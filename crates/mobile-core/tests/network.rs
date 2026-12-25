//! Answers that no web framework would give.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::Phone;
use fitness_contracts::{ErrorCode, IpcError};
use fitness_mobile_core::{BuildSettings, CoreError, MobileCore};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// Signs in at a server that answers every connection with these bytes and then hangs up.
async fn sign_in_at(answer: &'static [u8]) -> CoreError {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut connection, _) = listener.accept().await.unwrap();
            let _ = connection.read(&mut [0; 4096]).await;
            let _ = connection.write_all(answer).await;
        }
    });
    let phone = Phone::new().await;
    let settings = BuildSettings { auth_url: Some(format!("http://localhost:{port}")), ..phone.settings() };
    let core = MobileCore::open(phone.dir.path(), phone.clock.clone(), settings).await.unwrap();
    core.start(phone.platform()).await;
    core.sign_in_google().await.unwrap_err()
}

#[tokio::test]
async fn broken_answers_count_as_a_lost_connection() {
    for answer in
        [&b""[..], b"HTTP/1.1 200 OK\r\ncontent-length: 500\r\n\r\n{\"access_token\":", b"this is not HTTP"]
    {
        let error = sign_in_at(answer).await;
        assert!(matches!(error, CoreError::Offline { maybe_sent: true }), "{error:?}");
    }
}

#[tokio::test]
async fn redirects_and_other_pages_are_not_followed_or_believed() {
    for answer in [
        &b"HTTP/1.1 302 Found\r\nlocation: https://other.example.test/\r\ncontent-length: 0\r\n\r\n"[..],
        b"HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: 6\r\n\r\n<html>",
        b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}",
    ] {
        assert_eq!(IpcError::from(sign_in_at(answer).await).code, ErrorCode::Internal);
    }
}
