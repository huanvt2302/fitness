#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::{
    io,
    sync::{Arc, Mutex},
};

use common::{Phone, eventually, fake::Fault};
use fitness_contracts::{
    CreateCommentRequest, CreateProfileRequest, InviteCodeRequest, IpcError, PublishRequest, SearchRequest,
};
use fitness_mobile_core::redact::Sensitive;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn sensitive_values_do_not_reach_the_log() {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt().with_writer(move || writer.clone()).finish();
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(latitude = %Sensitive(12.345_67), token = ?Sensitive("secret-token"), "sample saved");
    });
    let text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("sample saved") && text.contains("[redacted]"));
    assert!(!text.contains("12.345") && !text.contains("secret-token"));
}

/// One thread, so that the background work of the core is recorded too.
#[tokio::test(flavor = "current_thread")]
async fn the_log_of_a_whole_visit_holds_nothing_personal() {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let phone = Phone::new().await;
    let core = phone.start().await;
    let mut errors = Vec::new();
    phone.server.fault("POST /token", Fault::Auth(400, "bad_jwt"));
    errors.push(core.sign_in_google().await.unwrap_err());
    core.sign_in_google().await.unwrap();
    let request = CreateProfileRequest {
        username: "secret.name".into(),
        display_name: "Secret Person".into(),
        birth_date: "1990-02-03".into(),
        accepts_terms: true,
    };
    core.create_profile(request).await.unwrap();
    phone.server.fault("GET /users", Fault::Before(500));
    errors.push(core.search_people(SearchRequest { query: "searched".into() }).await.unwrap_err());
    errors.push(core.accept_invite(InviteCodeRequest { code: "ABCDEFGHJK".into() }).await.unwrap_err());
    phone.server.fault("PUT /files", Fault::Before(403));
    phone.server.fault("POST /posts", Fault::Problem(413, "VALIDATION", "", ""));
    let draft_id = phone.draft(&core).await.draft_id;
    let post = PublishRequest { draft_id, caption: Some("secret caption".into()), visibility: None };
    core.publish(post).await.unwrap();
    eventually("refused", async || {
        phone.clock.advance(1000);
        core.resume().await;
        phone.server.with(|s| s.faults.is_empty())
    })
    .await;
    let comment = CreateCommentRequest { post_id: draft_id, body: "secret comment".into() };
    errors.push(core.create_comment(comment).await.unwrap_err());
    phone.server.with(|s| s.refresh.clear());
    phone.clock.advance(3600);
    errors.push(core.my_profile().await.unwrap_err());
    eventually("closed", async || core.account().is_none()).await;
    core.sign_out().await.unwrap();

    let mut text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("a post was refused"));
    for error in errors {
        text += &format!("{error} {error:?} ");
        text += &format!("{:?}", IpcError::from(error));
    }
    let nonce =
        phone.server.seen("POST /token?grant_type=id_token")[1].body["nonce"].as_str().unwrap().to_owned();
    for secret in [
        "access-",
        "refresh-",
        "secret",
        "Secret",
        "1990-02-03",
        "searched",
        "ABCDEFGHJK",
        "signature",
        "example.test",
        &nonce,
    ] {
        let line = text.lines().find(|line| line.contains(secret));
        assert_eq!(line, None, "{secret}");
    }
}
