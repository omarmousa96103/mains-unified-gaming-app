//! Settings read from environment variables (see `.env.example`).

use anyhow::Context;

pub struct Config {
    pub database_url: String,
    /// Address the server listens on, e.g. `0.0.0.0:8080`.
    pub bind_addr: String,
    /// The website's address, allowed to call the API from the browser (CORS).
    pub web_origin: String,
    /// `true` in production so the session cookie is only sent over HTTPS.
    pub cookie_secure: bool,
    /// The API's own public address, e.g. `http://localhost:8080` (Steam sends players back here).
    pub public_api_url: String,
    /// Optional keys. Features that need a missing key are switched off, not broken.
    pub igdb_client_id: Option<String>,
    pub igdb_client_secret: Option<String>,
    pub steam_api_key: Option<String>,
}

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?,
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
            web_origin: std::env::var("WEB_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".into()),
            cookie_secure: std::env::var("COOKIE_SECURE").map(|v| v == "true").unwrap_or(false),
            public_api_url: std::env::var("PUBLIC_API_URL").unwrap_or_else(|_| "http://localhost:8080".into()),
            igdb_client_id: optional("IGDB_CLIENT_ID"),
            igdb_client_secret: optional("IGDB_CLIENT_SECRET"),
            steam_api_key: optional("STEAM_API_KEY"),
        })
    }
}
