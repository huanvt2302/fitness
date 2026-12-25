#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use std::path::Path;

use common::{
    Phone,
    fake::Fault,
    refusal,
    transfer::{Files, RECORDS, contents, data, export, now, open, open_list, prepare, restore, saved, sql},
    user,
};
use fitness_contracts::{DataCounts, IpcError, SocialPart};
use fitness_mobile_core::CoreError;
use serde_json::{Value, json};

const ALL: DataCounts = DataCounts {
    activities: 4,
    routes: 1,
    sets: 2,
    routines: 1,
    exercises: 1,
    plans: 2,
    goals: 2,
    habits: 1,
    step_days: 1,
};

fn transfer_reason<T: std::fmt::Debug>(result: Result<T, CoreError>) -> &'static str {
    match result.unwrap_err() {
        CoreError::Transfer(reason) => reason,
        other => panic!("{other:?}"),
    }
}

/// All rows of all tables, so that nothing can change unseen.
async fn everything(core: &fitness_mobile_core::MobileCore) -> Vec<u8> {
    let account = core.account().unwrap();
    let path = account.storage.writer();
    sqlx::raw_sql("PRAGMA wal_checkpoint(TRUNCATE)").execute(path).await.unwrap();
    let file: String = sqlx::query_scalar("SELECT file FROM pragma_database_list WHERE name = 'main'")
        .fetch_one(path)
        .await
        .unwrap();
    std::fs::read(file).unwrap()
}

#[tokio::test]
async fn saved_deleted_and_restored_records_are_the_same() {
    let (phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let ready = prepare(&core, false).await.unwrap();
    assert_eq!((ready.counts, ready.left_out, ready.open_left_out), (ALL, 0, false));
    assert_eq!((ready.social, ready.posts), (SocialPart::LeftOut, 0));
    let first = saved(&core).await;
    assert_eq!(ready.bytes, first.values().map(|bytes| bytes.len() as i64).sum::<i64>());
    let overview = core.data_overview().await.unwrap();
    assert_eq!((overview.counts, overview.imported), (ALL, 1));
    assert_eq!(overview.first_date.as_deref(), Some("2023-11-14"));
    assert_eq!(overview.last_export_at_ms, Some(now().wall_ms));
    assert!(!phone.dir.path().join("transfer").exists(), "nothing stays behind");

    let empty = core.data_delete_local().await.unwrap();
    assert_eq!((empty.counts, empty.last_export_at_ms), (DataCounts::default(), None));
    let preview = open(&core, &first).await.unwrap();
    assert!(preview.same_account);
    assert_eq!((preview.in_file, preview.to_add, preview.app_version.as_str()), (ALL, ALL, "0.5.0"));
    assert_eq!(core.data_overview().await.unwrap().counts, DataCounts::default(), "a preview adds nothing");
    assert_eq!(core.import_apply(&now()).await.unwrap(), ALL);
    assert_eq!(transfer_reason(core.import_apply(&now()).await), "gone");

    let second = export(&core).await;
    assert_eq!(data(&first), data(&second));
    assert_eq!(first, second);
    // The interface reads the restored records like the ones that were made here.
    let account = core.account().unwrap();
    let run = "20000000-0000-4000-8000-000000000002".parse().unwrap();
    let detail = fitness_mobile_core::running::get(&account.storage, run).await.unwrap();
    assert_eq!(detail.splits.len(), 2);
    let route = fitness_mobile_core::running::route(&account.storage, run, true).await;
    assert!(route.is_ok(), "{route:?}");
}

/// A file from the first version that could save one. Never change these files: people have such files.
#[tokio::test]
async fn a_file_of_the_first_version_can_still_be_restored() {
    let kept = contents(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files/export-v1"));
    let (_phone, core) = Phone::signed_in().await;
    assert_eq!(restore(&core, &kept).await.unwrap(), ALL);
    assert_eq!(data(&export(&core).await)["activities"], data(&kept)["activities"]);
}

#[tokio::test]
async fn the_file_holds_what_was_stored() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "README.txt",
            "fitness/activities.csv",
            "fitness/data.json",
            "fitness/routes/20000000-0000-4000-8000-000000000002.gpx",
            "fitness/sets.csv",
            "manifest.json",
        ]
    );
    let text = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    let data = data(&files);
    let run = &data["activities"][1];
    assert_eq!((&run["distanceM"], &run["avgHeartRateBpm"]), (&json!(8_123.456_789_012_345), &Value::Null));
    assert_eq!(run["run"]["points"], 4);
    assert_eq!(data["activities"][3]["distanceM"], 0.0, "zero is not unknown");
    assert_eq!(data["deletedImports"][0]["externalId"], "hc-deleted");
    let route = text("fitness/routes/20000000-0000-4000-8000-000000000002.gpx");
    assert_eq!(route.matches("<trkseg>").count(), 2);
    assert_eq!(route.matches("<ele>").count(), 2, "an altitude that is no number is unknown: {route}");
    assert!(!route.contains("4.5"), "the accuracy is not in the file");
    let table = text("fitness/activities.csv");
    assert!(table.starts_with("\u{feff}id,date,start,type"));
    assert!(
        table.contains("2023-11-14,2023-11-14T23:30:00-03:30,RUNNING,GPS,,58.33,8.123,,true,\r\n"),
        "{table}"
    );
    let sets = text("fitness/sets.csv");
    assert!(sets.contains(",\"Kéo tạ \"\"đặc biệt\"\", =1+1\",1,8,82.5\r\n"), "{sets}");
    assert!(sets.contains(",2,6,\r\n"), "{sets}");
}

