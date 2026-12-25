//! The app-only address `http://media.localhost/`. The interface shows every picture through it.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use fitness_mobile_core::{CoreError, MobileCore};
use tauri::{
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{HeaderValue, Method, Request, Response, StatusCode, header},
};

pub const SCHEME: &str = "media";
/// The WebView gives up after 30 seconds and then shows the picture as missing.
const ANSWER_LIMIT: Duration = Duration::from_secs(25);

/// One lock for each address in use, so that a repeated request does not download the picture again.
#[derive(Default)]
pub struct Downloads(Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>);

impl Downloads {
    fn lock(&self, path: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        locks.retain(|_, lock| Arc::strong_count(lock) > 1);
        locks.entry(path.to_owned()).or_default().clone()
    }
}

pub fn answer<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let core = app.state::<MobileCore>();
        let downloads = app.state::<Downloads>();
        responder.respond(picture(&core, &downloads, &request, ANSWER_LIMIT).await);
    });
}

/// The reason for a refusal goes to the log only. The interface learns nothing from the 404.
async fn picture(
    core: &MobileCore,
    downloads: &Downloads,
    request: &Request<Vec<u8>>,
    limit: Duration,
) -> Response<Vec<u8>> {
    let Some(path) = path(request) else { return not_found() };
    let work = async {
        // Whoever waited here still asks the server, and then finds the saved copy.
        let turn = downloads.lock(path).lock_owned().await;
        let (core, path) = (core.clone(), path.to_owned());
        // In its own task, so that the download goes on when nobody waits any more.
        tauri::async_runtime::spawn(async move {
            let _turn = turn;
            core.picture(&path).await
        })
        .await
    };
    match tokio::time::timeout(limit, work).await {
        Ok(Ok(Ok(bytes))) => response(StatusCode::OK, "image/jpeg", bytes),
        Ok(Ok(Err(CoreError::NotFound))) => not_found(),
        Ok(Ok(Err(error))) => {
            eprintln!("picture not shown: {error}");
            not_found()
        }
        Ok(Err(_)) => not_found(),
        // Still loading. The interface may ask again.
        Err(_) => response(StatusCode::SERVICE_UNAVAILABLE, "text/plain", Vec::new()),
    }
}

/// Tauri turns `http://media.localhost/a` into `media://localhost/a`. The core checks the path itself.
fn path(request: &Request<Vec<u8>>) -> Option<&str> {
    let uri = request.uri();
    let plain = request.method() == Method::GET && uri.host() == Some("localhost") && uri.query().is_none();
    plain.then(|| uri.path())
}

fn not_found() -> Response<Vec<u8>> {
    response(StatusCode::NOT_FOUND, "text/plain", Vec::new())
}

