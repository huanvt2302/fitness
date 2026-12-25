//! Checks access tokens from the sign-in service.

use std::{
    sync::{PoisonError, RwLock},
    time::{Duration, Instant},
};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use uuid::Uuid;

use crate::{App, error::ApiError};

const AUDIENCE: &str = "authenticated";
/// Unknown key IDs cannot make the API call the sign-in service more often than this.
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

pub struct Verifier {
    issuer: String,
    jwks_url: Option<String>,
    http: reqwest::Client,
    keys: RwLock<(JwkSet, Instant)>,
}

#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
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

    pub async fn verify(&self, token: &str) -> Result<Uuid, ApiError> {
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
        Ok(decode::<Claims>(token, &key, &rules).map_err(refused)?.claims.sub)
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

/// The signed-in person. A handler with this argument cannot run without one.
#[derive(Debug, Clone, Copy)]
pub struct Viewer(pub Uuid);

impl FromRequestParts<App> for Viewer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthenticated)?;
        app.verifier.verify(token).await.map(Self)
    }
}
