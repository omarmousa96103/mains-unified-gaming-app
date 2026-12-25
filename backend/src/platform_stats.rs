//! Saving verified stats from any platform (shared by PlayStation and Xbox; Steam has its own copy).
//!
//! Lifetime totals go to platform_game_stats; the difference since the last sync becomes a play
//! session (used by monthly ladders). Impossible jumps (more playtime than time passed) are
//! flagged as suspicious and never count on ladders.

use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

pub struct Stat {
    pub game_id: Uuid,
    pub minutes: Option<i32>,
    pub trophies: Option<(i32, i32)>,
    pub last_played: Option<OffsetDateTime>,
}

/// Turns names into a comparable form: "Marvel's Spider-Man 2™" -> "marvelsspiderman2".
pub fn normalize(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>()
        .replace("trademark", "")
}

/// Finds our game for a platform title: first by store id, then by exact (normalized) name.
pub async fn match_game(db: &PgPool, platform: &str, store_id: Option<&str>, name: &str) -> Result<Option<Uuid>, sqlx::Error> {
    if let Some(id) = store_id {
        let row: Option<(Uuid,)> = sqlx::query_as("SELECT game_id FROM game_platform_ids WHERE platform = $1 AND external_game_id = $2")
            .bind(platform)
            .bind(id)
            .fetch_optional(db)
            .await?;
        if let Some((g,)) = row {
            return Ok(Some(g));
        }
    }
    let key = normalize(name);
    if key.len() < 3 {
        return Ok(None);
    }
    // Prefer the most popular game with that exact name (remasters often share names).
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM games WHERE regexp_replace(lower(title), '[^a-z0-9]', '', 'g') = $1
         ORDER BY total_rating_count DESC NULLS LAST LIMIT 1",
    )
    .bind(key)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| r.0))
}

pub fn is_suspicious(added_minutes: i32, since_last_sync_minutes: Option<i64>) -> bool {
    match since_last_sync_minutes {
        Some(elapsed) => added_minutes as i64 > elapsed + 15,
        None => false,
    }
}

pub async fn record(db: &PgPool, account_id: Uuid, user_id: Uuid, platform: &str, elapsed: Option<i64>, s: &Stat) -> Result<bool, sqlx::Error> {
    let previous: Option<(i32,)> = sqlx::query_as("SELECT minutes_played FROM platform_game_stats WHERE user_id = $1 AND game_id = $2 AND platform = $3")
        .bind(user_id)
        .bind(s.game_id)
        .bind(platform)
        .fetch_optional(db)
        .await?;
    let added = s.minutes.map(|m| m - previous.map(|p| p.0).unwrap_or(0)).unwrap_or(0);
    if added <= 0 && s.trophies.is_none() && previous.is_some() {
        return Ok(false);
    }
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO platform_game_stats (user_id, game_id, platform, minutes_played, trophies_earned, trophies_total, last_played_at, updated_at)
         VALUES ($1, $2, $3, COALESCE($4, 0), COALESCE($5, 0), COALESCE($6, 0), $7, now())
         ON CONFLICT (user_id, game_id, platform) DO UPDATE SET
           minutes_played = COALESCE($4, platform_game_stats.minutes_played),
           trophies_earned = COALESCE($5, platform_game_stats.trophies_earned),
           trophies_total = COALESCE($6, platform_game_stats.trophies_total),
           last_played_at = COALESCE(EXCLUDED.last_played_at, platform_game_stats.last_played_at),
           updated_at = now()",
    )
    .bind(user_id)
    .bind(s.game_id)
    .bind(platform)
    .bind(s.minutes)
    .bind(s.trophies.map(|t| t.0))
    .bind(s.trophies.map(|t| t.1))
    .bind(s.last_played)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO stat_snapshots (platform_account_id, game_id, minutes_played, trophies_earned) VALUES ($1, $2, $3, $4)")
        .bind(account_id)
        .bind(s.game_id)
        .bind(s.minutes.unwrap_or(0))
        .bind(s.trophies.map(|t| t.0).unwrap_or(0))
        .execute(&mut *tx)
        .await?;
    if added > 0 && previous.is_some() {
        sqlx::query(
            "INSERT INTO play_sessions (user_id, game_id, platform, minutes, ended_at, suspicious) VALUES ($1, $2, $3, $4, COALESCE($5, now()), $6)",
        )
        .bind(user_id)
        .bind(s.game_id)
        .bind(platform)
        .bind(added)
        .bind(s.last_played)
        .bind(is_suspicious(added, elapsed))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalizes_titles() {
        assert_eq!(normalize("Marvel's Spider-Man 2™"), "marvelsspiderman2");
        assert_eq!(normalize("ELDEN RING"), "eldenring");
        assert_eq!(normalize("Grand Theft Auto V"), "grandtheftautov");
    }
}
