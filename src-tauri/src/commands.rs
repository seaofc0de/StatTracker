use crate::db::DashboardStats;
use crate::tracker::{TrackerState, TrackingStatus};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_dashboard_stats(
    range: String,
    tracker: State<'_, Arc<TrackerState>>,
) -> Result<DashboardStats, String> {
    tracker.flush_now();
    tracker.db.get_dashboard(&range)
}

#[tauri::command]
pub fn get_tracking_status(tracker: State<'_, Arc<TrackerState>>) -> TrackingStatus {
    tracker.status()
}

#[tauri::command]
pub fn set_tracking_paused(
    paused: bool,
    tracker: State<'_, Arc<TrackerState>>,
) -> TrackingStatus {
    tracker.paused.store(paused, Ordering::Relaxed);
    if paused {
        tracker.flush_now();
    }
    tracker.status()
}

#[tauri::command]
pub fn clear_all_data(tracker: State<'_, Arc<TrackerState>>) -> Result<(), String> {
    if let Ok(mut p) = tracker.pending.lock() {
        p.active_seconds = 0;
        p.idle_seconds = 0;
        p.key_presses = 0;
        p.mouse_clicks = 0;
        p.scroll_ticks = 0;
        p.bytes_rx = 0;
        p.bytes_tx = 0;
        p.apps.clear();
        p.keys.clear();
        p.mouse_buttons.clear();
    }
    tracker.db.clear_all()
}

#[tauri::command]
pub fn export_data_json(tracker: State<'_, Arc<TrackerState>>) -> Result<String, String> {
    tracker.flush_now();
    tracker.db.export_json()
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const AUTOSTART_REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_VALUE_NAME: &str = "StatTracker";

#[tauri::command]
pub fn get_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("reg")
            .args(["query", AUTOSTART_REG_KEY, "/v", AUTOSTART_VALUE_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = format!("\"{}\" --autostart", exe.to_string_lossy());
            let out = std::process::Command::new("reg")
                .args([
                    "add",
                    AUTOSTART_REG_KEY,
                    "/v",
                    AUTOSTART_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &value,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err("Failed to add startup entry".to_string());
            }
            Ok(true)
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", AUTOSTART_REG_KEY, "/v", AUTOSTART_VALUE_NAME, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            Ok(false)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(false)
    }
}

#[tauri::command]
pub fn get_bg_allowlist(tracker: State<'_, Arc<TrackerState>>) -> Vec<String> {
    let mut list: Vec<String> = tracker
        .bg_allowlist
        .lock()
        .map(|s| s.iter().cloned().collect())
        .unwrap_or_default();
    list.sort();
    list
}

#[tauri::command]
pub fn set_app_bg_tracking(
    app_name: String,
    enabled: bool,
    tracker: State<'_, Arc<TrackerState>>,
) -> Result<Vec<String>, String> {
    let updated = tracker.db.set_app_bg_tracking(&app_name, enabled)?;
    if let Ok(mut g) = tracker.bg_allowlist.lock() {
        *g = updated.clone();
    }
    let mut list: Vec<String> = updated.into_iter().collect();
    list.sort();
    Ok(list)
}
