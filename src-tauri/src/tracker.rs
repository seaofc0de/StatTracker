use crate::db::{Database, PendingBatch};
use chrono::{Local, Timelike};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use sysinfo::Networks;

const IDLE_THRESHOLD_MS: u32 = 180_000; // 3 dakika

#[derive(Debug, Clone, Serialize)]
pub struct TrackingStatus {
    pub paused: bool,
    pub is_idle: bool,
    pub current_app: String,
    pub current_title: String,
    pub live_rx_bps: u64,
    pub live_tx_bps: u64,
    pub db_path: String,
}

pub struct TrackerState {
    pub paused: AtomicBool,
    pub is_idle: AtomicBool,
    pub live_rx_bps: AtomicU64,
    pub live_tx_bps: AtomicU64,
    pub current_app: Mutex<String>,
    pub current_title: Mutex<String>,
    pub bg_allowlist: Mutex<HashSet<String>>,
    pub pending: Mutex<PendingBatch>,
    pub db: Arc<Database>,
}

static GLOBAL_TRACKER: OnceLock<Arc<TrackerState>> = OnceLock::new();

impl TrackerState {
    pub fn new(db: Arc<Database>) -> Arc<Self> {
        let now = Local::now();
        let allowlist = db.get_bg_allowlist();
        let state = Arc::new(Self {
            paused: AtomicBool::new(false),
            is_idle: AtomicBool::new(false),
            live_rx_bps: AtomicU64::new(0),
            live_tx_bps: AtomicU64::new(0),
            current_app: Mutex::new(String::new()),
            current_title: Mutex::new(String::new()),
            bg_allowlist: Mutex::new(allowlist),
            pending: Mutex::new(PendingBatch {
                date: now.format("%Y-%m-%d").to_string(),
                hour: now.hour(),
                ..Default::default()
            }),
            db,
        });
        let _ = GLOBAL_TRACKER.set(state.clone());
        state
    }

    pub fn status(&self) -> TrackingStatus {
        TrackingStatus {
            paused: self.paused.load(Ordering::Relaxed),
            is_idle: self.is_idle.load(Ordering::Relaxed),
            current_app: self.current_app.lock().map(|s| s.clone()).unwrap_or_default(),
            current_title: self.current_title.lock().map(|s| s.clone()).unwrap_or_default(),
            live_rx_bps: self.live_rx_bps.load(Ordering::Relaxed),
            live_tx_bps: self.live_tx_bps.load(Ordering::Relaxed),
            db_path: crate::db::data_dir().join("stattracker.db").to_string_lossy().to_string(),
        }
    }

    pub fn flush_now(&self) {
        let snapshot = {
            let mut p = match self.pending.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let now = Local::now();
            let old = std::mem::replace(
                &mut *p,
                PendingBatch {
                    date: now.format("%Y-%m-%d").to_string(),
                    hour: now.hour(),
                    ..Default::default()
                },
            );
            old
        };
        let _ = self.db.flush(&snapshot);
    }

    fn record_key(&self, key_name: String) {
        if self.paused.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut p) = self.pending.lock() {
            p.key_presses += 1;
            *p.keys.entry(key_name).or_insert(0) += 1;
        }
    }

    fn record_click(&self, button_name: &'static str) {
        if self.paused.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut p) = self.pending.lock() {
            p.mouse_clicks += 1;
            *p.mouse_buttons.entry(button_name.to_string()).or_insert(0) += 1;
        }
    }

    fn record_scroll(&self) {
        if self.paused.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut p) = self.pending.lock() {
            p.scroll_ticks += 1;
        }
    }
}

