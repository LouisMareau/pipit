// Listing the app's own commands makes Tauri generate an `allow-<command>`
// permission for each and refuse any call a capability does not grant
// (`capabilities/main.json`). Without the list every command is open to every
// page in every window.
const COMMANDS: &[&str] = &[
    "pick_folder",
    "check_executable",
    "pick_infinite_fusion",
    "list_registry",
    "list_save_slots",
    "pick_save_slot",
    "forget",
    "launch",
    "stop",
    "list_runs",
    "host_place",
    "host_key",
    "host_focus",
    "host_volume",
    "open_report",
    "desktop_build_available",
    "desktop_build_start",
    "desktop_build_cancel",
    "desktop_build_restart",
    "startup_intent",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run the Tauri build script");
}
