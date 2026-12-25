//! PlayStation Network: "Sign in with PlayStation" (NPSSO) and the "About Me code" fallback.
//!
//! This uses the same unofficial endpoints as the PlayStation mobile app (Sony has no public
//! API). Risks accepted in decisions.md. Security rules followed here:
//! 1. The NPSSO the player pastes is used once to get tokens and is never stored.
//! 2. Tokens are encrypted (crypto.rs) with a key kept outside the database.
//! 3. Only read calls: profile, game list with playtime, trophies. Nothing that writes or buys.
//! 4. Disconnecting deletes the tokens and stats (routes/links.rs).
//! 5. Refresh tokens last about 2 months; the player is asked to re-link before then.

use std::time::Duration;

use serde::Deserialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{crypto, platform_stats as stats};

const AUTH: &str = "https://ca.account.sony.com/api/authz/v3/oauth";
const API: &str = "https://m.np.playstation.com/api";
// The public client of the PlayStation app (the same one every PSN tool uses).
const CLIENT_ID: &str = "09515159-7237-4370-9b40-3806e67c0891";
const CLIENT_BASIC: &str = "MDk1MTUxNTktNzIzNy00MzcwLTliNDAtMzgwNmU2N2MwODkxOnVjUGprYTV0bnRCMktxc1A=";
const REDIRECT: &str = "com.scee.psxandroid.scecompcall://redirect";
const SCOPE: &str = "psn:mobile.v2.core psn:clientapp";

#[derive(Deserialize, Debug)]
pub struct Tokens {
    pub access_token: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub refresh_token_expires_in: i64,
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .expect("http client")
}

/// Pulls `code=...` out of Sony's redirect address.
pub fn code_from_location(location: &str) -> Option<String> {
    let query = location.split_once('?')?.1;
    query.split('&').find_map(|kv| kv.strip_prefix("code=")).map(|c| c.to_string()).filter(|c| !c.is_empty())
}

/// Accepts the raw NPSSO or the whole `{"npsso":"..."}` text people copy from Sony's page.
pub fn clean_npsso(input: &str) -> Option<String> {
    let t = input.trim();
    let value = if t.starts_with('{') {
        serde_json::from_str::<serde_json::Value>(t).ok()?.get("npsso")?.as_str()?.to_string()
    } else {
        t.trim_matches('"').to_string()
    };
    (value.len() == 64 && value.chars().all(|c| c.is_ascii_alphanumeric())).then_some(value)
}

/// NPSSO -> tokens. The NPSSO is not kept anywhere.
pub async fn exchange_npsso(npsso: &str) -> anyhow::Result<Tokens> {
    let c = http();
    let res = c
        .get(format!("{AUTH}/authorize"))
        .query(&[("access_type", "offline"), ("client_id", CLIENT_ID), ("redirect_uri", REDIRECT), ("response_type", "code"), ("scope", SCOPE)])
        .header("Cookie", format!("npsso={npsso}"))
        .send()
        .await?;
    let location = res.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let code = code_from_location(&location).ok_or_else(|| anyhow::anyhow!("Sony didn't accept that code. It may have expired: sign in again and copy a fresh one."))?;
    let tokens = c
        .post(format!("{AUTH}/token"))
        .header("Authorization", format!("Basic {CLIENT_BASIC}"))
        .form(&[("code", code.as_str()), ("redirect_uri", REDIRECT), ("grant_type", "authorization_code"), ("token_format", "jwt")])
        .send()
        .await?
        .error_for_status()?
        .json::<Tokens>()
        .await?;
    Ok(tokens)
}

