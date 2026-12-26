//! Xbox through OpenXBL (xbl.io), using Mains' own OpenXBL key.
//!
//! Linking: the player gives their gamertag, puts a short code in their Xbox bio, and we check
//! it's there (proves the account is theirs). Then we read their public achievements and minutes
//! played. The free OpenXBL plan allows 150 requests an hour, so syncs are spaced out, minutes are
//! read ten games at a time, and after the first sync only for recently played games.

use std::{collections::HashMap, time::Duration};

use serde_json::{json, Value};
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
    let res = client(key)?.get(format!("{API}/search/{}", urlencode(gamertag))).send().await?;
    if res.status() == 404 {
        return Ok(None);
    }
    let v = unwrap(res.error_for_status()?.json().await?);
    match pick(&v, gamertag) {
        Some(xuid) => profile(key, &xuid).await.map(Some),
        None => Ok(None),
    }
}

/// OpenXBL wraps its answers as {"content": ..., "code": 200}. Older ones came bare, so accept both.
pub fn unwrap(mut v: Value) -> Value {
    match v.get_mut("content") {
        Some(c) if c.is_object() || c.is_array() => c.take(),
        _ => v,
    }
}

/// The search also returns similar names, so prefer the exact one (ignoring capitals and spaces).
fn pick(v: &Value, gamertag: &str) -> Option<String> {
    let same = |s: &str| s.to_lowercase().replace(' ', "");
    let people = v["people"].as_array()?;
    let exact = people.iter().find(|p| p["gamertag"].as_str().is_some_and(|g| same(g) == same(gamertag)));
    exact.or(people.first())?["xuid"].as_str().map(String::from)
}

/// Minutes played for several games in one request: (title id, minutes). Games without that number are left out.
const TITLES_PER_REQUEST: usize = 10;
async fn minutes_played(c: &reqwest::Client, xuid: &str, titles: &[String]) -> anyhow::Result<Vec<(String, i32)>> {
    let list = |name: &str| titles.iter().map(|t| json!({"name": name, "titleId": t})).collect::<Vec<_>>();
    let body = json!({"arrangebyfield": "xuid", "xuids": [xuid], "groups": list("Hero"), "stats": list("MinutesPlayed")});
    let v = c.post(format!("{API}/player/stats")).json(&body).send().await?.error_for_status()?.json().await?;
    Ok(parse_minutes(&unwrap(v)))
}

fn parse_minutes(v: &Value) -> Vec<(String, i32)> {
    let text = |x: &Value| x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string()));
    v["statlistscollection"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|l| l["stats"].as_array().into_iter().flatten())
        .filter(|s| s["name"] == "MinutesPlayed")
        .filter_map(|s| {
            let title = text(&s["titleid"]).or_else(|| text(&s["titleId"]))?;
            Some((title, text(&s["value"])?.parse::<f64>().ok()? as i32))
        })
        .collect()
}

pub async fn profile(key: &str, xuid: &str) -> anyhow::Result<XboxProfile> {
    let c = client(key)?;
    let v = unwrap(c.get(format!("{API}/account/{xuid}")).send().await?.error_for_status()?.json().await?);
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
    let v = unwrap(c.get(format!("{API}/achievements/player/{xuid}")).send().await?.error_for_status()?.json().await?);
    let titles = v["titles"].as_array().cloned().unwrap_or_default();
    // Only games Mains knows.
    let mut played = vec![];
    for t in titles.iter().take(300) {
        let Some(game_id) = stats::match_game(db, "xbox", None, t["name"].as_str().unwrap_or_default()).await? else { continue };
        let title_id = t["titleId"].as_str().map(String::from).or_else(|| t["titleId"].as_i64().map(|n| n.to_string())).unwrap_or_default();
        let last_played = t
            .pointer("/titleHistory/lastTimePlayed")
            .and_then(|x| x.as_str())
            .and_then(|d| OffsetDateTime::parse(d, &time::format_description::well_known::Rfc3339).ok());
        played.push((t, game_id, title_id, last_played));
    }
    // Hours: the whole library the first time (up to 100 games), later only what was played in the last 2 weeks.
    let ask: Vec<String> = played
        .iter()
        .filter(|(_, _, id, at)| !id.is_empty() && (last.is_none() || at.is_some_and(|d| OffsetDateTime::now_utc() - d < time::Duration::days(14))))
        .map(|(_, _, id, _)| id.clone())
        .take(if last.is_none() { 100 } else { 2 * TITLES_PER_REQUEST })
        .collect();
    let mut minutes: HashMap<String, i32> = HashMap::new();
    for chunk in ask.chunks(TITLES_PER_REQUEST) {
        match minutes_played(&c, &xuid, chunk).await {
            Ok(m) => minutes.extend(m),
            // Achievements are still worth saving; hours come with a later sync.
            Err(e) => {
                tracing::warn!("Xbox playtime failed: {e}");
                break;
            }
        }
    }
    let mut changed = 0;
    for (t, game_id, title_id, last_played) in played {
        let earned = t.pointer("/achievement/currentAchievements").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let total = t.pointer("/achievement/totalAchievements").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let trophies = (total > 0).then_some((earned, total));
        let stat = stats::Stat { game_id, minutes: minutes.get(&title_id).copied(), trophies, last_played };
        if stats::record(db, account, user_id, "xbox", elapsed, &stat).await? {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_their_wrapped_answers() {
        let v = unwrap(json!({"content": {"people": [{"xuid": "1", "gamertag": "Kai Two"}, {"xuid": "2", "gamertag": "KaiPlays"}]}, "code": 200}));
        assert_eq!(pick(&v, "kai plays").as_deref(), Some("2"), "the exact name, not the first hit");
        assert_eq!(pick(&v, "someone").as_deref(), Some("1"));
        assert_eq!(unwrap(json!({"people": []})), json!({"people": []}), "bare answers still work");
        assert_eq!(pick(&unwrap(json!({"content": {"people": []}, "code": 200})), "kai"), None);
    }

    #[test]
    fn reads_minutes_for_several_games() {
        let v = json!({"groups": [], "statlistscollection": [{"arrangebyfield": "xuid", "arrangebyfieldid": "9", "stats": [
            {"name": "MinutesPlayed", "titleid": "896928775", "type": "Integer", "value": "4215"},
            {"name": "MinutesPlayed", "titleid": "1144039928"},
            {"name": "GamesPlayed", "titleid": "5", "value": "3"}]}]});
        assert_eq!(parse_minutes(&v), [("896928775".to_string(), 4215)]);
        assert!(parse_minutes(&json!({"groups": [], "statlistscollection": []})).is_empty());
    }
}
