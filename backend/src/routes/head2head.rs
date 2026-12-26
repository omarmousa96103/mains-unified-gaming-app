//! Head 2 Head: compare yourself with another player, overall or on one game you both played.
//!
//! You only ever compare yourself, and only with someone whose activity you may see (`can_see_activity`,
//! so friends only for under-18s). The refusal is the same whatever the reason, so it gives nothing away.
//! Hours and trophies come from linked accounts. A player without them has `null` there, not zero, and
//! that round isn't scored.

use axum::{
    extract::{Path, State},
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
pub struct Card {
    #[serde(skip)]
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct GameRef {
    #[serde(skip)]
    id: Uuid,
    slug: String,
    title: String,
    cover_url: Option<String>,
}

/// One line of the comparison. The higher number wins.
#[derive(Serialize)]
pub struct Round {
    key: &'static str,
    mine: Option<i64>,
    theirs: Option<i64>,
    /// "me", "them", "tie", or null when one side has no number.
    winner: Option<&'static str>,
}

#[derive(Serialize)]
pub struct Score {
    me: usize,
    them: usize,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SharedGame {
    slug: String,
    title: String,
    cover_url: Option<String>,
    my_minutes: Option<i64>,
    their_minutes: Option<i64>,
}

#[derive(Serialize)]
pub struct Head2Head {
    me: Card,
    them: Card,
    /// Set when this compares one game.
    game: Option<GameRef>,
    rounds: Vec<Round>,
    score: Score,
    /// Games you both played, most played first (only on the overall comparison).
    shared: Vec<SharedGame>,
}

#[derive(sqlx::FromRow)]
struct Numbers {
    minutes: Option<i64>,
    month_minutes: Option<i64>,
    trophies: Option<i64>,
    progress: Option<i64>,
    games: i64,
    finished: i64,
    reviews: i64,
}

/// Everything about one player ($1), on one game or on all of them ($2 null).
async fn numbers(state: &AppState, user: Uuid, game: Option<Uuid>) -> Result<Numbers, sqlx::Error> {
    sqlx::query_as(
        "WITH stats AS (SELECT * FROM platform_game_stats WHERE user_id = $1 AND ($2::uuid IS NULL OR game_id = $2)),
              logs AS (SELECT * FROM game_logs WHERE user_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR game_id = $2)),
              known AS (SELECT EXISTS (SELECT 1 FROM stats)
                            OR ($2::uuid IS NULL AND EXISTS (SELECT 1 FROM platform_accounts WHERE user_id = $1)) AS yes)
         SELECT CASE WHEN known.yes THEN (SELECT COALESCE(sum(minutes_played), 0)::bigint FROM stats) END AS minutes,
                CASE WHEN known.yes THEN (SELECT COALESCE(sum(minutes), 0)::bigint FROM play_sessions
                    WHERE user_id = $1 AND ($2::uuid IS NULL OR game_id = $2) AND NOT suspicious
                      AND ended_at >= date_trunc('month', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC') END AS month_minutes,
                CASE WHEN known.yes THEN (SELECT COALESCE(sum(trophies_earned), 0)::bigint FROM stats) END AS trophies,
                -- A game on two platforms has two trophy lists: the best one counts.
                (SELECT max(trophies_earned::bigint * 100 / trophies_total) FROM stats WHERE trophies_total > 0) AS progress,
                (SELECT count(*) FROM (SELECT game_id FROM logs UNION SELECT game_id FROM stats WHERE minutes_played > 0) g) AS games,
                (SELECT CASE WHEN $2::uuid IS NULL THEN count(DISTINCT game_id) ELSE count(*) END FROM logs WHERE status = 'completed') AS finished,
                (SELECT count(*) FROM logs WHERE review IS NOT NULL) AS reviews
         FROM known",
    )
    .bind(user)
    .bind(game)
    .fetch_one(&state.db)
    .await
}

fn round(key: &'static str, mine: Option<i64>, theirs: Option<i64>) -> Round {
    let winner = match (mine, theirs) {
        (Some(a), Some(b)) if a > b => Some("me"),
        (Some(a), Some(b)) if a < b => Some("them"),
        (Some(_), Some(_)) => Some("tie"),
        _ => None,
    };
    Round { key, mine, theirs, winner }
}

async fn card(state: &AppState, id: Uuid) -> Result<Card, sqlx::Error> {
    sqlx::query_as("SELECT id, username, display_name, avatar_url FROM users WHERE id = $1").bind(id).fetch_one(&state.db).await
}

async fn players(state: &AppState, me: Uuid, username: &str) -> AppResult<(Card, Card)> {
    let them: Card = sqlx::query_as(
        "SELECT id, username, display_name, avatar_url FROM users u
         WHERE username = lower($1) AND banned_at IS NULL AND deletion_requested_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = u.id AND blocked_id = $2)",
    )
    .bind(username.trim_start_matches('@'))
    .bind(me)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("User not found"))?;
    if them.id == me {
        return Err(AppError::bad("HEAD2HEAD_SELF", "Pick another player to go head 2 head with"));
    }
    let open: bool = sqlx::query_scalar("SELECT can_see_activity($1, $2)").bind(me).bind(them.id).fetch_one(&state.db).await?;
    if !open {
        return Err(AppError::bad("HEAD2HEAD_PRIVATE", "You can't compare with this player"));
    }
    Ok((card(state, me).await?, them))
}

fn answer(me: Card, them: Card, game: Option<GameRef>, rounds: Vec<Round>, shared: Vec<SharedGame>) -> Json<Head2Head> {
    let won = |who| rounds.iter().filter(|r| r.winner == Some(who)).count();
    let score = Score { me: won("me"), them: won("them") };
    Json(Head2Head { me, them, game, rounds, score, shared })
}

/// GET /users/{username}/head-2-head
pub async fn overall(State(state): State<AppState>, user: CurrentUser, Path(username): Path<String>) -> AppResult<Json<Head2Head>> {
    let (me, them) = players(&state, user.id, &username).await?;
    let (a, b) = (numbers(&state, me.id, None).await?, numbers(&state, them.id, None).await?);
    let rounds = vec![
        round("hours", a.minutes, b.minutes),
        round("month_hours", a.month_minutes, b.month_minutes),
        round("trophies", a.trophies, b.trophies),
        round("games", Some(a.games), Some(b.games)),
        round("finished", Some(a.finished), Some(b.finished)),
        round("reviews", Some(a.reviews), Some(b.reviews)),
    ];
    let shared = sqlx::query_as::<_, SharedGame>(
        "WITH played AS (
            SELECT p.user_id, p.game_id, (SELECT sum(minutes_played)::bigint FROM platform_game_stats s WHERE s.user_id = p.user_id AND s.game_id = p.game_id) AS minutes
            FROM (SELECT user_id, game_id FROM game_logs WHERE user_id IN ($1, $2) AND deleted_at IS NULL
                  UNION SELECT user_id, game_id FROM platform_game_stats WHERE user_id IN ($1, $2) AND minutes_played > 0) p)
         SELECT g.slug, g.title, g.cover_url, a.minutes AS my_minutes, b.minutes AS their_minutes
         FROM played a JOIN played b ON b.game_id = a.game_id AND b.user_id = $2 JOIN games g ON g.id = a.game_id
         WHERE a.user_id = $1
         ORDER BY COALESCE(a.minutes, 0) + COALESCE(b.minutes, 0) DESC, g.title LIMIT 100",
    )
    .bind(me.id)
    .bind(them.id)
    .fetch_all(&state.db)
    .await?;
    Ok(answer(me, them, None, rounds, shared))
}

/// GET /users/{username}/head-2-head/{slug}: only for a game both have played.
pub async fn on_game(State(state): State<AppState>, user: CurrentUser, Path((username, slug)): Path<(String, String)>) -> AppResult<Json<Head2Head>> {
    let (me, them) = players(&state, user.id, &username).await?;
    let game: GameRef = sqlx::query_as("SELECT id, slug, title, cover_url FROM games WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;
    let (a, b) = (numbers(&state, me.id, Some(game.id)).await?, numbers(&state, them.id, Some(game.id)).await?);
    if a.games == 0 || b.games == 0 {
        return Err(AppError::bad("HEAD2HEAD_NOT_SHARED", "You both need to have played this game"));
    }
    let rounds = vec![
        round("hours", a.minutes, b.minutes),
        round("month_hours", a.month_minutes, b.month_minutes),
        round("trophies", a.trophies, b.trophies),
        round("progress", a.progress, b.progress),
        round("times_finished", Some(a.finished), Some(b.finished)),
    ];
    Ok(answer(me, them, Some(game), rounds, vec![]))
}
