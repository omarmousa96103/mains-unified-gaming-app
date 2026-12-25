//! Steam: "Sign in through Steam" (OpenID 2.0) and playtime/achievement sync.
//!
//! Linking:
//! 1. The website sends the player to `/links/steam/start`, which redirects to Steam's own sign-in page.
//! 2. Steam sends them back to `/links/steam/callback` with a signed answer.
//! 3. We ask Steam to confirm that answer is genuine (check_authentication), then read the SteamID64.
//!    We never see the player's Steam password, and no token is stored: Steam's Web API only
//!    needs our key plus the public SteamID.
//!
//! Syncing (needs STEAM_API_KEY):
//! - GetOwnedGames gives total minutes per game. The difference since the last sync becomes a
//!   play session (used for monthly ladders and "played 2h ago").
//! - For games played in the last two weeks we also fetch achievement counts.
//! - Steam only shares this if the player's profile *and* game details are public.

use std::collections::HashMap;

use anyhow::{bail, Context};
use serde::Deserialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

const OPENID_URL: &str = "https://steamcommunity.com/openid/login";
const API: &str = "https://api.steampowered.com";

/// Where to send the player to sign in with Steam.
pub fn login_url(public_api_url: &str) -> String {
    let return_to = format!("{public_api_url}/api/v1/links/steam/callback");
    let identity = "http://specs.openid.net/auth/2.0/identifier_select";
    let params = [
        ("openid.ns", "http://specs.openid.net/auth/2.0"),
        ("openid.mode", "checkid_setup"),
        ("openid.return_to", return_to.as_str()),
        ("openid.realm", public_api_url),
        ("openid.identity", identity),
        ("openid.claimed_id", identity),
    ];
    let query: Vec<String> = params.iter().map(|(k, v)| format!("{k}={}", urlencode(v))).collect();
    format!("{OPENID_URL}?{}", query.join("&"))
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Pulls the SteamID64 out of Steam's answer, e.g. https://steamcommunity.com/openid/id/76561197960435530
pub fn steam_id_from_claimed_id(claimed_id: &str) -> Option<String> {
    let id = claimed_id
        .strip_prefix("https://steamcommunity.com/openid/id/")
        .or_else(|| claimed_id.strip_prefix("http://steamcommunity.com/openid/id/"))?;
    (id.len() == 17 && id.chars().all(|c| c.is_ascii_digit())).then(|| id.to_string())
}

/// Checks with Steam that the sign-in answer is genuine and meant for us. Returns the SteamID64.
pub async fn verify_callback(params: &HashMap<String, String>, public_api_url: &str) -> anyhow::Result<String> {
    let expected_return = format!("{public_api_url}/api/v1/links/steam/callback");
    match params.get("openid.return_to") {
        Some(r) if r == &expected_return => {}
        _ => bail!("Steam sign-in answer was not meant for Mains"),
    }
    let claimed = params.get("openid.claimed_id").context("missing claimed_id")?;
    let steam_id = steam_id_from_claimed_id(claimed).context("unexpected Steam id format")?;

    let mut form: Vec<(String, String)> =
        params.iter().filter(|(k, _)| k.starts_with("openid.")).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in form.iter_mut() {
        if k == "openid.mode" {
            *v = "check_authentication".into();
        }
    }
    let body = reqwest::Client::new().post(OPENID_URL).form(&form).send().await?.text().await?;
    if !body.lines().any(|l| l.trim() == "is_valid:true") {
        bail!("Steam could not confirm the sign-in");
    }
    Ok(steam_id)
}

// ---------- Web API responses ----------

#[derive(Deserialize)]
struct OwnedGamesEnvelope {
    response: OwnedGames,
}
#[derive(Deserialize, Default)]
struct OwnedGames {
    #[serde(default)]
    games: Vec<OwnedGame>,
    game_count: Option<u32>,
}
#[derive(Deserialize)]
struct OwnedGame {
    appid: u64,
    playtime_forever: i32,
    #[serde(default)]
    playtime_2weeks: i32,
    #[serde(default)]
    rtime_last_played: i64,
}

#[derive(Deserialize)]
struct AchievementsEnvelope {
    playerstats: PlayerStats,
}
#[derive(Deserialize)]
struct PlayerStats {
    #[serde(default)]
    achievements: Vec<Achievement>,
    #[serde(default)]
    success: bool,
}
#[derive(Deserialize)]
struct Achievement {
    achieved: u8,
}

#[derive(Deserialize)]
struct SummariesEnvelope {
    response: Summaries,
}
#[derive(Deserialize)]
struct Summaries {
    players: Vec<Summary>,
}
#[derive(Deserialize)]
pub struct Summary {
    pub personaname: String,
    pub avatarfull: Option<String>,
}

pub async fn player_summary(key: &str, steam_id: &str) -> anyhow::Result<Option<Summary>> {
    let url = format!("{API}/ISteamUser/GetPlayerSummaries/v2/?key={key}&steamids={steam_id}");
    let env: SummariesEnvelope = reqwest::get(url).await?.error_for_status()?.json().await?;
    Ok(env.response.players.into_iter().next())
}

/// A session longer than the time that passed since the last sync (plus 15 min slack) is flagged.
pub fn is_suspicious(added_minutes: i32, since_last_sync_minutes: Option<i64>) -> bool {
    match since_last_sync_minutes {
        Some(elapsed) => added_minutes as i64 > elapsed + 15,
        None => false, // first sync: lifetime totals, nothing to compare with
    }
}

/// Syncs one linked Steam account. Returns how many games got new playtime.
pub async fn sync_account(db: &PgPool, key: &str, account_id: Uuid) -> anyhow::Result<usize> {
    let (user_id, steam_id, last_synced): (Uuid, String, Option<OffsetDateTime>) = sqlx::query_as(
        "SELECT user_id, external_id, last_synced_at FROM platform_accounts WHERE id = $1 AND platform = 'steam'",
    )
    .bind(account_id)
    .fetch_one(db)
    .await?;

    let url = format!(
        "{API}/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}&include_played_free_games=1&format=json"
    );
    let owned: OwnedGamesEnvelope = reqwest::get(url).await?.error_for_status()?.json().await?;
    if owned.response.game_count.is_none() {
        sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_sync_error = $2 WHERE id = $1")
            .bind(account_id)
            .bind("Steam didn't share your games. Set your Steam profile and Game details to Public.")
            .execute(db)
            .await?;
        return Ok(0);
    }

    // Only games we know about (matched by Steam app id from the IGDB catalog).
    let app_ids: Vec<String> = owned.response.games.iter().map(|g| g.appid.to_string()).collect();
    let known: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT external_game_id, game_id FROM game_platform_ids WHERE platform = 'steam' AND external_game_id = ANY($1)",
    )
    .bind(&app_ids)
    .fetch_all(db)
    .await?;
    let known: HashMap<String, Uuid> = known.into_iter().collect();

    let elapsed = last_synced.map(|t| (OffsetDateTime::now_utc() - t).whole_minutes());
    let http = reqwest::Client::new();
    let mut changed = 0;

    for g in owned.response.games.iter().filter(|g| g.playtime_forever > 0) {
        let Some(&game_id) = known.get(&g.appid.to_string()) else { continue };

        let previous: Option<(i32,)> = sqlx::query_as(
            "SELECT minutes_played FROM platform_game_stats WHERE user_id = $1 AND game_id = $2 AND platform = 'steam'",
        )
        .bind(user_id)
        .bind(game_id)
        .fetch_optional(db)
        .await?;
        let added = g.playtime_forever - previous.map(|p| p.0).unwrap_or(0);

        // Achievements: only for recently played games, to keep API calls low.
        let mut trophies: Option<(i32, i32)> = None;
        if g.playtime_2weeks > 0 || previous.is_none() {
            let url = format!(
                "{API}/ISteamUserStats/GetPlayerAchievements/v1/?key={key}&steamid={steam_id}&appid={}",
                g.appid
            );
            if let Ok(res) = http.get(url).send().await {
                if let Ok(env) = res.json::<AchievementsEnvelope>().await {
                    if env.playerstats.success {
                        let total = env.playerstats.achievements.len() as i32;
                        let earned = env.playerstats.achievements.iter().filter(|a| a.achieved == 1).count() as i32;
                        trophies = Some((earned, total));
                    }
                }
            }
        }

        if added <= 0 && trophies.is_none() {
            continue;
        }
        let last_played = OffsetDateTime::from_unix_timestamp(g.rtime_last_played).ok().filter(|_| g.rtime_last_played > 0);

        let mut tx = db.begin().await?;
        sqlx::query(
            "INSERT INTO platform_game_stats (user_id, game_id, platform, minutes_played, trophies_earned, trophies_total, last_played_at, updated_at)
             VALUES ($1, $2, 'steam', $3, COALESCE($4, 0), COALESCE($5, 0), $6, now())
             ON CONFLICT (user_id, game_id, platform) DO UPDATE SET
               minutes_played = EXCLUDED.minutes_played,
               trophies_earned = COALESCE($4, platform_game_stats.trophies_earned),
               trophies_total = COALESCE($5, platform_game_stats.trophies_total),
               last_played_at = COALESCE(EXCLUDED.last_played_at, platform_game_stats.last_played_at),
               updated_at = now()",
        )
        .bind(user_id)
        .bind(game_id)
        .bind(g.playtime_forever)
        .bind(trophies.map(|t| t.0))
        .bind(trophies.map(|t| t.1))
        .bind(last_played)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO stat_snapshots (platform_account_id, game_id, minutes_played, trophies_earned) VALUES ($1, $2, $3, $4)",
        )
        .bind(account_id)
        .bind(game_id)
        .bind(g.playtime_forever)
        .bind(trophies.map(|t| t.0).unwrap_or(0))
        .execute(&mut *tx)
        .await?;

        // The first sync brings lifetime totals; only later syncs create sessions.
        if added > 0 && previous.is_some() {
            sqlx::query(
                "INSERT INTO play_sessions (user_id, game_id, platform, minutes, ended_at, suspicious)
                 VALUES ($1, $2, 'steam', $3, COALESCE($4, now()), $5)",
            )
            .bind(user_id)
            .bind(game_id)
            .bind(added)
            .bind(last_played)
            .bind(is_suspicious(added, elapsed))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        changed += 1;
    }

    sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_sync_error = NULL WHERE id = $1")
        .bind(account_id)
        .execute(db)
        .await?;
    Ok(changed)
}

