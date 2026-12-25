//! A small sign-in service and API on this computer, with faults to order.
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, Method, Response, Uri},
};
use serde_json::{Value, json};
use tokio::{
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};
use uuid::Uuid;

use super::JPEG;

#[derive(Debug, Clone)]
pub struct Seen {
    pub method: String,
    /// Without `/api/v1`, with the query.
    pub path: String,
    pub token: Option<String>,
    pub body: Value,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    /// The request does nothing, and something in between answers.
    Before(u16),
    /// The request is carried out, but its answer is lost.
    After,
    /// The API itself answers with this status, code, field and reason.
    Problem(u16, &'static str, &'static str, &'static str),
    /// 429 with this `Retry-After`.
    Busy(u64),
    /// An answer of the sign-in service with this `error_code`.
    Auth(u16, &'static str),
    /// Waits this many milliseconds and then works.
    Slow(u64),
    /// Works at once, and answers after this many milliseconds.
    SlowAnswer(u64),
    /// Does nothing, and answers 429 after this many milliseconds.
    SlowBusy(u64),
}

#[derive(Default)]
pub struct Server {
    pub seen: Vec<Seen>,
    /// Used up from the front by requests whose `METHOD /path` starts like this.
    pub faults: Vec<(String, Fault)>,
    /// Fixed answers for `METHOD /path` without the query.
    pub replies: HashMap<String, (u16, Value)>,
    pub access: HashMap<String, Uuid>,
    /// Tokens whose sign-in is recent.
    pub recent: HashSet<String>,
    pub refresh: HashMap<String, Uuid>,
    pub ended: Vec<String>,
    pub profiles: HashMap<Uuid, Value>,
    pub deleting: HashSet<Uuid>,
    pub files: HashMap<String, Vec<u8>>,
    /// Media ID to `AWAITING_UPLOAD`, `READY` or `REJECTED`.
    pub media: HashMap<String, &'static str>,
    pub posts: Vec<Value>,
    pub gone: HashSet<String>,
    pub expires_in: u64,
    /// Accepts every token as this person's, for tokens of the real sign-in service.
    pub anyone: Option<Uuid>,
    /// Works like the API before a refusal saved what makes something narrower.
    pub is_older: bool,
    count: u32,
    base: String,
}

type Shared = Arc<Mutex<Server>>;

/// Connections go through a small relay, so that the network can be cut.
pub struct Fake {
    pub state: Shared,
    pub url: String,
    port: u16,
    inner: u16,
    relay: Mutex<Option<JoinHandle<()>>>,
}

impl Fake {
    pub async fn start() -> Self {
        let state = Shared::default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let inner = listener.local_addr().unwrap().port();
        let app = Router::new().fallback(handle).with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let front = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = front.local_addr().unwrap().port();
        // Not `localhost`: that also means ::1, where nobody listens. The system can then give the client the
        // very port it wants to reach, and the client talks to itself.
        let url = format!("http://127.0.0.1:{port}");
        {
            let mut state = state.lock().unwrap();
            state.expires_in = 3600;
            state.base = url.clone();
        }
        let relay = Mutex::new(Some(tokio::spawn(relay(front, inner))));
        Self { state, url, port, inner, relay }
    }

    pub async fn cut(&self) {
        let task = self.relay.lock().unwrap().take();
        if let Some(task) = task {
            task.abort();
            let _ = task.await;
            // Lets the clients notice that their open connections have ended. Otherwise the next request can
            // still use one of them, even after `connect`.
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    pub async fn connect(&self) {
        let front = TcpListener::bind(("127.0.0.1", self.port)).await.unwrap();
        *self.relay.lock().unwrap() = Some(tokio::spawn(relay(front, self.inner)));
    }

    pub fn fault(&self, request: &str, fault: Fault) {
        self.state.lock().unwrap().faults.push((request.into(), fault));
    }

    pub fn reply(&self, request: &str, status: u16, body: Value) {
        self.state.lock().unwrap().replies.insert(request.into(), (status, body));
    }

    /// The requests that start like this, for example `POST /posts`.
    pub fn seen(&self, request: &str) -> Vec<Seen> {
        let state = self.state.lock().unwrap();
        state
            .seen
            .iter()
            .filter(|s| format!("{} {}", s.method, s.path).starts_with(request))
            .cloned()
            .collect()
    }

    /// A request that was lost on its way arrives now, and nobody hears the answer.
    pub fn arrive(&self, late: &Seen) -> u16 {
        self.with(|s| api(s, &late.method, &late.path, late.token.as_deref(), &late.body).0)
    }

    pub fn with<T>(&self, change: impl FnOnce(&mut Server) -> T) -> T {
        change(&mut self.state.lock().unwrap())
    }

    pub fn add_profile(&self, user: Uuid, name: &str) {
        self.with(|s| s.profiles.insert(user, profile(user, name)));
    }
}

async fn relay(front: TcpListener, inner: u16) {
    let mut connections = JoinSet::new();
    loop {
        let (mut client, _) = front.accept().await.unwrap();
        connections.spawn(async move {
            let mut server = TcpStream::connect(("127.0.0.1", inner)).await.unwrap();
            let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
        });
    }
}

pub fn profile(user: Uuid, name: &str) -> Value {
    json!({ "id": user, "username": name, "displayName": name, "bio": null, "preferredActivities": [],
        "avatarVersion": null, "searchable": true, "defaultVisibility": "ONLY_ME",
        "wordsRevision": 1, "privacyRevision": 1 })
}

pub fn post(id: &str, author: Uuid, media: &str, caption: &str) -> Value {
    json!({ "id": id, "author": { "id": author, "username": "binh", "displayName": "Binh", "avatarVersion": null },
        "caption": caption, "visibility": null, "wordsRevision": null, "privacyRevision": null,
        "media": [{ "mediaId": media, "width": 40, "height": 30 }],
        "publishedAtMs": 1, "reactions": [], "myReaction": null, "commentCount": 0 })
}

type Reply = (u16, Value);

fn problem(status: u16, code: &str, field: &str, reason: &str) -> Reply {
    let fields = if field.is_empty() { json!([]) } else { json!([{ "field": field, "reason": reason }]) };
    (status, json!({ "title": "x", "status": status, "code": code, "fields": fields }))
}

fn missing() -> Reply {
    problem(404, "NOT_FOUND", "", "")
}

async fn handle(
    State(state): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response<Body> {
    let full = uri.path_and_query().unwrap().as_str();
    let is_api = full.starts_with("/api/v1");
    let path = full.strip_prefix("/api/v1").unwrap_or(full).to_owned();
    let token = headers.get("authorization").and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "));
    let request = format!("{method} {path}");
    let fault = {
        let mut state = state.lock().unwrap();
        state.seen.push(Seen {
            method: method.to_string(),
            path: path.clone(),
            token: token.map(Into::into),
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
        });
        let found = state.faults.iter().position(|(start, _)| request.starts_with(start));
        found.map(|index| state.faults.remove(index).1)
    };
    match fault {
        Some(Fault::Before(status)) => return plain(status, "<html>proxy</html>"),
        Some(Fault::Problem(status, code, field, reason)) => {
            return answer(problem(status, code, field, reason), true);
        }
        Some(Fault::Busy(seconds)) => {
            let mut busy = answer(problem(429, "RATE_LIMITED", "", ""), true);
            busy.headers_mut().insert("retry-after", seconds.into());
            return busy;
        }
        Some(Fault::Auth(status, code)) => {
            return answer((status, json!({ "code": status, "error_code": code, "msg": "x" })), false);
        }
        Some(Fault::Slow(ms)) => tokio::time::sleep(std::time::Duration::from_millis(ms)).await,
        Some(Fault::SlowBusy(ms)) => {
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            return answer(problem(429, "RATE_LIMITED", "", ""), true);
        }
        Some(Fault::After | Fault::SlowAnswer(_)) | None => {}
    }
    let done = respond(&state, fault, &method, &path, token, body, is_api);
    if let Some(Fault::SlowAnswer(ms)) = fault {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
    }
    done
}

fn respond(
    state: &Shared,
    fault: Option<Fault>,
    method: &Method,
    path: &str,
    token: Option<&str>,
    body: Bytes,
    is_api: bool,
) -> Response<Body> {
    let mut state = state.lock().unwrap();
    if path.starts_with("/files/") {
        let reply = file(&mut state, method, path, body);
        return if fault == Some(Fault::After) { plain(502, "lost") } else { reply };
    }
    let text = path.split('?').next().unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let mut reply = if let Some(reply) = state.replies.get(&format!("{method} {text}")) {
        reply.clone()
    } else if is_api {
        api(&mut state, method.as_str(), text, token, &json)
    } else {
        auth(&mut state, path, token, &json)
    };
    leave_out_groups(&mut reply.1);
    if fault == Some(Fault::After) { plain(502, "lost") } else { answer(reply, is_api) }
}

/// The API never sends the audience `SELECTED_GROUP`.
fn leave_out_groups(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(leave_out_groups),
        Value::Object(fields) => {
            for (name, value) in fields {
                if name == "visibility" && value == "SELECTED_GROUP" {
                    *value = Value::Null;
                }
                leave_out_groups(value);
            }
        }
        _ => {}
    }
}

fn plain(status: u16, text: &'static str) -> Response<Body> {
    Response::builder().status(status).header("content-type", "text/html").body(text.into()).unwrap()
}

fn answer((status, body): Reply, is_api: bool) -> Response<Body> {
    let kind = if is_api && status >= 400 { "application/problem+json" } else { "application/json" };
    let body = if status == 204 { Body::empty() } else { body.to_string().into() };
    Response::builder().status(status).header("content-type", kind).body(body).unwrap()
}

fn file(state: &mut Server, method: &Method, path: &str, body: Bytes) -> Response<Body> {
    if method == Method::PUT {
        state.files.insert(path.into(), body.to_vec());
        return plain(200, "");
    }
    match state.files.get(path) {
        Some(bytes) => Response::new(bytes.clone().into()),
        None => plain(403, "expired"),
    }
}

impl Server {
    pub fn grant(&mut self, user: Uuid, recent: bool) -> Value {
        self.count += 1;
        let (access, refresh) = (format!("access-{}", self.count), format!("refresh-{}", self.count));
        self.access.insert(access.clone(), user);
        self.refresh.insert(refresh.clone(), user);
        if recent {
            self.recent.insert(access.clone());
        }
        json!({ "access_token": access, "refresh_token": refresh, "expires_in": self.expires_in,
            "token_type": "bearer", "user": { "id": user, "email": "an@example.test" } })
    }
}

fn auth(state: &mut Server, path: &str, token: Option<&str>, body: &Value) -> Reply {
    let refused = |code: &str| (400, json!({ "code": 400, "error_code": code, "msg": "x" }));
    match path {
        "/token?grant_type=id_token" => {
            // A test token is `<user>:<hashed nonce>`.
            let (user, hash) = body["id_token"].as_str().unwrap().split_once(':').unwrap();
            if hash != super::sha256_hex(body["nonce"].as_str().unwrap()) {
                return (400, json!({ "error": "invalid nonce", "error_description": "Nonces mismatch" }));
            }
            (200, state.grant(Uuid::from_u128(user.parse().unwrap()), true))
        }
        "/token?grant_type=refresh_token" => {
            match state.refresh.remove(body["refresh_token"].as_str().unwrap()) {
                Some(user) => (200, state.grant(user, false)),
                None => refused("refresh_token_not_found"),
            }
        }
        "/logout?scope=local" => {
            state.ended.push(token.unwrap().into());
            (204, Value::Null)
        }
        other => panic!("unknown sign-in address {other}"),
    }
}

fn api(state: &mut Server, method: &str, path: &str, token: Option<&str>, body: &Value) -> Reply {
    let known = token.and_then(|t| state.access.get(t)).copied();
    let Some(user) = known.or(state.anyone.filter(|_| token.is_some())) else {
        return problem(401, "UNAUTHENTICATED", "", "");
    };
    let recent = state.recent.contains(token.unwrap());
    let deleting = state.deleting.contains(&user);
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        ("POST", ["me", "deletion"]) if deleting => (204, Value::Null),
        ("POST", ["me", "deletion"]) if !recent => problem(403, "UNAUTHENTICATED", "", ""),
        ("POST", ["me", "deletion"]) => {
            state.deleting.insert(user);
            (204, Value::Null)
        }
        ("GET" | "POST", ["me"]) if deleting => problem(409, "CONFLICT", "account", "deleting"),
        ("GET", ["me"]) => state.profiles.get(&user).map_or_else(missing, |p| (200, p.clone())),
        ("POST", ["me"]) => {
            let name = body["username"].as_str().unwrap();
            if state.profiles.iter().any(|(id, p)| *id != user && p["username"] == name) {
                return problem(409, "CONFLICT", "username", "taken");
            }
            let known = state.profiles.entry(user).or_insert_with(|| profile(user, name));
            if known["username"] == name { (201, known.clone()) } else { problem(409, "CONFLICT", "", "") }
        }
        _ if deleting || !state.profiles.contains_key(&user) => problem(401, "UNAUTHENTICATED", "", ""),
        ("PATCH", ["me"]) => {
            let profile = state.profiles.get_mut(&user).unwrap();
            change(
                profile,
                body,
                &["displayName", "bio", "preferredActivities", "searchable", "defaultVisibility"],
                state.is_older,
            )
        }
        ("PUT", ["me", "avatar"]) => {
            let profile = state.profiles.get_mut(&user).unwrap();
            profile["avatarVersion"] = body["mediaId"].clone();
            (200, profile.clone())
        }
        ("DELETE", ["me", "content"]) if !recent => problem(403, "UNAUTHENTICATED", "", ""),
        ("DELETE", ["me", "content"]) => {
            state.posts.clear();
            (204, Value::Null)
        }
        ("POST", ["media", "uploads"]) => {
            let id = body["id"].as_str().unwrap().to_owned();
            if *state.media.entry(id.clone()).or_insert("AWAITING_UPLOAD") != "AWAITING_UPLOAD" {
                return problem(409, "CONFLICT", "", "");
            }
            let url = format!("{}/files/uploads/{id}?signature=secret-signature", state.base);
            (201, json!({ "mediaId": id, "url": url, "expiresInSeconds": 300 }))
        }
        ("POST", ["media", id, "complete"]) => complete(state, id),
        ("DELETE", ["media", id]) => {
            state.media.remove(*id);
            (204, Value::Null)
        }
        ("POST", ["posts"]) => create_post(state, user, body),
        ("GET", ["feed"]) => (200, json!({ "items": state.posts, "nextCursor": "more" })),
        ("GET", ["users", id, "posts"]) => {
            let items: Vec<_> = state.posts.iter().filter(|p| p["author"]["id"] == *id).collect();
            (200, json!({ "items": items, "nextCursor": null }))
        }
        ("GET", ["posts", id]) => find(state, id).map_or_else(missing, |p| (200, p)),
        ("PATCH", ["posts", id]) => {
            let found = state.posts.iter_mut().find(|p| p["id"] == *id);
            found.map_or_else(missing, |post| change(post, body, &["caption", "visibility"], state.is_older))
        }
        ("DELETE", ["posts", id]) => {
            if find(state, id).is_none() {
                return missing();
            }
            state.posts.retain(|p| p["id"] != *id);
            state.gone.insert((*id).into());
            (204, Value::Null)
        }
        ("GET", ["posts", id, "media", media]) if find(state, id).is_some() => {
            let name = format!("/files/media/{media}");
            state.files.entry(name.clone()).or_insert_with(|| JPEG.to_vec());
            (200, json!({ "url": format!("{}{name}", state.base), "expiresInSeconds": 60 }))
        }
        _ => missing(),
    }
}

/// As the API does it: words need their current revision, and privacy only to become wider. An empty text removes it.
/// A refusal still saves what makes something narrower.
fn change(current: &mut Value, body: &Value, fields: &[&str], is_older: bool) -> Reply {
    let width = |value: &Value| match value.as_str() {
        Some(text) => ["ONLY_ME", "SELECTED_GROUP", "CLOSE_FRIENDS", "FRIENDS"]
            .iter()
            .position(|known| *known == text)
            .unwrap(),
        None => usize::from(value == true),
    };
    let asked = fields.iter().copied().filter(|field| !body[*field].is_null());
    let (privacy, words): (Vec<_>, Vec<_>) =
        asked.partition(|field| ["visibility", "defaultVisibility", "searchable"].contains(field));
    let is_wider = privacy.iter().any(|field| width(&body[*field]) > width(&current[*field]));
    let mut outdated = Vec::new();
    for (is_checked, field) in [(!words.is_empty(), "wordsRevision"), (is_wider, "privacyRevision")] {
        if is_checked && body[field] != current[field] {
            outdated.push(json!({ "field": field, "reason": "outdated" }));
        }
    }
    if !outdated.is_empty() {
        let kept: Vec<_> =
            privacy.into_iter().filter(|field| width(&body[*field]) <= width(&current[*field])).collect();
        if !is_older && !kept.is_empty() {
            for field in kept {
                current[field] = body[field].clone();
            }
            current["privacyRevision"] = (current["privacyRevision"].as_i64().unwrap() + 1).into();
        }
        let (status, mut body) = problem(409, "CONFLICT", "", "");
        body["fields"] = outdated.into();
        return (status, body);
    }
    for (part, revision) in [(words, "wordsRevision"), (privacy, "privacyRevision")] {
        for field in &part {
            current[*field] = if body[*field] == "" { Value::Null } else { body[*field].clone() };
        }
        current[revision] = (current[revision].as_i64().unwrap() + i64::from(!part.is_empty())).into();
    }
    (200, current.clone())
}

fn find(state: &Server, id: &str) -> Option<Value> {
    state.posts.iter().find(|p| p["id"] == id).cloned()
}

fn complete(state: &mut Server, id: &str) -> Reply {
    let sent = state.files.keys().any(|name| name.starts_with(&format!("/files/uploads/{id}")));
    match state.media.get(id) {
        None => return missing(),
        Some(&"REJECTED") => return problem(422, "VALIDATION", "file", "notAnImage"),
        Some(&"AWAITING_UPLOAD") if !sent => return problem(422, "VALIDATION", "file", "notUploaded"),
        _ => {}
    }
    state.media.insert(id.into(), "READY");
    (200, json!({ "mediaId": id, "width": 40, "height": 30 }))
}

fn create_post(state: &mut Server, user: Uuid, body: &Value) -> Reply {
    let id = body["id"].as_str().unwrap();
    if state.gone.contains(id) {
        return missing();
    }
    if let Some(first) = find(state, id) {
        return (200, first);
    }
    let media = body["mediaIds"][0].as_str().unwrap();
    let used = state.posts.iter().any(|p| p["media"][0]["mediaId"] == media);
    if state.media.get(media) != Some(&"READY") || used {
        return problem(422, "VALIDATION", "mediaIds", "notReady");
    }
    let mut new = post(id, user, media, body["caption"].as_str().unwrap_or_default());
    new["visibility"] = body["visibility"].clone();
    if let Some(group) = body["groupId"].as_str() {
        new["group"] = json!({ "id": group, "name": "Runners" });
    }
    new["wordsRevision"] = 1.into();
    new["privacyRevision"] = 1.into();
    state.posts.push(new.clone());
    (201, new)
}
