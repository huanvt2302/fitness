use std::{error::Error, io::Write, net::SocketAddr, sync::Arc};

use fitness_api::{
    App, MIGRATOR, account,
    admin_site::AdminSite,
    ai::{self, Ai},
    auth::{AuthAdmin, Verifier},
    config::{Config, ConfigError, required},
    jobs::{Worker, reapply_deletions},
    limits::Limits,
    reports, router,
    store::Store,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

/// `fitness-api` serves requests. `fitness-api migrate` changes the schema with a separate, stronger role.
/// `reports` and `resolve` are for the operator. `reapply-deletions` follows the restore of a backup.
/// `grant-admin`, `revoke-admin` and `list-admins` decide who sees the AI administration.
/// `find-account` and `erase-account` answer a request for deletion by email.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().json().with_env_filter(filter).init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => serve().await,
        Some("migrate") => migrate().await,
        Some("check") => check().await,
        Some("reports" | "resolve") => {
            let config = Config::from_env()?;
            reports::cli(&app(&config, Verifier::refuse_all()).await?, &args).await
        }
        Some("grant-admin" | "revoke-admin" | "list-admins") => {
            let url = required("DATABASE_URL")?;
            ai::cli(&PgPoolOptions::new().max_connections(1).connect(&url).await?, &args).await
        }
        Some("reapply-deletions") => reapply().await,
        Some("find-account") => find_account().await,
        Some("erase-account") => erase_account(args.get(1)).await,
        Some(_) => Err("unknown command".into()),
    }
}

async fn migrate() -> Result<(), Box<dyn Error>> {
    let db = PgPoolOptions::new().max_connections(1).connect(&required("MIGRATION_DATABASE_URL")?).await?;
    MIGRATOR.run(&db).await?;
    tracing::info!("migrations are complete");
    Ok(())
}

/// Used by the container's health check, which has no other HTTP client.
async fn check() -> Result<(), Box<dyn Error>> {
    let url = format!("http://127.0.0.1:{}/health", bind_port());
    reqwest::get(url).await?.error_for_status()?;
    Ok(())
}

async fn reapply() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let path = config.deletion_log.as_ref().ok_or("DELETION_LOG is not set")?;
    let db = PgPoolOptions::new().max_connections(1).connect(&config.database_url).await?;
    let (applied, unreadable) = reapply_deletions(&db, path).await?;
    tracing::info!(applied, unreadable, "deletions were applied again");
    if unreadable > 0 { Err("some lines of the deletion log could not be read".into()) } else { Ok(()) }
}

/// The address comes from standard input, so that it does not stay in the shell's history.
async fn find_account() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let admin = config.auth_admin.as_ref().ok_or("AUTH_ADMIN_URL and AUTH_ADMIN_TOKEN are not set")?;
    let db = PgPoolOptions::new().max_connections(1).connect(&config.database_url).await?;
    let mut address = String::new();
    std::io::stdin().read_line(&mut address)?;
    let text = account::find(&db, &AuthAdmin::new(admin)?, &address).await?;
    writeln!(std::io::stdout().lock(), "{text}")?;
    Ok(())
}

async fn erase_account(person: Option<&String>) -> Result<(), Box<dyn Error>> {
    let person =
        person.and_then(|text| text.parse().ok()).ok_or("usage: fitness-api erase-account <user-id>")?;
    let config = Config::from_env()?;
    let db = PgPoolOptions::new().max_connections(1).connect(&config.database_url).await?;
    let is_new = account::erase(&db, person).await?;
    let text = if is_new {
        "accepted: the account is hidden now, and erased within days"
    } else {
        "already accepted"
    };
    writeln!(std::io::stdout().lock(), "{text}")?;
    Ok(())
}

async fn app(config: &Config, verifier: Verifier) -> Result<App, Box<dyn Error>> {
    Ok(App {
        db: PgPoolOptions::new().max_connections(10).connect(&config.database_url).await?,
        store: config.storage.as_ref().map(Store::new).transpose()?,
        verifier: Arc::new(verifier),
        limits: Arc::new(Limits::new(config.trust_cf_connecting_ip)),
        turns: Arc::default(),
        contact: config.contact.as_deref().map(Arc::from),
        ai: Arc::new(Ai::new(config.ai_secret.clone(), ai_test_address())),
        admin_site: admin_site(config)?.map(Arc::new),
    })
}

/// People sign in there, so it also needs the address of the sign-in service.
fn admin_site(config: &Config) -> Result<Option<AdminSite>, ConfigError> {
    let Some(client) = &config.google_client else { return Ok(None) };
    let auth = config.auth.as_ref().ok_or(ConfigError("AUTH_ISSUER"))?;
    AdminSite::new(client, &auth.issuer).map(Some).ok_or(ConfigError("GOOGLE_CLIENT_ID"))
}

/// An invented AI service on this computer. A release build never reads this variable.
fn ai_test_address() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("AI_TEST_ADDRESS").ok() } else { None }
}

async fn serve() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let verifier = if let Some(auth) = &config.auth {
        Verifier::load(&auth.issuer, &auth.jwks_url).await?
    } else {
        tracing::warn!("no sign-in service is configured: every private request is refused");
        Verifier::refuse_all()
    };
    if config.storage.is_none() {
        tracing::warn!("no photo storage is configured: photo requests answer 503");
    }
    if config.deletion_log.is_none() {
        tracing::warn!(
            "DELETION_LOG is not set: after a backup is restored, deleted accounts, posts and comments come back"
        );
    }
    if config.ai_secret.is_none() {
        tracing::warn!("AI_SECRET is not set: the AI coach is off");
    }
    let app = app(&config, verifier).await?;
    let admin = config.auth_admin.as_ref().map(AuthAdmin::new).transpose()?;
    let worker = Worker::new(app.db.clone(), app.store.clone(), admin, config.deletion_log.clone());
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!(address = %listener.local_addr()?, "ready");
    let service = router(app).into_make_service_with_connect_info::<SocketAddr>();
    tokio::select! {
        result = axum::serve(listener, service).with_graceful_shutdown(stop()) => Ok(result?),
        // It never ends by itself. Stopping lets the container start again instead of leaving data behind.
        _ = tokio::spawn(worker.run()) => Err("the job worker stopped".into()),
    }
}

fn bind_port() -> String {
    let bind = std::env::var("BIND").unwrap_or_default();
    bind.rsplit(':').next().filter(|port| !port.is_empty()).unwrap_or("8080").to_owned()
}

async fn stop() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! { _ = interrupt => {}, _ = terminate.recv() => {} }
            return;
        }
    }
    let _ = interrupt.await;
}
