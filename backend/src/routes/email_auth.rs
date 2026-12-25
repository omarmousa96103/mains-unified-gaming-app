//! Email confirmation and "forgot password".
//!
//! Links carry a random token; only its SHA-256 hash is stored. Confirmation links last
//! 3 days, reset links 1 hour, and each works once. Asking for a reset never says whether
//! an email has an account, so it can't be used to find out who uses Mains.

use axum::{extract::State, http::StatusCode, Json};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    auth::{self, CurrentUser},
    error::{AppError, AppResult},
    mailer::{layout, Email},
    AppState,
};

fn new_token() -> (String, String) {
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = hex::encode(raw);
    let hash = hex::encode(Sha256::digest(token.as_bytes()));
    (token, hash)
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
}

/// Creates a confirmation link and emails it. Errors are logged, not shown: signing up still works.
pub async fn send_verification(state: &AppState, user: Uuid) -> AppResult<()> {
    let (email, name): (String, String) = sqlx::query_as("SELECT email, display_name FROM users WHERE id = $1").bind(user).fetch_one(&state.db).await?;
    let (token, token_hash) = new_token();
    sqlx::query("INSERT INTO email_tokens (token_hash, user_id, purpose, expires_at) VALUES ($1, $2, 'verify', now() + interval '3 days')")
        .bind(&token_hash)
        .bind(user)
        .execute(&state.db)
        .await?;
    let link = format!("{}/verify?token={token}", state.config.web_origin);
    let (text, html) = layout(
        &format!("Welcome to Mains, {name}!"),
        "Confirm your email so you can get back into your account if you ever forget your password.",
        "Confirm my email",
        &link,
        "This link works for 3 days. If you didn't sign up for Mains, you can ignore this email.",
    );
    let mailer = state.mailer.clone();
    tokio::spawn(async move {
        if let Err(e) = mailer.send(Email { to: email, subject: "Confirm your email for Mains".into(), text, html }).await {
            tracing::warn!("verification email failed: {e}");
        }
    });
    Ok(())
}

#[derive(Deserialize)]
pub struct TokenBody {
    pub token: String,
}

/// POST /auth/verify-email
pub async fn verify(State(state): State<AppState>, Json(b): Json<TokenBody>) -> AppResult<StatusCode> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM email_tokens WHERE token_hash = $1 AND purpose = 'verify' AND expires_at > now() RETURNING user_id",
    )
    .bind(hash(&b.token))
    .fetch_optional(&state.db)
    .await?;
    let (user,) = row.ok_or(AppError::bad("INVALID_LINK", "This link has expired or was already used. Ask for a new one in Settings."))?;
    sqlx::query("UPDATE users SET email_verified_at = COALESCE(email_verified_at, now()) WHERE id = $1").bind(user).execute(&state.db).await?;
    sqlx::query("DELETE FROM email_tokens WHERE user_id = $1 AND purpose = 'verify'").bind(user).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /auth/resend-verification: at most one every 2 minutes and 5 a day.
pub async fn resend(State(state): State<AppState>, user: CurrentUser) -> AppResult<StatusCode> {
    let (verified, last_minutes, today): (bool, Option<f64>, i64) = sqlx::query_as(
        "SELECT (SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1),
                (SELECT EXTRACT(EPOCH FROM now() - max(created_at)) / 60 FROM email_tokens WHERE user_id = $1 AND purpose = 'verify')::float8,
                (SELECT count(*) FROM email_tokens WHERE user_id = $1 AND purpose = 'verify' AND created_at > now() - interval '1 day')",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    if verified {
        return Err(AppError::bad("ALREADY_VERIFIED", "Your email is already confirmed"));
    }
    if last_minutes.is_some_and(|m| m < 2.0) || today >= 5 {
        return Err(AppError::bad("SLOW_DOWN", "We just sent one. Check your inbox (and spam), or try again in a few minutes."));
    }
    send_verification(&state, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ForgotBody {
    pub email: String,
}

/// POST /auth/forgot-password: always answers the same way.
pub async fn forgot(State(state): State<AppState>, Json(b): Json<ForgotBody>) -> AppResult<StatusCode> {
    let email = b.email.trim().to_lowercase();
    let row: Option<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT u.id, u.display_name,
                (SELECT count(*) FROM email_tokens t WHERE t.user_id = u.id AND t.purpose = 'reset' AND t.created_at > now() - interval '1 hour')
         FROM users u WHERE u.email = $1 AND u.banned_at IS NULL",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;
    if let Some((user, name, recent)) = row {
        if recent < 3 {
            let (token, token_hash) = new_token();
            sqlx::query("INSERT INTO email_tokens (token_hash, user_id, purpose, expires_at) VALUES ($1, $2, 'reset', now() + interval '1 hour')")
                .bind(&token_hash)
                .bind(user)
                .execute(&state.db)
                .await?;
            let link = format!("{}/reset?token={token}", state.config.web_origin);
            let (text, html) = layout(
                &format!("Reset your password, {name}"),
                "Someone (hopefully you) asked to reset the password for your Mains account.",
                "Choose a new password",
                &link,
                "This link works for 1 hour. If you didn't ask for this, ignore this email: your password stays the same.",
            );
            let mailer = state.mailer.clone();
            tokio::spawn(async move {
                if let Err(e) = mailer.send(Email { to: email, subject: "Reset your Mains password".into(), text, html }).await {
                    tracing::warn!("reset email failed: {e}");
                }
            });
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ResetBody {
    pub token: String,
    pub password: String,
}

/// POST /auth/reset-password: sets the new password and signs out everywhere.
pub async fn reset(State(state): State<AppState>, Json(b): Json<ResetBody>) -> AppResult<StatusCode> {
    if b.password.chars().count() < 8 {
        return Err(AppError::bad("WEAK_PASSWORD", "Password must be at least 8 characters"));
    }
    let row: Option<(Uuid,)> = sqlx::query_as(
        "DELETE FROM email_tokens WHERE token_hash = $1 AND purpose = 'reset' AND expires_at > now() RETURNING user_id",
    )
    .bind(hash(&b.token))
    .fetch_optional(&state.db)
    .await?;
    let (user,) = row.ok_or(AppError::bad("INVALID_LINK", "This link has expired or was already used. Ask for a new one."))?;
    let hashed = auth::hash_password(&b.password)?;
    // Using the link proves they own the inbox, so the email counts as confirmed too.
    sqlx::query("UPDATE users SET password_hash = $2, email_verified_at = COALESCE(email_verified_at, now()) WHERE id = $1")
        .bind(user)
        .bind(hashed)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(user).execute(&state.db).await?;
    sqlx::query("DELETE FROM email_tokens WHERE user_id = $1 AND purpose = 'reset'").bind(user).execute(&state.db).await?;
    sqlx::query("DELETE FROM login_failures WHERE email = (SELECT email FROM users WHERE id = $1)").bind(user).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}
