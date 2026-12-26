//! Game logs and reviews (like Letterboxd).
//!
//! - Log a game when you finish (or drop) it: first playthrough or replay, platform,
//!   optional rating (half stars, stored 1–10), optional review, date finished.
//! - The same game can be logged many times (every replay is its own entry).
//! - Reviews marked as spoilers are sent with `spoilers: true`; the website hides them
//!   behind a "Show review" button. Reviews are spoiler-free by default.
//! - Verified hours from linked platforms are shown next to the log when available.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, Date, OffsetDateTime};
use uuid::Uuid;

use crate::{
    auth::{CurrentUser, MaybeUser},
    error::{AppError, AppResult},
    routes::posts::Author,
    AppState,
};

time::serde::format_description!(ymd, Date, "[year]-[month]-[day]");

const PLATFORMS: [&str; 6] = ["psn", "xbox", "steam", "switch", "mobile", "other"];

#[derive(Deserialize)]
pub struct LogBody {
    pub playthrough: String,
    pub status: Option<String>,
    pub platform: Option<String>,
    pub rating: Option<i16>,
    pub review: Option<String>,
    #[serde(default)]
    pub spoilers: bool,
    #[serde(default, with = "ymd::option")]
    pub finished_on: Option<Date>,
}

fn validate(b: &LogBody) -> AppResult<()> {
    if !["first", "replay"].contains(&b.playthrough.as_str()) {
        return Err(AppError::bad("INVALID_PLAYTHROUGH", "Choose first playthrough or replay"));
    }
    if let Some(s) = &b.status {
        if !["completed", "dropped"].contains(&s.as_str()) {
            return Err(AppError::bad("INVALID_STATUS", "Unknown status"));
        }
    }
    if let Some(p) = &b.platform {
        if !PLATFORMS.contains(&p.as_str()) {
            return Err(AppError::bad("INVALID_PLATFORM", "Unknown platform"));
        }
    }
    if let Some(r) = b.rating {
        if !(1..=10).contains(&r) {
            return Err(AppError::bad("INVALID_RATING", "Ratings are ½ to 5 stars"));
        }
    }
    if b.review.as_deref().is_some_and(|r| r.chars().count() > 5000) {
        return Err(AppError::bad("REVIEW_TOO_LONG", "Reviews are up to 5,000 characters"));
    }
    if let Some(d) = b.finished_on {
        let today = OffsetDateTime::now_utc().date();
        if d > today.next_day().unwrap_or(today) || d.year() < 1970 {
            return Err(AppError::bad("INVALID_DATE", "Pick a real date, not in the future"));
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct LogView {
    pub id: Uuid,
    pub author: Author,
    pub game: GameRef,
    pub playthrough: String,
    pub status: String,
    pub platform: Option<String>,
    pub rating: Option<i16>,
    pub review: Option<String>,
    pub spoilers: bool,
    #[serde(with = "ymd")]
    pub finished_on: Date,
    pub like_count: i32,
    pub liked_by_me: bool,
    pub mine: bool,
    /// Verified playtime on that platform from linked accounts, if any.
    pub verified_minutes: Option<i32>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct GameRef {
    pub slug: String,
    pub title: String,
    pub cover_url: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    game_slug: String,
    game_title: String,
    cover_url: Option<String>,
    playthrough: String,
    status: String,
    platform: Option<String>,
    rating: Option<i16>,
    review: Option<String>,
    spoilers: bool,
    finished_on: Date,
    like_count: i32,
    liked_by_me: bool,
    mine: bool,
    verified_minutes: Option<i32>,
    created_at: OffsetDateTime,
}

impl From<Row> for LogView {
    fn from(r: Row) -> Self {
        LogView {
            id: r.id,
            author: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
            game: GameRef { slug: r.game_slug, title: r.game_title, cover_url: r.cover_url },
            playthrough: r.playthrough,
            status: r.status,
            platform: r.platform,
            rating: r.rating,
            review: r.review,
            spoilers: r.spoilers,
            finished_on: r.finished_on,
            like_count: r.like_count,
            liked_by_me: r.liked_by_me,
            mine: r.mine,
            verified_minutes: r.verified_minutes,
            created_at: r.created_at.format(&Rfc3339).unwrap_or_default(),
        }
    }
}

/// Shared SELECT. $1 = viewer (nil for visitors).
const SELECT: &str = "
    SELECT l.id, u.username, u.display_name, u.avatar_url, g.slug AS game_slug, g.title AS game_title, g.cover_url,
           l.playthrough, l.status, l.platform, l.rating, l.review, l.spoilers, l.finished_on, l.like_count,
           EXISTS (SELECT 1 FROM game_log_likes k WHERE k.log_id = l.id AND k.user_id = $1) AS liked_by_me,
           (l.user_id = $1) AS mine,
           (SELECT s.minutes_played FROM platform_game_stats s
             WHERE s.user_id = l.user_id AND s.game_id = l.game_id AND s.platform = l.platform AND s.minutes_played > 0) AS verified_minutes,
           l.created_at
    FROM game_logs l JOIN users u ON u.id = l.user_id JOIN games g ON g.id = l.game_id
    WHERE l.deleted_at IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
      AND NOT hidden_from($1, l.user_id, NULL)";

async fn one(state: &AppState, viewer: Uuid, id: Uuid) -> AppResult<LogView> {
    let row = sqlx::query_as::<_, Row>(&format!("{SELECT} AND l.id = $2"))
        .bind(viewer)
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Log not found"))?;
    Ok(row.into())
}

fn clean_review(r: Option<String>) -> Option<String> {
    r.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// POST /games/{slug}/logs
pub async fn create(State(state): State<AppState>, user: CurrentUser, Path(slug): Path<String>, Json(b): Json<LogBody>) -> AppResult<Json<LogView>> {
    validate(&b)?;
    let (game_id,): (Uuid,) = sqlx::query_as("SELECT id FROM games WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;
    let (today,): (i64,) = sqlx::query_as("SELECT count(*) FROM game_logs WHERE user_id = $1 AND created_at > now() - interval '1 day'")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if today >= 50 {
        return Err(AppError::bad("SLOW_DOWN", "That's a lot of logs for one day. Try again tomorrow."));
    }
    let review = clean_review(b.review);
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO game_logs (user_id, game_id, playthrough, status, platform, rating, review, spoilers, finished_on)
         VALUES ($1, $2, $3, COALESCE($4, 'completed'), $5, $6, $7, $8 AND $7 IS NOT NULL, COALESCE($9, current_date))
         RETURNING id",
    )
    .bind(user.id)
    .bind(game_id)
    .bind(&b.playthrough)
    .bind(&b.status)
    .bind(&b.platform)
    .bind(b.rating)
    .bind(&review)
    .bind(b.spoilers)
    .bind(b.finished_on)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(one(&state, user.id, id).await?))
}

/// PATCH /logs/{id} (your own logs only; send every field)
pub async fn update(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>, Json(b): Json<LogBody>) -> AppResult<Json<LogView>> {
    validate(&b)?;
    let review = clean_review(b.review);
    let changed = sqlx::query(
        "UPDATE game_logs SET playthrough = $3, status = COALESCE($4, status), platform = $5, rating = $6, review = $7,
                              spoilers = $8 AND $7 IS NOT NULL, finished_on = COALESCE($9, finished_on), updated_at = now()
         WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .bind(&b.playthrough)
    .bind(&b.status)
    .bind(&b.platform)
    .bind(b.rating)
    .bind(&review)
    .bind(b.spoilers)
    .bind(b.finished_on)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(AppError::NotFound("Log not found"));
    }
    Ok(Json(one(&state, user.id, id).await?))
}

/// DELETE /logs/{id}: the author, or the site admin.
pub async fn delete(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let changed = sqlx::query(
        "UPDATE game_logs SET deleted_at = now()
         WHERE id = $1 AND deleted_at IS NULL AND (user_id = $2 OR (SELECT is_admin FROM users WHERE id = $2))",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(AppError::NotFound("Log not found"));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ListParams {
    /// recent (default) or popular
    pub sort: Option<String>,
    /// Page through older entries.
    pub before: Option<String>,
}

#[derive(Serialize)]
pub struct ReviewsPage {
    pub items: Vec<LogView>,
    pub next_cursor: Option<String>,
    /// Ratings summary for the game: count per half-star (index 0 = ½ star … 9 = 5 stars).
    pub histogram: [i64; 10],
    pub average: Option<f64>,
    pub ratings: i64,
    pub logs: i64,
    pub my_logs: Vec<LogView>,
}

/// GET /games/{slug}/reviews: written reviews plus the game's rating summary.
pub async fn game_reviews(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
    Query(p): Query<ListParams>,
) -> AppResult<Json<ReviewsPage>> {
    let viewer = viewer.map(|v| v.id).unwrap_or(Uuid::nil());
    let (game_id,): (Uuid,) = sqlx::query_as("SELECT id FROM games WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;
    let before = match &p.before {
        Some(c) => Some(OffsetDateTime::parse(c, &Rfc3339).map_err(|_| AppError::bad("INVALID_CURSOR", "Bad cursor"))?),
        None => None,
    };
    let popular = p.sort.as_deref() == Some("popular");
    let order = if popular { "l.like_count DESC, l.created_at DESC" } else { "l.created_at DESC" };
    let rows = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} AND l.game_id = $2 AND l.review IS NOT NULL AND ($3::timestamptz IS NULL OR l.created_at < $3)
         ORDER BY {order} LIMIT 20"
    ))
    .bind(viewer)
    .bind(game_id)
    .bind(if popular { None } else { before })
    .fetch_all(&state.db)
    .await?;
    let next_cursor = if rows.len() == 20 && !popular { rows.last().map(|r| r.created_at.format(&Rfc3339).unwrap_or_default()) } else { None };

    let counts: Vec<(i16, i64)> = sqlx::query_as(
        "SELECT l.rating, count(*) FROM game_logs l JOIN users u ON u.id = l.user_id
         WHERE l.game_id = $1 AND l.deleted_at IS NULL AND l.rating IS NOT NULL AND u.banned_at IS NULL
         GROUP BY l.rating",
    )
    .bind(game_id)
    .fetch_all(&state.db)
    .await?;
    let mut histogram = [0i64; 10];
    for (r, n) in counts {
        histogram[(r - 1) as usize] = n;
    }
    let ratings: i64 = histogram.iter().sum();
    let average = (ratings > 0).then(|| histogram.iter().enumerate().map(|(i, n)| (i as f64 + 1.0) * *n as f64).sum::<f64>() / ratings as f64 / 2.0);
    let (logs,): (i64,) = sqlx::query_as("SELECT count(*) FROM game_logs WHERE game_id = $1 AND deleted_at IS NULL")
        .bind(game_id)
        .fetch_one(&state.db)
        .await?;
    let my_logs = sqlx::query_as::<_, Row>(&format!("{SELECT} AND l.game_id = $2 AND l.user_id = $1 ORDER BY l.finished_on DESC, l.created_at DESC"))
        .bind(viewer)
        .bind(game_id)
        .fetch_all(&state.db)
        .await?;

    Ok(Json(ReviewsPage {
        items: rows.into_iter().map(LogView::from).collect(),
        next_cursor,
        histogram,
        average: average.map(|a| (a * 100.0).round() / 100.0),
        ratings,
        logs,
        my_logs: my_logs.into_iter().map(LogView::from).collect(),
    }))
}

#[derive(Serialize)]
pub struct Diary {
    pub items: Vec<LogView>,
    pub next_cursor: Option<String>,
    pub total: i64,
    pub this_year: i64,
}

/// GET /users/{username}/logs: a player's diary, newest first.
pub async fn diary(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(username): Path<String>,
    Query(p): Query<ListParams>,
) -> AppResult<Json<Diary>> {
    let viewer = viewer.map(|v| v.id).unwrap_or(Uuid::nil());
    let (user_id,): (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE username = lower($1) AND banned_at IS NULL AND deletion_requested_at IS NULL")
        .bind(username.trim_start_matches('@'))
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("User not found"))?;
    let before = match &p.before {
        Some(c) => Some(OffsetDateTime::parse(c, &Rfc3339).map_err(|_| AppError::bad("INVALID_CURSOR", "Bad cursor"))?),
        None => None,
    };
    let rows = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} AND l.user_id = $2 AND ($3::timestamptz IS NULL OR l.created_at < $3)
           -- What an under-18 plays, and when, is for their friends. Reviews they published are public.
           AND (l.review IS NOT NULL OR u.birth_date <= current_date - interval '18 years' OR can_see_activity($1, u.id))
         ORDER BY l.created_at DESC LIMIT 30"
    ))
    .bind(viewer)
    .bind(user_id)
    .bind(before)
    .fetch_all(&state.db)
    .await?;
    let next_cursor = if rows.len() == 30 { rows.last().map(|r| r.created_at.format(&Rfc3339).unwrap_or_default()) } else { None };
    let (total, this_year): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE date_part('year', finished_on) = date_part('year', current_date))
         FROM game_logs WHERE user_id = $1 AND deleted_at IS NULL AND status = 'completed'",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Diary { items: rows.into_iter().map(LogView::from).collect(), next_cursor, total, this_year }))
}

