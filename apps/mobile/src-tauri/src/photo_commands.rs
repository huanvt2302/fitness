use fitness_contracts::{ErrorCode, IpcError, MediaDraft};
use fitness_domain::ValidationError;
use fitness_mobile_core::MobileCore;
use tauri::{AppHandle, State};
use tauri_plugin_android_platform::{AndroidPlatformExt, Photo, PhotoError};

use crate::{
    commands::{Reply, failed},
    health_commands::platform_failed,
};

#[tauri::command]
pub async fn media_pick(app: AppHandle, core: State<'_, MobileCore>) -> Reply<Option<MediaDraft>> {
    // Otherwise the person would choose a picture that nobody can keep.
    core.signed_in().await.map_err(failed)?;
    keep(&core, app.android_platform().photo_pick().await).await
}

#[tauri::command]
pub async fn media_capture(app: AppHandle, core: State<'_, MobileCore>) -> Reply<Option<MediaDraft>> {
    core.signed_in().await.map_err(failed)?;
    keep(&core, app.android_platform().photo_capture().await).await
}

async fn keep(core: &MobileCore, photo: Result<Option<Photo>, PhotoError>) -> Reply<Option<MediaDraft>> {
    let photo = match photo {
        Ok(Some(photo)) => photo,
        // After a second fast tap the first request still brings the picture.
        Ok(None) | Err(PhotoError::Busy) => return Ok(None),
        Err(error) => return Err(photo_failed(error)),
    };
    core.accept_picture(&photo.path).await.map(Some).map_err(failed)
}

fn photo_failed(error: PhotoError) -> IpcError {
    match error {
        PhotoError::Unreadable => ValidationError { field: "file", reason: "notAnImage" }.into(),
        PhotoError::StorageFull => ErrorCode::Storage.into(),
        PhotoError::Platform(error) => platform_failed(error),
        PhotoError::Busy => ErrorCode::Conflict.into(),
    }
}

#[cfg(test)]
mod tests {
    use tauri_plugin_android_platform::PlatformError;

    use super::*;

    #[test]
    fn each_failure_has_its_own_code() {
        let unreadable = photo_failed(PhotoError::Unreadable);
        assert_eq!(unreadable.code, ErrorCode::Validation);
        assert_eq!((&*unreadable.fields[0].field, &*unreadable.fields[0].reason), ("file", "notAnImage"));
        assert_eq!(photo_failed(PhotoError::StorageFull).code, ErrorCode::Storage);
        let no_camera = photo_failed(PhotoError::Platform(PlatformError::Unavailable));
        assert_eq!(no_camera.code, ErrorCode::CapabilityUnavailable);
    }
}
