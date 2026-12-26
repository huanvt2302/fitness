//! Connects the interface and Android to the mobile core. Contains no business rules.

mod android;
#[cfg(any(target_os = "android", test))]
mod bridge;
mod build_settings;
mod commands;
mod core;
mod data_commands;
mod fitness_commands;
mod group_commands;
mod health_commands;
mod health_source;
#[cfg(target_os = "android")]
mod jni;
mod media;
#[cfg(test)]
mod phone;
mod photo_commands;
mod run_commands;
mod social_commands;
mod watch;
mod widget_commands;

use tauri::{
    App, Manager, RunEvent, WebviewWindowBuilder,
    webview::{PermissionKind, PermissionResponse},
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .setup(setup)
        .on_permission_request(|_, kind| page_permission(kind))
        .register_asynchronous_uri_scheme_protocol(media::SCHEME, media::answer)
        .plugin(navigation_guard())
        .plugin(tauri_plugin_android_platform::init())
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::activity_list,
            fitness_commands::activity_create,
            fitness_commands::activity_get,
            fitness_commands::activity_update,
            fitness_commands::activity_delete,
            fitness_commands::session_current,
            fitness_commands::timer_start,
            fitness_commands::session_pause,
            fitness_commands::session_resume,
            fitness_commands::session_finish,
            fitness_commands::session_discard,
            fitness_commands::exercise_list,
            fitness_commands::exercise_save,
            fitness_commands::exercise_archive,
            fitness_commands::exercise_history,
            fitness_commands::routine_list,
            fitness_commands::routine_save,
            fitness_commands::routine_archive,
            fitness_commands::gym_suggest,
            fitness_commands::gym_start,
            fitness_commands::gym_exercise_add,
            fitness_commands::gym_exercise_remove,
            fitness_commands::gym_set_save,
            fitness_commands::gym_set_delete,
            fitness_commands::gym_rest,
            fitness_commands::guided_set_done,
            fitness_commands::guided_show,
            fitness_commands::quick_log_save,
            fitness_commands::screen_keep_on,
            fitness_commands::schedule_get,
            fitness_commands::schedule_save,
            fitness_commands::schedule_end,
            fitness_commands::plan_get,
            fitness_commands::occurrence_change,
            fitness_commands::reminder_status,
            fitness_commands::reminder_update,
            fitness_commands::reminder_ask_permission,
            fitness_commands::phone_page_open,
            fitness_commands::analytics_get,
            fitness_commands::recap_get,
            fitness_commands::training_get,
            fitness_commands::goal_list,
            fitness_commands::goal_save,
            fitness_commands::goal_end,
            fitness_commands::habit_save,
            fitness_commands::habit_archive,
            fitness_commands::habit_check,
            health_commands::health_status,
            health_commands::health_request_permissions,
            health_commands::health_sync,
            health_commands::health_disconnect,
            health_commands::health_open,
            health_commands::health_steps,
            health_commands::activity_origin,
            health_commands::overlap_resolve,
            run_commands::run_check,
            run_commands::run_current,
            run_commands::run_start,
            run_commands::run_pause,
            run_commands::run_resume,
            run_commands::run_finish,
            run_commands::run_discard,
            run_commands::run_list,
            run_commands::run_get,
            run_commands::run_route,
            run_commands::run_delete_route,
            run_commands::run_watch,
            watch::app_watch,
            data_commands::data_overview,
            data_commands::data_export_prepare,
            data_commands::data_export_save,
            data_commands::data_import_open,
            data_commands::data_import_apply,
            data_commands::data_transfer_cancel,
            data_commands::data_delete_local,
            data_commands::problem_list,
            data_commands::problem_clear,
            data_commands::problem_report,
            social_commands::auth_sign_in_google,
            social_commands::auth_sign_out,
            social_commands::profile_create,
            social_commands::profile_me,
            social_commands::profile_update,
            social_commands::profile_set_avatar,
            social_commands::profile_get,
            social_commands::friends_search,
            social_commands::friends_list,
            social_commands::friends_request,
            social_commands::friends_respond,
            social_commands::friends_cancel,
            social_commands::friends_remove,
            social_commands::friends_set_close,
            social_commands::friends_set_blocked,
            social_commands::invite_create,
            social_commands::invite_cancel_all,
            social_commands::invite_accept,
            photo_commands::media_pick,
            photo_commands::media_capture,
            social_commands::media_discard,
            social_commands::feed_list,
            social_commands::post_list,
            social_commands::post_get,
            social_commands::post_publish,
            social_commands::post_pending,
            social_commands::post_retry,
            social_commands::post_cancel,
            social_commands::post_update,
            social_commands::post_delete,
            social_commands::post_set_hidden,
            social_commands::comment_list,
            social_commands::comment_create,
            social_commands::comment_delete,
            social_commands::reaction_set,
            social_commands::report_create,
            social_commands::settings_get,
            social_commands::settings_update,
            social_commands::account_delete_content,
            social_commands::account_delete,
            group_commands::group_list,
            group_commands::group_get,
            group_commands::group_create,
            group_commands::group_rename,
            group_commands::group_delete,
            group_commands::group_leave,
            group_commands::group_answer,
            group_commands::group_invite,
            group_commands::group_remove,
            group_commands::group_hand_over,
            group_commands::group_posts,
            group_commands::challenge_create,
            group_commands::challenge_delete,
            group_commands::challenge_preview,
            group_commands::challenge_share,
            group_commands::challenge_take_back,
            group_commands::event_save,
            group_commands::event_delete,
            group_commands::event_answer,
            group_commands::notification_list,
            group_commands::notification_unread,
            group_commands::notification_seen,
            group_commands::journey_get,
            fitness_commands::personal_get,
            fitness_commands::personal_save,
            fitness_commands::program_list,
            fitness_commands::companion_get,
            fitness_commands::companion_seen,
            fitness_commands::coach_get,
            fitness_commands::coach_agree,
            fitness_commands::coach_withdraw,
            fitness_commands::coach_save_plan,
            fitness_commands::coach_end_plan,
            fitness_commands::coach_review_get,
            fitness_commands::coach_review_use,
            group_commands::coach_service,
            group_commands::coach_ask_plan,
            group_commands::coach_review_ask,
            group_commands::journey_read_photos,
            widget_commands::widget_status,
            widget_commands::widget_update,
            widget_commands::widget_add
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| match event {
            // Tauri ends the process when its last window closes. That would also end an active run,
            // so Android decides when the process ends.
            RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
            // The phone may have a connection again.
            #[cfg(target_os = "android")]
            RunEvent::WindowEvent { event: tauri::WindowEvent::Resumed, .. } => {
                app.state::<watch::Watchers>().visible.send_replace(true);
                let core = app.state::<fitness_mobile_core::MobileCore>().inner().clone();
                tauri::async_runtime::spawn(async move { core.resume().await });
            }
            #[cfg(target_os = "android")]
            RunEvent::WindowEvent { event: tauri::WindowEvent::Suspended, .. } => {
                app.state::<watch::Watchers>().visible.send_replace(false);
            }
            #[cfg(target_os = "android")]
            RunEvent::ActivityRequested { activity_id, .. } => reopen_window(app, activity_id),
            _ => {
                let _ = app;
            }
        }),
        Err(error) => panic!("the app could not start: {error}"),
    }
}

