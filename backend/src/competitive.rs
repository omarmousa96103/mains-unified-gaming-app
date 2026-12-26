//! Competitive stats: CS2 (FACEIT), Fortnite (fortnite-api.com) and Apex Legends (apexlegendsapi.com).
//!
//! CS2 through FACEIT is verified: the FACEIT account must belong to the same Steam account the
//! player linked on Mains. Fortnite and Apex can't be proven from their public APIs, so they show
//! as "not verified" and never count toward ladders. Valorant waits for Riot's approval.

use std::time::Duration;

use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::config::Config;

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(20)).build().expect("http client")
}

pub struct Fetched {
    pub external_id: Option<String>,
    pub handle: String,
    pub verified: bool,
    pub stats: Value,
}

pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Players are found by their Epic name, or by the PlayStation or Xbox name they play with.
fn fortnite_url(name: &str, platform: Option<&str>) -> String {
    let account = match platform {
        Some("psn") => "psn",
        Some("xbox") => "xbl",
        _ => "epic",
    };
    format!("https://fortnite-api.com/v2/stats/br/v2?name={}&accountType={account}", enc(name))
}

/// Looks the player up and returns their headline stats. `steam_id`: their linked Steam account, if any.
pub async fn fetch(config: &Config, game: &str, handle: &str, platform: Option<&str>, steam_id: Option<&str>) -> anyhow::Result<Option<Fetched>> {
    let c = http();
    match game {
        "cs2" => {
            let key = config.faceit_api_key.as_deref().ok_or_else(|| anyhow::anyhow!("not configured"))?;
            let res = c.get(format!("https://open.faceit.com/data/v4/players?nickname={}&game=cs2", enc(handle))).bearer_auth(key).send().await?;
            if res.status() == 404 {
                return Ok(None);
            }
            let p: Value = res.error_for_status()?.json().await?;
            let id = p["player_id"].as_str().unwrap_or_default().to_string();
            let life: Value = c
                .get(format!("https://open.faceit.com/data/v4/players/{id}/stats/cs2"))
                .bearer_auth(key)
                .send()
                .await?
                .json()
                .await
                .unwrap_or(Value::Null);
            let verified = steam_id.is_some() && p["steam_id_64"].as_str() == steam_id;
            Ok(Some(Fetched {
                external_id: Some(id),
                handle: p["nickname"].as_str().unwrap_or(handle).to_string(),
                verified,
                stats: json!({
                    "level": p.pointer("/games/cs2/skill_level"),
                    "elo": p.pointer("/games/cs2/faceit_elo"),
                    "matches": life.pointer("/lifetime/Matches"),
                    "win_rate": life.pointer("/lifetime/Win Rate %"),
                    "kd": life.pointer("/lifetime/Average K~D Ratio").or(life.pointer("/lifetime/Average K/D Ratio")),
                    "headshots": life.pointer("/lifetime/Average Headshots %"),
                }),
            }))
        }
        "fortnite" => {
            let key = config.fortnite_api_key.as_deref().ok_or_else(|| anyhow::anyhow!("not configured"))?;
            let res = c.get(fortnite_url(handle, platform)).header("Authorization", key).send().await?;
            if [400, 403, 404].contains(&res.status().as_u16()) {
                return Ok(None); // 400 = not a possible name, 403 = the player's stats are private
            }
            let v: Value = res.error_for_status()?.json().await?;
            let o = v.pointer("/data/stats/all/overall").cloned().unwrap_or(Value::Null);
            Ok(Some(Fetched {
                external_id: v.pointer("/data/account/id").and_then(|x| x.as_str()).map(String::from),
                // Console names stay as typed: the answer may hold the Epic name, which a later console lookup wouldn't find.
                handle: match platform {
                    Some("psn" | "xbox") => handle.to_string(),
                    _ => v.pointer("/data/account/name").and_then(|x| x.as_str()).unwrap_or(handle).to_string(),
                },
                verified: false,
                stats: json!({ "platform": match platform { Some("psn") => "PS4", Some("xbox") => "X1", _ => "PC" }, "wins": o["wins"], "kd": o["kd"], "matches": o["matches"], "win_rate": o["winRate"], "kills": o["kills"] }),
            }))
        }
        "apex" => {
            let key = config.apex_api_key.as_deref().ok_or_else(|| anyhow::anyhow!("not configured"))?;
            let plat = match platform.unwrap_or("pc") {
                "psn" => "PS4",
                "xbox" => "X1",
                _ => "PC",
            };
            let res = c
                .get(format!("https://api.apexlegendsstatus.com/bridge?player={}&platform={plat}", enc(handle)))
                .header("Authorization", key)
                .send()
                .await?;
            if res.status() == 404 {
                return Ok(None);
            }
            // 403 = they don't accept the key: new ones need a Discord account connected first.
            let v: Value = res.error_for_status()?.json().await?;
            if v.get("Error").is_some() || v.pointer("/global/name").is_none() {
                return Ok(None);
            }
            Ok(Some(Fetched {
                external_id: v.pointer("/global/uid").map(|x| x.to_string().trim_matches('"').to_string()),
                handle: v.pointer("/global/name").and_then(|x| x.as_str()).unwrap_or(handle).to_string(),
                verified: false,
                stats: json!({
                    "rank": v.pointer("/global/rank/rankName"),
                    "division": v.pointer("/global/rank/rankDiv"),
                    "rank_score": v.pointer("/global/rank/rankScore"),
                    "level": v.pointer("/global/level"),
                    "platform": plat,
                }),
            }))
        }
        _ => anyhow::bail!("unknown game"),
    }
}

