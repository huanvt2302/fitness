//! The app-only address `http://media.localhost/`. The interface shows every picture through it.

use fitness_mobile_core::{CoreError, MobileCore};
use tauri::{
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{HeaderValue, Method, Request, Response, StatusCode, header},
};

pub const SCHEME: &str = "media";

pub fn answer<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let core = app.state::<MobileCore>();
        responder.respond(picture(&core, &request).await);
    });
}

/// The reason for a refusal goes to the log only. The interface learns nothing from the 404.
async fn picture(core: &MobileCore, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(path) = path(request) else { return not_found() };
    match core.picture(path).await {
        Ok(bytes) => response(StatusCode::OK, "image/jpeg", bytes),
        Err(CoreError::NotFound) => not_found(),
        Err(error) => {
            eprintln!("picture not shown: {error}");
            not_found()
        }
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
    use fitness_mobile_core::BuildSettings;
    use uuid::Uuid;

    use super::*;
    use crate::phone::{JPEG, core};

    fn get(uri: &str) -> Request<Vec<u8>> {
        Request::get(uri).body(Vec::new()).unwrap()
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

        let shown = picture(&core, &get(&uri)).await;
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
            assert_hidden(&picture(&core, &get(&bad)).await, &bad);
        }
        let post = Request::post(&uri).body(Vec::new()).unwrap();
        assert_hidden(&picture(&core, &post).await, "POST");
    }

    #[tokio::test]
    async fn nothing_is_shown_without_a_connection_or_a_person() {
        let id = Uuid::from_u128(1);
        for signed_in in [true, false] {
            let dir = tempfile::TempDir::new().unwrap();
            let core = core(dir.path(), signed_in, BuildSettings::default()).await;
            for path in [format!("post/{id}/{id}"), format!("avatar/{id}/{id}"), format!("draft/{id}")] {
                let uri = format!("media://localhost/{path}");
                assert_hidden(&picture(&core, &get(&uri)).await, &uri);
            }
        }
    }
}
