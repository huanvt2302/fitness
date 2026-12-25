use std::env;

use thiserror::Error;

#[derive(Debug, Error)]
#[error("environment variable {0} is missing or invalid")]
pub struct ConfigError(pub &'static str);

/// Has no `Debug`, so that secrets cannot be printed by accident.
pub struct Config {
    pub bind: String,
    pub database_url: String,
    pub auth_issuer: String,
    pub auth_jwks_url: String,
    pub storage: StorageConfig,
}

#[derive(Clone)]
pub struct StorageConfig {
    pub endpoint: String,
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
            auth_issuer: required("AUTH_ISSUER")?,
            auth_jwks_url: required("AUTH_JWKS_URL")?,
            storage: StorageConfig {
                endpoint: required("S3_ENDPOINT")?,
                region: required("S3_REGION")?,
                bucket: required("S3_BUCKET")?,
                access_key: required("S3_ACCESS_KEY")?,
                secret_key: required("S3_SECRET_KEY")?,
            },
        })
    }
}

pub fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).ok().filter(|v| !v.is_empty()).ok_or(ConfigError(name))
}
