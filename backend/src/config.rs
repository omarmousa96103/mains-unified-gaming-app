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
    /// Cloudflare R2 for pictures. Without it, uploads are saved in `upload_dir` and served by the API.
    pub r2: Option<R2Config>,
    pub upload_dir: String,
    /// Resend for emails. Without it, emails are printed to the server log (fine for testing).
    pub resend_api_key: Option<String>,
    pub email_from: String,
}

pub struct R2Config {
    pub account_id: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub bucket: String,
    /// The bucket's public address, e.g. https://media.mains.gg or https://pub-xxxx.r2.dev
    pub public_url: String,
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
            r2: match (
                optional("R2_ACCOUNT_ID"),
                optional("R2_ACCESS_KEY_ID"),
                optional("R2_SECRET_ACCESS_KEY"),
                optional("R2_BUCKET"),
                optional("R2_PUBLIC_URL"),
            ) {
                (Some(account_id), Some(access_key_id), Some(secret_access_key), Some(bucket), Some(public_url)) => {
                    Some(R2Config { account_id, access_key_id, secret_access_key, bucket, public_url: public_url.trim_end_matches('/').into() })
                }
                _ => None,
            },
            upload_dir: std::env::var("UPLOAD_DIR").unwrap_or_else(|_| "./uploads".into()),
            resend_api_key: optional("RESEND_API_KEY"),
            email_from: std::env::var("EMAIL_FROM").unwrap_or_else(|_| "Mains <onboarding@resend.dev>".into()),
        })
    }
}