fn response(status: StatusCode, kind: &'static str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicUsize, Ordering::SeqCst},
    };

    use fitness_mobile_core::BuildSettings;
    use uuid::Uuid;

    use super::*;
    use crate::phone::{JPEG, core};

    fn get(uri: &str) -> Request<Vec<u8>> {
        Request::get(uri).body(Vec::new()).unwrap()
    }

    async fn show(core: &MobileCore, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
        picture(core, &Downloads::default(), request, ANSWER_LIMIT).await
    }

    fn assert_hidden(response: &Response<Vec<u8>>, uri: &str) {
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
        assert!(response.body().is_empty(), "{uri}");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }

    #[tokio::test]
    async fn a_draft_is_shown_to_its_owner_only_at_its_exact_address() {
        let dir = tempfile::TempDir::new().unwrap();
        let core = core(dir.path(), true, BuildSettings::default()).await;
        let file = dir.path().join("prepared.jpg");
        std::fs::write(&file, JPEG).unwrap();
        let id = core.accept_picture(&file).await.unwrap().draft_id;
        let uri = format!("media://localhost/draft/{id}");

        let shown = show(&core, &get(&uri)).await;
        assert_eq!((shown.status(), shown.body().as_slice()), (StatusCode::OK, &JPEG[..]));
        assert_eq!(shown.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(shown.headers()[header::CACHE_CONTROL], "no-store");

        for bad in [
            format!("{uri}?x=1"),
            format!("{uri}/"),
            format!("{uri}/{id}"),
            format!("media://localhost//draft/{id}"),
            format!("media://localhost/draft/%2e%2e/{id}"),
            format!("media://localhost/draft/{id}.jpg"),
            format!("media://localhost/draft/{}", Uuid::nil()),
            "media://localhost/draft/../../active-account".into(),
            "media://localhost/active-account".into(),
            "media://localhost/".into(),
            format!("media://other.example.test/draft/{id}"),
        ] {
            assert_hidden(&show(&core, &get(&bad)).await, &bad);
        }
        let post = Request::post(&uri).body(Vec::new()).unwrap();
        assert_hidden(&show(&core, &post).await, "POST");
    }

    #[tokio::test]
    async fn nothing_is_shown_without_a_connection_or_a_person() {
        let id = Uuid::from_u128(1);
        for signed_in in [true, false] {
            let dir = tempfile::TempDir::new().unwrap();
            let core = core(dir.path(), signed_in, BuildSettings::default()).await;
            for path in [format!("post/{id}/{id}"), format!("avatar/{id}/{id}"), format!("draft/{id}")] {
                let uri = format!("media://localhost/{path}");
                assert_hidden(&show(&core, &get(&uri)).await, &uri);
            }
        }
    }

    /// Renews the session, gives a link to a picture, and sends the picture itself late. Counts the downloads.
    fn slow_server(delay: Duration) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let link = serde_json::json!({ "url": format!("{address}/file"), "expiresInSeconds": 60 });
        let grant = serde_json::json!({ "access_token": "invented", "refresh_token": "invented",
            "expires_in": 3600, "user": { "id": Uuid::from_u128(7) } });
        let downloads = Arc::new(AtomicUsize::new(0));
        let count = downloads.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let (link, grant, count) = (link.to_string(), grant.to_string(), count.clone());
                std::thread::spawn(move || {
                    let mut head = [0; 4096];
                    let size = stream.read(&mut head).unwrap();
                    let body = if head[..size].starts_with(b"GET /file") {
                        count.fetch_add(1, SeqCst);
                        std::thread::sleep(delay);
                        JPEG.to_vec()
                    } else if head[..size].starts_with(b"GET /api/v1/posts/") {
                        link.into_bytes()
                    } else {
                        grant.into_bytes()
                    };
                    let length = body.len();
                    let head =
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
                    let _ = stream.write_all(&[head.as_bytes(), &body[..]].concat());
                });
            }
        });
        (address, downloads)
    }

    /// The WebView gives up after 30 seconds, while a download may take five minutes.
    #[tokio::test]
    async fn a_slow_picture_is_answered_in_time_and_downloaded_once() {
        let dir = tempfile::TempDir::new().unwrap();
        let (address, count) = slow_server(Duration::from_secs(2));
        let (api_url, auth_url) = (Some(address.clone()), Some(address));
        let settings = BuildSettings { api_url, auth_url, ..BuildSettings::default() };
        let core = core(dir.path(), true, settings).await;
        let downloads = Downloads::default();
        let id = Uuid::from_u128(1);
        let request = get(&format!("media://localhost/post/{id}/{id}"));

        for _ in 0..2 {
            let early = picture(&core, &downloads, &request, Duration::from_millis(500)).await;
            assert_eq!(early.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert!(early.body().is_empty());
        }
        let shown = picture(&core, &downloads, &request, ANSWER_LIMIT).await;
        assert_eq!((shown.status(), shown.body().as_slice()), (StatusCode::OK, &JPEG[..]));
        assert_eq!(count.load(SeqCst), 1);
    }
}
