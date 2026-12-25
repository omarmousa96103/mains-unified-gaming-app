//! Imports the game catalog from IGDB (igdb.com, run by Twitch).
//!
//! How it works:
//! 1. Get an app token from Twitch with our Client ID + Secret.
//! 2. Ask IGDB for games 500 at a time, in id order, starting after the last id we saw.
//! 3. Save each game in our own `games` table (insert or update), with its platforms,
//!    genres, ratings, cover art and store ids (Steam / PlayStation / Xbox).
//! 4. Remember where we stopped in `sync_state`, so the next run continues from there.
//!
//! Mains search runs on our copy, so the website never calls IGDB directly.
//! IGDB allows 4 requests a second; we wait 300 ms between pages to stay under that.

use std::time::Duration;

use anyhow::{bail, Context};
use serde::Deserialize;
use sqlx::PgPool;
use time::OffsetDateTime;

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const GAMES_URL: &str = "https://api.igdb.com/v4/games";
const PAGE_SIZE: usize = 500;
const COVER_URL: &str = "https://images.igdb.com/igdb/image/upload/t_cover_big";

// IGDB platform ids → our three ladder platforms. Everything else (Switch, mobile…)
// is still shown in `platform_names`, it just has no ladder.
const PLAYSTATION: &[u64] = &[7, 8, 9, 38, 46, 48, 167];
const XBOX: &[u64] = &[11, 12, 49, 169];
const PC: &[u64] = &[3, 6, 14];

// IGDB external_game_source ids for the stores we import stats from.
const SOURCE_STEAM: u64 = 1;
const SOURCE_MICROSOFT: u64 = 11;
const SOURCE_XBOX: u64 = 31;
const SOURCE_PLAYSTATION: u64 = 36;

#[derive(Debug, Deserialize)]
pub struct IgdbGame {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub summary: Option<String>,
    pub storyline: Option<String>,
    /// Unix seconds
    pub first_release_date: Option<i64>,
    pub rating: Option<f32>,
    pub rating_count: Option<i32>,
    pub aggregated_rating: Option<f32>,
    pub aggregated_rating_count: Option<i32>,
    pub total_rating: Option<f32>,
    pub total_rating_count: Option<i32>,
    pub cover: Option<Cover>,
    #[serde(default)]
    pub genres: Vec<Named>,
    #[serde(default)]
    pub platforms: Vec<Platform>,
    #[serde(default)]
    pub external_games: Vec<ExternalGame>,
    /// Unix seconds
    pub updated_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct Cover {
    pub image_id: String,
}

#[derive(Debug, Deserialize)]
pub struct Named {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Platform {
    pub id: u64,
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExternalGame {
    pub uid: Option<String>,
    /// Newer field name.
    pub external_game_source: Option<u64>,
    /// Older field name (deprecated by IGDB, still sent for many games).
    pub category: Option<u64>,
}

/// What we store, worked out from one IGDB game.
#[derive(Debug, PartialEq)]
pub struct CatalogGame {
    pub igdb_id: i64,
    pub title: String,
    pub slug: String,
    pub summary: Option<String>,
    pub storyline: Option<String>,
    pub release_date: Option<time::Date>,
    pub cover_url: Option<String>,
    pub genres: Vec<String>,
    pub platform_names: Vec<String>,
    /// Our ladder platforms: "psn", "xbox", "steam"
    pub ladder_platforms: Vec<&'static str>,
    /// (platform, store id)
    pub store_ids: Vec<(&'static str, String)>,
    pub user_rating: Option<f32>,
    pub user_rating_count: i32,
    pub critic_rating: Option<f32>,
    pub critic_rating_count: i32,
    pub total_rating: Option<f32>,
    pub total_rating_count: i32,
    pub updated_at: Option<OffsetDateTime>,
}

impl From<IgdbGame> for CatalogGame {
    fn from(g: IgdbGame) -> Self {
        let mut ladder_platforms = Vec::new();
        for (ids, name) in [(PLAYSTATION, "psn"), (XBOX, "xbox"), (PC, "steam")] {
            if g.platforms.iter().any(|p| ids.contains(&p.id)) {
                ladder_platforms.push(name);
            }
        }

        let mut store_ids = Vec::new();
        for e in &g.external_games {
            let Some(uid) = e.uid.as_ref().filter(|u| !u.is_empty()) else { continue };
            let platform = match e.external_game_source.or(e.category) {
                Some(SOURCE_STEAM) => "steam",
                Some(SOURCE_PLAYSTATION) => "psn",
                Some(SOURCE_XBOX) | Some(SOURCE_MICROSOFT) => "xbox",
                _ => continue,
            };
            if !store_ids.iter().any(|(p, u)| *p == platform && u == uid) {
                store_ids.push((platform, uid.clone()));
            }
        }

        let mut platform_names: Vec<String> = g.platforms.iter().filter_map(|p| p.name.clone()).collect();
        platform_names.sort();
        platform_names.dedup();

        CatalogGame {
            igdb_id: g.id as i64,
            title: g.name,
            slug: g.slug,
            summary: g.summary,
            storyline: g.storyline,
            release_date: g
                .first_release_date
                .and_then(|t| OffsetDateTime::from_unix_timestamp(t).ok())
                .map(|t| t.date()),
            cover_url: g.cover.map(|c| format!("{COVER_URL}/{}.jpg", c.image_id)),
            genres: g.genres.into_iter().map(|n| n.name).collect(),
            platform_names,
            ladder_platforms,
            store_ids,
            user_rating: g.rating,
            user_rating_count: g.rating_count.unwrap_or(0),
            critic_rating: g.aggregated_rating,
            critic_rating_count: g.aggregated_rating_count.unwrap_or(0),
            total_rating: g.total_rating,
            total_rating_count: g.total_rating_count.unwrap_or(0),
            updated_at: g.updated_at.and_then(|t| OffsetDateTime::from_unix_timestamp(t).ok()),
        }
    }
}

pub struct IgdbClient {
    http: reqwest::Client,
    client_id: String,
    client_secret: String,
    token: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

impl IgdbClient {
    pub fn new(client_id: String, client_secret: String) -> Self {
        Self { http: reqwest::Client::new(), client_id, client_secret, token: None }
    }

