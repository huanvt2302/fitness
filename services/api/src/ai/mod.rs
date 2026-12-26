//! The AI coach (F22): asks the service that an administrator has set up, and keeps only numbers of requests.
//! What is sent and answered is neither stored nor logged.

mod prompt;
mod provider;
mod secret;

use std::{io::Write as _, time::Instant};

use axum::{
    Json, Router,
    extract::{FromRequestParts, State, rejection::JsonRejection},
    http::request::Parts,
    routing::{get, post},
};
use fitness_contracts::{
    AiModel, AiModelsRequest, AiProvider, AiSettings, AiSettingsRequest, AiStatus, AiTest, AiUse, CoachDraft,
    CoachPlanBody, CoachReview, CoachReviewBody,
};
use fitness_domain::coach::is_built_in;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tokio::sync::Semaphore;
use uuid::Uuid;

pub use secret::Secret;

use crate::{App, error::ApiError, limits::Limit, shared::Member};
use provider::{Answer, Question, Target, Trouble, base_of, checked_address, client};

const AT_ONCE: usize = 4;
const FIRST_DAILY_LIMIT: u32 = 10;
const DAILY_LIMIT: std::ops::RangeInclusive<u32> = 1..=50;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/ai", get(status))
        .route("/ai/plan", post(plan))
        .route("/ai/review", post(review))
        .route("/admin/ai", get(settings).put(save))
        .route("/admin/ai/models", post(models))
        .route("/admin/ai/test", post(test))
}

pub struct Ai {
    secret: Option<Secret>,
    /// Replaces the address of every provider, for tests and for development on one computer.
    test_address: Option<String>,
    http: reqwest::Client,
    places: Semaphore,
}

impl Ai {
    #[must_use]
    pub fn new(secret: Option<Secret>, test_address: Option<String>) -> Self {
        Self { secret, test_address, http: client(), places: Semaphore::new(AT_ONCE) }
    }

    fn target(&self, provider: AiProvider, address: &str, key: String) -> Target {
        let base = match &self.test_address {
            Some(address) => format!("{address}/{}", provider_text(provider)),
            None => base_of(provider, address),
        };
        Target { provider, base, key }
    }
}

/// An administrator. For everyone else these routes do not exist.
struct Admin(Uuid);

impl FromRequestParts<App> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let Member(id) = Member::from_request_parts(parts, app).await?;
        if is_admin(&app.db, id).await? { Ok(Self(id)) } else { Err(ApiError::NotFound) }
    }
}

async fn is_admin(db: &PgPool, person: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM admins WHERE person_id = $1)")
        .bind(person)
        .fetch_one(db)
        .await
}

fn provider_text(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Google => "GOOGLE",
        AiProvider::Anthropic => "ANTHROPIC",
        AiProvider::Openai => "OPENAI",
        AiProvider::Compatible => "COMPATIBLE",
    }
}

fn read_provider(text: &str) -> AiProvider {
    match text {
        "ANTHROPIC" => AiProvider::Anthropic,
        "OPENAI" => AiProvider::Openai,
        "COMPATIBLE" => AiProvider::Compatible,
        _ => AiProvider::Google,
    }
}

fn is_model(text: &str) -> bool {
    (1..=200).contains(&text.len())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "._:/@-".contains(c))
        && !text.contains("..")
}

/// The saved settings. Has no `Debug`, because it can hold the key.
struct Saved {
    is_on: bool,
    provider: AiProvider,
    address: String,
    model: String,
    sealed: Option<Vec<u8>>,
    daily_limit: u32,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            is_on: false,
            provider: AiProvider::Google,
            address: String::new(),
            model: String::new(),
            sealed: None,
            daily_limit: FIRST_DAILY_LIMIT,
        }
    }
}

/// The key is bound to this text, so it can never be used with another provider or address.
fn place(provider: AiProvider, address: &str) -> String {
    format!("{} {address}", provider_text(provider))
}

