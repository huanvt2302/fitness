//! Checks access tokens from the sign-in service.

use std::{
    sync::{PoisonError, RwLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use uuid::Uuid;

use crate::{App, config::AuthAdminConfig, error::ApiError, pages::is_address};

const AUDIENCE: &str = "authenticated";
/// Unknown key IDs cannot make the API call the sign-in service more often than this.
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
/// How old the Google sign-in may be for a deletion, and how far the clocks may differ.
const RECENT_SECONDS: i64 = 5 * 60;
const CLOCK_SKEW_SECONDS: i64 = 30;

pub struct Verifier {
    issuer: String,
    jwks_url: Option<String>,
    http: reqwest::Client,
    keys: RwLock<(JwkSet, Instant)>,
}

#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
    /// Read loosely: an unknown form must not end a session, it only never counts as recent.
    #[serde(default)]
    amr: serde_json::Value,
}

impl Claims {
    /// `iat` would not do, because a refresh renews it. A refresh keeps the times in `amr`.
    fn signed_in_at(&self) -> Option<i64> {
        let entries = self.amr.as_array()?.iter();
        entries
            .filter(|entry| entry["method"] == "oauth")
            .filter_map(|entry| entry["timestamp"].as_i64())
            .max()
    }
}

impl Verifier {
    /// Refuses every token. Used until a sign-in service is configured.
    #[must_use]
    pub fn refuse_all() -> Self {
        Self::fixed("", JwkSet { keys: Vec::new() })
    }

    /// With fixed keys, for tests.
    #[must_use]
    pub fn fixed(issuer: &str, keys: JwkSet) -> Self {
        Self {
            issuer: issuer.to_owned(),
            jwks_url: None,
            http: reqwest::Client::new(),
            keys: RwLock::new((keys, Instant::now())),
        }
    }

    pub async fn load(issuer: &str, jwks_url: &str) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).build()?;
        let keys = fetch(&http, jwks_url).await?;
        Ok(Self {
            issuer: issuer.to_owned(),
            jwks_url: Some(jwks_url.to_owned()),
            http,
            keys: RwLock::new((keys, Instant::now())),
        })
    }

    pub async fn verify(&self, token: &str) -> Result<SignIn, ApiError> {
        let refused = |_| ApiError::Unauthenticated;
        let kid = decode_header(token).map_err(refused)?.kid.ok_or(ApiError::Unauthenticated)?;
        let key = match self.key(&kid) {
            Some(key) => key,
            None => {
                self.refresh().await;
                self.key(&kid).ok_or(ApiError::Unauthenticated)?
            }
        };
        // The algorithm is fixed here. The token's own claim about it is not trusted.
        let mut rules = Validation::new(Algorithm::ES256);
        rules.set_audience(&[AUDIENCE]);
        rules.set_issuer(&[&self.issuer]);
        rules.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        rules.leeway = 30;
        let claims = decode::<Claims>(token, &key, &rules).map_err(refused)?.claims;
        Ok(SignIn { person: claims.sub, signed_in_at: claims.signed_in_at() })
    }

    fn key(&self, kid: &str) -> Option<DecodingKey> {
        let keys = self.keys.read().unwrap_or_else(PoisonError::into_inner);
        DecodingKey::from_jwk(keys.0.find(kid)?).ok()
    }

    async fn refresh(&self) {
        let Some(url) = &self.jwks_url else { return };
        {
            let mut keys = self.keys.write().unwrap_or_else(PoisonError::into_inner);
            if keys.1.elapsed() < REFRESH_INTERVAL {
                return;
            }
            keys.1 = Instant::now();
        }
        match fetch(&self.http, url).await {
            Ok(new) => self.keys.write().unwrap_or_else(PoisonError::into_inner).0 = new,
            Err(error) => tracing::warn!(error = %error.without_url(), "could not refresh sign-in keys"),
        }
    }
}

async fn fetch(http: &reqwest::Client, url: &str) -> Result<JwkSet, reqwest::Error> {
    http.get(url).send().await?.error_for_status()?.json().await
}

/// The signed-in person and the time of their Google sign-in.
#[derive(Debug, Clone, Copy)]
pub struct SignIn {
    pub person: Uuid,
    signed_in_at: Option<i64>,
}

impl SignIn {
    /// Deletions need a sign-in from the last minutes, so that a found phone is not enough.
    pub fn require_recent(&self) -> Result<(), ApiError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |age| age.as_secs());
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        if self.is_recent(now) { Ok(()) } else { Err(ApiError::SignInAgain) }
    }

    fn is_recent(&self, now: i64) -> bool {
        self.signed_in_at.is_some_and(|at| (-CLOCK_SKEW_SECONDS..=RECENT_SECONDS).contains(&(now - at)))
    }
}

