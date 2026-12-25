//! Top 4: read and replace the signed-in player's four games.
//!
//! Rules (from the app description):
//! - At most 4 games, positions 1–4, each game once.
//! - Adding a game joins its community automatically (if not already a member).
//! - Removing a game does NOT leave the community.

use std::collections::HashSet;

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    AppState,
};

#[derive(Deserialize)]
pub struct Slot {
    pub position: i16,
    pub game_id: Uuid,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct TopGame {
    pub position: i16,
    pub game_id: Uuid,
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
}

#[derive(Serialize)]
pub struct Top4Response {
    pub top4: Vec<TopGame>,
    /// Communities joined by this change (so the website can say "You joined 2 communities").
    pub joined_communities: Vec<String>,
}

pub async fn get_top4(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<TopGame>>> {
    Ok(Json(load_top4(&state.db, user.id).await?))
}

pub async fn put_top4(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(slots): Json<Vec<Slot>>,
) -> AppResult<Json<Top4Response>> {
    validate(&slots)?;

    // Everything below happens in one transaction: either all of it is saved, or none.
    let mut tx = state.db.begin().await?;

    let ids: Vec<Uuid> = slots.iter().map(|s| s.game_id).collect();
    let found: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM games WHERE id = ANY($1)")
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await?;
    if found.len() != ids.len() {
        return Err(AppError::bad("UNKNOWN_GAME", "One of those games doesn't exist"));
    }

    // Keep custom posters for games that stay in the Top 4 (even if they move position).
    let posters: Vec<(Uuid, Option<String>)> = sqlx::query_as("DELETE FROM top_games WHERE user_id = $1 RETURNING game_id, poster_url")
        .bind(user.id)
        .fetch_all(&mut *tx)
        .await?;
    let poster_for = |game: Uuid| posters.iter().find(|(g, _)| *g == game).and_then(|(_, p)| p.clone());
    // Posters of games that left the Top 4 can be cleaned up.
    for (game, url) in &posters {
        if url.is_some() && !ids.contains(game) {
            sqlx::query("UPDATE uploads SET used_at = NULL WHERE user_id = $1 AND url = $2").bind(user.id).bind(url).execute(&mut *tx).await?;
        }
    }

    let mut joined = Vec::new();
    for slot in &slots {
        sqlx::query("INSERT INTO top_games (user_id, position, game_id, poster_url) VALUES ($1, $2, $3, $4)")
            .bind(user.id)
            .bind(slot.position)
            .bind(slot.game_id)
            .bind(poster_for(slot.game_id))
            .execute(&mut *tx)
            .await?;

        // Make sure the game has a community (every game gets exactly one).
        let (community_id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO communities (game_id) VALUES ($1)
             ON CONFLICT (game_id) DO UPDATE SET game_id = EXCLUDED.game_id
             RETURNING id",
        )
        .bind(slot.game_id)
        .fetch_one(&mut *tx)
        .await?;

        // Join it, unless already a member.
        let newly_joined = sqlx::query(
            "INSERT INTO community_members (community_id, user_id, source)
             SELECT $1, $2, 'top4' WHERE NOT is_community_banned($1, $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(community_id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;

        if newly_joined {
            sqlx::query("UPDATE communities SET member_count = member_count + 1 WHERE id = $1")
                .bind(community_id)
                .execute(&mut *tx)
                .await?;
            let (slug,): (String,) = sqlx::query_as("SELECT slug FROM games WHERE id = $1")
                .bind(slot.game_id)
                .fetch_one(&mut *tx)
                .await?;
            joined.push(slug);
        }
    }

    tx.commit().await?;

    Ok(Json(Top4Response { top4: load_top4(&state.db, user.id).await?, joined_communities: joined }))
}

fn validate(slots: &[Slot]) -> AppResult<()> {
    if slots.len() > 4 {
        return Err(AppError::bad("TOP4_FULL", "You can pick up to 4 games"));
    }
    let mut positions = HashSet::new();
    let mut games = HashSet::new();
    for s in slots {
        if !(1..=4).contains(&s.position) {
            return Err(AppError::bad("INVALID_POSITION", "Positions go from 1 to 4"));
        }
        if !positions.insert(s.position) {
            return Err(AppError::bad("DUPLICATE_POSITION", "Each position can hold only one game"));
        }
        if !games.insert(s.game_id) {
            return Err(AppError::bad("DUPLICATE_GAME", "A game can only be in your Top 4 once"));
        }
    }
    Ok(())
}

async fn load_top4(db: &sqlx::PgPool, user_id: Uuid) -> AppResult<Vec<TopGame>> {
    Ok(sqlx::query_as::<_, TopGame>(
        "SELECT t.position, g.id AS game_id, g.title, g.slug, g.cover_url
         FROM top_games t JOIN games g ON g.id = t.game_id
         WHERE t.user_id = $1 ORDER BY t.position",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(position: i16, n: u128) -> Slot {
        Slot { position, game_id: Uuid::from_u128(n) }
    }

    #[test]
    fn accepts_up_to_four_distinct_games() {
        assert!(validate(&[slot(1, 1), slot(2, 2), slot(3, 3), slot(4, 4)]).is_ok());
        assert!(validate(&[]).is_ok());
    }

    #[test]
    fn rejects_bad_top4s() {
        assert!(validate(&[slot(1, 1), slot(2, 2), slot(3, 3), slot(4, 4), slot(4, 5)]).is_err());
        assert!(validate(&[slot(1, 1), slot(1, 2)]).is_err());
        assert!(validate(&[slot(1, 1), slot(2, 1)]).is_err());
        assert!(validate(&[slot(5, 1)]).is_err());
    }
}
