use chrono::{Duration, Local, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Default)]
pub struct PendingBatch {
    pub date: String,
    pub hour: u32,
    pub active_seconds: u64,
    pub idle_seconds: u64,
    pub key_presses: u64,
    pub mouse_clicks: u64,
    pub scroll_ticks: u64,
    pub bytes_rx: u64,
    pub bytes_tx: u64,
    pub apps: HashMap<String, (String, String, u64, u64)>, // app_name -> (exe_path, last_title, fg_seconds, bg_seconds)
    pub keys: HashMap<String, u64>,
    pub mouse_buttons: HashMap<String, u64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DashboardStats {
    pub range: String,
    pub start_date: String,
    pub end_date: String,
    pub active_seconds: u64,
    pub idle_seconds: u64,
    pub key_presses: u64,
    pub mouse_clicks: u64,
    pub scroll_ticks: u64,
    pub bytes_rx: u64,
    pub bytes_tx: u64,
    pub top_apps: Vec<AppStat>,
    pub top_keys: Vec<KeyStat>,
    pub mouse_buttons: Vec<MouseButtonStat>,
    pub hourly: Vec<HourlyStat>,
    pub daily: Vec<DailyStat>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MouseButtonStat {
    pub button_name: String,
    pub count: u64,
    pub share: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppStat {
    pub app_name: String,
    pub exe_path: String,
    pub last_title: String,
    pub seconds: u64,
    pub bg_seconds: u64,
    pub track_bg: bool,
    pub share: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct KeyStat {
    pub key_name: String,
    pub count: u64,
    pub share: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HourlyStat {
    pub hour: u32,
    pub active_seconds: u64,
    pub key_presses: u64,
    pub mouse_clicks: u64,
    pub bytes_rx: u64,
    pub bytes_tx: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DailyStat {
    pub date: String,
    pub active_seconds: u64,
    pub idle_seconds: u64,
    pub key_presses: u64,
    pub mouse_clicks: u64,
    pub bytes_rx: u64,
    pub bytes_tx: u64,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let dir = data_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create data directory: {e}"))?;
        let db_path = dir.join("stattracker.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Failed to open database: {e}"))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;

             CREATE TABLE IF NOT EXISTS daily_totals (
                 date TEXT PRIMARY KEY,
                 active_seconds INTEGER NOT NULL DEFAULT 0,
                 idle_seconds INTEGER NOT NULL DEFAULT 0,
                 key_presses INTEGER NOT NULL DEFAULT 0,
                 mouse_clicks INTEGER NOT NULL DEFAULT 0,
                 scroll_ticks INTEGER NOT NULL DEFAULT 0,
                 bytes_rx INTEGER NOT NULL DEFAULT 0,
                 bytes_tx INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS app_usage (
                 date TEXT NOT NULL,
                 app_name TEXT NOT NULL,
                 exe_path TEXT NOT NULL DEFAULT '',
                 last_title TEXT NOT NULL DEFAULT '',
                 seconds INTEGER NOT NULL DEFAULT 0,
                 bg_seconds INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (date, app_name)
             );

             CREATE TABLE IF NOT EXISTS key_counts (
                 date TEXT NOT NULL,
                 key_name TEXT NOT NULL,
                 count INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (date, key_name)
             );

             CREATE TABLE IF NOT EXISTS mouse_buttons (
                 date TEXT NOT NULL,
                 button_name TEXT NOT NULL,
                 count INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (date, button_name)
             );

             CREATE TABLE IF NOT EXISTS bg_allowlist (
                 app_name TEXT PRIMARY KEY
             );

             CREATE TABLE IF NOT EXISTS meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS hourly_activity (
                 date TEXT NOT NULL,
                 hour INTEGER NOT NULL,
                 active_seconds INTEGER NOT NULL DEFAULT 0,
                 key_presses INTEGER NOT NULL DEFAULT 0,
                 mouse_clicks INTEGER NOT NULL DEFAULT 0,
                 bytes_rx INTEGER NOT NULL DEFAULT 0,
                 bytes_tx INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (date, hour)
             );",
        )
        .map_err(|e| format!("Failed to initialize tables: {e}"))?;

        // Mevcut veritabanı için güvenli sütun ekleme (arka plan süresi)
        let _ = conn.execute(
            "ALTER TABLE app_usage ADD COLUMN bg_seconds INTEGER NOT NULL DEFAULT 0",
            [],
        );

        // İlk kurulumda varsayılan arka plan izin listesini yükle
        let seeded: Option<String> = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'bg_allowlist_seeded'",
                [],
                |r| r.get(0),
            )
            .ok();
        if seeded.is_none() {
            for default_app in [
                "Spotify",
                "Discord",
                "Slack",
                "Microsoft Teams",
                "Telegram",
                "WhatsApp",
            ] {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO bg_allowlist (app_name) VALUES (?1)",
                    params![default_app],
                );
            }
            let _ = conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('bg_allowlist_seeded', '1')",
                [],
            );
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn flush(&self, batch: &PendingBatch) -> Result<(), String> {
        let has_data = batch.active_seconds > 0
            || batch.idle_seconds > 0
            || batch.key_presses > 0
            || batch.mouse_clicks > 0
            || batch.scroll_ticks > 0
            || batch.bytes_rx > 0
            || batch.bytes_tx > 0
            || !batch.apps.is_empty()
            || !batch.keys.is_empty();

        if !has_data {
            return Ok(());
        }

        let mut conn = self.conn.lock().map_err(|_| "Database lock error".to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        tx.execute(
            "INSERT INTO daily_totals (date, active_seconds, idle_seconds, key_presses, mouse_clicks, scroll_ticks, bytes_rx, bytes_tx)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(date) DO UPDATE SET
                 active_seconds = active_seconds + excluded.active_seconds,
                 idle_seconds = idle_seconds + excluded.idle_seconds,
                 key_presses = key_presses + excluded.key_presses,
                 mouse_clicks = mouse_clicks + excluded.mouse_clicks,
                 scroll_ticks = scroll_ticks + excluded.scroll_ticks,
                 bytes_rx = bytes_rx + excluded.bytes_rx,
                 bytes_tx = bytes_tx + excluded.bytes_tx",
            params![
                batch.date,
                batch.active_seconds as i64,
                batch.idle_seconds as i64,
                batch.key_presses as i64,
                batch.mouse_clicks as i64,
                batch.scroll_ticks as i64,
                batch.bytes_rx as i64,
                batch.bytes_tx as i64,
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "INSERT INTO hourly_activity (date, hour, active_seconds, key_presses, mouse_clicks, bytes_rx, bytes_tx)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(date, hour) DO UPDATE SET
                 active_seconds = active_seconds + excluded.active_seconds,
                 key_presses = key_presses + excluded.key_presses,
                 mouse_clicks = mouse_clicks + excluded.mouse_clicks,
                 bytes_rx = bytes_rx + excluded.bytes_rx,
                 bytes_tx = bytes_tx + excluded.bytes_tx",
            params![
                batch.date,
                batch.hour as i64,
                batch.active_seconds as i64,
                batch.key_presses as i64,
                batch.mouse_clicks as i64,
                batch.bytes_rx as i64,
                batch.bytes_tx as i64,
            ],
        )
        .map_err(|e| e.to_string())?;

        for (app_name, (exe_path, last_title, seconds, bg_seconds)) in &batch.apps {
            tx.execute(
                "INSERT INTO app_usage (date, app_name, exe_path, last_title, seconds, bg_seconds)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(date, app_name) DO UPDATE SET
                     exe_path = CASE WHEN excluded.exe_path != '' THEN excluded.exe_path ELSE exe_path END,
                     last_title = CASE WHEN excluded.last_title != '' THEN excluded.last_title ELSE last_title END,
                     seconds = seconds + excluded.seconds,
                     bg_seconds = bg_seconds + excluded.bg_seconds",
                params![
                    batch.date,
                    app_name,
                    exe_path,
                    last_title,
                    *seconds as i64,
                    *bg_seconds as i64
                ],
            )
            .map_err(|e| e.to_string())?;
        }

        for (key_name, count) in &batch.keys {
            tx.execute(
                "INSERT INTO key_counts (date, key_name, count)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(date, key_name) DO UPDATE SET
                     count = count + excluded.count",
                params![batch.date, key_name, *count as i64],
            )
            .map_err(|e| e.to_string())?;
        }

        for (button_name, count) in &batch.mouse_buttons {
            tx.execute(
                "INSERT INTO mouse_buttons (date, button_name, count)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(date, button_name) DO UPDATE SET
                     count = count + excluded.count",
                params![batch.date, button_name, *count as i64],
            )
            .map_err(|e| e.to_string())?;
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_dashboard(&self, range: &str) -> Result<DashboardStats, String> {
        let conn = self.conn.lock().map_err(|_| "Database lock error".to_string())?;
        let (start_date, end_date) = if range == "all" {
            let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
            let first: Option<String> = conn
                .query_row("SELECT MIN(date) FROM daily_totals", [], |r| r.get(0))
                .ok()
                .flatten();
            (first.unwrap_or_else(|| today.clone()), today)
        } else {
            date_range(range)
        };

        let (active_seconds, idle_seconds, key_presses, mouse_clicks, scroll_ticks, bytes_rx, bytes_tx): (
            i64, i64, i64, i64, i64, i64, i64,
        ) = conn
            .query_row(
                "SELECT
                    COALESCE(SUM(active_seconds), 0),
                    COALESCE(SUM(idle_seconds), 0),
                    COALESCE(SUM(key_presses), 0),
                    COALESCE(SUM(mouse_clicks), 0),
                    COALESCE(SUM(scroll_ticks), 0),
                    COALESCE(SUM(bytes_rx), 0),
                    COALESCE(SUM(bytes_tx), 0)
                 FROM daily_totals
                 WHERE date BETWEEN ?1 AND ?2",
                params![start_date, end_date],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .map_err(|e| e.to_string())?;

        let allowlist = query_bg_allowlist(&conn);
        let top_apps = query_apps(&conn, &start_date, &end_date, 50, &allowlist)?;
        let top_keys = query_keys(&conn, &start_date, &end_date, 120)?;
        let mouse_buttons = query_mouse_buttons(&conn, &start_date, &end_date)?;

        // Hourly buckets 0..23
        let mut hourly_map: HashMap<u32, HourlyStat> = HashMap::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT hour,
                            SUM(active_seconds),
                            SUM(key_presses),
                            SUM(mouse_clicks),
                            SUM(bytes_rx),
                            SUM(bytes_tx)
                     FROM hourly_activity
                     WHERE date BETWEEN ?1 AND ?2
                     GROUP BY hour
                     ORDER BY hour ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok(HourlyStat {
                        hour: r.get::<_, i64>(0)? as u32,
                        active_seconds: r.get::<_, i64>(1)? as u64,
                        key_presses: r.get::<_, i64>(2)? as u64,
                        mouse_clicks: r.get::<_, i64>(3)? as u64,
                        bytes_rx: r.get::<_, i64>(4)? as u64,
                        bytes_tx: r.get::<_, i64>(5)? as u64,
                    })
                })
                .map_err(|e| e.to_string())?;
            for row in rows.flatten() {
                hourly_map.insert(row.hour, row);
            }
        }
        let hourly = (0..24)
            .map(|h| {
                hourly_map.remove(&h).unwrap_or(HourlyStat {
                    hour: h,
                    active_seconds: 0,
                    key_presses: 0,
                    mouse_clicks: 0,
                    bytes_rx: 0,
                    bytes_tx: 0,
                })
            })
            .collect();

        // Daily series
        let mut daily_map: HashMap<String, DailyStat> = HashMap::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT date, active_seconds, idle_seconds, key_presses, mouse_clicks, bytes_rx, bytes_tx
                     FROM daily_totals
                     WHERE date BETWEEN ?1 AND ?2
                     ORDER BY date ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok(DailyStat {
                        date: r.get(0)?,
                        active_seconds: r.get::<_, i64>(1)? as u64,
                        idle_seconds: r.get::<_, i64>(2)? as u64,
                        key_presses: r.get::<_, i64>(3)? as u64,
                        mouse_clicks: r.get::<_, i64>(4)? as u64,
                        bytes_rx: r.get::<_, i64>(5)? as u64,
                        bytes_tx: r.get::<_, i64>(6)? as u64,
                    })
                })
                .map_err(|e| e.to_string())?;
            for row in rows.flatten() {
                daily_map.insert(row.date.clone(), row);
            }
        }

        let start = NaiveDate::parse_from_str(&start_date, "%Y-%m-%d").unwrap_or_else(|_| Local::now().date_naive());
        let end = NaiveDate::parse_from_str(&end_date, "%Y-%m-%d").unwrap_or_else(|_| Local::now().date_naive());
        let mut daily = Vec::new();
        let mut cur = start;
        while cur <= end {
            let key = cur.format("%Y-%m-%d").to_string();
            daily.push(daily_map.remove(&key).unwrap_or(DailyStat {
                date: key,
                active_seconds: 0,
                idle_seconds: 0,
                key_presses: 0,
                mouse_clicks: 0,
                bytes_rx: 0,
                bytes_tx: 0,
            }));
            cur += Duration::days(1);
        }

        Ok(DashboardStats {
            range: range.to_string(),
            start_date,
            end_date,
            active_seconds: active_seconds.max(0) as u64,
            idle_seconds: idle_seconds.max(0) as u64,
            key_presses: key_presses.max(0) as u64,
            mouse_clicks: mouse_clicks.max(0) as u64,
            scroll_ticks: scroll_ticks.max(0) as u64,
            bytes_rx: bytes_rx.max(0) as u64,
            bytes_tx: bytes_tx.max(0) as u64,
            top_apps,
            top_keys,
            mouse_buttons,
            hourly,
            daily,
        })
    }

    pub fn clear_all(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "Database lock error".to_string())?;
        conn.execute_batch(
            "DELETE FROM daily_totals;
             DELETE FROM app_usage;
             DELETE FROM key_counts;
             DELETE FROM mouse_buttons;
             DELETE FROM hourly_activity;",
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn export_json(&self) -> Result<String, String> {
        let stats = self.get_dashboard("all")?;
        serde_json::to_string_pretty(&stats).map_err(|e| e.to_string())
    }

    pub fn get_bg_allowlist(&self) -> HashSet<String> {
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return HashSet::new(),
        };
        query_bg_allowlist(&conn)
    }

    pub fn set_app_bg_tracking(&self, app_name: &str, enabled: bool) -> Result<HashSet<String>, String> {
        let conn = self.conn.lock().map_err(|_| "Database lock error".to_string())?;
        if enabled {
            conn.execute(
                "INSERT OR IGNORE INTO bg_allowlist (app_name) VALUES (?1)",
                params![app_name],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM bg_allowlist WHERE app_name = ?1",
                params![app_name],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(query_bg_allowlist(&conn))
    }
}

fn query_bg_allowlist(conn: &Connection) -> HashSet<String> {
    let mut set = HashSet::new();
    if let Ok(mut stmt) = conn.prepare("SELECT app_name FROM bg_allowlist") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for name in rows.flatten() {
                set.insert(name);
            }
        }
    }
    set
}

fn query_apps(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
    limit: i64,
    allowlist: &HashSet<String>,
) -> Result<Vec<AppStat>, String> {
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(seconds), 0) FROM app_usage WHERE date BETWEEN ?1 AND ?2",
            params![start_date, end_date],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut stmt = conn
        .prepare(
            "SELECT app_name,
                    MAX(exe_path) as exe_path,
                    MAX(last_title) as last_title,
                    SUM(seconds) as total_sec,
                    SUM(bg_seconds) as total_bg_sec
             FROM app_usage
             WHERE date BETWEEN ?1 AND ?2
             GROUP BY app_name
             ORDER BY (total_sec + total_bg_sec) DESC, total_sec DESC
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![start_date, end_date, limit], |r| {
            let sec = r.get::<_, i64>(3)?.max(0) as u64;
            let bg_sec = r.get::<_, i64>(4)?.max(0) as u64;
            let share = if total > 0 {
                (sec as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            Ok(AppStat {
                app_name: r.get(0)?,
                exe_path: r.get(1)?,
                last_title: r.get(2)?,
                seconds: sec,
                bg_seconds: bg_sec,
                track_bg: false,
                share,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(rows
        .flatten()
        .map(|mut a| {
            a.track_bg = allowlist.contains(&a.app_name);
            a
        })
        .collect())
}

fn query_keys(conn: &Connection, start_date: &str, end_date: &str, limit: i64) -> Result<Vec<KeyStat>, String> {
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(count), 0) FROM key_counts WHERE date BETWEEN ?1 AND ?2",
            params![start_date, end_date],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut stmt = conn
        .prepare(
            "SELECT key_name, SUM(count) as total_cnt
             FROM key_counts
             WHERE date BETWEEN ?1 AND ?2
             GROUP BY key_name
             ORDER BY total_cnt DESC
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![start_date, end_date, limit], |r| {
            let cnt = r.get::<_, i64>(1)?.max(0) as u64;
            let share = if total > 0 {
                (cnt as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            Ok(KeyStat {
                key_name: r.get(0)?,
                count: cnt,
                share,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(rows.flatten().collect())
}

fn query_mouse_buttons(conn: &Connection, start_date: &str, end_date: &str) -> Result<Vec<MouseButtonStat>, String> {
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(count), 0) FROM mouse_buttons WHERE date BETWEEN ?1 AND ?2",
            params![start_date, end_date],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut stmt = conn
        .prepare(
            "SELECT button_name, SUM(count) as total_cnt
             FROM mouse_buttons
             WHERE date BETWEEN ?1 AND ?2
             GROUP BY button_name
             ORDER BY total_cnt DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![start_date, end_date], |r| {
            let cnt = r.get::<_, i64>(1)?.max(0) as u64;
            let share = if total > 0 {
                (cnt as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            Ok(MouseButtonStat {
                button_name: r.get(0)?,
                count: cnt,
                share,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(rows.flatten().collect())
}

fn date_range(range: &str) -> (String, String) {
    let today = Local::now().date_naive();
    let start = match range {
        "7d" => today - Duration::days(6),
        "30d" => today - Duration::days(29),
        _ => today,
    };
    (
        start.format("%Y-%m-%d").to_string(),
        today.format("%Y-%m-%d").to_string(),
    )
}

pub fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("StatTracker")
    } else {
        PathBuf::from(".").join("stattracker-data")
    }
}
