fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["app_status", "activity_create", "activity_list"]),
    ))
    .unwrap_or_else(|error| panic!("tauri build failed: {error:#}"));
}