impl Saved {
    async fn load(db: &PgPool) -> Result<Self, ApiError> {
        let row =
            sqlx::query("SELECT is_on, provider, address, model, api_key, daily_limit FROM ai_settings")
                .fetch_optional(db)
                .await?;
        let Some(row) = row else { return Ok(Self::default()) };
        Ok(Self {
            is_on: row.try_get("is_on")?,
            provider: read_provider(row.try_get("provider")?),
            address: row.try_get("address")?,
            model: row.try_get("model")?,
            sealed: row.try_get("api_key")?,
            daily_limit: u32::try_from(row.try_get::<i32, _>("daily_limit")?).unwrap_or(FIRST_DAILY_LIMIT),
        })
    }

    fn key(&self, ai: &Ai) -> Option<String> {
        ai.secret.as_ref()?.open(self.sealed.as_deref()?, &place(self.provider, &self.address))
    }

    /// What the person agrees to: the name of the company, or of the computer.
    fn service(&self) -> String {
        match self.provider {
            AiProvider::Google => "Google".to_owned(),
            AiProvider::Anthropic => "Anthropic".to_owned(),
            AiProvider::Openai => "OpenAI".to_owned(),
            AiProvider::Compatible => {
                self.address.trim_start_matches("https://").split('/').next().unwrap_or_default().to_owned()
            }
        }
    }

    fn is_ready(&self, ai: &Ai) -> bool {
        self.is_on && !self.model.is_empty() && self.key(ai).is_some()
    }

    fn target(&self, ai: &Ai) -> Result<Target, ApiError> {
        if ai.secret.is_none() {
            return Err(ApiError::Ai("noSecret"));
        }
        let key = self.key(ai).ok_or(ApiError::Ai("noKey"))?;
        Ok(ai.target(self.provider, &self.address, key))
    }
}

async fn used_today(db: &PgPool, person: Uuid) -> Result<u32, sqlx::Error> {
    let used: Option<i32> = sqlx::query_scalar(
        "SELECT requests FROM ai_usage WHERE person_id = $1 AND day = (now() AT TIME ZONE 'UTC')::date",
    )
    .bind(person)
    .fetch_optional(db)
    .await?;
    Ok(used.and_then(|used| u32::try_from(used).ok()).unwrap_or(0))
}

async fn status(State(app): State<App>, Member(me): Member) -> Result<Json<AiStatus>, ApiError> {
    let saved = Saved::load(&app.db).await?;
    Ok(Json(AiStatus {
        service: saved.is_ready(&app.ai).then(|| saved.service()),
        used: used_today(&app.db, me).await?,
        limit: saved.daily_limit,
        is_admin: is_admin(&app.db, me).await?,
    }))
}

/// Counts the request first, so that several at once cannot pass the limit.
async fn reserve(db: &PgPool, person: Uuid, limit: u32) -> Result<(), ApiError> {
    let row: Option<i32> = sqlx::query_scalar(
        "INSERT INTO ai_usage AS u (person_id, day, requests) VALUES ($1, (now() AT TIME ZONE 'UTC')::date, 1)
         ON CONFLICT (person_id, day) DO UPDATE SET requests = u.requests + 1 WHERE u.requests < $2
         RETURNING requests",
    )
    .bind(person)
    .bind(i32::try_from(limit).unwrap_or(i32::MAX))
    .fetch_optional(db)
    .await?;
    row.map(|_| ()).ok_or(ApiError::ConflictIn("ai", "dayLimit"))
}

/// At midnight this can touch the row of the new day, which then never goes below zero.
async fn note(db: &PgPool, person: Uuid, result: &Result<Answer, Trouble>) -> Result<(), ApiError> {
    let (back, input, output) = match result {
        Ok(answer) => (0, answer.input_tokens, answer.output_tokens),
        Err(trouble) => (i32::from(trouble.is_free()), 0, 0),
    };
    sqlx::query(
        "UPDATE ai_usage SET requests = GREATEST(requests - $2, 0), input_tokens = input_tokens + $3,
           output_tokens = output_tokens + $4
         WHERE person_id = $1 AND day = (now() AT TIME ZONE 'UTC')::date",
    )
    .bind(person)
    .bind(back)
    .bind(input)
    .bind(output)
    .execute(db)
    .await?;
    Ok(())
}

