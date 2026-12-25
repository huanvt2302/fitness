use std::{error::Error, sync::Arc};

use fitness_api::{
    App, MIGRATOR,
    auth::Verifier,
    config::{Config, required},
    router,
    store::Store,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

/// `fitness-api` serves requests. `fitness-api migrate` changes the schema with a separate, stronger role.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().json().with_env_filter(filter).init();

    if std::env::args().nth(1).as_deref() == Some("migrate") {
        let db =
            PgPoolOptions::new().max_connections(1).connect(&required("MIGRATION_DATABASE_URL")?).await?;
        MIGRATOR.run(&db).await?;
        tracing::info!("migrations are complete");
        return Ok(());
    }

    if std::env::args().nth(1).as_deref() == Some("check") {
        // Used by the container's health check, which has no other HTTP client.
        let url = format!("http://127.0.0.1:{}/health", bind_port());
        reqwest::get(url).await?.error_for_status()?;
        return Ok(());
    }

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
    let app = App {
        db: PgPoolOptions::new().max_connections(10).connect(&config.database_url).await?,
        store: config.storage.as_ref().map(Store::new).transpose()?,
        verifier: Arc::new(verifier),
        limits: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!(address = %listener.local_addr()?, "ready");
    axum::serve(listener, router(app)).with_graceful_shutdown(stop()).await?;
    Ok(())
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