/// A number that a faster reader of JSON gives back a little different.
#[tokio::test]
async fn distances_come_back_to_the_last_digit() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    sql(&core, "UPDATE activity_sessions SET distance_m = 101.73949805967081 WHERE source = 'MANUAL'").await;
    let files = export(&core).await;
    assert_eq!(data(&files)["activities"][3]["distanceM"], 101.739_498_059_670_81);
}

#[tokio::test]
async fn a_second_restore_adds_nothing_and_changes_nothing() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    sql(
        &core,
        "UPDATE activity_sessions SET notes = 'newer' WHERE source = 'MANUAL';
        UPDATE habits SET name = 'newer'; UPDATE daily_steps SET steps = 9;",
    )
    .await;
    assert_eq!(restore(&core, &files).await.unwrap(), DataCounts::default());
    let after = data(&export(&core).await);
    assert_eq!(after["activities"][3]["notes"], "newer");
    assert_eq!((&after["habits"][0]["name"], &after["steps"][0]["steps"]), (&json!("newer"), &json!(9)));
}

#[tokio::test]
async fn a_restore_leaves_other_records_alone() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    core.data_delete_local().await.unwrap();
    // The same swim, entered again by hand, a goal of the same kind and other reminder settings.
    sql(&core, "INSERT INTO activity_sessions (id,activity_type,source,status,started_at_ms,ended_at_ms,
          utc_offset_minutes,local_date,active_ms,distance_m,avg_heart_rate_bpm,created_at_ms,updated_at_ms)
        VALUES ('40000000-0000-4000-8000-000000000001','RUNNING','HEALTH_CONNECT','COMPLETED',1700017200000,
          1700020800000,-210,'2023-11-14',3500000,8100,150,1,1);
        INSERT INTO imported_health_records (external_id,record_type,source_package,session_id,start_ms,end_ms,
          external_modified_ms,imported_at_ms) VALUES ('hc-kept','EXERCISE','test.watch',
          '40000000-0000-4000-8000-000000000001',1700017200000,1700020800000,9,9);
        INSERT INTO fitness_goals VALUES ('40000000-0000-4000-8000-000000000002','WEEKLY_WORKOUTS',7,0,'2027-01-04',NULL,1);
        INSERT INTO reminder_settings VALUES (1,0,NULL,NULL);").await;
    let added = restore(&core, &files).await.unwrap();
    assert_eq!(
        (added.activities, added.goals, added.habits),
        (3, 0, 1),
        "an imported record is known by its source"
    );
    let after = data(&export(&core).await);
    let activities = after["activities"].as_array().unwrap();
    let own = activities.iter().find(|a| a["source"] == "GPS").unwrap();
    let imported = activities.iter().find(|a| a["source"] == "HEALTH_CONNECT").unwrap();
    assert_eq!(imported["id"], "40000000-0000-4000-8000-000000000001");
    assert_eq!(
        (&own["supersededBy"], &imported["supersededBy"]),
        (&Value::Null, &own["id"]),
        "one run counts once"
    );
    assert_eq!((&after["goals"][0]["target"], &after["reminders"]["enabled"]), (&json!(7), &json!(false)));
}