/// Members need not know why the owner's account with the provider does not work.
fn for_members(trouble: Trouble) -> ApiError {
    ApiError::Ai(match trouble {
        Trouble::KeyRefused | Trouble::ModelUnknown | Trouble::NoCredit => "unreachable",
        other => other.reason(),
    })
}

async fn ask(
    app: &App,
    me: Uuid,
    agreed: &str,
    instructions: String,
    data: String,
    schema: Value,
) -> Result<Value, ApiError> {
    let saved = Saved::load(&app.db).await?;
    if !saved.is_ready(&app.ai) {
        return Err(ApiError::Ai("off"));
    }
    if saved.service() != agreed {
        return Err(ApiError::ConflictIn("ai", "serviceChanged"));
    }
    let target = saved.target(&app.ai)?;
    app.limits.check(me, Limit::Ai)?;
    reserve(&app.db, me, saved.daily_limit).await?;
    let question = Question { model: &saved.model, instructions: &instructions, data: &data, schema };
    let result = match app.ai.places.try_acquire() {
        Ok(_place) => target.ask(&app.ai.http, &question).await,
        Err(_) => Err(Trouble::Busy),
    };
    note(&app.db, me, &result).await?;
    result.map(|answer| answer.value).map_err(for_members)
}

async fn plan(
    State(app): State<App>,
    Member(me): Member,
    body: Result<Json<CoachPlanBody>, JsonRejection>,
) -> Result<Json<CoachDraft>, ApiError> {
    let Json(body) = body?;
    body.profile.check()?;
    let (instructions, data) = (prompt::plan_instructions(body.language), prompt::plan_data(&body.profile));
    let schema = prompt::plan_schema(&body.profile);
    let answer = ask(&app, me, &body.service, instructions, data, schema).await?;
    prompt::read_plan(answer, &body.profile).map(Json).ok_or(ApiError::Ai("badAnswer"))
}

/// Also makes sure that no text of a person can be among the values.
fn is_valid(body: &CoachReviewBody) -> bool {
    let is_name = |text: &str| {
        let number = text.strip_prefix("custom-");
        is_built_in(text)
            || number.is_some_and(|n| (1..=2).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()))
    };
    let within = |value: Option<u32>, max| value.is_none_or(|value| value <= max);
    (1..=60).contains(&body.exercises.len())
        && body.minutes <= 48 * 60
        && body.planned <= 300
        && body.done <= 300
        && body.exercises.iter().all(|e| {
            is_name(&e.exercise)
                && within(e.target_sets, 20)
                && within(e.target_reps, 1000)
                && within(e.rest_seconds, 900)
                && e.sets.len() <= 100
                && e.last_sets.len() <= 100
                && e.sets.iter().chain(&e.last_sets).all(|set| {
                    (1..=1000).contains(&set.reps)
                        && set.weight_g.is_none_or(|g| (1..=1_000_000).contains(&g))
                })
        })
}

async fn review(
    State(app): State<App>,
    Member(me): Member,
    body: Result<Json<CoachReviewBody>, JsonRejection>,
) -> Result<Json<CoachReview>, ApiError> {
    let Json(body) = body?;
    if let Some(profile) = &body.profile {
        profile.check()?;
    }
    if !is_valid(&body) {
        return Err(ApiError::Malformed);
    }
    let (instructions, data) = (prompt::review_instructions(body.language), prompt::review_data(&body));
    let answer = ask(&app, me, &body.service, instructions, data, prompt::review_schema(&body)).await?;
    prompt::read_review(answer, &body).map(Json).ok_or(ApiError::Ai("badAnswer"))
}

// Administration

