mod commands;
mod db;
mod tracker;

use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let database = Arc::new(db::Database::open().expect("Failed to initialize database"));
    let tracker_state = tracker::TrackerState::new(database);
    tracker::start_tracking(tracker_state.clone());

    let state_for_exit = tracker_state.clone();

    tauri::Builder::default()
        .manage(tracker_state)
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Show StatTracker", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("StatTracker — Usage Tracker")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _ = tray_builder.build(app);

            // Windows açılışında --autostart ile başladıysa pencereyi tepside gizli başlat
            if std::env::args().any(|a| a == "--autostart") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_stats,
            commands::get_tracking_status,
            commands::set_tracking_paused,
            commands::clear_all_data,
            commands::export_data_json,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::get_bg_allowlist,
            commands::set_app_bg_tracking,
        ])
        .build(tauri::generate_context!())
        .expect("Failed to start StatTracker")
        .run(move |_app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }) {
                state_for_exit.flush_now();
            }
        });
}
