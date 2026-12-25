//! Passwords, sessions and the `CurrentUser` extractor.
//!
//! How sign-in works:
//! 1. On register/login we make a random 32-byte token and put it in a cookie.
//! 2. The database stores only a SHA-256 hash of it, so a leaked database
//!    can't be used to log in as anyone.
//! 3. Handlers that need a signed-in user take a `CurrentUser` argument; Axum
//!    runs `from_request_parts` below, which reads the cookie and looks it up.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use rand::RngCore;
use sha2::{Digest, Sha256};
use time::Duration;
use uuid::Uuid;

use crate::{error::AppError, AppState};

pub const SESSION_COOKIE: &str = "mains_session";
const SESSION_DAYS: i64 = 30;

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("hashing failed: {e}"))?;
    Ok(hash.to_string())
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Creates a session for `user_id` and returns the cookie to send back.
pub async fn create_session(
    state: &AppState,
    user_id: Uuid,
    user_agent: Option<String>,
) -> Result<Cookie<'static>, AppError> {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let token = hex::encode(bytes);

    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at, user_agent)
         VALUES ($1, $2, now() + make_interval(days => $3), $4)",
    )
    .bind(hash_token(&token))
    .bind(user_id)
    .bind(SESSION_DAYS as i32)
    .bind(user_agent)
    .execute(&state.db)
    .await?;

    Ok(session_cookie(token, state.config.cookie_secure, Duration::days(SESSION_DAYS)))
}

pub async fn delete_session(state: &AppState, token: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(&state.db)
        .await?;
    Ok(())
}

pub fn session_cookie(value: String, secure: bool, max_age: Duration) -> Cookie<'static> {
    // SameSite=None only when the site and API are on different domains (and then it must be Secure).
    let cross_site = secure && std::env::var("COOKIE_SAME_SITE").is_ok_and(|v| v.eq_ignore_ascii_case("none"));
    Cookie::build((SESSION_COOKIE, value))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(if cross_site { SameSite::None } else { SameSite::Lax })
        .max_age(max_age)
        .build()
}

/// For pages anyone can see (like profiles) that show a bit more to signed-in users.
/// `MaybeUser(None)` means a visitor who isn't signed in.
pub struct MaybeUser(pub Option<CurrentUser>);

impl FromRequestParts<AppState> for MaybeUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        match CurrentUser::from_request_parts(parts, state).await {
            Ok(user) => Ok(MaybeUser(Some(user))),
            Err(AppError::Unauthorized) => Ok(MaybeUser(None)),
            Err(other) => Err(other),
        }
    }
}

/// The signed-in user, available to any handler that asks for it.
#[derive(Debug, Clone)]
#[allow(dead_code)] // is_admin is used by the admin routes coming next
pub struct CurrentUser {
    pub id: Uuid,
    pub is_admin: bool,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(SESSION_COOKIE).map(|c| c.value().to_owned()).ok_or(AppError::Unauthorized)?;

        let row: Option<(Uuid, bool)> = sqlx::query_as(
            "SELECT u.id, u.is_admin
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now() AND u.banned_at IS NULL",
        )
        .bind(hash_token(&token))
        .fetch_optional(&state.db)
        .await?;

        let (id, is_admin) = row.ok_or(AppError::Unauthorized)?;
        Ok(CurrentUser { id, is_admin })
    }
}
