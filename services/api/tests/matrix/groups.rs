//! The same for everything in a group: a post, a challenge and an event, all made by `Maker`.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Viewer {
    /// A member who made the post, the challenge and the event, shared a number and answered.
    Maker,
    /// A friend of Maker.
    Owner,
    /// Not a friend of Maker.
    Other,
    /// A member whom Maker blocked.
    BlockedMember,
    /// A member who blocked Maker.
    BlockingMember,
    /// A friend of Maker with an open invitation.
    Invited,
    /// The same person after declining.
    Refused,
    /// Declined, and then the owner took the invitation back.
    Withdrawn,
    Left,
    Removed,
    /// A close friend of Maker.
    Outside,
    Unrelated,
    NoToken,
    WithoutProfile,
    /// A member who asked for their own account to be deleted.
    Leaving,
}

use Viewer::*;

const VIEWERS: [Viewer; 15] = [
    Maker,
    Owner,
    Other,
    BlockedMember,
    BlockingMember,
    Invited,
    Refused,
    Withdrawn,
    Left,
    Removed,
    Outside,
    Unrelated,
    NoToken,
    WithoutProfile,
    Leaving,
];

struct Things {
    group: Uuid,
    /// The maker, who is a member.
    member: Uuid,
    /// A friend of the owner who is not in the group.
    friend: Uuid,
    post: Uuid,
    media: Uuid,
    comment: Uuid,
    challenge: Uuid,
    event: Uuid,
}

const GROUP: Uuid = Uuid::from_u128(0x90);
const MAKER: Uuid = Uuid::from_u128(0xa0);
const OWNER: Uuid = Uuid::from_u128(0xa1);
const FRIEND: Uuid = Uuid::from_u128(0xa2);
const VIEWER: Uuid = Uuid::from_u128(0xb0);

impl Things {
    fn real() -> Self {
        let id = Uuid::from_u128;
        Self {
            group: GROUP,
            member: MAKER,
            friend: FRIEND,
            post: id(0xe0),
            media: id(0xd1),
            comment: id(0xf0),
            challenge: id(0xc1),
            event: id(0xc2),
        }
    }

    fn missing() -> Self {
        let id = Uuid::new_v4;
        Self {
            group: id(),
            member: id(),
            friend: id(),
            post: id(),
            media: id(),
            comment: id(),
            challenge: id(),
            event: id(),
        }
    }
}

