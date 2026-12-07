//! Desktop shell: a native window showing the web app from `build/web`.
//!
//! Everything (emulation, storage, input, audio) runs inside the webview exactly
//! as in the browser; this binary provides the window, the installer and the
//! launch bridge (`bridge.rs`), the few native commands the page may call.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod games;
mod runs;
mod saves;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            bridge::setup(app.handle());
            Ok(())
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pipit");
}