#[tokio::test]
async fn another_account_is_named() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    let other = Phone::new().await;
    other.server.add_profile(user(2), "binh");
    other.google_gives(Ok(Some(2)));
    let core = other.start().await;
    core.sign_in_google().await.unwrap();
    assert!(!open(&core, &files).await.unwrap().same_account);
    assert_eq!(core.import_apply(&now()).await.unwrap(), ALL);
}

/// Changes one text in one file. It must be there.
fn changed(files: &Files, name: &str, from: &str, to: &str) -> Files {
    let mut files = files.clone();
    let text = String::from_utf8(files[name].clone()).unwrap();
    assert!(text.contains(from), "{from}");
    files.insert(name.into(), text.replacen(from, to, 1).into_bytes());
    files
}

#[tokio::test]
async fn a_bad_file_changes_nothing() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let good = export(&core).await;
    core.data_delete_local().await.unwrap();
    sql(&core, "INSERT INTO daily_steps VALUES ('2020-01-01', 5, 5)").await;
    let before = everything(&core).await;
    let (json, route) = ("fitness/data.json", "fitness/routes/20000000-0000-4000-8000-000000000002.gpx");
    let without = |name: &str| {
        let mut files = good.clone();
        files.remove(name).unwrap();
        files
    };
    let with = |name: &str| {
        let mut files = good.clone();
        files.insert(name.into(), b"x".to_vec());
        files
    };
    let mut cut = good.clone();
    let half = good[json].len() / 2;
    cut.get_mut(json).unwrap().truncate(half);
    let only_tables = Files::from([("fitness/sets.csv".to_owned(), good["fitness/sets.csv"].clone())]);
    let cases = [
        ("notOurs", only_tables),
        ("notOurs", Files::new()),
        ("notOurs", changed(&good, "manifest.json", "fitnesscircle-export", "other")),
        ("notOurs", changed(&good, "manifest.json", "{", "")),
        ("newer", changed(&good, "manifest.json", "\"formatVersion\": 1", "\"formatVersion\": 2")),
        ("damaged", changed(&good, "manifest.json", "\"formatVersion\": 1", "\"formatVersion\": 0")),
        ("damaged", cut),
        ("damaged", without(json)),
        ("damaged", without(route)),
        ("damaged", with("../active-account")),
        ("damaged", with("fitness/other.json")),
        ("damaged", with("fitness/routes/20000000-0000-4000-8000-000000000001.gpx")),
        ("damaged", changed(&good, route, "lat=\"1.2\"", "lat=\"91.2\"")),
        ("damaged", changed(&good, json, "\"points\": 4", "\"points\": 5")),
        (
            "damaged",
            changed(
                &good,
                json,
                "20000000-0000-4000-8000-000000000001",
                "20000000-0000-4000-8000-000000000004",
            ),
        ),
        ("damaged", changed(&good, json, "\"exerciseId\": \"1", "\"exerciseId\": \"9")),
        ("damaged", changed(&good, json, "\"supersededBy\": \"2", "\"supersededBy\": \"9")),
        ("damaged", changed(&good, json, "\"activeMs\": 3000000", "\"activeMs\": -1")),
        ("damaged", changed(&good, json, "\"avgHeartRateBpm\": 151", "\"avgHeartRateBpm\": 500")),
        ("damaged", changed(&good, json, "\"reps\": 8", "\"reps\": 0")),
        ("damaged", changed(&good, json, "2026-12-07", "2026-13-07")),
        ("damaged", changed(&good, json, "\"title\": \"Watch\"", "\"title\": \"a\\u0007\"")),
        ("damaged", changed(&good, json, "\"title\": \"Watch\"", "\"other\": 1, \"title\": \"Watch\"")),
        ("damaged", changed(&good, json, "2026-12-13\"", "2026-11-30\"")),
    ];
    for (i, (reason, files)) in cases.into_iter().enumerate() {
        assert_eq!(refusal(open(&core, &files).await), format!("file/{reason}"), "case {i}");
        assert_eq!(transfer_reason(core.import_apply(&now()).await), "gone");
    }
    let mut twice: Vec<(String, Vec<u8>)> = good.clone().into_iter().collect();
    twice.push(("manifest.json".into(), good["manifest.json"].clone()));
    assert_eq!(refusal(open_list(&core, &twice).await), "file/damaged");
    assert!(everything(&core).await == before, "the database is byte for byte the same");
    assert_eq!(restore(&core, &good).await.unwrap().activities, 4);
}

