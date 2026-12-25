//! Public pages that Google Play asks for. They have no scripts and set no cookies.

use axum::{
    Router,
    extract::{Request, State},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
};

use crate::{App, error::ApiError};

const DELETE_ACCOUNT: &str = include_str!("../pages/delete-account.html");
const PRIVACY: &str = include_str!("../pages/privacy.html");
/// The policy is not shown as long as it contains this word.
const DRAFT_MARK: &str = "DRAFT";
const SECURITY: &str = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; \
                        frame-ancestors 'none'";

pub fn routes() -> Router<App> {
    Router::new().route("/pages/delete-account", get(delete_account)).route("/pages/privacy", get(privacy))
}

async fn delete_account(State(app): State<App>, request: Request) -> Result<Response, ApiError> {
    page(&app, request, DELETE_ACCOUNT)
}

async fn privacy(State(app): State<App>, request: Request) -> Result<Response, ApiError> {
    page(&app, request, PRIVACY)
}

fn page(app: &App, request: Request, text: &str) -> Result<Response, ApiError> {
    app.limits.check_anonymous(&request.into_parts().0)?;
    let contact = app.contact.as_deref().ok_or(ApiError::NotFound)?;
    let text = filled(text, contact).ok_or(ApiError::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, SECURITY),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "public, max-age=3600"),
    ];
    Ok((headers, text).into_response())
}

/// Without the marks around the address, Cloudflare replaces it with a script, which the page forbids.
fn filled(text: &str, contact: &str) -> Option<String> {
    let link = format!("<!--email_off--><a href=\"mailto:{contact}\">{contact}</a><!--/email_off-->");
    (!text.contains(DRAFT_MARK)).then(|| text.replace("{contact}", &link))
}

/// One plain address, which is also safe inside HTML.
#[must_use]
pub fn is_address(text: &str) -> bool {
    let plain = |part: &str, more: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    text.split_once('@').is_some_and(|(name, host)| plain(name, "._+-") && plain(host, ".-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_address_is_accepted() {
        for good in ["a@b.test", "first.last+tag_1-2@mail.example.test"] {
            assert!(is_address(good), "{good}");
        }
        for bad in
            ["", "a", "@", "a@", "@b", "a@b@c", "a b@c", "A <a@b.c>", "\"a\"@b.c", "a@b.c\n", "a@b,c@d"]
        {
            assert!(!is_address(bad), "{bad}");
        }
    }

    #[test]
    fn a_draft_is_not_shown() {
        assert_eq!(filled("DRAFT {contact}", "a@b.test"), None);
        assert_eq!(filled(PRIVACY, "a@b.test"), None, "the policy needs a lawyer first");
        let text = filled(DELETE_ACCOUNT, "a@b.test").unwrap_or_default();
        assert_eq!(text.matches("mailto:a@b.test").count(), 2);
        for forbidden in ["{", "<script", "http", "src="] {
            assert!(!text.replace("{ ", "").contains(forbidden), "{forbidden}");
        }
    }
}
