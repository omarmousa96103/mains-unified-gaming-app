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
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?,
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
            web_origin: std::env::var("WEB_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".into()),
            cookie_secure: std::env::var("COOKIE_SECURE").map(|v| v == "true").unwrap_or(false),
        })
    }
}