async fn uses(db: &PgPool, days: i32) -> Result<AiUse, ApiError> {
    let row = sqlx::query(
        "SELECT COALESCE(SUM(requests), 0)::bigint AS requests, COUNT(DISTINCT person_id) AS people,
           COALESCE(SUM(input_tokens), 0)::bigint AS input, COALESCE(SUM(output_tokens), 0)::bigint AS output
         FROM ai_usage WHERE requests > 0 AND day > (now() AT TIME ZONE 'UTC')::date - $1",
    )
    .bind(days)
    .fetch_one(db)
    .await?;
    let small = |name| Ok::<_, sqlx::Error>(u32::try_from(row.try_get::<i64, _>(name)?).unwrap_or(u32::MAX));
    Ok(AiUse {
        requests: small("requests")?,
        people: small("people")?,
        input_tokens: row.try_get("input")?,
        output_tokens: row.try_get("output")?,
    })
}

async fn view(app: &App) -> Result<Json<AiSettings>, ApiError> {
    let saved = Saved::load(&app.db).await?;
    let key = saved.key(&app.ai);
    // Of a short key, four characters would tell too much.
    let end = |key: &String| {
        let count = if key.len() >= 20 { 4 } else { 0 };
        key.chars().skip(key.chars().count() - count).collect()
    };
    Ok(Json(AiSettings {
        has_secret: app.ai.secret.is_some(),
        is_on: saved.is_on,
        provider: saved.provider,
        address: saved.address,
        model: saved.model,
        is_key_readable: key.is_some() || saved.sealed.is_none(),
        key_end: key.as_ref().map(end),
        daily_limit: saved.daily_limit,
        today: uses(&app.db, 1).await?,
        month: uses(&app.db, 30).await?,
    }))
}

async fn settings(State(app): State<App>, _: Admin) -> Result<Json<AiSettings>, ApiError> {
    view(&app).await
}

fn address_of(provider: AiProvider, text: &str) -> Result<String, ApiError> {
    if provider != AiProvider::Compatible {
        return Ok(String::new());
    }
    checked_address(text).ok_or(ApiError::Invalid("address", "format"))
}

fn checked_key(text: Option<String>) -> Result<Option<String>, ApiError> {
    let Some(text) = text else { return Ok(None) };
    let text = text.trim();
    let is_valid = (8..=400).contains(&text.len()) && text.chars().all(|c| c.is_ascii_graphic());
    if is_valid { Ok(Some(text.to_owned())) } else { Err(ApiError::Invalid("apiKey", "format")) }
}

async fn save(
    State(app): State<App>,
    _: Admin,
    body: Result<Json<AiSettingsRequest>, JsonRejection>,
) -> Result<Json<AiSettings>, ApiError> {
    let Json(body) = body?;
    let Some(secret) = &app.ai.secret else { return Err(ApiError::Ai("noSecret")) };
    let address = address_of(body.provider, &body.address)?;
    let model = body.model.trim();
    if !model.is_empty() && !is_model(model) {
        return Err(ApiError::Invalid("model", "format"));
    }
    if !DAILY_LIMIT.contains(&body.daily_limit) {
        return Err(ApiError::Invalid("dailyLimit", "outOfRange"));
    }
    let old = Saved::load(&app.db).await?;
    let is_same_place = old.provider == body.provider && old.address == address;
    let sealed = match checked_key(body.api_key)? {
        Some(key) => {
            let sealed = secret.seal(&key, &place(body.provider, &address));
            Some(sealed.ok_or_else(|| ApiError::Storage("the key could not be encrypted".to_owned()))?)
        }
        // A key that cannot be read any more is of no use.
        None if is_same_place && old.key(&app.ai).is_some() => old.sealed,
        None => None,
    };
    if body.is_on && sealed.is_none() {
        return Err(ApiError::Invalid("apiKey", "required"));
    }
    if body.is_on && model.is_empty() {
        return Err(ApiError::Invalid("model", "required"));
    }
    sqlx::query(
        "INSERT INTO ai_settings (is_on, provider, address, model, api_key, daily_limit)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (id) DO UPDATE SET is_on = excluded.is_on, provider = excluded.provider,
           address = excluded.address, model = excluded.model, api_key = excluded.api_key,
           daily_limit = excluded.daily_limit, updated_at = now()",
    )
    .bind(body.is_on)
    .bind(provider_text(body.provider))
    .bind(&address)
    .bind(model)
    .bind(sealed)
    .bind(i32::try_from(body.daily_limit).unwrap_or(1))
    .execute(&app.db)
    .await?;
    tracing::info!(provider = provider_text(body.provider), on = body.is_on, "AI settings changed");
    view(&app).await
}

