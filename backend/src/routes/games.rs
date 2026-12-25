//! Game catalog: search and game pages.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    AppState,
};

#[derive(Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct GameSummary {
    pub id: Uuid,
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
    /// e.g. ["psn", "steam", "xbox"]
    pub platforms: Vec<String>,
}

#[derive(Serialize)]
pub struct GamePage {
    #[serde(flatten)]
    pub game: GameSummary,
    pub community_id: Option<Uuid>,
    pub member_count: i32,
}

const GAME_COLUMNS: &str = "g.id, g.title, g.slug, g.cover_url,
    COALESCE(ARRAY(SELECT platform FROM game_platforms gp WHERE gp.game_id = g.id ORDER BY platform), '{}') AS platforms";

pub async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> AppResult<Json<Vec<GameSummary>>> {
    let limit = params.limit.unwrap_or(20).clamp(1, 50);
    let q = params.q.unwrap_or_default().trim().to_lowercase();

    // Matches anywhere in the title; titles that start with the search come first.
    let sql = format!(
        "SELECT {GAME_COLUMNS} FROM games g
         WHERE $1 = '' OR lower(g.title) LIKE '%' || $1 || '%'
         ORDER BY (lower(g.title) LIKE $1 || '%') DESC, g.title
         LIMIT $2"
    );
    let games = sqlx::query_as::<_, GameSummary>(&sql)
        .bind(escape_like(&q))
        .bind(limit)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(games))
}

pub async fn get_game(State(state): State<AppState>, Path(slug): Path<String>) -> AppResult<Json<GamePage>> {
    let sql = format!("SELECT {GAME_COLUMNS} FROM games g WHERE g.slug = $1");
    let game = sqlx::query_as::<_, GameSummary>(&sql)
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;

    let community: Option<(Uuid, i32)> =
        sqlx::query_as("SELECT id, member_count FROM communities WHERE game_id = $1")
            .bind(game.id)
            .fetch_optional(&state.db)
            .await?;

    Ok(Json(GamePage {
        community_id: community.map(|c| c.0),
        member_count: community.map(|c| c.1).unwrap_or(0),
        game,
    }))
}

/// Stops `%` and `_` typed by the user from acting as wildcards.
fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