/// POST /logs/{id}/like
pub async fn like(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let added = sqlx::query(
        "INSERT INTO game_log_likes (log_id, user_id) SELECT id, $2 FROM game_logs WHERE id = $1 AND deleted_at IS NULL AND NOT hidden_from($2, user_id, NULL) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if added == 1 {
        let (author,): (Uuid,) = sqlx::query_as("UPDATE game_logs SET like_count = like_count + 1 WHERE id = $1 RETURNING user_id")
            .bind(id)
            .fetch_one(&state.db)
            .await?;
        if author != user.id {
            sqlx::query(
                "INSERT INTO notifications (user_id, kind, actor_id, log_id, data)
                 SELECT $1, 'review_like', $2, $3, jsonb_build_object('game_slug', g.slug, 'game_title', g.title)
                 FROM game_logs l JOIN games g ON g.id = l.game_id
                 WHERE l.id = $3 AND NOT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2)",
            )
            .bind(author)
            .bind(user.id)
            .bind(id)
            .execute(&state.db)
            .await?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /logs/{id}/like
pub async fn unlike(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let removed = sqlx::query("DELETE FROM game_log_likes WHERE log_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if removed == 1 {
        sqlx::query("UPDATE game_logs SET like_count = GREATEST(like_count - 1, 0) WHERE id = $1").bind(id).execute(&state.db).await?;
        sqlx::query("DELETE FROM notifications WHERE kind = 'review_like' AND actor_id = $1 AND log_id = $2 AND read_at IS NULL")
            .bind(user.id)
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(playthrough: &str, rating: Option<i16>) -> LogBody {
        LogBody { playthrough: playthrough.into(), status: None, platform: Some("steam".into()), rating, review: None, spoilers: false, finished_on: None }
    }

    #[test]
    fn validates_logs() {
        assert!(validate(&body("first", Some(9))).is_ok());
        assert!(validate(&body("replay", None)).is_ok());
        assert!(validate(&body("second", None)).is_err());
        assert!(validate(&body("first", Some(0))).is_err());
        assert!(validate(&body("first", Some(11))).is_err());
        let mut b = body("first", None);
        b.finished_on = Some(time::macros::date!(2999 - 01 - 01));
        assert!(validate(&b).is_err());
    }
}
