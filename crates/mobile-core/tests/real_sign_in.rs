//! Checks the sign-in protocol against the real service. Needs `services/dev/up.sh`. Run it with
//! `cargo test -p fitness-mobile-core --test real_sign_in -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::process::Command;

use common::{Phone, eventually};
use fitness_contracts::{ErrorCode, IpcError, SessionState};
use fitness_mobile_core::{BuildSettings, MobileCore, Notice};
use serde_json::{Value, json};
use uuid::Uuid;

const AUTH: &str = "http://localhost:55909";

fn nonce() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Puts a token where a debug build looks for it.
fn google_gives(phone: &Phone, name: &str, in_token: &str, sent: &str) {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../services/dev/id-token.py");
    let output = Command::new("python3").args([script, name, in_token]).output().unwrap();
    assert!(output.status.success(), "id-token.py failed");
    let token = String::from_utf8(output.stdout).unwrap();
    std::fs::write(phone.dir.path().join("dev-id-token"), format!("{}\n{sent}\n", token.trim())).unwrap();
}

async fn sign_in(phone: &Phone, core: &MobileCore, name: &str) -> Uuid {
    let nonce = nonce();
    google_gives(phone, name, &nonce, &nonce);
    assert!(core.sign_in_google().await.unwrap().is_some());
    core.account().unwrap().id
}

fn stored_refresh_token(phone: &Phone) -> String {
    let saved: Value = serde_json::from_str(&phone.vault.values.lock().unwrap()["session"]).unwrap();
    saved["refresh_token"].as_str().unwrap().to_owned()
}

fn last_access_token(phone: &Phone) -> String {
    phone.server.with(|s| s.seen.last().unwrap().token.clone().unwrap())
}

/// The `error_code` for a refresh token, straight from the service.
async fn refresh_error(refresh_token: &str) -> String {
    let url = format!("{AUTH}/token?grant_type=refresh_token");
    let request = reqwest::Client::new().post(url).json(&json!({ "refresh_token": refresh_token }));
    let answer: Value = request.send().await.unwrap().json().await.unwrap();
    answer["error_code"].as_str().unwrap_or("none").to_owned()
}

#[tokio::test]
#[ignore = "needs the local services of services/dev"]
async fn the_real_service_follows_the_protocol() {
    let phone = Phone::new().await;
    let settings = BuildSettings {
        auth_url: Some(AUTH.into()),
        dev_issuer: Some("http://issuer".into()),
        ..phone.settings()
    };
    let core = MobileCore::open(phone.dir.path(), phone.clock.clone(), settings).await.unwrap();
    core.start(phone.platform()).await;
    let name = format!("core-{}", Uuid::new_v4().simple());

    // No token file stands for a closed sheet.
    assert_eq!(core.sign_in_google().await.unwrap(), None);

    // A token made for another nonce is refused.
    google_gives(&phone, &name, &nonce(), &nonce());
    let refused = IpcError::from(core.sign_in_google().await.unwrap_err());
    assert_eq!((refused.code, phone.active()), (ErrorCode::Unauthenticated, None));

    // Sign-in, and the same person again after a sign-out.
    let id = sign_in(&phone, &core, &name).await;
    phone.server.with(|s| s.anyone = Some(id));
    phone.server.add_profile(id, "an");
    core.my_profile().await.unwrap();
    assert_eq!(core.app_status("1").await.unwrap().session, SessionState::SignedIn);

    // Renewal changes both tokens.
    let before = (stored_refresh_token(&phone), last_access_token(&phone));
    phone.clock.advance(3600);
    core.my_profile().await.unwrap();
    let after = (stored_refresh_token(&phone), last_access_token(&phone));
    assert!(before.0 != after.0 && before.1 != after.1);

    // Sign-out ends the session at the service too.
    core.sign_out().await.unwrap();
    assert_eq!(phone.vault.text(), "{}");
    let code = refresh_error(&after.0).await;
    assert!(["refresh_token_not_found", "session_not_found"].contains(&code.as_str()), "{code}");
    assert_eq!(sign_in(&phone, &core, &name).await, id);

    // A session that was ended elsewhere signs the phone out at the next renewal.
    core.my_profile().await.unwrap();
    let logout = reqwest::Client::new().post(format!("{AUTH}/logout?scope=global"));
    let answer = logout.bearer_auth(last_access_token(&phone)).send().await.unwrap();
    assert_eq!(answer.status(), 204);
    phone.clock.advance(3600);
    let ended = IpcError::from(core.my_profile().await.unwrap_err());
    assert_eq!(ended.code, ErrorCode::Unauthenticated);
    eventually("explained", async || core.changes().borrow().notice == Some(Notice::SessionEnded)).await;
    assert_eq!((phone.active(), phone.vault.text().as_str()), (None, "{}"));
}

/// The confirmation before a deletion replaces the session, and the old one ends at the service.
#[tokio::test]
#[ignore = "needs the local services of services/dev"]
async fn confirming_ends_the_old_session() {
    let phone = Phone::new().await;
    let settings = BuildSettings {
        auth_url: Some(AUTH.into()),
        dev_issuer: Some("http://issuer".into()),
        ..phone.settings()
    };
    let core = MobileCore::open(phone.dir.path(), phone.clock.clone(), settings).await.unwrap();
    core.start(phone.platform()).await;
    let name = format!("core-{}", Uuid::new_v4().simple());
    let id = sign_in(&phone, &core, &name).await;
    phone.server.with(|s| s.anyone = Some(id));
    phone.server.add_profile(id, "an");
    phone.server.reply("DELETE /me/content", 204, Value::Null);
    let old = stored_refresh_token(&phone);
    let nonce = nonce();
    google_gives(&phone, &name, &nonce, &nonce);
    assert!(core.delete_content().await.unwrap());
    assert_ne!(stored_refresh_token(&phone), old);
    let code = refresh_error(&old).await;
    assert!(["refresh_token_not_found", "session_not_found"].contains(&code.as_str()), "{code}");
    phone.clock.advance(3600);
    core.my_profile().await.unwrap();

    // Another person's Google account does not confirm anything.
    let nonce = self::nonce();
    google_gives(&phone, &format!("{name}-other"), &nonce, &nonce);
    let error = IpcError::from(core.delete_account().await.unwrap_err());
    assert_eq!(error.fields[0].reason, "otherAccount");
    core.sign_out().await.unwrap();
}
