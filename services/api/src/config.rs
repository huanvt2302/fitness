use std::{env, path::PathBuf};

use thiserror::Error;

use crate::{ai::Secret, pages::is_address};

#[derive(Debug, Error)]
#[error("environment variable {0} is missing or invalid")]
pub struct ConfigError(pub &'static str);

/// Has no `Debug`, so that secrets cannot be printed by accident.
pub struct Config {
    pub bind: String,
    pub database_url: String,
    /// Without it, every request that needs a signed-in person is refused.
    pub auth: Option<AuthConfig>,
    /// Without it, photo requests answer 503.
    pub storage: Option<StorageConfig>,
    /// Without it, erasing an account waits before the step that removes the sign-in user.
    pub auth_admin: Option<AuthAdminConfig>,
    /// Believe the visitor's address that Cloudflare adds. Only safe when nobody can reach the API directly.
    pub trust_cf_connecting_ip: bool,
    /// Accepted deletions are added here, to be repeated after a backup is restored. Without it, they come back.
    pub deletion_log: Option<PathBuf>,
    /// Shown on the public pages, which do not exist without it.
    pub contact: Option<String>,
    /// Encrypts the key of the AI service. Without it, the AI coach is off.
    pub ai_secret: Option<Secret>,
    /// The web client ID of Google that the app is built with. Turns on the administration website.
    pub google_client: Option<String>,
}

pub struct AuthConfig {
    pub issuer: String,
    pub jwks_url: String,
}

#[derive(Clone)]
pub struct AuthAdminConfig {
    pub url: String,
    pub token: String,
}

#[derive(Clone)]
pub struct StorageConfig {
    /// Where the API itself reaches storage.
    pub endpoint: String,
    /// The address in links for phones, when it is another one.
    pub public_endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            bind: env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_owned()),
            database_url: required("DATABASE_URL")?,
            auth: if any_set(&["AUTH_ISSUER", "AUTH_JWKS_URL"]) {
                Some(AuthConfig { issuer: required("AUTH_ISSUER")?, jwks_url: required("AUTH_JWKS_URL")? })
            } else {
                None
            },
            storage: if any_set(&[
                "S3_ENDPOINT",
                "S3_PUBLIC_ENDPOINT",
                "S3_REGION",
                "S3_BUCKET",
                "S3_ACCESS_KEY",
                "S3_SECRET_KEY",
            ]) {
                Some(StorageConfig {
                    endpoint: required("S3_ENDPOINT")?,
                    public_endpoint: required("S3_PUBLIC_ENDPOINT").ok(),
                    region: required("S3_REGION")?,
                    bucket: required("S3_BUCKET")?,
                    access_key: required("S3_ACCESS_KEY")?,
                    secret_key: required("S3_SECRET_KEY")?,
                })
            } else {
                None
            },
            auth_admin: if any_set(&["AUTH_ADMIN_URL", "AUTH_ADMIN_TOKEN"]) {
                Some(AuthAdminConfig {
                    url: required("AUTH_ADMIN_URL")?,
                    token: required("AUTH_ADMIN_TOKEN")?,
                })
            } else {
                None
            },
            trust_cf_connecting_ip: flag("TRUST_CF_CONNECTING_IP")?,
            deletion_log: any_set(&["DELETION_LOG"])
                .then(|| required("DELETION_LOG").map(PathBuf::from))
                .transpose()?,
            contact: match env::var("CONTACT_EMAIL").ok().filter(|v| !v.is_empty()) {
                Some(address) if !is_address(&address) => return Err(ConfigError("CONTACT_EMAIL")),
                address => address,
            },
            ai_secret: any_set(&["AI_SECRET"])
                .then(|| Secret::parse(&required("AI_SECRET")?).ok_or(ConfigError("AI_SECRET")))
                .transpose()?,
            google_client: env::var("GOOGLE_CLIENT_ID").ok().filter(|v| !v.is_empty()),
        })
    }
}

/// Unset means no. Anything other than `true` or `false` is a mistake and stops the start.
fn flag(name: &'static str) -> Result<bool, ConfigError> {
    match env::var(name).as_deref() {
        Ok("true") => Ok(true),
        Ok("false" | "") | Err(env::VarError::NotPresent) => Ok(false),
        _ => Err(ConfigError(name)),
    }
}

/// A partly filled group is a mistake and stops the start.
fn any_set(names: &[&str]) -> bool {
    names.iter().any(|name| env::var(name).is_ok_and(|v| !v.is_empty()))
}

pub fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).ok().filter(|v| !v.is_empty()).ok_or(ConfigError(name))
}