    async fn token(&mut self) -> anyhow::Result<String> {
        if let Some(t) = &self.token {
            return Ok(t.clone());
        }
        let res = self
            .http
            .post(TOKEN_URL)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("grant_type", "client_credentials"),
            ])
            .send()
            .await
            .context("couldn't reach Twitch to get an IGDB token")?;
        if !res.status().is_success() {
            bail!("Twitch refused the IGDB Client ID / Secret ({}). Check backend/.env", res.status());
        }
        let token = res.json::<TokenResponse>().await?.access_token;
        self.token = Some(token.clone());
        Ok(token)
    }

    /// One page of main games (no DLCs or editions) with an id above `after_id`.
    pub async fn games_after(&mut self, after_id: u64) -> anyhow::Result<Vec<IgdbGame>> {
        let query = format!(
            "fields name, slug, summary, storyline, first_release_date, rating, rating_count, \
             aggregated_rating, aggregated_rating_count, total_rating, total_rating_count, \
             cover.image_id, genres.name, platforms.name, external_games.uid, \
             external_games.external_game_source, external_games.category, updated_at; \
             where id > {after_id} & parent_game = null & version_parent = null & platforms != null; \
             sort id asc; limit {PAGE_SIZE};"
        );
        for attempt in 0..3 {
            let token = self.token().await?;
            let res = self
                .http
                .post(GAMES_URL)
                .header("Client-ID", &self.client_id)
                .bearer_auth(&token)
                .body(query.clone())
                .send()
                .await?;
            match res.status().as_u16() {
                200 => return Ok(res.json().await.context("unexpected IGDB response")?),
                401 => self.token = None, // token expired: get a new one and retry
                429 => tokio::time::sleep(Duration::from_secs(1 + attempt)).await,
                code => bail!("IGDB answered {code}: {}", res.text().await.unwrap_or_default()),
            }
        }
        bail!("IGDB kept refusing requests; try again later")
    }
}

/// Saves one game. Returns true if it was new.
pub async fn upsert(db: &PgPool, g: &CatalogGame) -> anyhow::Result<bool> {
    let mut tx = db.begin().await?;

    // A game added by hand (dev seed) with the same slug gets linked to IGDB instead of duplicated.
    sqlx::query("UPDATE games SET igdb_id = $1 WHERE slug = $2 AND igdb_id IS NULL")
        .bind(g.igdb_id)
        .bind(&g.slug)
        .execute(&mut *tx)
        .await?;

    let (game_id, inserted): (uuid::Uuid, bool) = sqlx::query_as(
        "INSERT INTO games (igdb_id, title, slug, summary, storyline, release_date, cover_url, genres,
                            platform_names, user_rating, user_rating_count, critic_rating, critic_rating_count,
                            total_rating, total_rating_count, igdb_updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
         ON CONFLICT (igdb_id) DO UPDATE SET
            title = EXCLUDED.title, summary = EXCLUDED.summary, storyline = EXCLUDED.storyline,
            release_date = EXCLUDED.release_date, cover_url = EXCLUDED.cover_url, genres = EXCLUDED.genres,
            platform_names = EXCLUDED.platform_names, user_rating = EXCLUDED.user_rating,
            user_rating_count = EXCLUDED.user_rating_count, critic_rating = EXCLUDED.critic_rating,
            critic_rating_count = EXCLUDED.critic_rating_count, total_rating = EXCLUDED.total_rating,
            total_rating_count = EXCLUDED.total_rating_count, igdb_updated_at = EXCLUDED.igdb_updated_at
         RETURNING id, (xmax = 0) AS inserted",
    )
    .bind(g.igdb_id)
    .bind(&g.title)
    .bind(&g.slug)
    .bind(&g.summary)
    .bind(&g.storyline)
    .bind(g.release_date)
    .bind(&g.cover_url)
    .bind(&g.genres)
    .bind(&g.platform_names)
    .bind(g.user_rating)
    .bind(g.user_rating_count)
    .bind(g.critic_rating)
    .bind(g.critic_rating_count)
    .bind(g.total_rating)
    .bind(g.total_rating_count)
    .bind(g.updated_at)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM game_platforms WHERE game_id = $1").bind(game_id).execute(&mut *tx).await?;
    for p in &g.ladder_platforms {
        sqlx::query("INSERT INTO game_platforms (game_id, platform) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(game_id)
            .bind(p)
            .execute(&mut *tx)
            .await?;
    }
    for (platform, uid) in &g.store_ids {
        sqlx::query(
            "INSERT INTO game_platform_ids (game_id, platform, external_game_id) VALUES ($1, $2, $3)
             ON CONFLICT (platform, external_game_id) DO UPDATE SET game_id = EXCLUDED.game_id",
        )
        .bind(game_id)
        .bind(platform)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(inserted)
}

/// Imports up to `max_pages` pages (500 games each), continuing from the last run.
/// When it reaches the end of the catalog it starts over next time, picking up changes.
pub async fn sync(db: &PgPool, client_id: String, client_secret: String, max_pages: usize) -> anyhow::Result<()> {
    let mut client = IgdbClient::new(client_id, client_secret);
    let mut after: u64 = sqlx::query_as::<_, (String,)>("SELECT value FROM sync_state WHERE key = 'igdb_last_id'")
        .fetch_optional(db)
        .await?
        .and_then(|(v,)| v.parse().ok())
        .unwrap_or(0);

    let (mut new, mut updated) = (0usize, 0usize);
    for page in 0..max_pages {
        let games = client.games_after(after).await?;
        if games.is_empty() {
            tracing::info!("IGDB: reached the end of the catalog; next run starts from the beginning");
            after = 0;
            save_cursor(db, after).await?;
            break;
        }
        for g in games {
            after = after.max(g.id);
            match upsert(db, &CatalogGame::from(g)).await {
                Ok(true) => new += 1,
                Ok(false) => updated += 1,
                Err(e) => tracing::warn!(error = ?e, "IGDB: skipped a game"),
            }
        }
        save_cursor(db, after).await?;
        tracing::info!(page = page + 1, last_id = after, new, updated, "IGDB: imported a page");
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    tracing::info!(new, updated, "IGDB sync finished");
    Ok(())
}

async fn save_cursor(db: &PgPool, after: u64) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO sync_state (key, value) VALUES ('igdb_last_id', $1)
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(after.to_string())
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed example of a real IGDB response.
    const SAMPLE: &str = r#"[{
        "id": 119133, "name": "Elden Ring", "slug": "elden-ring",
        "summary": "Rise, Tarnished.", "first_release_date": 1645747200,
        "rating": 91.2, "rating_count": 1500, "aggregated_rating": 95.0, "aggregated_rating_count": 40,
        "total_rating": 93.1, "total_rating_count": 1540,
        "cover": {"id": 1, "image_id": "co4jni"},
        "genres": [{"id": 12, "name": "Role-playing (RPG)"}, {"id": 31, "name": "Adventure"}],
        "platforms": [{"id": 6, "name": "PC (Microsoft Windows)"}, {"id": 167, "name": "PlayStation 5"},
                      {"id": 169, "name": "Xbox Series X|S"}, {"id": 48, "name": "PlayStation 4"}],
        "external_games": [{"id": 1, "uid": "1245620", "category": 1},
                           {"id": 2, "uid": "PPSA04609", "external_game_source": 36},
                           {"id": 3, "uid": "9P3J32CTXLRZ", "external_game_source": 11},
                           {"id": 4, "uid": "elden-ring", "external_game_source": 5}],
        "updated_at": 1700000000
    }]"#;

    #[test]
    fn maps_an_igdb_game() {
        let games: Vec<IgdbGame> = serde_json::from_str(SAMPLE).unwrap();
        let g = CatalogGame::from(games.into_iter().next().unwrap());
        assert_eq!(g.title, "Elden Ring");
        assert_eq!(g.release_date, Some(time::macros::date!(2022 - 02 - 25)));
        assert_eq!(g.cover_url.as_deref(), Some("https://images.igdb.com/igdb/image/upload/t_cover_big/co4jni.jpg"));
        assert_eq!(g.ladder_platforms, vec!["psn", "xbox", "steam"]);
        assert_eq!(
            g.store_ids,
            vec![("steam", "1245620".to_string()), ("psn", "PPSA04609".to_string()), ("xbox", "9P3J32CTXLRZ".to_string())]
        );
        assert_eq!(g.genres, vec!["Role-playing (RPG)", "Adventure"]);
        assert_eq!(g.platform_names.len(), 4);
        assert_eq!(g.critic_rating, Some(95.0));
    }

    #[test]
    fn handles_missing_fields() {
        let g: IgdbGame = serde_json::from_str(r#"{"id": 5, "name": "Tiny", "slug": "tiny"}"#).unwrap();
        let c = CatalogGame::from(g);
        assert!(c.ladder_platforms.is_empty() && c.store_ids.is_empty() && c.cover_url.is_none());
        assert_eq!(c.total_rating_count, 0);
    }
}
