//! "Your friend is online on PlayStation / Xbox / Steam."
//!
//! Every few minutes we ask each platform which linked players are online. When someone goes from
//! offline to online, their friends (people who follow each other) get one notification, at most
//! once every 4 hours per player. Nothing is sent when the player hides their activity, and each
//! person can turn these notifications off.

use std::{collections::HashMap, time::Duration};

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{config::Config, psn};

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub online: bool,
    pub game: Option<String>,
}

/// Steam: GetPlayerSummaries answers for up to 100 players at once.
pub fn parse_steam(v: &Value) -> HashMap<String, Status> {
    let players = v.pointer("/response/players").and_then(Value::as_array).cloned().unwrap_or_default();
    players
        .iter()
        .filter_map(|p| {
            let id = p["steamid"].as_str()?.to_string();
            let game = p["gameextrainfo"].as_str().map(String::from);
            // 0 = offline (or a private profile); everything else is some kind of online.
            Some((id, Status { online: p["personastate"].as_i64().unwrap_or(0) != 0, game }))
        })
        .collect()
}

pub fn parse_psn(v: &Value) -> Option<Status> {
    let b = v.get("basicPresence")?;
    Some(Status {
        online: b.pointer("/primaryPlatformInfo/onlineStatus").and_then(Value::as_str) == Some("online"),
        game: b.pointer("/gameTitleInfoList/0/titleName").and_then(Value::as_str).map(String::from),
    })
}

pub fn parse_xbox(v: &Value) -> HashMap<String, Status> {
    let list = v.as_array().cloned().or_else(|| v.get("people").and_then(Value::as_array).cloned())
        // One player may come back on their own instead of in a list.
        .unwrap_or_else(|| vec![v.clone()]);
    list.iter()
        .filter_map(|p| {
            let id = p["xuid"].as_str()?.to_string();
            let game = p["devices"].as_array().into_iter().flatten().flat_map(|d| d["titles"].as_array().cloned().unwrap_or_default())
                .find(|t| t["placement"] == "Full" && t["name"] != "Home")
                .and_then(|t| t["name"].as_str().map(String::from));
            Some((id, Status { online: p["state"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("online")), game }))
        })
        .collect()
}

/// Saves a player's status. Returns how many friends were notified.
pub async fn record(db: &PgPool, account: Uuid, s: &Status) -> Result<u64, sqlx::Error> {
    let mut tx = db.begin().await?;
    let before: Option<(bool, bool)> = sqlx::query_as(
        "SELECT online, (notified_at IS NULL OR notified_at < now() - interval '4 hours') FROM presence WHERE platform_account_id = $1 FOR UPDATE",
    )
    .bind(account)
    .fetch_optional(&mut *tx)
    .await?;
    // The very first check only learns the current state, so linking an account doesn't alert everyone.
    let announce = s.online && matches!(before, Some((false, true)));
    sqlx::query(
        "INSERT INTO presence (platform_account_id, online, game_name) VALUES ($1, $2, $3)
         ON CONFLICT (platform_account_id) DO UPDATE SET online = $2, game_name = $3, checked_at = now(),
             -- Only count play time when we saw the game start: not on the first check or after a long gap.
             game_since = CASE WHEN NOT $2 OR $3::text IS NULL OR presence.checked_at < now() - interval '30 minutes' THEN NULL
                               WHEN presence.online AND presence.game_name = $3 THEN presence.game_since
                               ELSE now() END,
             notified_at = CASE WHEN $4 THEN now() ELSE presence.notified_at END",
    )
    .bind(account)
    .bind(s.online)
    .bind(&s.game)
    .bind(announce)
    .execute(&mut *tx)
    .await?;
    let mut sent = 0;
    if announce {
        // Replace an older unread "is online" from the same friend instead of piling up.
        sqlx::query(
            "DELETE FROM notifications WHERE kind = 'friend_online' AND read_at IS NULL
               AND actor_id = (SELECT user_id FROM platform_accounts WHERE id = $1)",
        )
        .bind(account)
        .execute(&mut *tx)
        .await?;
        sent = sqlx::query(
            "INSERT INTO notifications (user_id, kind, actor_id, data)
             SELECT friend.id, 'friend_online', u.id, jsonb_strip_nulls(jsonb_build_object('platform', a.platform, 'game', $2::text))
             FROM platform_accounts a JOIN users u ON u.id = a.user_id
             JOIN follows f1 ON f1.followee_id = u.id
             JOIN follows f2 ON f2.follower_id = u.id AND f2.followee_id = f1.follower_id
             JOIN users friend ON friend.id = f1.follower_id
             WHERE a.id = $1 AND u.activity_visibility <> 'nobody' AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
               AND friend.notify_friend_online AND NOT hidden_from(friend.id, u.id, NULL)",
        )
        .bind(account)
        .bind(&s.game)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    tx.commit().await?;
    Ok(sent)
}

async fn accounts(db: &PgPool, platform: &str) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "SELECT a.id, a.external_id FROM platform_accounts a JOIN users u ON u.id = a.user_id
         WHERE a.platform = $1 AND u.activity_visibility <> 'nobody' AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
         ORDER BY a.created_at",
    )
    .bind(platform)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

