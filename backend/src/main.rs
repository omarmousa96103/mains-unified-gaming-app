//! Mains API server.
//!
//! Starts an Axum web server, connects to Postgres, runs database migrations
//! and serves the JSON API under `/api/v1`.

mod auth;
mod badges;
mod chat;
mod clips;
mod competitive;
mod config;
mod crypto;
mod error;
mod igdb;
mod limits;
mod mailer;
mod platform_stats;
mod presence;
mod psn;
mod rawg;
mod wikidata;
mod routes;
mod steam;
mod storage;
mod xbox;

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
    /// Live chat channels, one per community (see chat.rs).
    pub chat: std::sync::Arc<chat::ChatHub>,
    /// Where uploaded pictures are saved (R2 or a local folder).
    pub storage: std::sync::Arc<storage::Storage>,
    pub mailer: std::sync::Arc<mailer::Mailer>,
    pub limiter: std::sync::Arc<limits::AuthLimiter>,
    /// Games whose description, crew and cast are being fetched right now (see routes/games.rs).
    pub filling: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<uuid::Uuid>>>,
}

#[cfg(test)]
mod api_tests;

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

    // `cargo run -- migrate` creates or updates the database tables and exits.
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        println!("Database is ready");
        return Ok(());
    }

    // `cargo run -- sync-games` imports the game catalog once and exits.
    if std::env::args().nth(1).as_deref() == Some("sync-games") {
        if let Some(key) = config.rawg_api_key.clone() {
            let rawg = rawg::Rawg::new(db.clone(), key, config.rawg_api_url.clone());
            let n = rawg.sync_popular().await? + rawg.sync_new().await?;
            println!("Imported {n} games from RAWG");
            return Ok(());
        }
        let (Some(id), Some(secret)) = (config.igdb_client_id.clone(), config.igdb_client_secret.clone()) else {
            anyhow::bail!("Set RAWG_API_KEY (or IGDB_CLIENT_ID and IGDB_CLIENT_SECRET) in backend/.env first");
        };
        let pages = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(2000);
        return igdb::sync(&db, id, secret, pages).await;
    }

    // `cargo run -- award-badges 2026-12`: hand out a month's ladder badges now (normally automatic on the 1st).
    // `cargo run -- daily-ranks`: run the daily ladder update now.
    match std::env::args().nth(1).as_deref() {
        Some("award-badges") => {
            let month = std::env::args().nth(2).ok_or_else(|| anyhow::anyhow!("Usage: award-badges YYYY-MM"))?;
            let season = time::Date::parse(&format!("{month}-01"), time::macros::format_description!("[year]-[month]-[day]"))?;
            let n = badges::award_season(&db, season).await?;
            println!("{n} badges awarded for {month} (0 means that month was already awarded or had no players)");
            return Ok(());
        }
        Some("daily-ranks") => {
            let n = badges::daily_ranks(&db).await?;
            println!("{n} rank notifications sent");
            return Ok(());
        }
        _ => {}
    }

    // `cargo run -- make-admin <username>`: give the site owner the admin role.
    if std::env::args().nth(1).as_deref() == Some("make-admin") {
        let username = std::env::args().nth(2).ok_or_else(|| anyhow::anyhow!("Usage: make-admin <username>"))?;
        let done = sqlx::query("UPDATE users SET is_admin = true WHERE username = lower($1)")
            .bind(username.trim_start_matches('@'))
            .execute(&db)
            .await?
            .rows_affected();
        anyhow::ensure!(done == 1, "No player called {username}");
        println!("{username} is now an admin");
        return Ok(());
    }

    // `cargo run -- grant-premium <username> [days]`: gift Premium (for beta testers; no payments yet).
    // Use 0 days to take it away.
    if std::env::args().nth(1).as_deref() == Some("grant-premium") {
        let username = std::env::args().nth(2).ok_or_else(|| anyhow::anyhow!("Usage: grant-premium <username> [days]"))?;
        let days: i32 = std::env::args().nth(3).and_then(|d| d.parse().ok()).unwrap_or(30);
        let done = sqlx::query(
            "UPDATE users SET premium_until = CASE WHEN $2 = 0 THEN NULL ELSE now() + make_interval(days => $2) END
             WHERE username = lower($1)",
        )
        .bind(username.trim_start_matches('@'))
        .bind(days)
        .execute(&db)
        .await?
        .rows_affected();
        anyhow::ensure!(done == 1, "No player called {username}");
        println!("{username}: {}", if days == 0 { "Premium removed".to_string() } else { format!("Premium for {days} days") });
        return Ok(());
    }

    // The game library comes from one place: RAWG if its key is set, otherwise IGDB.
    if let Some(key) = config.rawg_api_key.clone() {
        tokio::spawn(rawg::Rawg::new(db.clone(), key, config.rawg_api_url.clone()).run());
    } else
    // With IGDB keys set, keep the catalog fresh in the background: once at start, then daily.
    if let (Some(id), Some(secret)) = (config.igdb_client_id.clone(), config.igdb_client_secret.clone()) {
        let db = db.clone();
        tokio::spawn(async move {
            loop {
                if let Err(e) = igdb::sync(&db, id.clone(), secret.clone(), 2000).await {
                    tracing::warn!(error = ?e, "IGDB sync failed; will retry in an hour");
                    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                    continue;
                }
                tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
            }
        });
    } else {
        tracing::info!("RAWG_API_KEY not set: game catalog sync is off (using the games already in the database)");
    }

    if let Some(key) = config.steam_api_key.clone() {
        tokio::spawn(steam::sync_loop(db.clone(), key));
    } else {
        tracing::info!("STEAM_API_KEY not set: Steam accounts can be linked, but playtime won't sync");
    }

    tokio::spawn(badges::run(db.clone()));

    let addr: SocketAddr = config.bind_addr.parse()?;
    let storage = std::sync::Arc::new(storage::Storage::from_config(&config));
    let mailer = std::sync::Arc::new(mailer::Mailer::new(config.resend_api_key.clone(), config.email_from.clone()));
    let state = AppState { db, config: std::sync::Arc::new(config), chat: Default::default(), storage, mailer, limiter: Default::default(), filling: Default::default() };
    tokio::spawn(routes::cleanup_loop(state.clone()));
    tokio::spawn(presence::run(state.db.clone(), state.config.clone()));
    tokio::spawn(routes::uploads_cleanup(state.clone()));
    // PlayStation: tokens need TOKEN_ENCRYPTION_KEY; "About Me" links need PSN_SERVICE_NPSSO.
    if state.config.token_encryption_key.is_some() || state.config.psn_service_npsso.is_some() {
        tokio::spawn(psn::sync_loop(state.db.clone(), state.config.token_encryption_key, state.config.psn_service_npsso.clone()));
    } else {
        tracing::info!("TOKEN_ENCRYPTION_KEY not set: PlayStation linking is off");
    }
    if let Some(key) = state.config.openxbl_api_key.clone() {
        tokio::spawn(xbox::sync_loop(state.db.clone(), key));
    }
    tokio::spawn(competitive::refresh_loop(state.db.clone(), state.config.clone()));

    let app = routes::router(state).layer(TraceLayer::new_for_http());

    tracing::info!("Mains API listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}