/// Refreshes everyone's competitive stats every 6 hours.
pub async fn refresh_loop(db: PgPool, config: std::sync::Arc<Config>) {
    loop {
        let due: Vec<(Uuid, Uuid, String, String, Option<String>)> = sqlx::query_as(
            "SELECT c.id, c.user_id, c.game, c.handle, c.stats->>'platform'
             FROM competitive_accounts c WHERE c.last_synced_at IS NULL OR c.last_synced_at < now() - interval '6 hours'
             ORDER BY c.last_synced_at NULLS FIRST LIMIT 40",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for (id, user, game, handle, platform) in due {
            let steam: Option<(String,)> = sqlx::query_as("SELECT external_id FROM platform_accounts WHERE user_id = $1 AND platform = 'steam'")
                .bind(user)
                .fetch_optional(&db)
                .await
                .unwrap_or(None);
            let platform = platform.map(|p| match p.as_str() { "PS4" => "psn".to_string(), "X1" => "xbox".into(), "SWITCH" => "switch".into(), _ => "pc".into() });
            match fetch(&config, &game, &handle, platform.as_deref(), steam.as_ref().map(|s| s.0.as_str())).await {
                Ok(Some(f)) => {
                    let _ = sqlx::query("UPDATE competitive_accounts SET stats = $2, verified = $3, last_synced_at = now(), last_sync_error = NULL WHERE id = $1")
                        .bind(id)
                        .bind(f.stats)
                        .bind(f.verified)
                        .execute(&db)
                        .await;
                }
                Ok(None) => {
                    let _ = sqlx::query("UPDATE competitive_accounts SET last_synced_at = now(), last_sync_error = 'Player not found or stats are private' WHERE id = $1")
                        .bind(id)
                        .execute(&db)
                        .await;
                }
                Err(_) => {
                    let _ = sqlx::query("UPDATE competitive_accounts SET last_synced_at = now() WHERE id = $1").bind(id).execute(&db).await;
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        tokio::time::sleep(Duration::from_secs(900)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fortnite_names_are_looked_up_where_they_belong() {
        assert!(fortnite_url("Kai & Co", Some("psn")).ends_with("?name=Kai%20%26%20Co&accountType=psn"));
        assert!(fortnite_url("kai", Some("xbox")).ends_with("accountType=xbl"));
        assert!(fortnite_url("kai", None).ends_with("accountType=epic"));
    }
}