/// Background job: every 10 minutes, sync Steam accounts not synced in the last 45 minutes.
pub async fn sync_loop(db: PgPool, key: String) {
    loop {
        let due: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM platform_accounts WHERE platform = 'steam'
               AND (last_synced_at IS NULL OR last_synced_at < now() - interval '45 minutes')
             ORDER BY last_synced_at NULLS FIRST LIMIT 50",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for (id,) in due {
            if let Err(e) = sync_account(&db, &key, id).await {
                tracing::warn!(account = %id, error = ?e, "Steam sync failed");
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_steam_login_url() {
        let url = login_url("http://localhost:8080");
        assert!(url.starts_with("https://steamcommunity.com/openid/login?"));
        assert!(url.contains("openid.mode=checkid_setup"));
        assert!(url.contains("openid.return_to=http%3A%2F%2Flocalhost%3A8080%2Fapi%2Fv1%2Flinks%2Fsteam%2Fcallback"));
    }

    #[test]
    fn reads_steam_ids() {
        assert_eq!(
            steam_id_from_claimed_id("https://steamcommunity.com/openid/id/76561197960435530").as_deref(),
            Some("76561197960435530")
        );
        assert_eq!(steam_id_from_claimed_id("https://evil.example/openid/id/76561197960435530"), None);
        assert_eq!(steam_id_from_claimed_id("https://steamcommunity.com/openid/id/123"), None);
    }

    #[test]
    fn flags_impossible_sessions() {
        assert!(!is_suspicious(60, Some(60)));
        assert!(is_suspicious(300, Some(60)));
        assert!(!is_suspicious(5000, None));
    }
}
