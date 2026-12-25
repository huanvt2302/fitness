/// Each needs a permission in `capabilities/`. Anything else is refused.
const COMMANDS: &[&str] = &[
    "app_status",
    "activity_create",
    "activity_list",
    "health_status",
    "health_request_permissions",
    "health_sync",
    "run_current",
    "run_start",
    "run_pause",
    "run_resume",
    "run_finish",
    "run_recover",
    "run_watch",
    "spike_reminders",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .unwrap_or_else(|error| panic!("tauri build failed: {error:#}"));
}
