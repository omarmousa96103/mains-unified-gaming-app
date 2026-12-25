//! Monthly ladder badges and the daily rank update.
//!
//! - On the 1st of each month (UTC) the top 3 of every monthly ladder (per game and platform)
//!   win gold, silver or bronze. Ties share a place, so a tie for first gives two golds.
//!   At least 1 hour of verified (non-suspicious) play is needed to win. Awards wait until
//!   6:00 UTC on the 1st, so the last hours of the month have time to sync.
//! - Once a day, players get one notification about their biggest ladder move in their
//!   Top 4 games ("You moved up 3 places on Elden Ring · PC, now #5").

use serde_json::json;
use sqlx::PgPool;
use time::{Date, Month, OffsetDateTime, Time};
use uuid::Uuid;

/// First day of the month before `now`.
pub fn previous_season(now: OffsetDateTime) -> Date {
    let (y, m) = if now.month() == Month::January { (now.year() - 1, Month::December) } else { (now.year(), now.month().previous()) };
    Date::from_calendar_date(y, m, 1).expect("valid date")
}

pub fn month_start(now: OffsetDateTime) -> Date {
    Date::from_calendar_date(now.year(), now.month(), 1).expect("valid date")
}

/// Awards one month's badges. Does nothing if that month was already awarded.
/// Returns how many badges were given.
pub async fn award_season(db: &PgPool, season: Date) -> Result<u64, sqlx::Error> {
    let start = season.with_time(Time::MIDNIGHT).assume_utc();
    let end = crate::routes::ladders::season_end(start);
    let mut tx = db.begin().await?;
    let fresh = sqlx::query("INSERT INTO awarded_seasons (season) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(season)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if fresh == 0 {
        return Ok(0);
    }
    let winners: Vec<(Uuid, Uuid, String, i32, i64)> = sqlx::query_as(
        "WITH totals AS (
           SELECT s.user_id, s.game_id, s.platform, SUM(s.minutes)::bigint AS minutes
           FROM play_sessions s JOIN users u ON u.id = s.user_id
           WHERE s.ended_at >= $1 AND s.ended_at < $2 AND NOT s.suspicious
             AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
           GROUP BY s.user_id, s.game_id, s.platform
           HAVING SUM(s.minutes) >= 60
         ), ranked AS (
           SELECT *, RANK() OVER (PARTITION BY game_id, platform ORDER BY minutes DESC)::int AS place FROM totals
         )
         SELECT user_id, game_id, platform, place, minutes FROM ranked WHERE place <= 3",
    )
    .bind(start)
    .bind(end)
    .fetch_all(&mut *tx)
    .await?;
    for (user, game, platform, place, minutes) in &winners {
        sqlx::query(
            "INSERT INTO ladder_badges (user_id, game_id, platform, season, place, minutes) VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT DO NOTHING",
        )
        .bind(user)
        .bind(game)
        .bind(platform)
        .bind(season)
        .bind(*place as i16)
        .bind(*minutes as i32)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO notifications (user_id, kind, data)
             SELECT $1, 'badge_won', jsonb_build_object('game_slug', g.slug, 'game_title', g.title, 'platform', $3::text,
                                                         'place', $4::int, 'season', $5::text)
             FROM games g WHERE g.id = $2",
        )
        .bind(user)
        .bind(game)
        .bind(platform)
        .bind(place)
        .bind(season.to_string())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(winners.len() as u64)
}

