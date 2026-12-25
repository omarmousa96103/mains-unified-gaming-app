//! Joining and leaving communities, and listing the ones you're in.
//! Communities are open: anyone can join or leave any community at any time.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    AppState,
};

#[derive(Serialize, sqlx::FromRow)]
pub struct MyCommunity {
    pub community_id: Uuid,
    pub game_title: String,
    pub game_slug: String,
    pub cover_url: Option<String>,
    pub member_count: i32,
    pub role: String,
    /// "top4" (joined by picking the game) or "manual"
    pub source: String,
}

/// GET /me/communities
pub async fn my_communities(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<MyCommunity>>> {
    let rows = sqlx::query_as::<_, MyCommunity>(
        "SELECT c.id AS community_id, g.title AS game_title, g.slug AS game_slug, g.cover_url,
                c.member_count, m.role, m.source
         FROM community_members m
         JOIN communities c ON c.id = m.community_id
         JOIN games g ON g.id = c.game_id
         WHERE m.user_id = $1
         ORDER BY m.joined_at",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

/// POST /communities/{game_slug}/membership: join with one tap.
pub async fn join(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> AppResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let (game_id,): (Uuid,) = sqlx::query_as("SELECT id FROM games WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;

    let (community_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO communities (game_id) VALUES ($1)
         ON CONFLICT (game_id) DO UPDATE SET game_id = EXCLUDED.game_id RETURNING id",
    )
    .bind(game_id)
    .fetch_one(&mut *tx)
    .await?;

    let (banned,): (bool,) = sqlx::query_as("SELECT is_community_banned($1, $2)")
        .bind(community_id)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    if banned {
        return Err(AppError::bad("BANNED", "You're banned from this community"));
    }

    let added = sqlx::query(
        "INSERT INTO community_members (community_id, user_id, source) VALUES ($1, $2, 'manual')
         ON CONFLICT DO NOTHING",
    )
    .bind(community_id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    if added == 1 {
        sqlx::query("UPDATE communities SET member_count = member_count + 1 WHERE id = $1")
            .bind(community_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /communities/{game_slug}/membership: leave.
pub async fn leave(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
) -> AppResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let removed = sqlx::query(
        "DELETE FROM community_members m
         USING communities c, games g
         WHERE m.community_id = c.id AND c.game_id = g.id AND g.slug = $1 AND m.user_id = $2",
    )
    .bind(&slug)
    .bind(user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    if removed == 1 {
        sqlx::query(
            "UPDATE communities c SET member_count = GREATEST(member_count - 1, 0)
             FROM games g WHERE c.game_id = g.id AND g.slug = $1",
        )
        .bind(&slug)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct PopularCommunity {
    pub game_title: String,
    pub game_slug: String,
    pub cover_url: Option<String>,
    pub member_count: i32,
    /// Posts in the last 7 days, a sign the community is active.
    pub posts_this_week: i64,
}

/// GET /communities/popular: the biggest and most active communities, to discover new ones.
pub async fn popular(State(state): State<AppState>) -> AppResult<Json<Vec<PopularCommunity>>> {
    let rows = sqlx::query_as::<_, PopularCommunity>(
        "SELECT g.title AS game_title, g.slug AS game_slug, g.cover_url, c.member_count,
                (SELECT count(*) FROM posts p WHERE p.community_id = c.id AND p.deleted_at IS NULL
                   AND p.created_at > now() - interval '7 days') AS posts_this_week
         FROM communities c JOIN games g ON g.id = c.game_id
         WHERE c.member_count > 0
         ORDER BY c.member_count DESC, posts_this_week DESC LIMIT 24",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}