#[tokio::test]
async fn what_the_phone_can_store_can_be_restored() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, "INSERT INTO activity_sessions (id,activity_type,title,source,status,started_at_ms,ended_at_ms,
          utc_offset_minutes,local_date,active_ms,distance_m,created_at_ms,updated_at_ms) VALUES
        ('50000000-0000-4000-8000-000000000001','OTHER',NULL,'MANUAL','COMPLETED',0,1,0,'1970-01-01',1,NULL,-5,0),
        ('50000000-0000-4000-8000-000000000002','OTHER',NULL,'TIMER','COMPLETED',915148800000,915148800000,0,'1999-01-01',0,1000000,2,2),
        ('50000000-0000-4000-8000-000000000003','OTHER',NULL,'MANUAL','COMPLETED',5680281600000,5680281600001,1080,'2150-01-01',0,NULL,3,3),
        ('50000000-0000-4000-8000-000000000004','RUNNING',NULL,'GPS','COMPLETED',1700000000000,1700086400000,0,'2023-11-14',172800000,1050000,4,4),
        ('50000000-0000-4000-8000-000000000005','RUNNING',char(9)||'Morning'||char(9)||'run'||char(9),'HEALTH_CONNECT','COMPLETED',1800000000000,1800000000001,0,'2027-01-15',1,NULL,5,5);
        INSERT INTO running_sessions (session_id,recorder_state,updated_at_ms) VALUES ('50000000-0000-4000-8000-000000000004','{}',1);
        INSERT INTO imported_health_records (external_id,record_type,source_package,source_name,session_id,start_ms,end_ms,external_modified_ms,imported_at_ms)
          VALUES ('x'||char(10),'EXERCISE','p',char(10)||char(9)||printf('%.*c',4998,'n'),'50000000-0000-4000-8000-000000000005',1,2,3,4);
        INSERT INTO daily_steps VALUES ('2150-01-01',4294967295,1);
        INSERT INTO workout_schedules VALUES ('50000000-0000-4000-8000-000000000006','Far','OTHER',NULL,'2150-01-01',NULL,'00:00',127,1440,1440,0,NULL,1,1);
        INSERT INTO workout_schedules VALUES ('50000000-0000-4000-8000-000000000007','Ended before it began','OTHER',NULL,'2026-12-10','2026-12-09','00:00',127,NULL,0,0,NULL,1,1);").await;
    let files = export(&core).await;
    assert_eq!(data(&files)["activities"][4]["title"], "Morning run");
    core.data_delete_local().await.unwrap();
    assert_eq!(restore(&core, &files).await.unwrap().activities, 5);
    assert_eq!(export(&core).await, files);
}

#[tokio::test]
async fn damaged_records_are_left_out_and_counted() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    // The own exercise is unusable, so what refers to it goes too. The run cannot be read, so the watch counts.
    sql(
        &core,
        "PRAGMA ignore_check_constraints = ON;
        UPDATE exercises SET created_at_ms = 'soon' WHERE is_custom = 1;
        UPDATE route_points SET recorded_at_ms = 999999999999999 WHERE seq = 5;
        UPDATE daily_steps SET steps = 5000000000;
        PRAGMA ignore_check_constraints = OFF;",
    )
    .await;
    let ready = prepare(&core, false).await.unwrap();
    assert_eq!((ready.left_out, ready.counts.activities, ready.counts.exercises), (3, 3, 0));
    let files = saved(&core).await;
    assert!(!files.keys().any(|name| name.ends_with(".gpx")));
    let data = data(&files);
    assert_eq!(data["routines"][0]["exercises"].as_array().unwrap().len(), 1);
    assert_eq!(data["activities"][0]["gym"].as_array().unwrap().len(), 1);
    let watch = &data["activities"][1];
    assert_eq!((&watch["supersededBy"], &watch["overlapReviewed"]), (&Value::Null, &json!(false)));
    core.data_delete_local().await.unwrap();
    assert_eq!(restore(&core, &files).await.unwrap(), ready.counts);
}

