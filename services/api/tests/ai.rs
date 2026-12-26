//! Needs the services in `compose.test.yml`. The AI service here is invented and runs on this computer.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use common::*;
use fitness_api::ai::{Ai, Secret, cli};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const KEY: &str = "invented-key-1234567890";

struct Asked {
    uri: String,
    headers: HeaderMap,
    body: Value,
}

/// Remembers every request, and gives the answer that the test has set.
struct Service {
    address: String,
    asked: Mutex<Vec<Asked>>,
    answer: Mutex<(u16, Value)>,
}

impl Service {
    async fn start() -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let service = Arc::new(Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            asked: Mutex::default(),
            answer: Mutex::new((200, Value::Null)),
        });
        let router = Router::new().fallback(answer).with_state(service.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        service
    }

    fn says(&self, status: u16, answer: Value) {
        *self.answer.lock().unwrap() = (status, answer);
    }

    fn count(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    fn last(&self) -> Asked {
        self.asked.lock().unwrap().pop().unwrap()
    }
}

async fn answer(State(service): State<Arc<Service>>, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    service.asked.lock().unwrap().push(Asked { uri: uri.to_string(), headers, body });
    let (status, answer) = service.answer.lock().unwrap().clone();
    let mut response = (StatusCode::from_u16(status).unwrap(), Json(answer)).into_response();
    if status == 302 {
        response.headers_mut().insert("location", "https://other.example/".parse().unwrap());
    }
    response
}

struct World {
    db: PgPool,
    app: Router,
    service: Arc<Service>,
    admin: Uuid,
    me: Uuid,
}

fn settings(provider: &str) -> Value {
    let address = if provider == "COMPATIBLE" { "https://api.example.com/v1" } else { "" };
    json!({ "isOn": true, "provider": provider, "address": address, "model": "model-1", "apiKey": KEY,
        "dailyLimit": 10 })
}

impl World {
    async fn new(db: PgPool) -> Self {
        let service = Service::start().await;
        let ai = Ai::new(Some(Secret::new([3; 32])), Some(service.address.clone()));
        let (admin, me) = (person(&db, "admin").await, person(&db, "member").await);
        cli(&db, &["grant-admin".into(), admin.to_string()]).await.unwrap();
        Self { app: app_with_ai(&db, None, ai), db, service, admin, me }
    }

    async fn with(db: PgPool, provider: &str) -> Self {
        let world = Self::new(db).await;
        let saved = ask(&world.app, world.admin, "PUT", "/admin/ai", Some(settings(provider))).await;
        assert_eq!(saved.0, 200, "{}", saved.1);
        world
    }

    async fn admin(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        ask(&self.app, self.admin, method, path, body).await
    }

    async fn plan(&self, service: &str) -> (StatusCode, Value) {
        ask(&self.app, self.me, "POST", "/ai/plan", Some(plan_body(service))).await
    }

    async fn used(&self) -> Value {
        ask(&self.app, self.me, "GET", "/ai", None).await.1["used"].clone()
    }
}

fn profile() -> Value {
    json!({ "heightCm": 171, "weightG": 65_500, "goal": "MUSCLE", "level": "BEGINNER", "equipment": "DUMBBELLS",
        "minutes": 45, "weekdays": [1, 4] })
}

fn plan_body(service: &str) -> Value {
    json!({ "service": service, "language": "VI", "profile": profile() })
}

fn review_body(exercise: &str) -> Value {
    json!({ "service": "Anthropic", "language": "EN", "profile": null, "minutes": 40, "planned": 4, "done": 3,
        "exercises": [{ "exercise": exercise, "muscleGroup": "LEGS", "targetSets": 3, "targetReps": 8,
            "restSeconds": 90, "sets": [{ "reps": 8, "weightG": 60_000 }], "lastSets": [] }] })
}

fn a_plan() -> Value {
    let day = |exercise: &str| {
        json!({ "name": "Ngày 1", "focus": "Toàn thân", "exercises": [
            { "exercise": exercise, "sets": 40, "reps": 10.0, "restSeconds": 90 },
            { "exercise": "deadlift", "sets": 3, "reps": 10, "restSeconds": 90 },
            { "exercise": "push-up", "sets": 3, "reps": 10, "restSeconds": 90 }] })
    };
    json!({ "summary": "Nhẹ nhàng.", "progression": "Tăng dần.", "days": [day("goblet-squat"), day("lunge")] })
}

