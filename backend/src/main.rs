//! Mains API server.
//!
//! Starts an Axum web server, connects to Postgres, runs database migrations
//! and serves the JSON API under `/api/v1`.

mod auth;
mod config;
mod error;
mod routes;

use std::net::SocketAddr;

use sqlx::postgres::PgPoolOptions;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::config::Config;

/// Shared state that every request handler can use.
/// `Clone` is cheap: the pool and config are reference-counted inside.
#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub config: std::sync::Arc<Config>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Read variables from a `.env` file if there is one (handy in development).
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "mains_api=debug,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;

    // Apply any new files in `migrations/` to the database.
    sqlx::migrate!("./migrations").run(&db).await?;

    let addr: SocketAddr = config.bind_addr.parse()?;
    let state = AppState { db, config: std::sync::Arc::new(config) };

    let app = routes::router(state).layer(TraceLayer::new_for_http());

    tracing::info!("Mains API listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