pub fn start_tracking(state: Arc<TrackerState>) {
    // 1. Low-level Windows input hook thread (keyboard counts + mouse clicks/scroll)
    #[cfg(windows)]
    thread::Builder::new()
        .name("stattracker-input-hook".into())
        .spawn(|| {
            win_hooks::run_hook_loop();
        })
        .ok();

    // 2. 1-second sampler thread (active app, idle state, network bytes, periodic DB flush)
    thread::Builder::new()
        .name("stattracker-sampler".into())
        .spawn(move || {
            let mut networks = Networks::new_with_refreshed_list();
            let (mut prev_rx, mut prev_tx) = sum_non_loopback(&networks);

            let mut ticks_since_flush: u32 = 0;

            loop {
                thread::sleep(Duration::from_secs(1));

                let paused = state.paused.load(Ordering::Relaxed);
                networks.refresh(true);
                let (cur_rx, cur_tx) = sum_non_loopback(&networks);
                let delta_rx = cur_rx.saturating_sub(prev_rx);
                let delta_tx = cur_tx.saturating_sub(prev_tx);
                prev_rx = cur_rx;
                prev_tx = cur_tx;

                state.live_rx_bps.store(delta_rx, Ordering::Relaxed);
                state.live_tx_bps.store(delta_tx, Ordering::Relaxed);

                if paused {
                    continue;
                }

                let now = Local::now();
                let cur_date = now.format("%Y-%m-%d").to_string();
                let cur_hour = now.hour();

                #[cfg(windows)]
                let idle = win_hooks::is_user_idle(IDLE_THRESHOLD_MS);
                #[cfg(not(windows))]
                let idle = false;

                state.is_idle.store(idle, Ordering::Relaxed);

                #[cfg(windows)]
                let (app_name, exe_path, title) = win_hooks::active_window_info();
                #[cfg(not(windows))]
                let (app_name, exe_path, title) = (String::new(), String::new(), String::new());

                #[cfg(windows)]
                let open_bg_apps = win_hooks::open_window_apps();
                #[cfg(not(windows))]
                let open_bg_apps: Vec<(String, String, String)> = Vec::new();

                if !app_name.is_empty() {
                    if let Ok(mut g) = state.current_app.lock() {
                        *g = app_name.clone();
                    }
                }
                if let Ok(mut g) = state.current_title.lock() {
                    *g = title.clone();
                }

                let mut need_rollover_flush = None;
                if let Ok(mut p) = state.pending.lock() {
                    if p.date != cur_date || p.hour != cur_hour {
                        need_rollover_flush = Some(std::mem::replace(
                            &mut *p,
                            PendingBatch {
                                date: cur_date,
                                hour: cur_hour,
                                ..Default::default()
                            },
                        ));
                    }

                    p.bytes_rx += delta_rx;
                    p.bytes_tx += delta_tx;

                    if idle {
                        p.idle_seconds += 1;
                    } else {
                        p.active_seconds += 1;
                        if !app_name.is_empty() {
                            let entry = p
                                .apps
                                .entry(app_name.clone())
                                .or_insert_with(|| (exe_path.clone(), title.clone(), 0, 0));
                            if !exe_path.is_empty() {
                                entry.0 = exe_path.clone();
                            }
                            if !title.is_empty() {
                                entry.1 = title.clone();
                            }
                            entry.2 += 1;
                        }
                    }

                    // Yalnızca izin listesindeki (ör. Spotify, Discord) arka plan uygulamalarını say
                    let allow = state
                        .bg_allowlist
                        .lock()
                        .map(|s| s.clone())
                        .unwrap_or_default();
                    for (bg_name, bg_exe, bg_title) in open_bg_apps {
                        if bg_name.is_empty()
                            || (!idle && bg_name == app_name)
                            || !allow.contains(&bg_name)
                        {
                            continue;
                        }
                        let entry = p
                            .apps
                            .entry(bg_name)
                            .or_insert_with(|| (bg_exe.clone(), bg_title.clone(), 0, 0));
                        if entry.0.is_empty() && !bg_exe.is_empty() {
                            entry.0 = bg_exe;
                        }
                        if entry.1.is_empty() && !bg_title.is_empty() {
                            entry.1 = bg_title;
                        }
                        entry.3 += 1;
                    }
                }

                if let Some(old_batch) = need_rollover_flush {
                    let _ = state.db.flush(&old_batch);
                }

                ticks_since_flush += 1;
                if ticks_since_flush >= 5 {
                    ticks_since_flush = 0;
                    state.flush_now();
                }
            }
        })
        .ok();
}

fn sum_non_loopback(networks: &Networks) -> (u64, u64) {
    let mut rx: u64 = 0;
    let mut tx: u64 = 0;
    for (name, data) in networks {
        let lower = name.to_lowercase();
        if lower.contains("loopback") || lower.contains("pseudo-interface") {
            continue;
        }
        rx = rx.saturating_add(data.total_received());
        tx = tx.saturating_add(data.total_transmitted());
    }
    (rx, tx)
}