fn as_google(value: &Value) -> Value {
    json!({ "candidates": [{ "finishReason": "STOP", "content": { "parts": [
        { "thought": true, "text": "hidden" }, { "text": value.to_string() }] } }],
        "usageMetadata": { "promptTokenCount": 100, "candidatesTokenCount": 40, "thoughtsTokenCount": 10 } })
}

fn as_anthropic(value: &Value) -> Value {
    json!({ "stop_reason": "end_turn", "content": [
        { "type": "thinking", "thinking": "" }, { "type": "text", "text": value.to_string() }],
        "usage": { "input_tokens": 100, "output_tokens": 50 } })
}

fn as_openai(value: &Value) -> Value {
    json!({ "choices": [{ "finish_reason": "stop", "message": { "content": value.to_string(), "refusal": null } }],
        "usage": { "prompt_tokens": 100, "completion_tokens": 50 } })
}

type Wrap = fn(&Value) -> Value;

/// The same in the words of each provider: path, header with the key, and where the schema is.
const PROVIDERS: [(&str, &str, &str, &str, &str, Wrap); 4] = [
    (
        "GOOGLE",
        "Google",
        "/GOOGLE/models/model-1:generateContent",
        "x-goog-api-key",
        "/generationConfig/responseJsonSchema",
        as_google,
    ),
    (
        "ANTHROPIC",
        "Anthropic",
        "/ANTHROPIC/messages",
        "x-api-key",
        "/output_config/format/schema",
        as_anthropic,
    ),
    (
        "OPENAI",
        "OpenAI",
        "/OPENAI/chat/completions",
        "authorization",
        "/response_format/json_schema/schema",
        as_openai,
    ),
    ("COMPATIBLE", "api.example.com", "/COMPATIBLE/chat/completions", "authorization", "", as_openai),
];

#[sqlx::test(migrations = "./migrations")]
async fn every_provider_gets_its_own_form_and_gives_a_corrected_plan(db: PgPool) {
    let world = World::new(db).await;
    for (provider, name, path, header, schema, wrap) in PROVIDERS {
        world.admin("PUT", "/admin/ai", Some(settings(provider))).await;
        world.service.says(200, wrap(&a_plan()));
        let (status, plan) = world.plan(name).await;
        assert_eq!(status, 200, "{provider} {plan}");
        assert_eq!((&plan["days"][0]["weekday"], &plan["days"][1]["weekday"]), (&json!(1), &json!(4)));
        let first = &plan["days"][0]["exercises"];
        assert_eq!(first[0], json!({ "exercise": "goblet-squat", "sets": 6, "reps": 10, "restSeconds": 90 }));
        // A deadlift needs more than dumbbells.
        assert_eq!((&first[1]["exercise"], &first[2]), (&json!("push-up"), &Value::Null));

        let asked = world.service.last();
        assert_eq!(asked.uri, path);
        let key = asked.headers[header].to_str().unwrap();
        assert_eq!(key.trim_start_matches("Bearer "), KEY);
        let text = asked.body.to_string();
        assert!(text.contains("Vietnamese") && text.contains("65.5") && text.contains("Monday"), "{text}");
        for private in [world.me.to_string(), world.admin.to_string(), KEY.to_owned()] {
            assert!(!text.contains(&private));
        }
        if schema.is_empty() {
            assert!(text.contains("additionalProperties"));
        } else {
            let schema = asked.body.pointer(schema).unwrap();
            assert_eq!(schema["required"], json!(["summary", "progression", "days"]));
        }
    }
    let day: (i32, i64, i64) = sqlx::query_as("SELECT requests, input_tokens, output_tokens FROM ai_usage")
        .fetch_one(&world.db)
        .await
        .unwrap();
    assert_eq!(day, (4, 400, 200));
}

