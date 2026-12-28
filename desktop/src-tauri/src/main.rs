//! Desktop shell: a native window showing the web app from `build/web`.
//!
//! Everything (emulation, storage, input, audio) runs inside the webview exactly
//! as in the browser; this binary provides the window, the installer and the
//! launch bridge (`bridge.rs`), the few native commands the page may call.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
#[cfg(windows)]
mod game_audio;
mod games;
mod host;
mod report;
mod runs;
mod saves;
mod self_build;

use tauri::{Manager, WindowEvent};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            bridge::setup(app.handle());
            self_build::setup(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            // A hosted game lives inside the main window: stop it before the
            // window goes, or it would run on with nowhere to draw.
            if window.label() == "main"
                && matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed)
            {
                window.app_handle().state::<bridge::Bridge>().kill_hosted();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bridge::pick_folder,
            bridge::check_executable,
            bridge::pick_infinite_fusion,
            bridge::list_registry,
            saves::list_save_slots,
            saves::pick_save_slot,
            bridge::forget,
            bridge::launch,
            bridge::stop,
            bridge::list_runs,
            bridge::host_place,
            bridge::host_key,
            bridge::host_focus,
            bridge::host_volume,
            report::open_report,
            self_build::desktop_build_available,
            self_build::desktop_build_start,
            self_build::desktop_build_cancel,
            self_build::desktop_build_restart,
            self_build::startup_intent,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pipit");
}