#[tokio::test]
async fn an_open_activity_is_left_out_and_blocks_a_restore() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    core.data_delete_local().await.unwrap();
    let runs = &core.account().unwrap().runs;
    let run = runs.start(420, None).await.unwrap().session_id;
    let ready = prepare(&core, false).await.unwrap();
    assert!(ready.open_left_out && ready.counts.activities == 0);
    open(&core, &files).await.unwrap();
    assert_eq!(refusal(core.import_apply(&now()).await), "activity/open");
    assert_eq!(refusal(core.data_delete_local().await), "activity/open");
    runs.command(run, fitness_mobile_core::runs::RunCommand::Discard).await.unwrap();
    assert_eq!(core.import_apply(&now()).await.unwrap(), ALL, "the file is still there");
}

#[tokio::test]
async fn the_limits_hold_after_a_restore() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    let files = export(&core).await;
    core.data_delete_local().await.unwrap();
    sql(
        &core,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20)
        INSERT INTO habits SELECT '60000000-0000-4000-8000-0000000000'||(10+i), 'h', 1, NULL, 1, 1 FROM n",
    )
    .await;
    assert_eq!(refusal(open(&core, &files).await), "habits/limit");
    sql(
        &core,
        "DELETE FROM habits;
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 50)
        INSERT INTO workout_schedules SELECT '60000000-0000-4000-8000-0000000000'||(10+i), 'p', 'OTHER', NULL,
          '2027-01-01', NULL, '07:00', 1, NULL, NULL, 0, NULL, 1, 1 FROM n",
    )
    .await;
    assert_eq!(refusal(open(&core, &files).await), "plans/limit");
    assert_eq!(core.data_overview().await.unwrap().counts.activities, 0);
}

#[tokio::test]
async fn one_transfer_at_a_time() {
    let (phone, core) = Phone::signed_in().await;
    assert_eq!(transfer_reason(core.export_ready().await.map(|_| ())), "gone");
    prepare(&core, false).await.unwrap();
    let (work, folder, _) = core.export_ready().await.unwrap();
    assert_eq!(transfer_reason(prepare(&core, false).await), "busy");
    assert_eq!(transfer_reason(core.import_folder().await.map(|_| ())), "busy");
    drop(work);
    assert!(contents(&folder).contains_key("manifest.json"), "after an error, another place can be chosen");
    core.export_ready().await.unwrap();
    core.transfer_cancel();
    assert!(!folder.exists());
    assert_eq!(transfer_reason(core.export_ready().await.map(|_| ())), "gone");
    let error = IpcError::from(CoreError::Transfer("busy"));
    assert_eq!((error.fields[0].field.as_str(), error.retryable), ("transfer", false));

    // Cancelled while the server is asked: the work stops and cleans up by itself.
    phone.server.fault("GET /me", Fault::Busy(30));
    let asked = phone.server.seen("GET /me").len();
    let running = {
        let core = core.clone();
        tokio::spawn(async move { prepare(&core, true).await })
    };
    common::eventually("asking", async || phone.server.seen("GET /me").len() > asked).await;
    core.transfer_cancel();
    assert_eq!(transfer_reason(running.await.unwrap()), "gone");
    assert!(!folder.exists());

    prepare(&core, false).await.unwrap();
    core.sign_out().await.unwrap();
    assert!(!folder.exists(), "signing out empties it");
    assert!(matches!(core.export_ready().await.map(|_| ()), Err(CoreError::Unauthenticated)));
}

#[tokio::test]
async fn a_new_start_forgets_a_prepared_file() {
    let (phone, core) = Phone::signed_in().await;
    prepare(&core, false).await.unwrap();
    drop(core);
    let core = phone.start().await;
    assert_eq!(transfer_reason(core.export_ready().await.map(|_| ())), "gone");
    assert!(!phone.dir.path().join("transfer").exists());
}

fn social_server(phone: &Phone) {
    let me = user(1);
    let mut own = common::fake::post(
        "70000000-0000-4000-8000-000000000001",
        me,
        "70000000-0000-4000-8000-000000000002",
        "mine",
    );
    own["visibility"] = json!("CLOSE_FRIENDS");
    let other = common::fake::post(
        "70000000-0000-4000-8000-000000000003",
        user(2),
        "70000000-0000-4000-8000-000000000004",
        "theirs",
    );
    phone.server.with(|s| {
        s.posts = vec![own, other];
        s.profiles.get_mut(&me).unwrap()["avatarVersion"] = json!(user(9));
    });
    let page = |items: Value| json!({ "items": items, "nextCursor": null });
    phone.server.reply("GET /people", 200, page(json!([])));
    phone.server.reply(
        "GET /me/export",
        200,
        page(json!([{ "createdAtMs": 5, "postId": null, "value": null, "text": "Cố lên" }])),
    );
    phone.server.reply(&format!("GET /users/{me}/avatar"), 200, {
        phone.server.with(|s| s.files.insert("/files/avatar".into(), common::JPEG.to_vec()));
        json!({ "url": format!("{}/files/avatar", phone.server.url), "expiresInSeconds": 60 })
    });
}