/// A phone of 0.8 does not send them, one of 0.9 only when the person chose some.
#[sqlx::test(migrations = "./migrations")]
async fn target_muscles_reach_the_ai_when_there_are_some(db: PgPool) {
    let world = World::with(db, "ANTHROPIC").await;
    world.service.says(200, as_anthropic(&a_plan()));
    let mut body = plan_body("api.anthropic.com");
    body["service"] = json!(PROVIDERS.iter().find(|one| one.0 == "ANTHROPIC").unwrap().1);
    let send = async |body| ask(&world.app, world.me, "POST", "/ai/plan", Some(body)).await.0;
    let data = || -> Value {
        let content = world.service.last().body["messages"][0]["content"].clone();
        serde_json::from_str(content.as_str().unwrap()).unwrap()
    };
    assert_eq!(send(body.clone()).await, 200);
    assert_eq!(data().get("targetMuscles"), None);
    body["profile"]["muscles"] = json!(["ARMS", "CORE"]);
    assert_eq!(send(body.clone()).await, 200);
    assert_eq!(data()["targetMuscles"], json!(["ARMS", "CORE"]));
    body["profile"]["muscles"] = json!(vec!["ARMS"; 8]);
    assert_eq!(send(body).await, 422);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_review_is_bounded_by_what_was_done(db: PgPool) {
    let world = World::with(db, "ANTHROPIC").await;
    let change = |exercise: &str| json!({ "exercise": exercise, "sets": 4, "reps": 8, "restSeconds": 90, "weightKg": 200, "reason": "Next" });
    let review = json!({ "summary": "Good.", "wentWell": ["All sets"], "toImprove": [],
        "changes": [change("back-squat"), change("deadlift")] });
    world.service.says(200, as_anthropic(&review));
    let send = async |body| ask(&world.app, world.me, "POST", "/ai/review", Some(body)).await;
    let (status, answer) = send(review_body("back-squat")).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["changes"].as_array().unwrap().len(), 1);
    assert_eq!(answer["changes"][0]["weightG"], 63_000);
    let asked = world.service.last();
    assert_eq!(asked.headers["anthropic-version"], "2026-10-21");
    let data: Value = serde_json::from_str(asked.body["messages"][0]["content"].as_str().unwrap()).unwrap();
    assert_eq!(data["exercises"][0]["sets"], json!([{ "reps": 8, "weightKg": 60.0 }]));

    assert_eq!(send(review_body("custom-1")).await.0, 200);
    let before = world.service.count();
    for private in ["My secret exercise", "custom-x", "custom-+1", "custom-", "custom-300"] {
        assert_eq!(send(review_body(private)).await.0, 400, "{private}");
    }
    let mut extra = review_body("back-squat");
    extra["notes"] = json!("private");
    assert_eq!(send(extra).await.0, 400);
    assert_eq!(world.service.count(), before);
}

#[sqlx::test(migrations = "./migrations")]
async fn trouble_has_a_reason_and_only_real_work_counts(db: PgPool) {
    let world = World::with(db, "ANTHROPIC").await;
    // What the provider does, what the administrator reads, what a member reads, and whether it counts.
    let refused = json!({ "stop_reason": "refusal", "content": [] });
    let cut = json!({ "stop_reason": "max_tokens", "content": [] });
    let words = json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "Sure!" }] });
    for (status, answer, admin, member, counts) in [
        (401, json!({}), "ai/keyRefused", "ai/unreachable", 0),
        (404, json!({}), "ai/modelUnknown", "ai/unreachable", 0),
        (402, json!({}), "ai/noCredit", "ai/unreachable", 0),
        (529, json!({}), "ai/busy", "ai/busy", 0),
        (500, json!({}), "ai/unreachable", "ai/unreachable", 0),
        (302, json!({}), "ai/unreachable", "ai/unreachable", 0),
        (200, refused, "ai/declined", "ai/declined", 1),
        (200, cut, "ai/badAnswer", "ai/badAnswer", 2),
        (200, words, "ai/badAnswer", "ai/badAnswer", 3),
    ] {
        world.service.says(status, answer);
        assert_eq!(reason(&world.admin("POST", "/admin/ai/test", None).await), (503, admin.to_owned()));
        assert_eq!(reason(&world.plan("Anthropic").await), (503, member.to_owned()));
        assert_eq!(world.used().await, counts, "{status} {admin}");
    }
    let days = json!({ "summary": "a", "progression": "b", "days": [] });
    world.service.says(200, as_anthropic(&days));
    assert_eq!(reason(&world.plan("Anthropic").await), (503, "ai/badAnswer".to_owned()));
    world.service.says(200, as_anthropic(&json!({ "ready": true })));
    assert_eq!(world.admin("POST", "/admin/ai/test", None).await.0, 200);
}

