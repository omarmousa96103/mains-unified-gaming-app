//! Blocking. A block works both ways: neither player sees the other's posts, reviews, comments or
//! activity, and they can't message or follow each other. The blocked player isn't told.
//! (In public live chat, only the person who blocked stops seeing the messages.)

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    routes::posts::Author,
    AppState,
};

/// POST /users/{username}/block
pub async fn block(State(state): State<AppState>, user: CurrentUser, Path(username): Path<String>) -> AppResult<StatusCode> {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE username = lower($1)")
        .bind(username.trim_start_matches('@'))
        .fetch_optional(&state.db)
        .await?;
    let (target,) = row.ok_or(AppError::NotFound("User not found"))?;
    if target == user.id {
        return Err(AppError::bad("CANT_BLOCK_SELF", "You can't block yourself"));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(user.id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM follows WHERE (follower_id = $1 AND followee_id = $2) OR (follower_id = $2 AND followee_id = $1)")
        .bind(user.id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    // Clear what they already sent me.
    sqlx::query("DELETE FROM notifications WHERE user_id = $1 AND actor_id = $2")
        .bind(user.id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /users/{username}/block
pub async fn unblock(State(state): State<AppState>, user: CurrentUser, Path(username): Path<String>) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = (SELECT id FROM users WHERE username = lower($2))")
        .bind(user.id)
        .bind(username.trim_start_matches('@'))
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /me/blocks
pub async fn mine(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<Author>>> {
    Ok(Json(
        sqlx::query_as::<_, Author>(
            "SELECT u.username, u.display_name, u.avatar_url FROM blocks b JOIN users u ON u.id = b.blocked_id
             WHERE b.blocker_id = $1 ORDER BY b.created_at DESC",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}