impl FromRequestParts<App> for SignIn {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let result = match bearer(parts) {
            Some(token) => app.verifier.verify(token).await,
            None => Err(ApiError::Unauthenticated),
        };
        if result.is_err() {
            app.limits.check_anonymous(parts)?;
        }
        result
    }
}

fn bearer(parts: &Parts) -> Option<&str> {
    parts.headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

/// The signed-in person. A handler with this argument cannot run without one.
#[derive(Debug, Clone, Copy)]
pub struct Viewer(pub Uuid);

impl FromRequestParts<App> for Viewer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        SignIn::from_request_parts(parts, app).await.map(|sign_in| Self(sign_in.person))
    }
}

/// Removes sign-in users. Has no `Debug`, so that the token cannot be printed by accident.
#[derive(Clone)]
pub struct AuthAdmin {
    config: AuthAdminConfig,
    http: reqwest::Client,
}

impl AuthAdmin {
    pub fn new(config: &AuthAdminConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            // The token must not follow a redirect to another place.
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self { config: config.clone(), http })
    }

    /// Succeeds also when the user is gone already. The error is a text without address or token.
    ///
    /// The service must run with `GOTRUE_AUDIT_LOG_DISABLE_POSTGRES=true`, otherwise its audit table keeps the
    /// person's email address.
    pub async fn delete_user(&self, person: Uuid) -> Result<(), String> {
        let url = format!("{}/admin/users/{person}", self.config.url.trim_end_matches('/'));
        let request =
            self.http.delete(url).header("apikey", &self.config.token).bearer_auth(&self.config.token);
        let response = request.send().await.map_err(|error| error.without_url().to_string())?;
        let status = response.status();
        if status.is_success() || (status == reqwest::StatusCode::NOT_FOUND && names_user(response).await) {
            return Ok(());
        }
        Err(format!("the sign-in service answered {}", status.as_u16()))
    }

    /// People with exactly this email address. The filter of the service also finds parts of addresses.
    pub async fn find_users(&self, address: &str) -> Result<Vec<Uuid>, String> {
        if !is_address(address) {
            return Err("this is not an email address".to_owned());
        }
        // The service stores addresses in lower case.
        let filter = address.to_lowercase().replace('+', "%2B");
        let base = self.config.url.trim_end_matches('/');
        let request = self.http.get(format!("{base}/admin/users?per_page=1000&filter={filter}"));
        let request = request.header("apikey", &self.config.token).bearer_auth(&self.config.token);
        let response = request.send().await.map_err(|error| error.without_url().to_string())?;
        if !response.status().is_success() {
            return Err(format!("the sign-in service answered {}", response.status().as_u16()));
        }
        let found: FoundUsers = response.json().await.map_err(|error| error.without_url().to_string())?;
        Ok(found.users.into_iter().filter(|u| u.email.eq_ignore_ascii_case(address)).map(|u| u.id).collect())
    }
}

#[derive(Deserialize)]
struct FoundUsers {
    users: Vec<FoundUser>,
}

#[derive(Deserialize)]
struct FoundUser {
    id: Uuid,
    #[serde(default)]
    email: String,
}

/// A 404 for a wrong address, such as a missing path prefix, must not count as an erased user.
async fn names_user(response: reqwest::Response) -> bool {
    let body: serde_json::Value = response.json().await.unwrap_or_default();
    body["error_code"] == "user_not_found"
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(amr: serde_json::Value) -> SignIn {
        let claims = Claims { sub: Uuid::nil(), amr };
        SignIn { person: claims.sub, signed_in_at: claims.signed_in_at() }
    }

    #[test]
    fn a_recent_sign_in_has_limits_on_both_sides() {
        for (age, recent) in [(0, true), (300, true), (301, false), (-30, true), (-31, false)] {
            let sign_in = at(json!([{ "method": "oauth", "timestamp": 1000 - age }]));
            assert_eq!(sign_in.is_recent(1000), recent, "{age}");
        }
    }

    #[test]
    fn other_forms_of_amr_are_never_recent() {
        for amr in [
            json!(null),
            json!([]),
            json!(["oauth"]),
            json!("oauth"),
            json!([{ "method": "password", "timestamp": 1000 }]),
            json!([{ "method": "oauth" }]),
            json!([{ "method": "oauth", "timestamp": "1000" }]),
        ] {
            assert!(!at(amr.clone()).is_recent(1000), "{amr}");
        }
        let both = json!([{ "method": "oauth", "timestamp": 1 }, { "method": "oauth", "timestamp": 999 }]);
        assert!(at(both).is_recent(1000));
    }
}