pub async fn refresh(refresh_token: &str) -> anyhow::Result<Tokens> {
    Ok(http()
        .post(format!("{AUTH}/token"))
        .header("Authorization", format!("Basic {CLIENT_BASIC}"))
        .form(&[("refresh_token", refresh_token), ("grant_type", "refresh_token"), ("token_format", "jwt"), ("scope", SCOPE)])
        .send()
        .await?
        .error_for_status()?
        .json::<Tokens>()
        .await?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    account_id: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub online_id: String,
    #[serde(default)]
    pub about_me: String,
    #[serde(default)]
    pub avatars: Vec<Avatar>,
}

#[derive(Deserialize, Debug)]
pub struct Avatar {
    pub size: String,
    pub url: String,
}

impl Profile {
    pub fn avatar(&self) -> Option<String> {
        self.avatars.iter().find(|a| a.size == "l").or(self.avatars.last()).map(|a| a.url.clone())
    }
}

pub async fn my_account_id(access: &str) -> anyhow::Result<String> {
    let me: Me = http()
        .get("https://dms.api.playstation.com/api/v1/devices/accounts/me")
        .bearer_auth(access)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(me.account_id)
}

pub async fn profile(access: &str, account_id: &str) -> anyhow::Result<Profile> {
    Ok(http()
        .get(format!("{API}/userProfile/v1/internal/users/{account_id}/profiles"))
        .bearer_auth(access)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

/// Finds a player's account id from their online ID (for the About Me fallback).
pub async fn find_account(access: &str, online_id: &str) -> anyhow::Result<Option<String>> {
    let body = serde_json::json!({ "searchTerm": online_id, "domainRequests": [{ "domain": "SocialAllAccounts" }] });
    let v: serde_json::Value = http()
        .post(format!("{API}/search/v1/universalSearch"))
        .bearer_auth(access)
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let results = v.pointer("/domainResponses/0/results").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    Ok(results.iter().find_map(|r| {
        let m = r.get("socialMetadata")?;
        (m.get("onlineId")?.as_str()?.eq_ignore_ascii_case(online_id)).then(|| m.get("accountId")?.as_str().map(String::from))?
    }))
}

/// "PT228H56M33S" -> 13737 minutes.
pub fn iso_minutes(d: &str) -> Option<i32> {
    let t = d.strip_prefix("PT")?;
    let (mut total, mut num) = (0f64, String::new());
    for c in t.chars() {
        match c {
            '0'..='9' | '.' => num.push(c),
            'H' => { total += num.parse::<f64>().ok()? * 60.0; num.clear(); }
            'M' => { total += num.parse::<f64>().ok()?; num.clear(); }
            'S' => { total += num.parse::<f64>().ok()? / 60.0; num.clear(); }
            _ => return None,
        }
    }
    Some(total as i32)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TitleList {
    #[serde(default)]
    titles: Vec<Title>,
    next_offset: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    title_id: String,
    name: String,
    play_duration: Option<String>,
    last_played_date_time: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrophyTitles {
    #[serde(default)]
    trophy_titles: Vec<TrophyTitle>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrophyTitle {
    trophy_title_name: String,
    defined_trophies: Counts,
    earned_trophies: Counts,
}

#[derive(Deserialize)]
struct Counts {
    bronze: i32,
    silver: i32,
    gold: i32,
    platinum: i32,
}

impl Counts {
    fn total(&self) -> i32 {
        self.bronze + self.silver + self.gold + self.platinum
    }
}

/// Gets a working access token for a linked account, refreshing (and re-encrypting) when needed.
pub async fn access_for(db: &PgPool, key: &[u8; 32], account: Uuid) -> anyhow::Result<String> {
    let (access, refresh_tok, expires): (Option<Vec<u8>>, Option<Vec<u8>>, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT access_token, refresh_token, token_expires_at FROM platform_accounts WHERE id = $1")
            .bind(account)
            .fetch_one(db)
            .await?;
    if let (Some(a), Some(exp)) = (&access, expires) {
        if exp > OffsetDateTime::now_utc() + time::Duration::minutes(5) {
            return crypto::decrypt(key, a);
        }
    }
    let r = refresh_tok.ok_or_else(|| anyhow::anyhow!("no refresh token"))?;
    let t = refresh(&crypto::decrypt(key, &r)?).await?;
    save_tokens(db, key, account, &t).await?;
    Ok(t.access_token)
}

pub async fn save_tokens(db: &PgPool, key: &[u8; 32], account: Uuid, t: &Tokens) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE platform_accounts SET access_token = $2, refresh_token = $3, token_expires_at = now() + make_interval(secs => $4),
                refresh_expires_at = now() + make_interval(secs => $5) WHERE id = $1",
    )
    .bind(account)
    .bind(crypto::encrypt(key, &t.access_token)?)
    .bind(crypto::encrypt(key, &t.refresh_token)?)
    .bind(t.expires_in as f64)
    .bind(t.refresh_token_expires_in as f64)
    .execute(db)
    .await?;
    Ok(())
}

/// Service token for reading public profiles (About Me linking), from PSN_SERVICE_NPSSO.
pub async fn service_access(npsso: &str) -> anyhow::Result<String> {
    Ok(exchange_npsso(npsso).await?.access_token)
}

/// Syncs one PlayStation account: playtime from the game list, trophies from trophy titles.
pub async fn sync_account(db: &PgPool, key: Option<&[u8; 32]>, service_npsso: Option<&str>, account: Uuid) -> anyhow::Result<usize> {
    let (user_id, account_id, method, last): (Uuid, String, String, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT user_id, external_id, link_method, last_success_at FROM platform_accounts WHERE id = $1 AND platform = 'psn'")
            .bind(account)
            .fetch_one(db)
            .await?;
    let access = match (method.as_str(), key, service_npsso) {
        ("psn_signin", Some(k), _) => access_for(db, k, account).await?,
        ("about_me_code", _, Some(n)) => service_access(n).await?,
        _ => anyhow::bail!("PlayStation syncing isn't set up on this server yet"),
    };
    let c = http();
    let elapsed = last.map(|t| (OffsetDateTime::now_utc() - t).whole_minutes());
    let mut changed = 0;

    // Playtime (PS4/PS5). Shared only if the player's privacy settings allow it for About Me links.
    let mut offset = 0;
    loop {
        let res = c
            .get(format!("{API}/gamelist/v2/users/{account_id}/titles"))
            .query(&[("categories", "ps4_game,ps5_native_game"), ("limit", "200"), ("offset", &offset.to_string())])
            .bearer_auth(&access)
            .send()
            .await?;
        if !res.status().is_success() {
            break; // private game list: trophies below still work
        }
        let list: TitleList = res.json().await?;
        for t in &list.titles {
            let store_id = t.title_id.split('_').next();
            let Some(game_id) = stats::match_game(db, "psn", store_id, &t.name).await? else { continue };
            let minutes = t.play_duration.as_deref().and_then(iso_minutes);
            let last_played = t.last_played_date_time.as_deref().and_then(|d| OffsetDateTime::parse(d, &time::format_description::well_known::Rfc3339).ok());
            if stats::record(db, account, user_id, "psn", elapsed, &stats::Stat { game_id, minutes, trophies: None, last_played }).await? {
                changed += 1;
            }
        }
        match list.next_offset {
            Some(n) if n > offset && offset < 2000 => offset = n,
            _ => break,
        }
    }

    // Trophies.
    let res = c.get(format!("{API}/trophy/v1/users/{account_id}/trophyTitles")).query(&[("limit", "800")]).bearer_auth(&access).send().await?;
    if res.status().is_success() {
        let titles: TrophyTitles = res.json().await?;
        for t in &titles.trophy_titles {
            let Some(game_id) = stats::match_game(db, "psn", None, &t.trophy_title_name).await? else { continue };
            let trophies = Some((t.earned_trophies.total(), t.defined_trophies.total()));
            if stats::record(db, account, user_id, "psn", elapsed, &stats::Stat { game_id, minutes: None, trophies, last_played: None }).await? {
                changed += 1;
            }
        }
    }
    sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_success_at = now(), last_sync_error = NULL WHERE id = $1").bind(account).execute(db).await?;
    Ok(changed)
}

pub async fn sync_loop(db: PgPool, key: Option<[u8; 32]>, service_npsso: Option<String>) {
    loop {
        let due: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM platform_accounts WHERE platform = 'psn'
               AND (last_synced_at IS NULL OR last_synced_at < now() - interval '45 minutes')
             ORDER BY last_synced_at NULLS FIRST LIMIT 30",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for (id,) in due {
            if let Err(e) = sync_account(&db, key.as_ref(), service_npsso.as_deref(), id).await {
                tracing::warn!(account = %id, error = %e, "PlayStation sync failed");
                let _ = sqlx::query("UPDATE platform_accounts SET last_synced_at = now(), last_sync_error = $2 WHERE id = $1")
                    .bind(id)
                    .bind("Couldn't reach PlayStation. If this keeps happening, disconnect and link again.")
                    .execute(&db)
                    .await;
            }
            tokio::time::sleep(Duration::from_millis(500)).await; // be gentle with Sony
        }
        tokio::time::sleep(Duration::from_secs(600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_codes_and_durations() {
        assert_eq!(code_from_location("com.scee.psxandroid.scecompcall://redirect/?code=v3.AbC123&cid=x").as_deref(), Some("v3.AbC123"));
        assert_eq!(code_from_location("com.scee.psxandroid.scecompcall://redirect/?error=login_required"), None);
        assert_eq!(iso_minutes("PT228H56M33S"), Some(13736));
        assert_eq!(iso_minutes("PT45M"), Some(45));
        assert_eq!(iso_minutes("garbage"), None);
    }

    #[test]
    fn accepts_npsso_in_both_forms() {
        let raw = "a".repeat(64);
        assert_eq!(clean_npsso(&raw).as_deref(), Some(raw.as_str()));
        assert_eq!(clean_npsso(&format!("{{\"npsso\":\"{raw}\"}}")).as_deref(), Some(raw.as_str()));
        assert_eq!(clean_npsso("too-short"), None);
    }
}