#[tokio::test]
async fn the_social_part_is_whole_or_missing() {
    let (phone, core) = Phone::signed_in().await;
    social_server(&phone);
    phone.server.fault("GET /people", Fault::Busy(1));
    let ready = prepare(&core, true).await.unwrap();
    assert_eq!((ready.social, ready.posts), (SocialPart::Included, 1));
    let files = saved(&core).await;
    let social: Vec<&str> = files.keys().filter_map(|name| name.strip_prefix("social/")).collect();
    assert_eq!(
        social,
        [
            "account.json",
            "comments.json",
            "groups.json",
            "hidden-posts.json",
            "people.json",
            "pictures/70000000-0000-4000-8000-000000000002.jpg",
            "pictures/profile.jpg",
            "posts.json",
            "profile.json",
            "reactions.json",
            "reports.json",
        ]
    );
    let text = String::from_utf8(files["social/posts.json"].clone()).unwrap();
    assert!(text.contains("mine") && text.contains("CLOSE_FRIENDS") && !text.contains("theirs"));
    assert_eq!(open(&core, &files).await.unwrap().to_add, DataCounts::default(), "it is never restored");

    // An older server has no such route.
    phone.server.reply("GET /me/export", 404, json!({ "title": "x", "status": 404, "code": "NOT_FOUND" }));
    assert_eq!(prepare(&core, true).await.unwrap().social, SocialPart::Failed);
    assert!(!saved(&core).await.keys().any(|name| name.starts_with("social")));
    phone.server.cut().await;
    let ready = prepare(&core, true).await.unwrap();
    assert_eq!((ready.social, ready.posts), (SocialPart::Offline, 0));
    assert!(saved(&core).await.contains_key("fitness/data.json"));
}

/// The large history of the design. Run it optimized and by hand, as `scripts/measure-app.sh` does.
#[tokio::test]
#[ignore = "takes long"]
async fn a_large_history_is_saved_and_restored() {
    let (_phone, core) = Phone::signed_in().await;
    sql(&core, "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 999)
        INSERT INTO activity_sessions (id,activity_type,source,status,started_at_ms,ended_at_ms,utc_offset_minutes,
          local_date,active_ms,created_at_ms,updated_at_ms)
        SELECT printf('80000000-0000-4000-8000-%012d', i), CASE WHEN i < 300 THEN 'RUNNING' ELSE 'GYM' END,
          CASE WHEN i < 300 THEN 'GPS' ELSE 'GYM' END, 'COMPLETED', 1700000000000 + i * 86400000,
          1700003600000 + i * 86400000, 0, date(1700000000 + i * 86400, 'unixepoch'), 3000000, i, i FROM n;
        INSERT INTO workout_exercises SELECT printf('81000000-0000-4000-8000-%012d', created_at_ms), id,
          '00000000-0000-4000-8000-000000000001', 0, NULL, NULL, NULL FROM activity_sessions WHERE source = 'GYM';
        WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 21)
        INSERT INTO workout_sets SELECT printf('82000000-%04d-4000-8000-%s', i, substr(id, 25)), id, i, 8, 60000,
          1700000000000 FROM workout_exercises, n;
        INSERT INTO running_sessions (session_id, recorder_state, updated_at_ms)
          SELECT id, '{}', 1 FROM activity_sessions WHERE source = 'GPS';
        WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 2999)
        INSERT INTO route_points SELECT session_id, i, 0, 1700000000000 + i * 1000, 1.0 + i / 98765.0,
          -160.0 + i / 87654.0, 5.0, i / 10.0 FROM running_sessions, n;").await;
    let begin = std::time::Instant::now();
    let files = export(&core).await;
    let saved = begin.elapsed();
    core.data_delete_local().await.unwrap();
    let begin = std::time::Instant::now();
    let added = restore(&core, &files).await.unwrap();
    assert_eq!((added.activities, added.sets, added.routes), (1000, 15_400, 300));
    eprintln!("saved in {saved:?}, restored in {:?}", begin.elapsed());
}