#[sqlx::test(migrations = "./migrations")]
async fn limits_switch_and_agreement_are_checked_before_asking(db: PgPool) {
    let world = World::with(db, "GOOGLE").await;
    world.service.says(200, as_google(&a_plan()));
    assert_eq!(reason(&world.plan("Anthropic").await), (409, "ai/serviceChanged".to_owned()));
    let mut form = settings("GOOGLE");
    form["dailyLimit"] = json!(2);
    form["apiKey"] = Value::Null;
    assert_eq!(world.admin("PUT", "/admin/ai", Some(form.clone())).await.0, 200);
    for expected in [200, 200, 409] {
        assert_eq!(world.plan("Google").await.0, expected);
    }
    assert_eq!(reason(&world.plan("Google").await), (409, "ai/dayLimit".to_owned()));
    assert_eq!(world.used().await, 2);
    // Another person has a limit of their own.
    let other = ask(&world.app, world.admin, "POST", "/ai/plan", Some(plan_body("Google"))).await;
    assert_eq!(other.0, 200);
    let (_, view) = world.admin("GET", "/admin/ai", None).await;
    assert_eq!((&view["today"]["requests"], &view["month"]["people"]), (&json!(3), &json!(2)));
    form["isOn"] = json!(false);
    world.admin("PUT", "/admin/ai", Some(form)).await;
    let asked = world.service.count();
    assert_eq!(reason(&world.plan("Google").await), (503, "ai/off".to_owned()));
    let mut wrong = plan_body("Google");
    wrong["profile"]["heightCm"] = json!(40);
    let answer = ask(&world.app, world.me, "POST", "/ai/plan", Some(wrong)).await;
    assert_eq!(reason(&answer), (422, "heightCm/outOfRange".to_owned()));
    assert_eq!(world.service.count(), asked);
    let (_, status) = ask(&world.app, world.me, "GET", "/ai", None).await;
    assert_eq!(status, json!({ "service": null, "used": 2, "limit": 2, "isAdmin": false }));
}

