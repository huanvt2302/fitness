fn main() {
    // No command is exposed: only the app's Rust code uses this plugin.
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
