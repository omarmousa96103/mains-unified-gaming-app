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
    /// `lax` (default) when the website and API share a domain (mainsgg.com + api.mainsgg.com).
    /// `none` only if they're on different domains (e.g. a free vercel.app address); needs HTTPS.
    pub cookie_same_site_none: bool,
    /// The API's own public address, e.g. `http://localhost:8080` (Steam sends players back here).
    pub public_api_url: String,
    /// Optional keys. Features that need a missing key are switched off, not broken.
    pub rawg_api_key: Option<String>,
    /// Only changed in tests.
    pub rawg_api_url: String,
    /// Voice cast lookups. None switches them off.
    pub wikidata_url: Option<String>,
    pub igdb_client_id: Option<String>,
    /// `true` when the API runs behind Caddy: then the visitor's address is read from X-Forwarded-For.
    pub trust_proxy: bool,
    pub igdb_client_secret: Option<String>,
    pub steam_api_key: Option<String>,
    /// Cloudflare R2 for pictures. Without it, uploads are saved in `upload_dir` and served by the API.
    pub r2: Option<R2Config>,
    pub upload_dir: String,
    /// Resend for emails. Without it, emails are printed to the server log (fine for testing).
    pub resend_api_key: Option<String>,
    pub email_from: String,
    /// 32 random bytes as 64 hex characters. Encrypts PlayStation tokens. Kept outside the database.
    pub token_encryption_key: Option<[u8; 32]>,
    /// Optional: a PSN sign-in token (NPSSO) of a Mains-owned PlayStation account, used only for
    /// the "About Me code" linking (reading other players' public profiles).
    pub psn_service_npsso: Option<String>,
    pub openxbl_api_key: Option<String>,
    pub faceit_api_key: Option<String>,
    pub fortnite_api_key: Option<String>,
    pub apex_api_key: Option<String>,
}

pub struct R2Config {
    pub account_id: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub bucket: String,
    /// The bucket's public address, e.g. https://media.mainsgg.com or https://pub-xxxx.r2.dev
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
            cookie_same_site_none: std::env::var("COOKIE_SAME_SITE").map(|v| v.eq_ignore_ascii_case("none")).unwrap_or(false),
            public_api_url: std::env::var("PUBLIC_API_URL").unwrap_or_else(|_| "http://localhost:8080".into()),
            trust_proxy: std::env::var("TRUST_PROXY").map(|v| v == "true").unwrap_or(false),
            rawg_api_key: optional("RAWG_API_KEY"),
            rawg_api_url: optional("RAWG_API_URL").unwrap_or_else(|| crate::rawg::API.into()),
            wikidata_url: Some(optional("WIKIDATA_URL").unwrap_or_else(|| crate::wikidata::API.into())).filter(|u| u != "off"),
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
            token_encryption_key: match optional("TOKEN_ENCRYPTION_KEY") {
                Some(hex_key) => {
                    let bytes = hex::decode(&hex_key).context("TOKEN_ENCRYPTION_KEY must be 64 hex characters (openssl rand -hex 32)")?;
                    Some(bytes.try_into().map_err(|_| anyhow::anyhow!("TOKEN_ENCRYPTION_KEY must be exactly 32 bytes (64 hex characters)"))?)
                }
                None => None,
            },
            psn_service_npsso: optional("PSN_SERVICE_NPSSO"),
            openxbl_api_key: optional("OPENXBL_API_KEY"),
            faceit_api_key: optional("FACEIT_API_KEY"),
            fortnite_api_key: optional("FORTNITE_API_KEY"),
            apex_api_key: optional("APEX_API_KEY"),
            email_from: std::env::var("EMAIL_FROM").unwrap_or_else(|_| "Mains <onboarding@resend.dev>".into()),
        })
    }
}