/// Saves today's monthly rank for every player in each of their Top 4 games, and sends one
/// notification per player about their biggest move since the last snapshot.
pub async fn daily_ranks(db: &PgPool) -> Result<u64, sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    let today = now.date();
    let start = month_start(now).with_time(Time::MIDNIGHT).assume_utc();
    let mut tx = db.begin().await?;
    // Ranks of everyone on every monthly ladder, kept only for players' Top 4 games.
    sqlx::query(
        "INSERT INTO ladder_rank_snapshots (user_id, game_id, platform, day, rank)
         SELECT user_id, game_id, platform, $2, rank FROM (
           SELECT s.user_id, s.game_id, s.platform,
                  RANK() OVER (PARTITION BY s.game_id, s.platform ORDER BY SUM(s.minutes) DESC)::int AS rank
           FROM play_sessions s JOIN users u ON u.id = s.user_id
           WHERE s.ended_at >= $1 AND NOT s.suspicious AND u.banned_at IS NULL
           GROUP BY s.user_id, s.game_id, s.platform
         ) r
         WHERE EXISTS (SELECT 1 FROM top_games t WHERE t.user_id = r.user_id AND t.game_id = r.game_id)
         ON CONFLICT (user_id, game_id, platform, day) DO UPDATE SET rank = EXCLUDED.rank",
    )
    .bind(start)
    .bind(today)
    .execute(&mut *tx)
    .await?;

    // Biggest move per player since their previous snapshot (only within the same month,
    // since ladders restart on the 1st).
    let moves: Vec<(Uuid, String, String, String, i32, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (t.user_id) t.user_id, g.slug, g.title, t.platform, p.rank AS before, t.rank AS now
         FROM ladder_rank_snapshots t
         JOIN LATERAL (SELECT rank FROM ladder_rank_snapshots p
                       WHERE p.user_id = t.user_id AND p.game_id = t.game_id AND p.platform = t.platform
                         AND p.day < t.day AND p.day >= $2
                       ORDER BY p.day DESC LIMIT 1) p ON true
         JOIN games g ON g.id = t.game_id
         JOIN users u ON u.id = t.user_id
         WHERE t.day = $1 AND p.rank <> t.rank AND u.notify_daily_rank
           AND NOT EXISTS (SELECT 1 FROM notifications n WHERE n.user_id = t.user_id AND n.kind = 'daily_rank'
                             AND n.created_at >= $1::date)
         ORDER BY t.user_id, abs(p.rank - t.rank) DESC",
    )
    .bind(today)
    .bind(month_start(now))
    .fetch_all(&mut *tx)
    .await?;
    for (user, slug, title, platform, before, now_rank) in &moves {
        sqlx::query("INSERT INTO notifications (user_id, kind, data) VALUES ($1, 'daily_rank', $2)")
            .bind(user)
            .bind(json!({ "game_slug": slug, "game_title": title, "platform": platform, "before": before, "now": now_rank }))
            .execute(&mut *tx)
            .await?;
    }
    // Keep about two months of snapshots.
    sqlx::query("DELETE FROM ladder_rank_snapshots WHERE day < $1::date - 62").bind(today).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(moves.len() as u64)
}

/// Background job: awards last month's badges as soon as a new month starts, and runs the
/// daily rank update once a day (after 17:00 UTC, early evening in Beirut).
pub async fn run(db: PgPool) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(15 * 60));
    let mut last_daily: Option<Date> = None;
    loop {
        tick.tick().await;
        let now = OffsetDateTime::now_utc();
        // Wait 6 hours into the new month so the last playtime of the old month has synced.
        if now - month_start(now).with_time(Time::MIDNIGHT).assume_utc() >= time::Duration::hours(6) {
            match award_season(&db, previous_season(now)).await {
                Ok(n) if n > 0 => tracing::info!("awarded {n} ladder badges for {}", previous_season(now)),
                Ok(_) => {}
                Err(e) => tracing::warn!("badge awards failed: {e}"),
            }
        }
        if now.hour() >= 17 && last_daily != Some(now.date()) {
            match daily_ranks(&db).await {
                Ok(n) => {
                    last_daily = Some(now.date());
                    tracing::info!("daily rank update: {n} notifications");
                }
                Err(e) => tracing::warn!("daily rank update failed: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    #[test]
    fn previous_season_wraps_the_year() {
        assert_eq!(previous_season(datetime!(2027-01-01 0:05 UTC)), date!(2026-12-01));
        assert_eq!(previous_season(datetime!(2026-12-25 12:00 UTC)), date!(2026-11-01));
    }
}
