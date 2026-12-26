#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::Phone;
use fitness_contracts::{ErrorCode, IpcError, Language, Settings, Theme};

const FOLLOW_PHONE: Settings =
    Settings { language: Language::System, theme: Theme::System, keep_screen_on: false };
const CHOSEN: Settings = Settings { language: Language::Vi, theme: Theme::Dark, keep_screen_on: true };

#[tokio::test]
async fn settings_belong_to_the_phone() {
    let phone = Phone::new().await;
    // Before `start`, signed out and without a connection.
    let core = phone.open().await;
    assert_eq!(core.settings(), FOLLOW_PHONE);
    assert_eq!(core.update_settings(CHOSEN).unwrap(), CHOSEN);
    let core = phone.start().await;
    core.sign_in_google().await.unwrap();
    core.sign_out().await.unwrap();
    assert_eq!(phone.open().await.settings(), CHOSEN);
}

#[tokio::test]
async fn a_damaged_or_unwritable_file_does_no_harm() {
    let phone = Phone::new().await;
    let core = phone.open().await;
    let file = phone.dir.path().join("settings.json");
    for bad in ["", "{", r#"{"language":"KLINGON","theme":"DARK"}"#] {
        std::fs::write(&file, bad).unwrap();
        assert_eq!(core.settings(), FOLLOW_PHONE, "{bad}");
    }
    core.update_settings(CHOSEN).unwrap();
    // The place for the new file is taken by a folder.
    std::fs::create_dir(phone.dir.path().join("settings.part")).unwrap();
    assert_eq!(IpcError::from(core.update_settings(FOLLOW_PHONE).unwrap_err()).code, ErrorCode::Storage);
    assert_eq!(core.settings(), CHOSEN);
}