#[sqlx::test(migrations = "./migrations")]
async fn the_key_stays_with_its_provider_and_is_never_shown(db: PgPool) {
    let world = World::with(db, "GOOGLE").await;
    let (_, view) = world.admin("GET", "/admin/ai", None).await;
    assert_eq!((&view["keyEnd"], &view["isKeyReadable"]), (&json!("7890"), &json!(true)));
    assert!(!view.to_string().contains("invented-key"));
    let stored: String = sqlx::query_scalar("SELECT encode(api_key, 'escape') FROM ai_settings")
        .fetch_one(&world.db)
        .await
        .unwrap();
    assert!(!stored.contains("invented"));

    // Another provider or address without a key: never with the old one.
    for provider in ["ANTHROPIC", "COMPATIBLE"] {
        let mut form = settings(provider);
        form["apiKey"] = Value::Null;
        let answer = world.admin("PUT", "/admin/ai", Some(form.clone())).await;
        assert_eq!(reason(&answer), (422, "apiKey/required".to_owned()));
        let wanted = json!({ "provider": provider, "address": form["address"], "apiKey": null });
        let answer = world.admin("POST", "/admin/ai/models", Some(wanted)).await;
        assert_eq!(reason(&answer), (422, "apiKey/required".to_owned()));
    }
    assert_eq!(world.service.count(), 0);
    for (field, value, expected) in [
        ("address", json!("http://127.0.0.1:5432"), "address/format"),
        ("model", json!("a b"), "model/format"),
        ("model", json!(""), "model/required"),
        ("apiKey", json!("with space and more"), "apiKey/format"),
        ("dailyLimit", json!(51), "dailyLimit/outOfRange"),
    ] {
        let mut form = settings("COMPATIBLE");
        form[field] = value;
        assert_eq!(reason(&world.admin("PUT", "/admin/ai", Some(form)).await), (422, expected.to_owned()));
    }

    // The server got another secret, or has none.
    for (secret, has_secret, expected) in
        [(Some(Secret::new([4; 32])), true, "ai/noKey"), (None, false, "ai/noSecret")]
    {
        let app = app_with_ai(&world.db, None, Ai::new(secret, Some(world.service.address.clone())));
        let (_, view) = ask(&app, world.admin, "GET", "/admin/ai", None).await;
        assert_eq!((&view["hasSecret"], &view["isKeyReadable"]), (&json!(has_secret), &json!(false)));
        let answer = ask(&app, world.admin, "POST", "/admin/ai/test", None).await;
        assert_eq!(reason(&answer), (503, expected.to_owned()));
        let answer = ask(&app, world.me, "POST", "/ai/plan", Some(plan_body("Google"))).await;
        assert_eq!(reason(&answer), (503, "ai/off".to_owned()));
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn models_come_from_the_provider(db: PgPool) {
    let world = World::with(db, "GOOGLE").await;
    let get = async |provider: &str, key: Value| {
        let address = if provider == "COMPATIBLE" { "https://api.example.com/v1" } else { "" };
        let body = json!({ "provider": provider, "address": address, "apiKey": key });
        world.admin("POST", "/admin/ai/models", Some(body)).await.1
    };
    world.service.says(
        200,
        json!({ "models": [
            { "name": "models/one", "displayName": "One", "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/two", "displayName": "Two", "supportedGenerationMethods": ["embedContent"] },
            { "name": "models/../three", "displayName": "Three" }] }),
    );
    assert_eq!(get("GOOGLE", Value::Null).await, json!([{ "id": "one", "name": "One" }]));
    assert_eq!(world.service.last().uri, "/GOOGLE/models?pageSize=1000");
    world.service.says(200, json!({ "data": [{ "id": "claude-x", "display_name": "Claude X" }] }));
    assert_eq!(get("ANTHROPIC", json!(KEY)).await, json!([{ "id": "claude-x", "name": "Claude X" }]));
    world.service.says(200, json!({ "data": [{ "id": "maker/model" }] }));
    assert_eq!(get("COMPATIBLE", json!(KEY)).await, json!([{ "id": "maker/model", "name": "maker/model" }]));
}

#[sqlx::test(migrations = "./migrations")]
async fn only_the_operator_makes_administrators(db: PgPool) {
    let world = World::with(db, "GOOGLE").await;
    let command = async |name: &str, who: String| cli(&world.db, &[name.into(), who]).await;
    let sees = async |who| ask(&world.app, who, "GET", "/admin/ai", None).await.0.as_u16();
    assert_eq!((sees(world.admin).await, sees(world.me).await), (200, 404));
    command("grant-admin", world.me.to_string()).await.unwrap();
    command("grant-admin", world.me.to_string()).await.unwrap();
    assert_eq!(sees(world.me).await, 200);
    command("revoke-admin", world.me.to_string()).await.unwrap();
    assert_eq!(sees(world.me).await, 404);
    assert!(command("grant-admin", Uuid::new_v4().to_string()).await.is_err());
    assert!(command("grant-admin", "me".into()).await.is_err());
    // Nothing about the use or the right stays after the profile.
    world.service.says(200, as_google(&a_plan()));
    world.plan("Google").await;
    for person in [world.me, world.admin] {
        sqlx::query("DELETE FROM profiles WHERE id = $1").bind(person).execute(&world.db).await.unwrap();
    }
    let left: i64 =
        sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM admins) + (SELECT COUNT(*) FROM ai_usage)")
            .fetch_one(&world.db)
            .await
            .unwrap();
    assert_eq!(left, 0);
}

/// The website is public, so it must be the same for everyone and must not run anything foreign.
#[sqlx::test(migrator = "fitness_api::MIGRATOR")]
async fn the_website_has_a_strict_policy_and_holds_no_settings(db: PgPool) {
    use axum::{body::to_bytes, http::Request};
    use tower::ServiceExt;
    let world = World::with(db, "GOOGLE").await;
    for (path, kind) in [("", "text/html"), ("/app.js", "text/javascript"), ("/app.css", "text/css")] {
        let request = Request::get(format!("/api/v1/pages/admin{path}")).body(axum::body::Body::empty());
        let answer = world.app.clone().oneshot(request.unwrap()).await.unwrap();
        assert_eq!(answer.status(), 200, "{path}");
        let header = |name: &str| answer.headers()[name].to_str().unwrap().to_owned();
        assert!(header("content-type").starts_with(kind), "{path}");
        assert_eq!(header("x-content-type-options"), "nosniff");
        assert_eq!(header("cache-control"), "no-cache");
        let policy = header("content-security-policy");
        assert!(policy.contains("default-src 'none'") && policy.contains("frame-ancestors 'none'"));
        assert!(policy.contains("script-src 'self' https://accounts.google.com/gsi/client;"), "{policy}");
        assert!(!policy.contains('*'), "{policy}");
        let bytes = to_bytes(answer.into_body(), 1 << 20).await.unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        for forbidden in [KEY, "model-1", "7890", "\"{client}\"", "\"{auth}\"", " style=", " onclick="] {
            assert!(!text.contains(forbidden), "{path} holds {forbidden}");
        }
    }
}
