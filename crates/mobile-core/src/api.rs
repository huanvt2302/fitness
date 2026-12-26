//! The only HTTP client of the phone. It never logs addresses, bodies or tokens.

use std::time::Duration;

use fitness_contracts::{ErrorCode, rest::Problem};
use reqwest::{
    Certificate, Client, Method, RequestBuilder, Response, Url,
    header::{CONTENT_TYPE, RETRY_AFTER},
    redirect::Policy,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::CoreError;

const CONNECT_LIMIT: Duration = Duration::from_secs(10);
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
/// The server gives an AI service 75 seconds.
const PATIENT_LIMIT: Duration = Duration::from_secs(90);
/// A picture of 1 MB needs longer than a request on a weak connection. Equals the life of an upload link.
const FILE_LIMIT: Duration = Duration::from_secs(5 * 60);
const MAX_ANSWER: usize = 4 * 1024 * 1024;
pub const MAX_PICTURE: usize = 10 * 1024 * 1024;
/// The answers of the sign-in service that end a session. Everything else is temporary.
const SESSION_ENDED: [&str; 6] = [
    "refresh_token_not_found",
    "refresh_token_already_used",
    "session_not_found",
    "session_expired",
    "user_not_found",
    "user_banned",
];

/// One request to the API, without address and token. It can be sent again.
pub struct Call {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<Value>,
    limit: Duration,
}

impl Call {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self { method, path: path.into(), query: Vec::new(), body: None, limit: REQUEST_LIMIT }
    }
    pub fn get(path: impl Into<String>) -> Self {
        Self::new(Method::GET, path)
    }
    pub fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path)
    }
    pub fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path)
    }
    /// For an answer that takes long to make.
    pub fn patient(self) -> Self {
        Self { limit: PATIENT_LIMIT, ..self }
    }
    /// `PUT` to turn something on and `DELETE` to turn it off.
    pub fn switch(path: impl Into<String>, on: bool) -> Self {
        Self::new(if on { Method::PUT } else { Method::DELETE }, path)
    }
    pub fn query(mut self, name: &'static str, value: Option<impl Into<String>>) -> Self {
        self.query.extend(value.map(|v| (name, v.into())));
        self
    }
    pub fn body(mut self, body: &impl Serialize) -> Result<Self, CoreError> {
        self.body = Some(serde_json::to_value(body).map_err(|_| CoreError::Unexpected("request"))?);
        Ok(self)
    }
}

/// What Google said about the person, for the sign-in service.
pub struct Proof {
    pub token: String,
    pub nonce: String,
    /// The local test issuer instead of Google.
    #[cfg(debug_assertions)]
    pub dev_issuer: Option<String>,
}

/// A new session. It has no `Debug`, so that its tokens cannot be printed.
#[derive(Deserialize)]
pub struct Grant {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub user: GrantUser,
}

#[derive(Deserialize)]
pub struct GrantUser {
    pub id: Uuid,
}

pub enum RefreshError {
    /// The sign-in service ended the session.
    Ended,
    Temporary(CoreError),
}

pub struct Http {
    client: Client,
    api: Url,
    auth: Url,
}

impl Http {
    pub fn new(api: &str, auth: &str) -> Result<Self, CoreError> {
        Ok(Self { client: client()?, api: address(api)?, auth: address(auth)? })
    }

    pub async fn api<T: DeserializeOwned>(&self, call: &Call, token: &str) -> Result<T, CoreError> {
        let mut url = join(&self.api, &format!("/api/v1{}", call.path));
        if !call.query.is_empty() {
            url.query_pairs_mut().extend_pairs(&call.query);
        }
        let mut request =
            self.client.request(call.method.clone(), url).bearer_auth(token).timeout(call.limit);
        if let Some(body) = &call.body {
            request = request.json(body);
        }
        let answer = send(request, MAX_ANSWER).await?;
        if !answer.is_success() {
            return Err(answer.refusal());
        }
        // An answer without a body reads as "nothing".
        let body = if answer.body.is_empty() { b"null" } else { &answer.body[..] };
        serde_json::from_slice(body).map_err(|_| CoreError::Unexpected("body"))
    }