async fn models(
    State(app): State<App>,
    Admin(me): Admin,
    body: Result<Json<AiModelsRequest>, JsonRejection>,
) -> Result<Json<Vec<AiModel>>, ApiError> {
    let Json(body) = body?;
    let address = address_of(body.provider, &body.address)?;
    let key = match checked_key(body.api_key)? {
        Some(key) => key,
        None => {
            let saved = Saved::load(&app.db).await?;
            let is_same_place = saved.provider == body.provider && saved.address == address;
            let key = saved.key(&app.ai).filter(|_| is_same_place);
            key.ok_or(ApiError::Invalid("apiKey", "required"))?
        }
    };
    app.limits.check(me, Limit::Ai)?;
    let models = app.ai.target(body.provider, &address, key).models(&app.ai.http).await;
    models.map(Json).map_err(|trouble| ApiError::Ai(trouble.reason()))
}

/// With the saved settings, also while the AI is switched off. Holds no personal value.
async fn test(State(app): State<App>, Admin(me): Admin) -> Result<Json<AiTest>, ApiError> {
    let saved = Saved::load(&app.db).await?;
    let target = saved.target(&app.ai)?;
    if saved.model.is_empty() {
        return Err(ApiError::Invalid("model", "required"));
    }
    app.limits.check(me, Limit::Ai)?;
    let started = Instant::now();
    let question = Question {
        model: &saved.model,
        instructions: "This is a test of the connection. Answer with the field ready set to true.",
        data: "{}",
        schema: json!({ "type": "object", "properties": { "ready": { "type": "boolean" } },
            "required": ["ready"], "additionalProperties": false }),
    };
    let result = target.ask(&app.ai.http, &question).await;
    let answer = result.map_err(|trouble| ApiError::Ai(trouble.reason()))?;
    if answer.value["ready"] != true {
        return Err(ApiError::Ai("badAnswer"));
    }
    Ok(Json(AiTest { ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX) }))
}

/// `grant-admin <user-id>`, `revoke-admin <user-id>` and `list-admins`, for the operator.
pub async fn cli(db: &PgPool, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let person = || -> Result<Uuid, Box<dyn std::error::Error>> {
        let id = args.get(1).and_then(|text| text.parse().ok());
        id.ok_or_else(|| "usage: fitness-api grant-admin|revoke-admin <user-id>".into())
    };
    let text = match args.first().map(String::as_str) {
        Some("grant-admin") => {
            let done = sqlx::query(
                "INSERT INTO admins (person_id)
                 SELECT id FROM profiles WHERE id = $1 AND deletion_requested_at IS NULL
                 ON CONFLICT (person_id) DO UPDATE SET granted_at = admins.granted_at",
            )
            .bind(person()?)
            .execute(db)
            .await?;
            if done.rows_affected() == 0 {
                return Err("no profile has this ID".into());
            }
            "this person is an administrator".to_owned()
        }
        Some("revoke-admin") => {
            sqlx::query("DELETE FROM admins WHERE person_id = $1").bind(person()?).execute(db).await?;
            "this person is not an administrator".to_owned()
        }
        _ => {
            let ids: Vec<Uuid> =
                sqlx::query_scalar("SELECT person_id FROM admins ORDER BY granted_at").fetch_all(db).await?;
            format!(
                "administrators: {}{}",
                ids.len(),
                ids.iter().map(|id| format!("\n{id}")).collect::<String>()
            )
        }
    };
    writeln!(std::io::stdout().lock(), "{text}")?;
    Ok(())
}
