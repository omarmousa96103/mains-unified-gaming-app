//! What Home shows when it would otherwise be empty: communities to join and players to follow.
//!
//! Players under 18 are never suggested to anyone. They also get no suggested players themselves,
//! because that would point them at adults they don't know: they see communities only.

use axum::{extract::State, Json};
use serde::Serialize;

use crate::{auth::CurrentUser, error::AppResult, AppState};

#[derive(Serialize, sqlx::FromRow)]
pub struct Community {
    slug: String,
    title: String,
    cover_url: Option<String>,
    member_count: i32,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Player {
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    /// Games in both your Top 4s.
    mains: Vec<String>,
    /// Communities you're both in.
    communities: i64,
}

#[derive(Serialize)]
pub struct Suggestions {
    communities: Vec<Community>,
    players: Vec<Player>,
}

/// GET /me/suggestions
pub async fn mine(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Suggestions>> {
    // The biggest communities first, then popular games: a community starts when its first member joins.
    let communities = sqlx::query_as(
        "SELECT g.slug, g.title, g.cover_url, COALESCE(c.member_count, 0) AS member_count
         FROM games g LEFT JOIN communities c ON c.game_id = g.id
         WHERE NOT EXISTS (SELECT 1 FROM community_members m WHERE m.community_id = c.id AND m.user_id = $1)
           AND NOT EXISTS (SELECT 1 FROM community_bans b WHERE b.community_id = c.id AND b.user_id = $1 AND (b.until IS NULL OR b.until > now()))
         ORDER BY COALESCE(c.member_count, 0) DESC, g.total_rating_count DESC, g.title LIMIT 4",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;

    // Players with the same mains first, then the ones who share communities, then the most followed.
    // Someone who keeps their activity to friends or to themselves isn't put forward to strangers.
    let players = sqlx::query_as(
        "SELECT u.username, u.display_name, u.avatar_url, s.mains, s.communities
         FROM users me
         JOIN users u ON u.id <> me.id
         CROSS JOIN LATERAL (
            SELECT ARRAY(SELECT g.title FROM top_games a JOIN top_games b ON b.game_id = a.game_id AND b.user_id = me.id
                         JOIN games g ON g.id = a.game_id WHERE a.user_id = u.id ORDER BY b.position) AS mains,
                   (SELECT count(*) FROM community_members a JOIN community_members b ON b.community_id = a.community_id AND b.user_id = me.id
                    WHERE a.user_id = u.id) AS communities,
                   (SELECT count(*) FROM follows f WHERE f.followee_id = u.id) AS followers) s
         WHERE me.id = $1
           AND me.birth_date <= current_date - interval '18 years'
           AND u.birth_date <= current_date - interval '18 years'
           AND u.activity_visibility IN ('everyone', 'followers')
           AND u.onboarding_completed_at IS NOT NULL
           AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM follows f WHERE f.follower_id = me.id AND f.followee_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = u.id AND b.blocked_id = me.id) OR (b.blocker_id = me.id AND b.blocked_id = u.id))
         ORDER BY cardinality(s.mains) DESC, s.communities DESC, s.followers DESC, u.created_at DESC LIMIT 5",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(Suggestions { communities, players }))
}