    pub async fn sign_in(&self, proof: &Proof) -> Result<Grant, CoreError> {
        let body = json!({ "provider": "google", "id_token": proof.token, "nonce": proof.nonce });
        #[cfg(debug_assertions)]
        let body = match &proof.dev_issuer {
            None => body,
            Some(issuer) => json!({ "provider": issuer, "issuer": issuer, "client_id": "dev-client",
                "id_token": proof.token, "nonce": proof.nonce }),
        };
        let answer = self.grant("id_token", &body).await?;
        match answer.status {
            200..=299 => answer.grant(),
            400..=428 | 430..=499 => Err(CoreError::Unauthenticated),
            _ => Err(answer.refusal()),
        }
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<Grant, RefreshError> {
        let body = json!({ "refresh_token": refresh_token });
        let answer = self.grant("refresh_token", &body).await.map_err(RefreshError::Temporary)?;
        if answer.is_success() {
            return answer.grant().map_err(RefreshError::Temporary);
        }
        let ended = answer.error_code().is_some_and(|code| SESSION_ENDED.contains(&code.as_str()));
        Err(if ended { RefreshError::Ended } else { RefreshError::Temporary(answer.refusal()) })
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), CoreError> {
        let mut url = join(&self.auth, "/logout");
        url.set_query(Some("scope=local"));
        let answer = send(self.client.post(url).bearer_auth(token), MAX_ANSWER).await?;
        if answer.is_success() { Ok(()) } else { Err(answer.refusal()) }
    }

    /// Sends a file to a signed address. The link is the permission, so no token goes with it.
    pub async fn put_file(&self, link: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), CoreError> {
        let request = self.client.put(address(link)?).header(CONTENT_TYPE, content_type).body(bytes);
        let answer = send(request.timeout(FILE_LIMIT), MAX_ANSWER).await?;
        // A link that has expired gives 403. The next try gets a new link.
        if answer.is_success() { Ok(()) } else { Err(CoreError::Offline { maybe_sent: true }) }
    }

    pub async fn get_file(&self, link: &str) -> Result<Vec<u8>, CoreError> {
        let answer = send(self.client.get(address(link)?).timeout(FILE_LIMIT), MAX_PICTURE).await?;
        if answer.is_success() { Ok(answer.body) } else { Err(CoreError::Unexpected("picture")) }
    }

    async fn grant(&self, kind: &str, body: &Value) -> Result<Answer, CoreError> {
        let mut url = join(&self.auth, "/token");
        url.query_pairs_mut().append_pair("grant_type", kind);
        send(self.client.post(url).json(body), MAX_ANSWER).await
    }
}

/// TLS with the roots inside the app. With `tls_certs_only`, `reqwest` does not create the
/// platform verifier, which would need Android setup and stop the app without it.
fn client() -> Result<Client, CoreError> {
    // Fails only when a provider is installed already, which serves equally well.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().map(|root| Certificate::from_der(root));
    let roots: Vec<Certificate> = roots.collect::<Result<_, _>>().map_err(|_| CoreError::Corrupt("roots"))?;
    Client::builder()
        .tls_backend_rustls()
        .tls_certs_only(roots)
        .redirect(Policy::none())
        .no_proxy()
        .connect_timeout(CONNECT_LIMIT)
        .timeout(REQUEST_LIMIT)
        .user_agent(concat!("FitnessCircle/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| CoreError::Unexpected("client"))
}

fn address(text: &str) -> Result<Url, CoreError> {
    checked_address(text, cfg!(debug_assertions)).ok_or(CoreError::Unexpected("address"))
}

/// Only HTTPS. A debug build may also use this computer or phone itself.
fn checked_address(text: &str, debug: bool) -> Option<Url> {
    let url = Url::parse(text).ok()?;
    let here = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let allowed = url.scheme() == "https" || (debug && here && url.scheme() == "http");
    (allowed && url.has_host()).then_some(url)
}

fn join(base: &Url, path: &str) -> Url {
    let mut url = base.clone();
    url.set_path(&format!("{}{path}", base.path().trim_end_matches('/')));
    url
}

struct Answer {
    status: u16,
    is_problem: bool,
    wait: Option<Duration>,
    body: Vec<u8>,
}

async fn send(request: RequestBuilder, limit: usize) -> Result<Answer, CoreError> {
    let mut response = request.send().await.map_err(|e| failure(&e))?;
    let mut answer = Answer {
        status: response.status().as_u16(),
        is_problem: header(&response, CONTENT_TYPE)
            .is_some_and(|t| t.starts_with("application/problem+json")),
        wait: header(&response, RETRY_AFTER).and_then(|t| t.parse().ok()).map(Duration::from_secs),
        body: Vec::new(),
    };
    while let Some(part) = response.chunk().await.map_err(|e| failure(&e))? {
        if answer.body.len() + part.len() > limit {
            return Err(CoreError::Unexpected("size"));
        }
        answer.body.extend_from_slice(&part);
    }
    Ok(answer)
}

fn header(response: &Response, name: reqwest::header::HeaderName) -> Option<&str> {
    response.headers().get(name)?.to_str().ok()
}

fn failure(error: &reqwest::Error) -> CoreError {
    if error.is_builder() {
        return CoreError::Unexpected("request");
    }
    CoreError::Offline { maybe_sent: !error.is_connect() }
}

impl Answer {
    fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn grant(&self) -> Result<Grant, CoreError> {
        serde_json::from_slice(&self.body).map_err(|_| CoreError::Unexpected("session"))
    }

    fn error_code(&self) -> Option<String> {
        #[derive(Deserialize)]
        struct AuthError {
            error_code: String,
        }
        serde_json::from_slice::<AuthError>(&self.body).ok().map(|e| e.error_code)
    }

    /// Only the API's own error format counts as an answer of the API. A 404 from something in between must
    /// not look like "no profile".
    fn refusal(&self) -> CoreError {
        if self.status == 429 {
            return CoreError::RateLimited { wait: self.wait };
        }
        let problem = self.is_problem.then(|| serde_json::from_slice::<Problem>(&self.body).ok()).flatten();
        match (problem, self.status) {
            (Some(problem), status) => {
                CoreError::Refused { status, code: problem.code, fields: problem.fields }
            }
            (None, 502..=504) => CoreError::Offline { maybe_sent: true },
            _ => CoreError::Unexpected("status"),
        }
    }
}

/// True for an answer that will not change by waiting.
pub fn is_final(error: &CoreError) -> bool {
    match error {
        CoreError::Refused { status, code, .. } => {
            *code != ErrorCode::Unauthenticated
                && (*status < 500 || *code == ErrorCode::CapabilityUnavailable)
        }
        CoreError::Validation(_) | CoreError::NotFound | CoreError::Corrupt(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_is_built_with_the_bundled_roots() {
        assert!(webpki_root_certs::TLS_SERVER_ROOT_CERTS.len() > 50);
        client().unwrap();
    }

    /// Run it by hand, also on Android, where a platform verifier without setup would stop the process.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_certificates_are_checked() {
        let get = |url: &str| client().unwrap().get(url).header("user-agent", "test").send();
        get("https://www.google.com").await.unwrap();
        for bad in
            ["https://self-signed.badssl.com", "https://expired.badssl.com", "https://wrong.host.badssl.com"]
        {
            assert!(get(bad).await.unwrap_err().is_connect(), "{bad}");
        }
    }

    #[test]
    fn only_encrypted_addresses_are_used() {
        for debug in [true, false] {
            assert!(checked_address("https://fitness.example.test/a", debug).is_some());
            for bad in
                ["http://fitness.example.test", "http://localhost.example.test", "ftp://localhost", "x"]
            {
                assert!(checked_address(bad, debug).is_none(), "{bad}");
            }
        }
        assert!(checked_address("http://localhost:1", true).is_some());
        assert!(checked_address("http://localhost:1", false).is_none());
    }

    #[test]
    fn a_path_in_the_address_is_kept() {
        let base = Url::parse("https://example.test/auth/").unwrap();
        assert_eq!(join(&base, "/token").as_str(), "https://example.test/auth/token");
    }
}