async fn save_all(db: &PgPool, chunk: &[(Uuid, String)], found: HashMap<String, Status>) {
    for (account, external) in chunk {
        if let Some(s) = found.get(external) {
            if let Err(e) = record(db, *account, s).await {
                tracing::warn!("saving online status failed: {e}");
            }
        }
    }
}

async fn steam_round(db: &PgPool, http: &reqwest::Client, key: &str) -> anyhow::Result<()> {
    for chunk in accounts(db, "steam").await.chunks(100) {
        let ids: Vec<&str> = chunk.iter().map(|c| c.1.as_str()).collect();
        let v: Value = http
            .get("https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/")
            .query(&[("key", key), ("steamids", &ids.join(","))])
            .send().await.map_err(reqwest::Error::without_url)?
            .error_for_status().map_err(reqwest::Error::without_url)?
            .json().await.map_err(reqwest::Error::without_url)?;
        save_all(db, chunk, parse_steam(&v)).await;
    }
    Ok(())
}

async fn psn_round(db: &PgPool, http: &reqwest::Client, key: &[u8; 32]) -> anyhow::Result<()> {
    for (account, external) in accounts(db, "psn").await {
        // Each player's own link is used to read their own status.
        let Ok(access) = psn::access_for(db, key, account).await else { continue };
        let res = http
            .get(format!("https://m.np.playstation.com/api/userProfile/v1/internal/users/{external}/basicPresences?type=primary"))
            .bearer_auth(access)
            .send()
            .await;
        if let Ok(res) = res {
            if let Some(s) = res.json::<Value>().await.ok().as_ref().and_then(parse_psn) {
                record(db, account, &s).await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    Ok(())
}

async fn xbox_round(db: &PgPool, http: &reqwest::Client, key: &str) -> anyhow::Result<()> {
    for chunk in accounts(db, "xbox").await.chunks(50) {
        let ids: Vec<&str> = chunk.iter().map(|c| c.1.as_str()).collect();
        let v = http
            .get(format!("https://xbl.io/api/v2/{}/presence", ids.join(",")))
            .header("X-Authorization", key)
            .header("Accept", "application/json")
            .send().await?.error_for_status()?.json().await?;
        save_all(db, chunk, parse_xbox(&crate::xbox::unwrap(v))).await;
    }
    Ok(())
}

/// Steam and PlayStation every 3 minutes; Xbox every 9 (OpenXBL's free plan has a small hourly limit).
pub async fn run(db: PgPool, config: std::sync::Arc<Config>) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().expect("http client");
    let mut tick = tokio::time::interval(Duration::from_secs(180));
    let mut round = 0u64;
    loop {
        tick.tick().await;
        if let Some(key) = &config.steam_api_key {
            if let Err(e) = steam_round(&db, &http, key).await {
                tracing::warn!("Steam online check failed: {e}");
            }
        }
        if let Some(key) = &config.token_encryption_key {
            if let Err(e) = psn_round(&db, &http, key).await {
                tracing::warn!("PlayStation online check failed: {e}");
            }
        }
        if let (Some(key), 0) = (&config.openxbl_api_key, round % 3) {
            if let Err(e) = xbox_round(&db, &http, key).await {
                tracing::warn!("Xbox online check failed: {e}");
            }
        }
        round += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_each_platform() {
        let s = parse_steam(&json!({"response":{"players":[
            {"steamid":"1","personastate":1,"gameextrainfo":"ELDEN RING"}, {"steamid":"2","personastate":0}]}}));
        assert_eq!(s["1"], Status { online: true, game: Some("ELDEN RING".into()) });
        assert!(!s["2"].online);
        let p = parse_psn(&json!({"basicPresence":{"primaryPlatformInfo":{"onlineStatus":"online","platform":"PS5"},
            "gameTitleInfoList":[{"titleName":"Astro Bot"}]}})).unwrap();
        assert_eq!(p, Status { online: true, game: Some("Astro Bot".into()) });
        let x = parse_xbox(&json!([{"xuid":"9","state":"Online","devices":[{"titles":[
            {"name":"Home","placement":"Background"},{"name":"Halo Infinite","placement":"Full"}]}]}]));
        assert_eq!(x["9"].game.as_deref(), Some("Halo Infinite"));
    }
}
