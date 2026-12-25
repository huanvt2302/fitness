//! Connects the interface and Android to the mobile core. Contains no business rules.

#[cfg(any(target_os = "android", test))]
mod bridge;
mod commands;
mod core;
mod health_commands;
mod health_source;
#[cfg(target_os = "android")]
mod jni;
mod run_commands;
mod spike;

use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(run_commands::Watcher::default());
            app.manage(tauri::async_runtime::block_on(core::Core::get(&dir))?);
            Ok(())
        })
        .plugin(navigation_guard())
        .plugin(tauri_plugin_android_platform::init())
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::activity_create,
            commands::activity_list,
            health_commands::health_status,
            health_commands::health_request_permissions,
            health_commands::health_sync,
            run_commands::run_current,
            run_commands::run_start,
            run_commands::run_pause,
            run_commands::run_resume,
            run_commands::run_finish,
            run_commands::run_recover,
            run_commands::run_watch,
            spike::spike_reminders
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| match event {
            // Tauri ends the process when its last window closes. That would also end an active run,
            // so Android decides when the process ends.
            RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
            #[cfg(target_os = "android")]
            RunEvent::ActivityRequested { activity_id, .. } => reopen_window(app, activity_id),
            _ => {
                let _ = app;
            }
        }),
        Err(error) => panic!("the app could not start: {error}"),
    }
}

/// Opens the interface in a new Android screen: after a run kept the process alive, or when Android recreates
/// the screen. The old screen can still exist then, so each one needs its own window label.
#[cfg(target_os = "android")]
fn reopen_window(app: &tauri::AppHandle, activity_id: i32) {
    let Some(config) = app.config().app.windows.first() else { return };
    let mut config = config.clone();
    config.label = format!("main-{activity_id}");
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)
        .and_then(|builder| builder.activity_id(activity_id).build());
    if let Err(error) = window {
        eprintln!("the window could not open again: {error}");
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
