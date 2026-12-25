//! Checks the erasure of a sign-in user against the real service. Needs `services/dev/up.sh`. Run it with
//! `cargo test -p fitness-api --test real_sign_in_service -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{env, process::Command};

use fitness_api::{auth::AuthAdmin, config::AuthAdminConfig};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

const DEV: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../dev");

fn setting(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

/// The tables of the service that still name the person, by email address or ID.
async fn traces(db: &PgPool, name: &str, id: Uuid) -> Vec<String> {
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT tablename::text FROM pg_tables WHERE schemaname = 'auth' ORDER BY 1")
            .fetch_all(db)
            .await
            .unwrap();
    assert!(tables.iter().any(|table| table == "audit_log_entries"));
    let mut found = Vec::new();
    for table in tables {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM auth.\"{table}\" t WHERE strpos(t::text, $1) + strpos(t::text, $2) > 0)"
        );
        let named: bool = sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(name)
            .bind(id.to_string())
            .fetch_one(db)
            .await
            .unwrap();
        if named {
            found.push(table);
        }
    }
    found
}

/// Without `GOTRUE_AUDIT_LOG_DISABLE_POSTGRES=true`, the service keeps the address in `audit_log_entries`.
#[tokio::test]
#[ignore = "needs the local services of services/dev"]
async fn the_service_keeps_nothing_about_an_erased_person() {
    let url = setting("TEST_AUTH_URL", "http://localhost:55909");
    let db = setting("TEST_AUTH_DATABASE_URL", "postgres://postgres:dev@127.0.0.1:55832/fitness");
    let db = PgPool::connect(&db).await.unwrap();
    let (name, nonce) = (format!("api-{}", Uuid::new_v4().simple()), Uuid::new_v4().simple().to_string());
    let script = format!("{DEV}/id-token.py");
    let output = Command::new("python3").args([&script, &name, &nonce]).output().unwrap();
    assert!(output.status.success(), "id-token.py failed");
    let id_token = String::from_utf8(output.stdout).unwrap();
    let body = json!({ "provider": "http://issuer", "issuer": "http://issuer", "client_id": "dev-client",
        "id_token": id_token.trim(), "nonce": nonce });
    let request = reqwest::Client::new().post(format!("{url}/token?grant_type=id_token")).json(&body);
    let session: Value = request.send().await.unwrap().json().await.unwrap();
    let id: Uuid = session["user"]["id"].as_str().expect("a session").parse().unwrap();
    assert!(traces(&db, &name, id).await.contains(&"users".to_owned()));

    let settings = std::fs::read_to_string(format!("{DEV}/.env.local")).unwrap();
    let token = settings.lines().find_map(|line| line.strip_prefix("DEV_ADMIN_TOKEN=")).unwrap();
    let admin = AuthAdmin::new(&AuthAdminConfig { url, token: token.to_owned() }).unwrap();
    let address = format!("{name}@example.test");
    assert_eq!(admin.find_users(&address.to_uppercase()).await.unwrap(), [id]);
    assert_eq!(admin.find_users(address.strip_prefix("api").unwrap()).await.unwrap(), [] as [Uuid; 0]);
    admin.delete_user(id).await.unwrap();
    assert_eq!(admin.find_users(&address).await.unwrap(), [] as [Uuid; 0]);
    // A repeat, as after a lost answer.
    admin.delete_user(id).await.unwrap();
    assert_eq!(traces(&db, &name, id).await, Vec::<String>::new());
}
