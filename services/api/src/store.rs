//! Private object storage through the S3 interface, which Cloudflare R2, Supabase and MinIO share.

use std::time::Duration;

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};

use crate::{
    config::{ConfigError, StorageConfig},
    error::ApiError,
};

/// The API's own calls use a signature that is valid only briefly.
const OWN_CALL: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Store {
    /// For the API's own calls.
    bucket: Bucket,
    /// For links that phones open. The address is part of a signature, so it cannot be changed later.
    public: Bucket,
    credentials: Credentials,
    http: reqwest::Client,
}

impl Store {
    pub fn new(config: &StorageConfig) -> Result<Self, ConfigError> {
        let bucket_at = |address: &str, setting: &'static str| {
            let endpoint = address.parse().map_err(|_| ConfigError(setting))?;
            Bucket::new(endpoint, UrlStyle::Path, config.bucket.clone(), config.region.clone())
                .map_err(|_| ConfigError("S3_BUCKET"))
        };
        let bucket = bucket_at(&config.endpoint, "S3_ENDPOINT")?;
        let public = match &config.public_endpoint {
            Some(address) => bucket_at(address, "S3_PUBLIC_ENDPOINT")?,
            None => bucket.clone(),
        };
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| ConfigError("S3_ENDPOINT"))?;
        let credentials = Credentials::new(&config.access_key, &config.secret_key);
        Ok(Self { bucket, public, credentials, http })
    }

    /// Type and size are part of the signature, so storage refuses anything else.
    #[must_use]
    pub fn upload_url(&self, key: &str, content_type: &str, size: u32, valid: Duration) -> String {
        let mut action = self.public.put_object(Some(&self.credentials), key);
        action.headers_mut().insert("content-type", content_type.to_owned());
        action.headers_mut().insert("content-length", size.to_string());
        action.sign(valid).into()
    }

    #[must_use]
    pub fn read_url(&self, key: &str, valid: Duration) -> String {
        let mut action = self.public.get_object(Some(&self.credentials), key);
        action.query_mut().insert("response-cache-control", "private, no-store");
        action.sign(valid).into()
    }

    /// `None` when the object does not exist. Reads no more than `limit` bytes.
    pub async fn get(&self, key: &str, limit: usize) -> Result<Option<Vec<u8>>, ApiError> {
        let url = self.bucket.get_object(Some(&self.credentials), key).sign(OWN_CALL);
        let mut response = self.http.get(url).send().await.map_err(failed)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        response = response.error_for_status().map_err(failed)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(failed)? {
            if bytes.len() + chunk.len() > limit {
                return Err(ApiError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some(bytes))
    }

    pub async fn put(&self, key: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), ApiError> {
        let mut action = self.bucket.put_object(Some(&self.credentials), key);
        action.headers_mut().insert("content-type", content_type.to_owned());
        let request = self.http.put(action.sign(OWN_CALL)).header("content-type", content_type).body(bytes);
        request.send().await.and_then(reqwest::Response::error_for_status).map_err(failed)?;
        Ok(())
    }

    pub async fn delete(&self, key: &str) -> Result<(), ApiError> {
        let url = self.bucket.delete_object(Some(&self.credentials), key).sign(OWN_CALL);
        self.http.delete(url).send().await.and_then(reqwest::Response::error_for_status).map_err(failed)?;
        Ok(())
    }
}

/// Signed links are secrets, so the address is removed before the error can be logged.
fn failed(error: reqwest::Error) -> ApiError {
    ApiError::Storage(error.without_url().to_string())
}
