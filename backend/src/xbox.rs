//! Xbox through OpenXBL (xbl.io), using Mains' own OpenXBL key.
//!
//! Linking: the player gives their gamertag, puts a short code in their Xbox bio, and we check
//! it's there (proves the account is theirs). Then we read their public achievements and, for
//! recently played games, minutes played. The free OpenXBL plan has a small hourly limit, so
//! syncs are spaced out and only recently played games ask for minutes.

use std::time::Duration;

use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::platform_stats as stats;

const API: &str = "https://xbl.io/api/v2";

fn client(key: &str) -> anyhow::Result<reqwest::Client> {
    let mut h = reqwest::header::HeaderMap::new();
    h.insert("X-Authorization", key.parse()?);
    h.insert("Accept", "application/json".parse()?);
    Ok(reqwest::Client::builder().default_headers(h).timeout(Duration::from_secs(20)).build()?)
}

pub struct XboxProfile {
    pub xuid: String,
    pub gamertag: String,
    pub bio: String,
    pub avatar: Option<String>,
}

pub async fn find(key: &str, gamertag: &str) -> anyhow::Result<Option<XboxProfile>> {
    let c = client(key)?;
    let v: Value = c.get(format!("{API}/search/{}", urlencode(gamertag))).send().await?.error_for_status()?.json().await?;
    let Some(xuid) = v.pointer("/people/0/xuid").and_then(|x| x.as_str()).map(String::from) else { return Ok(None) };
    profile(key, &xuid).await.map(Some)
}

pub async fn profile(key: &str, xuid: &str) -> anyhow::Result<XboxProfile> {
    let c = client(key)?;
    let v: Value = c.get(format!("{API}/account/{xuid}")).send().await?.error_for_status()?.json().await?;
    let settings = v.pointer("/profileUsers/0/settings").and_then(|s| s.as_array()).cloned().unwrap_or_default();
    let get = |id: &str| settings.iter().find(|s| s["id"] == id).and_then(|s| s["value"].as_str()).unwrap_or_default().to_string();
    Ok(XboxProfile {
        xuid: xuid.to_string(),
        gamertag: get("Gamertag"),
        bio: get("Bio"),
        avatar: Some(get("GameDisplayPicRaw")).filter(|a| !a.is_empty()),
    })
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

pub async fn sync_account(db: &PgPool, key: &str, account: Uuid) -> anyhow::Result<usize> {
    let (user_id, xuid, last): (Uuid, String, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT user_id, external_id, last_success_at FROM platform_accounts WHERE id = $1 AND platform = 'xbox'")
            .bind(account)
            .fetch_one(db)
            .await?;
    let c = client(key)?;
    let elapsed = last.map(|t| (OffsetDateTime::now_utc() - t).whole_minutes());
    let v: Value = c.get(format!("{API}/achievements/player/{xuid}")).send().await?.error_for_status()?.json().await?;
    let titles = v["titles"].as_array().cloned().unwrap_or_default();
    let mut changed = 0;
    let mut minute_lookups = 0;
    for t in titles.iter().take(300) {
        let name = t["name"].as_str().unwrap_or_default();
        let Some(game_id) = stats::match_game(db, "xbox", None, name).await? else { continue };
        let earned = t.pointer("/achievement/currentAchievements").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let total = t.pointer("/achievement/totalAchievements").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let last_played = t
            .pointer("/titleHistory/lastTimePlayed")
            .and_then(|x| x.as_str())
            .and_then(|d| OffsetDateTime::parse(d, &time::format_description::well_known::Rfc3339).ok());
        // Minutes played costs one more call per game: only for games played in the last 2 weeks.
        let recent = last_played.is_some_and(|d| OffsetDateTime::now_utc() - d < time::Duration::days(14));
        let mut minutes = None;
        if recent && minute_lookups < 10 {
            minute_lookups += 1;
            if let Some(title_id) = t["titleId"].as_str() {
                if let Ok(res) = c.get(format!("{API}/achievements/stats/{xuid}/{title_id}")).send().await {
                    if let Ok(s) = res.json::<Value>().await {
                        minutes = s
                            .pointer("/statlistscollection/0/stats")
                            .and_then(|a| a.as_array())
                            .and_then(|a| a.iter().find(|x| x["name"] == "MinutesPlayed"))
                            .and_then(|x| x["value"].as_str().and_then(|v| v.parse::<i32>().ok()));
                    }
                }
            }
        }
        let trophies = (total > 0).then_some((earned, total));
        if stats::record(db, account, user_id, "xbox", elapsed, &stats::Stat { game_id, minutes, trophies, last_played }).await? {
            changed += 1;
        }
    }
    sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_success_at = now(), last_sync_error = NULL WHERE id = $1").bind(account).execute(db).await?;
    Ok(changed)
}

/// Every 10 minutes, sync Xbox accounts not synced in the last 2 hours (OpenXBL limits).
pub async fn sync_loop(db: PgPool, key: String) {
    loop {
        let due: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM platform_accounts WHERE platform = 'xbox'
               AND (last_synced_at IS NULL OR last_synced_at < now() - interval '2 hours')
             ORDER BY last_synced_at NULLS FIRST LIMIT 5",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for (id,) in due {
            if let Err(e) = sync_account(&db, &key, id).await {
                tracing::warn!(account = %id, error = %e, "Xbox sync failed");
                let _ = sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_sync_error = 'Couldn''t reach Xbox right now.' WHERE id = $1")
                    .bind(id)
                    .execute(&db)
                    .await;
            }
        }
        tokio::time::sleep(Duration::from_secs(600)).await;
    }
}
