//! Talks to the services. Each has a small function for its form of request and answer. Neither is ever logged.

use std::time::Duration;

use fitness_contracts::{AiModel, AiProvider};
use reqwest::{Client, RequestBuilder, StatusCode, Url, header::HeaderValue};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Cloudflare ends a request to this server after 100 seconds.
const WAIT: Duration = Duration::from_secs(75);
const CONNECT_WAIT: Duration = Duration::from_secs(10);
const MAX_ANSWER: usize = 1024 * 1024;
const MAX_TOKENS: u32 = 16_000;
const MAX_MODELS: usize = 1_000;
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// Why there is no answer. The names are reasons of the field `ai`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    KeyRefused,
    /// The model is unknown, or cannot do what is needed.
    ModelUnknown,
    NoCredit,
    Busy,
    Unreachable,
    Slow,
    /// The model did not want to answer.
    Declined,
    BadAnswer,
}

impl Trouble {
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::KeyRefused => "keyRefused",
            Self::ModelUnknown => "modelUnknown",
            Self::NoCredit => "noCredit",
            Self::Busy => "busy",
            Self::Unreachable => "unreachable",
            Self::Slow => "slow",
            Self::Declined => "declined",
            Self::BadAnswer => "badAnswer",
        }
    }

    /// The provider certainly did no work that costs money.
    #[must_use]
    pub fn is_free(self) -> bool {
        !matches!(self, Self::Slow | Self::Declined | Self::BadAnswer)
    }
}

/// Where to ask, and with which key. Has no `Debug`, so that the key cannot be printed by accident.
pub struct Target {
    pub provider: AiProvider,
    /// Without a slash at the end.
    pub base: String,
    pub key: String,
}

pub struct Question<'a> {
    pub model: &'a str,
    pub instructions: &'a str,
    pub data: &'a str,
    /// The JSON schema of the answer.
    pub schema: Value,
}

#[derive(Debug)]
pub struct Answer {
    pub value: Value,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

pub fn client() -> Client {
    let builder = Client::builder()
        .timeout(WAIT)
        .connect_timeout(CONNECT_WAIT)
        // The key must not follow a redirect to another place.
        .redirect(reqwest::redirect::Policy::none());
    builder.build().unwrap_or_default()
}

#[must_use]
pub fn base_of(provider: AiProvider, address: &str) -> String {
    match provider {
        AiProvider::Google => "https://generativelanguage.googleapis.com/v1beta".to_owned(),
        AiProvider::Anthropic => "https://api.anthropic.com/v1".to_owned(),
        AiProvider::Openai => "https://api.openai.com/v1".to_owned(),
        AiProvider::Compatible => address.trim_end_matches('/').to_owned(),
    }
}

/// Only an administrator can enter an address. It is public and encrypted, so that the key cannot be read on the
/// way and the server cannot be used to look into its own network.
#[must_use]
pub fn checked_address(text: &str) -> Option<String> {
    let url = Url::parse(text.trim()).ok()?;
    let Some(url::Host::Domain(host)) = url.host() else { return None };
    let host = host.trim_end_matches('.');
    let inside = ["localhost", "local", "internal", "lan", "home.arpa", "localdomain"];
    let is_inside = inside.iter().any(|end| host == *end || host.ends_with(&format!(".{end}")));
    let is_plain = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    let address = url.as_str().trim_end_matches('/').to_owned();
    let is_valid =
        url.scheme() == "https" && host.contains('.') && !is_inside && is_plain && address.len() <= 200;
    is_valid.then_some(address)
}

impl Target {
    fn url(&self, parts: &[&str]) -> Result<Url, Trouble> {
        let mut url = Url::parse(&self.base).map_err(|_| Trouble::Unreachable)?;
        url.path_segments_mut().map_err(|()| Trouble::Unreachable)?.pop_if_empty().extend(parts);
        Ok(url)
    }

    fn with_key(&self, request: RequestBuilder) -> Result<RequestBuilder, Trouble> {
        let secret = |text: String| {
            let mut value = HeaderValue::from_str(&text).map_err(|_| Trouble::KeyRefused)?;
            value.set_sensitive(true);
            Ok::<_, Trouble>(value)
        };
        Ok(match self.provider {
            AiProvider::Google => request.header("x-goog-api-key", secret(self.key.clone())?),
            AiProvider::Anthropic => request
                .header("x-api-key", secret(self.key.clone())?)
                .header("anthropic-version", ANTHROPIC_VERSION),
            AiProvider::Openai | AiProvider::Compatible => {
                request.header("authorization", secret(format!("Bearer {}", self.key))?)
            }
        })
    }

