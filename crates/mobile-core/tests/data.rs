#![allow(clippy::unwrap_used, clippy::expect_used)]
mod common;

use common::{
    NOW, Phone,
    health::{self, HOUR, import, run},
    transfer::{RECORDS, export, restore, sql},
};
use fitness_contracts::{Problem, ProblemSource};
use fitness_mobile_core::{MobileCore, health::sync, problems::write_panic};

/// A new table must be named here, as deleted with the fitness records or as kept.
#[tokio::test]
async fn deleting_leaves_only_what_is_not_fitness() {
    let (phone, core) = Phone::signed_in().await;
    sql(&core, RECORDS).await;
    sql(&core, "UPDATE health_connection SET connected = 1, changes_token = 'secret-token', last_success_ms = 5;
        INSERT INTO data_exports VALUES (1, 5);
        INSERT INTO scheduled_notifications VALUES (1,'10000000-0000-4000-8000-000000000005','2026-12-09',5,'SCHEDULED');
        INSERT INTO pending_uploads VALUES ('p','m','f.jpg','kept',  'ONLY_ME','FAILED',0,NULL,NULL,1,NULL);
        INSERT INTO own_posts VALUES ('p','m',4,3,5,'2026-12-01');
        INSERT INTO widget_settings VALUES (1,1,0,0);
        INSERT INTO companion VALUES (1,'NORMAL','FOX',1);").await;
    let draft = phone.draft(&core).await;
    let storage = &core.account().unwrap().storage;
    core.data_delete_local().await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(storage.reader())
    .await
    .unwrap();
    let mut kept = Vec::new();
    for table in &tables {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let rows: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(storage.reader()).await.unwrap();
        if rows > 0 {
            kept.push((table.as_str(), rows));
        }
    }
    let names: Vec<&str> = kept.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "_sqlx_migrations",
            "copy_clock",
            "exercises",
            "health_connection",
            "own_posts",
            "pending_uploads",
            "social_cache",
            "widget_settings"
        ]
    );
    assert_eq!(kept[2].1, 40, "the built-in exercises");
    assert_eq!(tables.len(), 38, "a new table needs a decision: {tables:?}");
    let connection: (bool, Option<String>, Option<i64>) =
        sqlx::query_as("SELECT connected, changes_token, last_success_ms FROM health_connection")
            .fetch_one(storage.reader())
            .await
            .unwrap();
    assert_eq!(connection, (false, None, None));
    assert!(core.picture(&format!("/draft/{}", draft.draft_id)).await.is_ok(), "drafts stay");
    for text in ["đặc biệt", "Đồng hồ", "secret-token", "Uống nước", "hc-deleted", "20000000-0000-4000"]
    {
        assert_eq!(phone.files_with(text), [] as [std::path::PathBuf; 0], "{text}");
    }
    let refused = sync(storage, &health::Fake::default(), NOW, false).await;
    assert_eq!(common::refusal(refused), "healthConnect/notConnected");
}

#[tokio::test]
async fn restored_imports_survive_connecting_again() {
    let (_phone, core) = Phone::signed_in().await;
    let storage = core.account().unwrap().storage.clone();
    let fake = health::Fake::default();
    fake.put(run("old", 5));
    fake.put(run("gone", 30));
    import(&storage, &fake).await.unwrap();
    let files = export(&core).await;
    core.data_delete_local().await.unwrap();
    assert_eq!(restore(&core, &files).await.unwrap().activities, 2);

    // Health Connect of a new phone knows only another workout.
    let new = health::Fake::default();
    new.put(run("other", 60));
    let result = import(&storage, &new).await.unwrap();
    assert_eq!((result.added, result.removed), (1, 0));
    assert_eq!(health::list(&storage).await.len(), 3);

    // It delivers one restored record, without a change, and forgets it in a later full reading.
    new.put(run("old", 5));
    assert_eq!(import(&storage, &new).await.unwrap().removed, 0);
    new.state().records.retain(|record| record.external_id != "old");
    new.state().expired = true;
    assert_eq!(import(&storage, &new).await.unwrap().removed, 1);
    let left: Vec<i64> =
        health::list(&storage).await.iter().map(|a| (NOW - a.started_at_ms) / HOUR).collect();
    assert_eq!(left, [30, 60], "a record that it never delivered stays");

    // A deletion that it names applies to a restored record as well.
    new.state().log.push(health::Change::Delete("gone".into()));
    assert_eq!(import(&storage, &new).await.unwrap().removed, 1);
}

fn told(core: &MobileCore, app_version: &str, last_exit: Option<(i64, &str)>) -> bool {
    core.problems_at_start(app_version, last_exit);
    let told = core.take_stopped();
    assert!(!core.take_stopped(), "once");
    told
}

fn sources(problems: &[Problem]) -> Vec<ProblemSource> {
    problems.iter().map(|problem| problem.source).collect()
}

#[tokio::test]
async fn problems_are_written_without_words() {
    let phone = Phone::new().await;
    write_panic(phone.dir.path(), "0.5.0", NOW - 5, "src/a.rs:12:3 \"Tên bí mật\"");
    let kotlin = r#"{"atMs":7,"appVersion":"0.5.0","source":"ANDROID","place":"java.lang.IllegalStateException a.B.c(B.kt:7)"}"#;
    std::fs::write(
        phone.dir.path().join("problem-android.json"),
        kotlin.replace(":7,", &format!(":{},", NOW - 4)),
    )
    .unwrap();
    let core = phone.start().await;
    assert!(told(&core, "0.5.0", Some((NOW - 3, "ANR"))));
    assert!(!told(&core, "0.5.0", Some((NOW - 3, "ANR"))), "told once");
    let problems = core.problems();
    assert_eq!(sources(&problems), [ProblemSource::System, ProblemSource::Android, ProblemSource::App]);
    assert_eq!(problems[1].place, "java.lang.IllegalStateException a.B.c(B.kt:7)");
    assert_eq!(problems[2].place, "src/a.rs:12:3 ?T?n b? m?t?");
    // A crash that Rust or Kotlin has described already is not listed twice.
    core.problems_clear().unwrap();
    assert!(core.problems().is_empty());
    assert!(!told(&core, "0.5.0", Some((NOW - 2, "CRASH"))));
    assert!(!told(&core, "0.5.0", Some((NOW - 3, "ANR"))), "older than the last one");

    for i in 0..9 {
        core.problem_from_page("0.5.0", &format!("main.js:1:{i}"));
    }
    assert_eq!(core.problems().len(), 5);
    assert!(!told(&core, "0.5.0", None), "the person saw an error of the interface");
    for i in 0..30 {
        write_panic(phone.dir.path(), "0.5.0", NOW, &format!("{i}{}", "x".repeat(400)));
    }
    let problems = core.problems();
    assert_eq!((problems.len(), problems[0].place.len()), (20, 300));
    phone.clock.advance(31 * 24 * 60 * 60);
    assert!(core.problems().is_empty(), "after 30 days they are forgotten");
    std::fs::write(phone.dir.path().join("problems.json"), "damaged").unwrap();
    assert!(core.problems().is_empty() && !told(&core, "0.5.0", None));
}