/// Opens the window last, because its page calls commands at once and they need the core.
fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    let core = tauri::async_runtime::block_on(core::get(&dir))?;
    app.manage(watch::Watchers::default());
    app.manage(media::Downloads::default());
    app.manage(core.clone());
    android::start(app.handle(), core.clone());
    if let Some(window) = app.config().app.windows.first() {
        WebviewWindowBuilder::from_config(app, window)?.build()?;
    }
    Ok(())
}

/// Opens the interface in a new Android screen: after a run kept the process alive, or when Android recreates
/// the screen. The old screen can still exist then, so each one needs its own window label.
#[cfg(target_os = "android")]
fn reopen_window(app: &tauri::AppHandle, activity_id: i32) {
    let Some(config) = app.config().app.windows.first() else { return };
    let mut config = config.clone();
    config.label = format!("main-{activity_id}");
    let window = WebviewWindowBuilder::from_config(app, &config)
        .and_then(|builder| builder.activity_id(activity_id).build());
    if let Err(error) = window {
        eprintln!("the window could not open again: {error}");
    }
}

/// The page needs no camera, microphone or position. Without this, Android gives it the precise position as soon
/// as the person has allowed it for runs.
fn page_permission(_: PermissionKind) -> PermissionResponse {
    PermissionResponse::Deny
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
    use super::*;

    #[test]
    fn the_page_gets_no_permission() {
        for kind in [PermissionKind::Geolocation, PermissionKind::Camera, PermissionKind::Microphone] {
            assert!(matches!(page_permission(kind), PermissionResponse::Deny));
        }
    }

    #[test]
    fn remote_pages_are_refused() {
        assert!(is_bundled_page("tauri", Some("localhost")));
        assert!(is_bundled_page("http", Some("tauri.localhost")));
        for scheme in ["https", "file", "data", "javascript"] {
            assert!(!is_bundled_page(scheme, Some("example.com")));
        }
    }
}