    pub async fn ask(&self, http: &Client, question: &Question<'_>) -> Result<Answer, Trouble> {
        let (url, body) = match self.provider {
            AiProvider::Google => {
                let model = question.model.trim_start_matches("models/");
                (self.url(&["models", &format!("{model}:generateContent")])?, google(question))
            }
            AiProvider::Anthropic => (self.url(&["messages"])?, anthropic(question)),
            AiProvider::Openai => (self.url(&["chat", "completions"])?, openai(question)),
            AiProvider::Compatible => (self.url(&["chat", "completions"])?, compatible(question)),
        };
        let answer: Value = send(self.with_key(http.post(url).json(&body))?).await?;
        match self.provider {
            AiProvider::Google => read_google(&answer),
            AiProvider::Anthropic => read_anthropic(&answer),
            AiProvider::Openai | AiProvider::Compatible => read_openai(&answer),
        }
    }

    /// Models that can answer with text, as far as the provider says.
    pub async fn models(&self, http: &Client) -> Result<Vec<AiModel>, Trouble> {
        let mut url = self.url(&["models"])?;
        match self.provider {
            AiProvider::Google => url.set_query(Some("pageSize=1000")),
            AiProvider::Anthropic => url.set_query(Some("limit=1000")),
            AiProvider::Openai | AiProvider::Compatible => {}
        }
        let answer: Value = send(self.with_key(http.get(url))?).await?;
        let (list, id, name) = match self.provider {
            AiProvider::Google => ("models", "name", "displayName"),
            AiProvider::Anthropic => ("data", "id", "display_name"),
            AiProvider::Openai | AiProvider::Compatible => ("data", "id", "id"),
        };
        let items = answer[list].as_array().ok_or(Trouble::BadAnswer)?.iter();
        let writes_text = |item: &&Value| {
            let ways = item["supportedGenerationMethods"].as_array();
            ways.is_none_or(|ways| ways.iter().any(|way| way == "generateContent"))
        };
        let models = items.filter(writes_text).filter_map(|item| {
            let id = item[id].as_str()?.trim_start_matches("models/");
            let name = fitness_domain::coach::plain_text(item[name].as_str().unwrap_or(id), 100);
            super::is_model(id).then(|| AiModel { id: id.to_owned(), name })
        });
        Ok(models.take(MAX_MODELS).collect())
    }
}

fn google(question: &Question<'_>) -> Value {
    json!({
        "systemInstruction": { "parts": [{ "text": question.instructions }] },
        "contents": [{ "role": "user", "parts": [{ "text": question.data }] }],
        "generationConfig": {
            "maxOutputTokens": MAX_TOKENS,
            "responseMimeType": "application/json",
            "responseJsonSchema": question.schema,
        },
    })
}

fn anthropic(question: &Question<'_>) -> Value {
    json!({
        "model": question.model,
        "max_tokens": MAX_TOKENS,
        "system": question.instructions,
        "messages": [{ "role": "user", "content": question.data }],
        "output_config": { "format": { "type": "json_schema", "schema": question.schema } },
    })
}

fn openai(question: &Question<'_>) -> Value {
    json!({
        "model": question.model,
        "max_completion_tokens": MAX_TOKENS,
        "messages": [
            { "role": "system", "content": question.instructions },
            { "role": "user", "content": question.data },
        ],
        "response_format": {
            "type": "json_schema",
            "json_schema": { "name": "answer", "strict": true, "schema": question.schema },
        },
    })
}

/// Many of these services know neither schemas nor the newer name of the limit, so the schema is in the text.
fn compatible(question: &Question<'_>) -> Value {
    let instructions = format!(
        "{}\n\nAnswer with one JSON object that follows this JSON schema, and nothing else:\n{}",
        question.instructions, question.schema
    );
    json!({
        "model": question.model,
        "max_tokens": MAX_TOKENS,
        "messages": [
            { "role": "system", "content": instructions },
            { "role": "user", "content": question.data },
        ],
        "response_format": { "type": "json_object" },
    })
}

fn read_google(answer: &Value) -> Result<Answer, Trouble> {
    if !answer["promptFeedback"]["blockReason"].is_null() {
        return Err(Trouble::Declined);
    }
    let first = &answer["candidates"][0];
    match first["finishReason"].as_str() {
        Some("STOP") | None => {}
        Some("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" | "RECITATION" | "ESCALATION") => {
            return Err(Trouble::Declined);
        }
        Some(_) => return Err(Trouble::BadAnswer),
    }
    let parts = first["content"]["parts"].as_array().ok_or(Trouble::BadAnswer)?;
    let text: String =
        parts.iter().filter(|p| p["thought"] != true).filter_map(|p| p["text"].as_str()).collect();
    let used = &answer["usageMetadata"];
    let thoughts = tokens(&used["thoughtsTokenCount"]);
    parse(&text, &used["promptTokenCount"], tokens(&used["candidatesTokenCount"]).saturating_add(thoughts))
}

fn read_anthropic(answer: &Value) -> Result<Answer, Trouble> {
    match answer["stop_reason"].as_str() {
        Some("end_turn") => {}
        Some("refusal") => return Err(Trouble::Declined),
        _ => return Err(Trouble::BadAnswer),
    }
    let parts = answer["content"].as_array().ok_or(Trouble::BadAnswer)?;
    let text: String =
        parts.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect();
    let used = &answer["usage"];
    parse(&text, &used["input_tokens"], tokens(&used["output_tokens"]))
}

fn read_openai(answer: &Value) -> Result<Answer, Trouble> {
    let first = &answer["choices"][0];
    let message = &first["message"];
    if message["refusal"].as_str().is_some_and(|text| !text.is_empty())
        || first["finish_reason"] == "content_filter"
    {
        return Err(Trouble::Declined);
    }
    if first["finish_reason"] == "length" {
        return Err(Trouble::BadAnswer);
    }
    let text = message["content"].as_str().ok_or(Trouble::BadAnswer)?;
    let used = &answer["usage"];
    parse(text, &used["prompt_tokens"], tokens(&used["completion_tokens"]))
}

fn tokens(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0).clamp(0, 100_000_000)
}

