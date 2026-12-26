//! The administration website (F24): three fixed files. Whoever opens it sees only a sign-in. What it shows and
//! changes goes through the same routes and checks as every other request.

use std::hash::{DefaultHasher, Hash, Hasher};

use axum::{
    Router,
    extract::{Request, State},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
};

use crate::{App, error::ApiError};

const PAGE: &str = include_str!("../pages/admin/index.html");
const SCRIPT: &str = include_str!("../pages/admin/app.js");
const STYLE: &str = include_str!("../pages/admin/app.css");

pub struct AdminSite {
    page: String,
    policy: String,
}

impl AdminSite {
    /// `None` when a value could mean something else inside the page or its policy.
    #[must_use]
    pub fn new(google_client: &str, issuer: &str) -> Option<Self> {
        let is_plain = |text: &str, more: &str| {
            !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
        };
        let is_address = issuer.starts_with("https://") || issuer.starts_with("http://localhost:");
        if !is_plain(google_client, "-.") || !is_plain(issuer, "-.:/") || !is_address {
            return None;
        }
        let issuer = issuer.trim_end_matches('/');
        Some(Self {
            page: PAGE
                .replace("{client}", google_client)
                .replace("{auth}", issuer)
                .replace("{version}", &version()),
            // The addresses of Google are the ones that its guide for this button names. Its script writes
            // styles into the page and has its logo as `data:`. The guide does not say so; without them the
            // button is a heap of unstyled parts.
            policy: format!(
                "default-src 'none'; script-src 'self' https://accounts.google.com/gsi/client; \
                 style-src 'self' 'unsafe-inline' https://accounts.google.com/gsi/style; img-src data:; \
                 connect-src 'self' {issuer}/ https://accounts.google.com/gsi/; \
                 frame-src https://accounts.google.com/gsi/; base-uri 'none'; form-action 'none'; \
                 frame-ancestors 'none'"
            ),
        })
    }
}

/// Changes with the files. Cloudflare lets browsers keep them for hours, whatever this server says.
fn version() -> String {
    let mut hasher = DefaultHasher::new();
    (SCRIPT, STYLE).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/pages/admin", get(page))
        .route("/pages/admin/app.js", get(script))
        .route("/pages/admin/app.css", get(style))
}

async fn page(State(app): State<App>, request: Request) -> Result<Response, ApiError> {
    answer(&app, request, "text/html; charset=utf-8", None)
}

async fn script(State(app): State<App>, request: Request) -> Result<Response, ApiError> {
    answer(&app, request, "text/javascript; charset=utf-8", Some(SCRIPT))
}

async fn style(State(app): State<App>, request: Request) -> Result<Response, ApiError> {
    answer(&app, request, "text/css; charset=utf-8", Some(STYLE))
}

fn answer(
    app: &App,
    request: Request,
    kind: &'static str,
    file: Option<&'static str>,
) -> Result<Response, ApiError> {
    app.limits.check_anonymous(&request.into_parts().0)?;
    let site = app.admin_site.as_deref().ok_or(ApiError::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::CONTENT_SECURITY_POLICY, site.policy.as_str()),
        // Google's window tells this page who signed in.
        (header::HeaderName::from_static("cross-origin-opener-policy"), "same-origin-allow-popups"),
        (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    Ok((headers, file.unwrap_or(&site.page).to_owned()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_values_enter_the_page() {
        let site = AdminSite::new("1-a.apps.example", "https://auth.example.test/").expect("plain values");
        assert!(
            site.page.contains(r#"data-client="1-a.apps.example" data-auth="https://auth.example.test""#)
        );
        assert!(site.policy.contains("connect-src 'self' https://auth.example.test/ https"));
        assert!(site.policy.contains("script-src 'self' https://accounts.google.com/gsi/client;"));
        assert_eq!(site.page.matches(&format!("?v={}\"", version())).count(), 2);
        assert!(AdminSite::new("dev-client", "http://localhost:55909").is_some());
        for (client, issuer) in [
            ("", "https://a.test"),
            ("a\"b", "https://a.test"),
            ("a", ""),
            ("a", "http://a.test"),
            ("a", "https://a.test; script-src *"),
            ("a", "https://a.test\"><script>"),
        ] {
            assert!(AdminSite::new(client, issuer).is_none(), "{client} {issuer}");
        }
    }
}
