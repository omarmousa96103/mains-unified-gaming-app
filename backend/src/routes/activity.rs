//! Friends' activity for the home page: recent gaming sessions, what people played most
//! this week, and games they just completed (all trophies/achievements).
//!
//! Only shows players you follow, and only if their "who can see your activity" setting
//! allows it: everyone / followers / friends (they follow you back) / nobody.
//! Data comes from linked platforms (verified), never from what players type.

use axum::{extract::State, Json};
use serde::Serialize;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{auth::CurrentUser, error::AppResult, routes::posts::Author, AppState};

/// Followed players whose activity the viewer ($1) may see.
const VISIBLE: &str = "
    SELECT u.id FROM follows f JOIN users u ON u.id = f.followee_id
    WHERE f.follower_id = $1 AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
      AND NOT EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = u.id AND b.blocked_id = $1)
                                               OR (b.blocker_id = $1 AND b.blocked_id = u.id))
      AND (
        -- Players under 18: friends only, whatever the setting says.
        (u.birth_date > current_date - interval '18 years' AND u.activity_visibility <> 'nobody'
         AND EXISTS (SELECT 1 FROM follows back WHERE back.follower_id = u.id AND back.followee_id = $1))
        OR (u.birth_date <= current_date - interval '18 years'
            AND (u.activity_visibility IN ('everyone', 'followers')
                 OR (u.activity_visibility = 'friends'
                     AND EXISTS (SELECT 1 FROM follows back WHERE back.follower_id = u.id AND back.followee_id = $1)))))";

#[derive(Serialize)]
pub struct GameRef {
    pub slug: String,
    pub title: String,
    pub cover_url: Option<String>,
}

#[derive(Serialize)]
pub struct Session {
    pub player: Author,
    pub game: GameRef,
    pub platform: String,
    pub minutes: i32,
    pub ended_at: String,
}

#[derive(Serialize)]
pub struct WeeklyPlayer {
    pub player: Author,
    pub game: GameRef,
    pub minutes: i64,
}

#[derive(Serialize)]
pub struct WeeklyGame {
    pub game: GameRef,
    pub minutes: i64,
    pub players: i64,
}

#[derive(Serialize)]
pub struct Completion {
    pub player: Author,
    pub game: GameRef,
    pub platform: String,
    pub trophies: i32,
    pub at: String,
}

#[derive(Serialize)]
pub struct Activity {
    pub sessions: Vec<Session>,
    /// Each player's most played game in the last 7 days.
    pub weekly_players: Vec<WeeklyPlayer>,
    /// The game your people played most in the last 7 days.
    pub top_game: Option<WeeklyGame>,
    pub completions: Vec<Completion>,
}

fn ts(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

type Row = (String, String, Option<String>, String, String, Option<String>);

fn split(r: Row) -> (Author, GameRef) {
    (
        Author { username: r.0, display_name: r.1, avatar_url: r.2 },
        GameRef { slug: r.3, title: r.4, cover_url: r.5 },
    )
}

/// GET /activity
pub async fn activity(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Activity>> {
    let sessions: Vec<(String, String, Option<String>, String, String, Option<String>, String, i32, OffsetDateTime)> = sqlx::query_as(&format!(
        "SELECT u.username, u.display_name, u.avatar_url, g.slug, g.title, g.cover_url, s.platform, s.minutes, s.ended_at
         FROM play_sessions s JOIN users u ON u.id = s.user_id JOIN games g ON g.id = s.game_id
         WHERE s.user_id IN ({VISIBLE}) AND s.ended_at > now() - interval '7 days' AND NOT s.suspicious
         ORDER BY s.ended_at DESC LIMIT 15"
    ))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;

    let weekly: Vec<(String, String, Option<String>, String, String, Option<String>, i64)> = sqlx::query_as(&format!(
        "SELECT DISTINCT ON (t.user_id) u.username, u.display_name, u.avatar_url, g.slug, g.title, g.cover_url, t.minutes
         FROM (SELECT user_id, game_id, SUM(minutes)::bigint AS minutes FROM play_sessions
               WHERE user_id IN ({VISIBLE}) AND ended_at > now() - interval '7 days' AND NOT suspicious
               GROUP BY user_id, game_id) t
         JOIN users u ON u.id = t.user_id JOIN games g ON g.id = t.game_id
         ORDER BY t.user_id, t.minutes DESC"
    ))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let mut weekly_players: Vec<WeeklyPlayer> = weekly
        .into_iter()
        .map(|r| {
            let (player, game) = split((r.0, r.1, r.2, r.3, r.4, r.5));
            WeeklyPlayer { player, game, minutes: r.6 }
        })
        .collect();
    weekly_players.sort_by(|a, b| b.minutes.cmp(&a.minutes));
    weekly_players.truncate(10);

    let top: Option<(String, String, Option<String>, i64, i64)> = sqlx::query_as(&format!(
        "SELECT g.slug, g.title, g.cover_url, SUM(s.minutes)::bigint, count(DISTINCT s.user_id)
         FROM play_sessions s JOIN games g ON g.id = s.game_id
         WHERE s.user_id IN ({VISIBLE}) AND s.ended_at > now() - interval '7 days' AND NOT s.suspicious
         GROUP BY g.id ORDER BY 4 DESC LIMIT 1"
    ))
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?;

    let completions: Vec<(String, String, Option<String>, String, String, Option<String>, String, i32, OffsetDateTime)> = sqlx::query_as(&format!(
        "SELECT u.username, u.display_name, u.avatar_url, g.slug, g.title, g.cover_url, p.platform, p.trophies_total, p.updated_at
         FROM platform_game_stats p JOIN users u ON u.id = p.user_id JOIN games g ON g.id = p.game_id
         WHERE p.user_id IN ({VISIBLE}) AND p.trophies_total > 0 AND p.trophies_earned >= p.trophies_total
           AND p.updated_at > now() - interval '14 days'
         ORDER BY p.updated_at DESC LIMIT 5"
    ))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(Activity {
        sessions: sessions
            .into_iter()
            .map(|r| {
                let (player, game) = split((r.0, r.1, r.2, r.3, r.4, r.5));
                Session { player, game, platform: r.6, minutes: r.7, ended_at: ts(r.8) }
            })
            .collect(),
        weekly_players,
        top_game: top.map(|t| WeeklyGame { game: GameRef { slug: t.0, title: t.1, cover_url: t.2 }, minutes: t.3, players: t.4 }),
        completions: completions
            .into_iter()
            .map(|r| {
                let (player, game) = split((r.0, r.1, r.2, r.3, r.4, r.5));
                Completion { player, game, platform: r.6, trophies: r.7, at: ts(r.8) }
            })
            .collect(),
    }))
}