#[cfg(windows)]
mod win_hooks {
    use super::GLOBAL_TRACKER;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, EnumWindows, GetForegroundWindow, GetMessageW,
        GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetWindowsHookExW,
        TranslateMessage, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
        WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
        WM_XBUTTONDOWN,
    };

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && (wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize) {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            let name = vk_to_name(kb.vkCode);
            if let Some(tracker) = GLOBAL_TRACKER.get() {
                tracker.record_key(name);
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            if let Some(tracker) = GLOBAL_TRACKER.get() {
                match wparam as u32 {
                    WM_LBUTTONDOWN => tracker.record_click("Left Click"),
                    WM_RBUTTONDOWN => tracker.record_click("Right Click"),
                    WM_MBUTTONDOWN => tracker.record_click("Middle Click"),
                    WM_XBUTTONDOWN => {
                        let ms = &*(lparam as *const MSLLHOOKSTRUCT);
                        let xbutton = ((ms.mouseData >> 16) & 0xFFFF) as u16;
                        match xbutton {
                            1 => tracker.record_click("Mouse Side 1"),
                            2 => tracker.record_click("Mouse Side 2"),
                            _ => tracker.record_click("Mouse Side"),
                        }
                    }
                    WM_MOUSEWHEEL => tracker.record_scroll(),
                    _ => {}
                }
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    pub fn run_hook_loop() {
        unsafe {
            let hmod = GetModuleHandleW(null());
            let _kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0);
            let _ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    pub fn is_user_idle(threshold_ms: u32) -> bool {
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii) != 0 {
                let now = GetTickCount();
                now.wrapping_sub(lii.dwTime) >= threshold_ms
            } else {
                false
            }
        }
    }

    pub fn active_window_info() -> (String, String, String) {
        unsafe {
            let hwnd = GetForegroundWindow();
            window_info_for_hwnd(hwnd)
        }
    }

    pub fn open_window_apps() -> Vec<(String, String, String)> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let (app_name, exe_path, title) = window_info_for_hwnd(hwnd);
            if app_name.is_empty() || title.is_empty() {
                return 1;
            }
            // Windows kabuk / arka plan yardımcı pencerelerini filtrele
            if matches!(
                title.as_str(),
                "Program Manager"
                    | "Windows Input Experience"
                    | "Microsoft Text Input Application"
                    | "Settings"
            ) {
                return 1;
            }
            let map = &mut *(lparam as *mut std::collections::HashMap<String, (String, String)>);
            map.entry(app_name).or_insert((exe_path, title));
            1
        }

        let mut map: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        unsafe {
            EnumWindows(Some(enum_proc), &mut map as *mut _ as LPARAM);
        }
        map.into_iter()
            .map(|(name, (exe, title))| (name, exe, title))
            .collect()
    }

    unsafe fn window_info_for_hwnd(hwnd: HWND) -> (String, String, String) {
        if hwnd.is_null() {
            return (String::new(), String::new(), String::new());
        }

        let mut title_buf = [0u16; 256];
        let title_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return (String::new(), String::new(), title);
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return (String::new(), String::new(), title);
        }

        let mut path_buf = [0u16; 512];
        let mut size = path_buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, path_buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);

        if ok == 0 || size == 0 {
            return (String::new(), String::new(), title);
        }

        let exe_path = String::from_utf16_lossy(&path_buf[..size as usize]);
        let app_name = friendly_app_name(&exe_path);
        (app_name, exe_path, title)
    }

    fn friendly_app_name(exe_path: &str) -> String {
        let stem = Path::new(exe_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown");

        match stem.to_lowercase().as_str() {
            "code" => "VS Code".to_string(),
            "chrome" => "Google Chrome".to_string(),
            "msedge" => "Microsoft Edge".to_string(),
            "firefox" => "Firefox".to_string(),
            "brave" => "Brave".to_string(),
            "opera" => "Opera".to_string(),
            "discord" => "Discord".to_string(),
            "spotify" => "Spotify".to_string(),
            "slack" => "Slack".to_string(),
            "teams" | "ms-teams" => "Microsoft Teams".to_string(),
            "explorer" => "File Explorer".to_string(),
            "windowsterminal" | "wt" => "Terminal".to_string(),
            "powershell" | "pwsh" => "PowerShell".to_string(),
            "cmd" => "Command Prompt".to_string(),
            "notepad" => "Notepad".to_string(),
            "steam" | "steamwebhelper" => "Steam".to_string(),
            "telegram" => "Telegram".to_string(),
            "whatsapp" => "WhatsApp".to_string(),
            "antigravity" => "Antigravity".to_string(),
            "stattracker" | "nabiz" => "StatTracker".to_string(),
            _ => {
                let mut chars = stem.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => "Unknown".to_string(),
                }
            }
        }
    }

    fn vk_to_name(vk: u32) -> String {
        match vk {
            0x08 => "Backspace".into(),
            0x09 => "Tab".into(),
            0x0D => "Enter".into(),
            0x10 | 0xA0 => "Shift".into(),
            0xA1 => "RShift".into(),
            0x11 | 0xA2 => "Ctrl".into(),
            0xA3 => "RCtrl".into(),
            0x12 | 0xA4 => "Alt".into(),
            0xA5 => "AltGr".into(),
            0x14 => "CapsLock".into(),
            0x1B => "Esc".into(),
            0x20 => "Space".into(),
            0x21 => "PgUp".into(),
            0x22 => "PgDn".into(),
            0x23 => "End".into(),
            0x24 => "Home".into(),
            0x25 => "Left".into(),
            0x26 => "Up".into(),
            0x27 => "Right".into(),
            0x28 => "Down".into(),
            0x2C => "PrtSc".into(),
            0x2D => "Insert".into(),
            0x2E => "Delete".into(),
            0x5B | 0x5C => "Win".into(),
            0x30..=0x39 => ((vk as u8) as char).to_string(),
            0x41..=0x5A => ((vk as u8) as char).to_string(),
            0x60..=0x69 => format!("Num{}", vk - 0x60),
            0x70..=0x7B => format!("F{}", vk - 0x6F),
            0xBA => "Ş".into(),
            0xBB => "=".into(),
            0xBC => "Ö".into(),
            0xBD => "-".into(),
            0xBE => "Ç".into(),
            0xBF => ".".into(),
            0xC0 => "\"".into(),
            0xDB => "Ğ".into(),
            0xDC => ",".into(),
            0xDD => "Ü".into(),
            0xDE => "İ".into(),
            _ => format!("K{:X}", vk),
        }
    }
}