fn parse(text: &str, input: &Value, output_tokens: i64) -> Result<Answer, Trouble> {
    // Some models put their JSON between ``` marks.
    let text = text.trim();
    let inner = text.strip_prefix("```").and_then(|rest| rest.strip_suffix("```"));
    let text = inner.map_or(text, |inner| inner.trim_start_matches("json"));
    let value = serde_json::from_str(text).map_err(|_| Trouble::BadAnswer)?;
    Ok(Answer { value, input_tokens: tokens(input), output_tokens })
}

async fn send<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, Trouble> {
    let failed = |error: reqwest::Error| match error.is_timeout() && !error.is_connect() {
        true => Trouble::Slow,
        false => Trouble::Unreachable,
    };
    let mut response = request.send().await.map_err(failed)?;
    let status = response.status();
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.map_err(failed)? {
        if body.len() + part.len() > MAX_ANSWER {
            return Err(Trouble::BadAnswer);
        }
        body.extend_from_slice(&part);
    }
    if status.is_success() {
        return serde_json::from_slice(&body).map_err(|_| Trouble::BadAnswer);
    }
    let trouble = refusal(status, &String::from_utf8_lossy(&body));
    // The text of the provider can quote the request, so only the number is logged.
    tracing::warn!(status = status.as_u16(), reason = trouble.reason(), "the AI service refused a request");
    Err(trouble)
}

fn refusal(status: StatusCode, text: &str) -> Trouble {
    let says = |words: &[&str]| words.iter().any(|word| text.contains(word));
    match status.as_u16() {
        400 if says(&["API_KEY_INVALID", "API key not valid"]) => Trouble::KeyRefused,
        400 if says(&["credit balance"]) => Trouble::NoCredit,
        401 | 403 => Trouble::KeyRefused,
        402 => Trouble::NoCredit,
        429 if says(&["insufficient_quota"]) => Trouble::NoCredit,
        429 | 503 | 529 => Trouble::Busy,
        400..=499 => Trouble::ModelUnknown,
        _ => Trouble::Unreachable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_public_and_encrypted() {
        let good = checked_address(" https://api.example.com/openai/v1/ ");
        assert_eq!(good.as_deref(), Some("https://api.example.com/openai/v1"));
        for bad in [
            "",
            "http://api.example.com",
            "https://localhost",
            "https://10.0.0.1",
            "https://0x7f.1",
            "https://[::1]",
            "https://postgres",
            "https://db.internal",
            "https://localhost.",
            "https://mac.local.",
            "https://a:b@api.example.com",
            "https://api.example.com?a=b",
            "https://api.example.com#a",
            "file:///etc/hosts",
        ] {
            assert_eq!(checked_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn refusals_have_a_reason() {
        let read = |status: u16, text| refusal(StatusCode::from_u16(status).unwrap(), text);
        assert_eq!(read(400, r#"{"reason":"API_KEY_INVALID"}"#), Trouble::KeyRefused);
        assert_eq!(read(400, "Your credit balance is too low"), Trouble::NoCredit);
        assert_eq!(read(400, "other"), Trouble::ModelUnknown);
        assert_eq!(read(401, ""), Trouble::KeyRefused);
        assert_eq!(read(404, ""), Trouble::ModelUnknown);
        assert_eq!(read(429, "insufficient_quota"), Trouble::NoCredit);
        assert_eq!(read(429, ""), Trouble::Busy);
        assert_eq!(read(529, ""), Trouble::Busy);
        assert_eq!(read(500, ""), Trouble::Unreachable);
        assert_eq!(read(302, ""), Trouble::Unreachable);
    }

    #[test]
    fn json_between_marks_is_read() {
        for text in ["{\"a\":1}", "```json\n{\"a\":1}\n```", "```\n{\"a\":1}```"] {
            assert_eq!(parse(text, &json!(3), 4).unwrap().value["a"], 1);
        }
        assert_eq!(parse("Sure! Here", &json!(3), 4).unwrap_err(), Trouble::BadAnswer);
    }
}