type Body = fn(&Things) -> Value;
type Entry = (&'static str, &'static str, Body, &'static str);

fn none(_: &Things) -> Value {
    Value::Null
}

fn day(offset: i64) -> String {
    let seconds = now() + offset * 24 * 3600;
    let at = jiff::Timestamp::from_second(seconds).unwrap();
    jiff::tz::TimeZone::UTC.to_datetime(at).date().to_string()
}

fn challenge(_: &Things) -> Value {
    json!({ "id": NEW, "title": "Invented goal", "kind": "WORKOUTS", "target": 4, "startDate": day(0), "endDate": day(6) })
}

fn event() -> Value {
    json!({ "title": "Another event", "place": "Invented park", "note": null, "startsAtMs": (now() + 7200) * 1000 })
}

fn new_event(_: &Things) -> Value {
    let mut body = event();
    body["id"] = json!(NEW);
    body
}

const SPAM: &str = "SPAM";

#[rustfmt::skip]
const ROUTES: &[Entry] = &[
    // Columns:                             maker owner other | blocked blocking | invited refused withdrawn left removed outside unrelated | no token, no profile, leaving
    ("GET", "/groups/{group}", none,                       "200 200 200 200 200 404 404 404 404 404 404 404 401 401 401"),
    ("PATCH", "/groups/{group}", |_| json!({ "name": "Another name" }), "403 200 403 403 403 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/groups/{group}", none,                    "403 204 403 403 403 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/groups/{group}/accept", none,               "200 200 200 200 200 200 200 404 404 404 404 404 401 401 401"),
    ("POST", "/groups/{group}/decline", none,              "404 404 404 404 404 204 204 404 404 404 404 404 401 401 401"),
    ("DELETE", "/groups/{group}/membership", none,         "204 409 204 204 204 204 204 204 204 204 204 204 401 401 401"),
    ("PUT", "/groups/{group}/members/{friend}", none,      "403 200 403 403 403 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/groups/{group}/members/{member}", none,   "403 200 403 403 403 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/groups/{group}/owner/{member}", none,       "403 200 403 403 403 404 404 404 404 404 404 404 401 401 401"),
    ("GET", "/groups/{group}/posts", none,                 "200 200 200 200 200 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/groups/{group}/challenges", challenge,      "201 201 201 201 201 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/challenges/{challenge}", none,            "200 200 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("PUT", "/challenges/{challenge}/number", |_| json!({ "value": 3 }), "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/challenges/{challenge}/number", none,     "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/groups/{group}/events", new_event,          "201 201 201 201 201 404 404 404 404 404 404 404 401 401 401"),
    ("PUT", "/events/{event}", |_| event(),                "200 403 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/events/{event}", none,                    "200 200 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("PUT", "/events/{event}/answer", |_| json!({ "answer": "GOING" }), "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/events/{event}/answer", none,             "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
];

/// Routes from before groups, about the post of Maker or as a report.
#[rustfmt::skip]
const OLD_ROUTES: &[Entry] = &[
    ("GET", "/posts/{post}", none,                         "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("PATCH", "/posts/{post}", |_| json!({ "privacyRevision": 1, "visibility": "SELECTED_GROUP" }), "200 403 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("DELETE", "/posts/{post}", none,                      "204 403 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("GET", "/posts/{post}/media/{media}", none,           "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("PUT", "/posts/{post}/hidden", none,                  "409 204 204 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("PUT", "/posts/{post}/reaction", |_| json!({ "kind": "FIRE" }), "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("GET", "/posts/{post}/comments", none,                "200 200 200 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/posts/{post}/comments", |_| json!({ "id": NEW, "body": "Invented words" }), "201 201 201 404 404 404 404 404 404 404 404 404 401 401 401"),
    // Written by the owner.
    ("DELETE", "/comments/{comment}", none,                "204 204 403 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/reports", |t| json!({ "targetKind": "GROUP", "targetId": t.group, "reason": SPAM, "details": null }), "204 409 204 204 204 204 204 404 404 404 404 404 401 401 401"),
    ("POST", "/reports", |t| json!({ "targetKind": "CHALLENGE", "targetId": t.challenge, "reason": SPAM, "details": null }), "409 204 204 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/reports", |t| json!({ "targetKind": "EVENT", "targetId": t.event, "reason": SPAM, "details": null }), "409 204 204 404 404 404 404 404 404 404 404 404 401 401 401"),
    ("POST", "/reports", |t| json!({ "targetKind": "POST", "targetId": t.post, "reason": SPAM, "details": null }), "409 204 204 404 404 404 404 404 404 404 404 404 401 401 401"),
];

pub fn new_routes() -> Vec<(String, String)> {
    ROUTES.iter().map(|(method, path, ..)| ((*method).to_owned(), anonymous(path))).collect()
}

pub async fn add_group(db: &PgPool, group: Uuid, owner: Uuid) {
    execute(db, "INSERT INTO groups (id, owner_id, name) VALUES ($1, $2, 'Invented group')", &[group, owner])
        .await;
    join(db, group, owner).await;
}

async fn join(db: &PgPool, group: Uuid, person: Uuid) {
    execute(
        db,
        "INSERT INTO group_members (group_id, user_id, status, joined_at) VALUES ($1, $2, 'JOINED', now())",
        &[group, person],
    )
    .await;
}

/// The group of an owner, with Maker and one viewer. People get into their state through the API where that matters.
async fn world(db: &PgPool, who: Viewer) -> World {
    execute(db, "DELETE FROM profiles", &[]).await;
    execute(db, "DELETE FROM jobs", &[]).await;
    execute(db, "DELETE FROM content_reports", &[]).await;
    let things = Things::real();
    let viewer = match who {
        Maker => Some(MAKER),
        Owner => Some(OWNER),
        NoToken => None,
        _ => Some(VIEWER),
    };
    let world = World {
        app: app(db),
        db: db.clone(),
        viewer,
        name: "the_viewer",
        own_picture: Uuid::from_u128(0xd3),
        writer: OWNER,
        target: Target::missing(),
        problems: RefCell::default(),
    };
    for (id, name) in [(MAKER, "the_maker"), (OWNER, "the_owner"), (FRIEND, "the_friend")] {
        add_person(db, id, name).await;
    }
    befriend(db, OWNER, MAKER).await;
    befriend(db, OWNER, FRIEND).await;
    add_group(db, GROUP, OWNER).await;
    join(db, GROUP, MAKER).await;
    add_post(db, things.post, things.media, MAKER, "SELECTED_GROUP", Some(GROUP)).await;
    add_comment(db, things.comment, things.post, OWNER).await;
    for sql in [
        "INSERT INTO challenges (id, group_id, creator_id, title, kind, target, start_date, end_date)
         VALUES ($1, $2, $3, 'Invented goal', 'WORKOUTS', 4, current_date - 1, current_date + 5)",
        "INSERT INTO challenge_numbers (challenge_id, user_id, value) SELECT $1, $3, 2 WHERE $2 IS NOT NULL",
    ] {
        execute(db, sql, &[things.challenge, GROUP, MAKER]).await;
    }
    for sql in [
        "INSERT INTO group_events (id, group_id, creator_id, title, starts_at)
         VALUES ($1, $2, $3, 'Invented event', now() + interval '1 day')",
        "INSERT INTO event_answers (event_id, user_id, answer) SELECT $1, $3, 'GOING' WHERE $2 IS NOT NULL",
    ] {
        execute(db, sql, &[things.event, GROUP, MAKER]).await;
    }
    if !matches!(who, Maker | Owner | NoToken | WithoutProfile) {
        add_person(db, VIEWER, "the_viewer").await;
        place(&world, who).await;
    }
    world
}

async fn place(world: &World, who: Viewer) {
    let db = &world.db;
    let ask = async |person: Uuid, method: &str, path: String| {
        let answer = world.ask(Some(person), method, &path, Value::Null).await;
        assert!(answer.status < 300, "{method} {path} {answer:?}");
    };
    let invite = async || {
        befriend(db, VIEWER, OWNER).await;
        befriend(db, VIEWER, MAKER).await;
        ask(OWNER, "PUT", format!("/groups/{GROUP}/members/{VIEWER}")).await;
    };
    match who {
        Outside => {
            befriend(db, VIEWER, MAKER).await;
            make_close(db, MAKER, VIEWER).await;
        }
        Invited | Refused | Withdrawn => {
            invite().await;
            if who != Invited {
                ask(VIEWER, "POST", format!("/groups/{GROUP}/decline")).await;
            }
            if who == Withdrawn {
                ask(OWNER, "DELETE", format!("/groups/{GROUP}/members/{VIEWER}")).await;
            }
        }
        Left | Removed => {
            invite().await;
            ask(VIEWER, "POST", format!("/groups/{GROUP}/accept")).await;
            if who == Left {
                ask(VIEWER, "DELETE", format!("/groups/{GROUP}/membership")).await;
            } else {
                ask(OWNER, "DELETE", format!("/groups/{GROUP}/members/{VIEWER}")).await;
            }
        }
        Other => join(db, GROUP, VIEWER).await,
        BlockedMember | BlockingMember => {
            join(db, GROUP, VIEWER).await;
            let (by, whom) = if who == BlockedMember { (MAKER, VIEWER) } else { (VIEWER, MAKER) };
            ask(by, "PUT", format!("/blocks/{whom}")).await;
        }
        Leaving => {
            join(db, GROUP, VIEWER).await;
            ask_deletion(db, VIEWER).await;
        }
        _ => {}
    }
}

async fn request(world: &World, entry: &Entry, things: &Things) -> Answer {
    let (method, path, body, _) = entry;
    let mut path = (*path).to_owned();
    for (name, id) in [
        ("group", things.group),
        ("member", things.member),
        ("friend", things.friend),
        ("post", things.post),
        ("media", things.media),
        ("comment", things.comment),
        ("challenge", things.challenge),
        ("event", things.event),
    ] {
        path = path.replace(&format!("{{{name}}}"), &id.to_string());
    }
    world.ask(world.viewer, method, &path, body(things)).await
}

async fn walk(db: &PgPool, who: Viewer) {
    let place = VIEWERS.iter().position(|viewer| *viewer == who).unwrap();
    let things = Things::real();
    let mut problems = Vec::new();
    for entry in ROUTES.iter().chain(OLD_ROUTES) {
        let label = format!("{who:?} {} {}", entry.0, entry.1);
        let expected: u16 = entry.3.split(' ').nth(place).unwrap().parse().unwrap();
        let world = world(db, who).await;
        let missing = request(&world, entry, &Things::missing()).await;
        let before = world.state().await;
        let answer = request(&world, entry, &things).await;
        world.check(answer.status == expected, || format!("{label}: expected {expected}, got {answer:?}"));
        if expected >= 400 {
            let unchanged = before == world.state().await;
            world.check(unchanged, || format!("{label}: refused, but data changed"));
        }
        if matches!(expected, 401 | 404) {
            world.check(answer == missing, || {
                format!("{label}: denied and missing differ\n  denied:  {answer:?}\n  missing: {missing:?}")
            });
        }
        // Whoever may not see Maker finds nothing of theirs in any answer, also not in their own changes.
        // Accepting makes a member.
        let sees_maker = matches!(who, Maker | Owner | Other)
            || (matches!(who, Invited | Refused) && entry.1.ends_with("/accept"));
        for id in [things.post, things.challenge, things.event, MAKER] {
            let asked = answer.status >= 400 || sees_maker || !answer.contains(id);
            world.check(asked, || format!("{label}: shows {id} in {answer:?}"));
        }
        if sees_maker && entry.0 == "GET" && entry.1 == "/groups/{group}" {
            let all = [things.challenge, things.event, MAKER, OWNER].iter().all(|id| answer.contains(*id));
            world.check(all, || format!("{label}: something is missing in {answer:?}"));
        }
        if sees_maker && entry.1 == "/groups/{group}/posts" {
            world.check(answer.contains(things.post), || format!("{label}: no post in {answer:?}"));
        }
        problems.append(&mut world.problems.borrow_mut());
    }
    // Everything else that this person can read.
    let world = world(db, who).await;
    if let Some(viewer) = world.viewer.filter(|_| !matches!(who, WithoutProfile | Leaving)) {
        let group = world.get(viewer, "/groups").await;
        let shown = matches!(who, Maker | Owner | Other | BlockedMember | BlockingMember | Invited | Refused);
        world.check(group.contains(GROUP) == shown, || format!("{who:?} /groups: {group:?}"));
        if matches!(who, Invited | Refused) {
            let list = if who == Invited { "invites" } else { "declined" };
            let invite = &group.body[list][0];
            let right = invite["name"] == json!("Invented group")
                && invite["owner"]["id"] == json!(OWNER)
                && invite["memberCount"] == json!(2)
                && !group.contains(MAKER);
            world.check(right, || format!("{who:?} is told {invite}"));
        }
        if who != Maker {
            for path in ["/feed".to_owned(), format!("/users/{MAKER}/posts")] {
                let answer = world.get(viewer, &path).await;
                world.check(!answer.contains(things.post), || format!("{who:?} {path}: {answer:?}"));
            }
        }
    }
    problems.append(&mut world.problems.borrow_mut());
    finish(problems);
}

macro_rules! viewers {
    ($($name:ident: $who:ident),+ $(,)?) => { $(
        #[sqlx::test(migrations = "./migrations")]
        async fn $name(db: PgPool) {
            walk(&db, $who).await;
        }
    )+ };
}

viewers!(
    as_maker: Maker,
    as_owner: Owner,
    as_other_member: Other,
    as_blocked_member: BlockedMember,
    as_blocking_member: BlockingMember,
    as_invited_person: Invited,
    as_person_who_declined: Refused,
    as_person_whose_invitation_was_taken_back: Withdrawn,
    as_person_who_left: Left,
    as_removed_person: Removed,
    as_close_friend_outside: Outside,
    as_unrelated_person: Unrelated,
    without_token: NoToken,
    without_profile: WithoutProfile,
    while_being_deleted: Leaving,
);

/// The five ways in which a post for a group becomes visible to its author alone.
#[sqlx::test(migrations = "./migrations")]
async fn who_leaves_takes_everything_along(db: PgPool) {
    let things = Things::real();
    for (person, method, path) in [
        (MAKER, "DELETE", format!("/groups/{GROUP}/membership")),
        (OWNER, "DELETE", format!("/groups/{GROUP}/members/{MAKER}")),
        (OWNER, "PUT", format!("/blocks/{MAKER}")),
        (MAKER, "PUT", format!("/blocks/{OWNER}")),
        (OWNER, "DELETE", format!("/groups/{GROUP}")),
        (OWNER, "POST", "/me/deletion".to_owned()),
        (MAKER, "POST", "/me/deletion".to_owned()),
    ] {
        let world = world(&db, Other).await;
        let answer = world.ask(Some(person), method, &path, Value::Null).await;
        assert!(answer.status < 300, "{method} {path}: {answer:?}");
        for reader in [OWNER, VIEWER] {
            let post = world.get(reader, &format!("/posts/{}", things.post)).await;
            assert!([401, 404].contains(&post.status), "{path}, {reader}: {post:?}");
            for list in ["/groups".to_owned(), format!("/groups/{GROUP}"), "/notifications".to_owned()] {
                let answer = world.get(reader, &list).await;
                for id in [things.post, things.challenge, things.event, MAKER] {
                    assert!(!answer.contains(id), "{path}, {reader} {list}: {answer:?}");
                }
            }
        }
        if path != "/me/deletion" || person != MAKER {
            let post = world.get(MAKER, &format!("/posts/{}", things.post)).await;
            assert_eq!(post.body["visibility"], "ONLY_ME", "{path}: {post:?}");
            assert_eq!(
                [&post.body["privacyRevision"], &post.body["group"]],
                [&json!(2), &Value::Null],
                "{path}"
            );
            assert_eq!(post.body["commentCount"], 0, "{path}: the words were for the group");
        }
        finish(world.problems.take());
    }
}
