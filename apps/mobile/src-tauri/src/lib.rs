//! Connects the interface and Android to the mobile core. Contains no business rules.

mod commands;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(tauri::async_runtime::block_on(state::AppState::open(&dir))?);
            Ok(())
        })
        .plugin(navigation_guard())
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::activity_create,
            commands::activity_list
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        panic!("the app could not start: {error}");
    }
}

/// Only bundled pages may open in the WebView.
fn navigation_guard<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|_, url| is_bundled_page(url.scheme(), url.host_str()))
        .build()
}

fn is_bundled_page(scheme: &str, host: Option<&str>) -> bool {
    let bundled = scheme == "tauri" || (scheme == "http" && host == Some("tauri.localhost"));
    let dev_server = cfg!(debug_assertions) && scheme == "http";
    bundled || dev_server
}

#[cfg(test)]
mod tests {
    use super::is_bundled_page;

    #[test]
    fn remote_pages_are_refused() {
        assert!(is_bundled_page("tauri", Some("localhost")));
        assert!(is_bundled_page("http", Some("tauri.localhost")));
        for scheme in ["https", "file", "data", "javascript"] {
            assert!(!is_bundled_page(scheme, Some("example.com")));
        }
    }
}
