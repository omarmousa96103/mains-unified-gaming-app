//! Ladders: rank players on one game and one platform, by verified hours or trophies.
//!
//! - period=month: minutes from play sessions that ended this calendar month (UTC),
//!   skipping sessions flagged as suspicious. Everyone starts at zero on the 1st.
//! - period=all: lifetime verified totals.
//! Only stats from linked accounts count; hours typed in by hand never do.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, Date, Month, OffsetDateTime, Time};
use uuid::Uuid;

use crate::{
    auth::MaybeUser,
    error::{AppError, AppResult},
    AppState,
};

#[derive(Deserialize)]
pub struct LadderParams {
    pub platform: Option<String>,
    pub period: Option<String>,
    pub metric: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Entry {
    pub rank: i64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    /// Minutes (metric=hours) or trophies earned (metric=trophies).
    pub value: i64,
}

#[derive(Serialize)]
pub struct Ladder {
    pub game_title: String,
    pub game_slug: String,
    /// Platforms this game has ladders on.
    pub platforms: Vec<String>,
    pub platform: String,
    pub period: String,
    pub metric: String,
    /// When the monthly season ends (null for all-time).
    pub season_ends_at: Option<String>,
    pub entries: Vec<Entry>,
    /// The signed-in player's place, if they're on this ladder.
    pub me: Option<Entry>,
}

/// First moment of next month (UTC): when the current season ends.
pub fn season_end(now: OffsetDateTime) -> OffsetDateTime {
    let (y, m) = if now.month() == Month::December { (now.year() + 1, Month::January) } else { (now.year(), now.month().next()) };
    Date::from_calendar_date(y, m, 1).expect("valid date").with_time(Time::MIDNIGHT).assume_utc()
}

/// GET /ladders/{slug}?platform=psn|xbox|steam&period=month|all&metric=hours|trophies
pub async fn get_ladder(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
    Query(params): Query<LadderParams>,
) -> AppResult<Json<Ladder>> {
    let (game_id, title): (Uuid, String) = sqlx::query_as("SELECT id, title FROM games WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;
    let platforms: Vec<(String,)> =
        sqlx::query_as("SELECT platform FROM game_platforms WHERE game_id = $1 ORDER BY platform")
            .bind(game_id)
            .fetch_all(&state.db)
            .await?;
    let platforms: Vec<String> = platforms.into_iter().map(|(p,)| p).collect();

    let platform = match params.platform {
        Some(p) if platforms.contains(&p) => p,
        Some(_) => return Err(AppError::bad("NO_LADDER", "This game has no ladder on that platform")),
        None => platforms.first().cloned().ok_or(AppError::bad("NO_LADDER", "This game has no ladders yet"))?,
    };
    let period = match params.period.as_deref() {
        None | Some("month") => "month",
        Some("all") => "all",
        Some(_) => return Err(AppError::bad("INVALID_PERIOD", "Use month or all")),
    };
    let metric = match params.metric.as_deref() {
        None | Some("hours") => "hours",
        Some("trophies") => "trophies",
        Some(_) => return Err(AppError::bad("INVALID_METRIC", "Use hours or trophies")),
    };
    if metric == "trophies" && period == "month" {
        // Needs per-trophy unlock times; comes with full trophy import.
        return Err(AppError::bad("NOT_YET", "Monthly trophy ladders are coming soon; try all-time"));
    }

    let now = OffsetDateTime::now_utc();
    let month_start = Date::from_calendar_date(now.year(), now.month(), 1)
        .expect("valid date")
        .with_time(Time::MIDNIGHT)
        .assume_utc();

    let scores = match (period, metric) {
        ("month", _) => {
            "SELECT user_id, SUM(minutes)::bigint AS value FROM play_sessions
             WHERE game_id = $1 AND platform = $2 AND ended_at >= $3 AND NOT suspicious
             GROUP BY user_id"
        }
        (_, "hours") => {
            "SELECT user_id, minutes_played::bigint AS value FROM platform_game_stats
             WHERE game_id = $1 AND platform = $2 AND minutes_played > 0 AND $3::timestamptz IS NOT NULL"
        }
        _ => {
            "SELECT user_id, trophies_earned::bigint AS value FROM platform_game_stats
             WHERE game_id = $1 AND platform = $2 AND trophies_earned > 0 AND $3::timestamptz IS NOT NULL"
        }
    };
    // Ties share a rank (1, 2, 2, 4). Banned players and accounts being deleted are left out.
    let sql = format!(
        "WITH scores AS ({scores}),
         ranked AS (
           SELECT RANK() OVER (ORDER BY s.value DESC) AS rank, u.id AS user_id, u.username, u.display_name,
                  u.avatar_url, s.value
           FROM scores s JOIN users u ON u.id = s.user_id
           WHERE u.banned_at IS NULL AND u.deletion_requested_at IS NULL
         )
         SELECT rank, username, display_name, avatar_url, value, user_id FROM ranked"
    );
    let all = sqlx::query_as::<_, Entry>(&format!("{sql} ORDER BY rank, username LIMIT 100"))
        .bind(game_id)
        .bind(&platform)
        .bind(month_start)
        .fetch_all(&state.db)
        .await?;
    let me = match viewer {
        Some(v) => sqlx::query_as::<_, Entry>(&format!("{sql} WHERE user_id = $4"))
            .bind(game_id)
            .bind(&platform)
            .bind(month_start)
            .bind(v.id)
            .fetch_optional(&state.db)
            .await?,
        None => None,
    };

    Ok(Json(Ladder {
        game_title: title,
        game_slug: slug,
        platforms,
        platform,
        period: period.into(),
        metric: metric.into(),
        season_ends_at: (period == "month").then(|| season_end(now).format(&Rfc3339).unwrap_or_default()),
        entries: all,
        me,
    }))
}

#[cfg(test)]
mod tests {
    use super::season_end;
    use time::macros::datetime;

    #[test]
    fn seasons_end_on_the_first_of_next_month() {
        assert_eq!(season_end(datetime!(2026-12-25 18:00 UTC)), datetime!(2027-01-01 0:00 UTC));
        assert_eq!(season_end(datetime!(2027-02-03 1:00 UTC)), datetime!(2027-03-01 0:00 UTC));
    }
}
