//! The game library from RAWG (rawg.io): titles, release dates, platforms, genres, scores, pictures.
//!
//! The free plan allows 20,000 requests a month, so we are careful with them:
//! - Once a week: the 10,000 most popular games, 40 at a time (250 requests).
//! - Once a day: new and upcoming releases (10 requests).
//! - A game's description, maker and crew need two requests of their own. They're fetched the first
//!   time someone opens the game's page and then kept.
//! Every request is counted, and we stop at MONTHLY_LIMIT.
//!
//! Search runs on our copy, so the website never calls RAWG. RAWG's terms ask for a link back to
//! them on every page that shows their data (see AppShell and the game page on the website).

use std::time::Duration;

use anyhow::{bail, Context};
use serde::Deserialize;
use sqlx::PgPool;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::platform_stats::normalize;

pub const API: &str = "https://api.rawg.io/api";
const PAGE_SIZE: usize = 40;
const POPULAR_PAGES: usize = 250;
const NEW_PAGES: usize = 10;
const MONTHLY_LIMIT: i64 = 18_000;

#[derive(Debug, Deserialize)]
struct PageOf<T> {
    next: Option<String>,
    results: Vec<T>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Named {
    pub name: String,
    #[serde(default)]
    pub slug: String,
}

#[derive(Debug, Deserialize)]
pub struct OnPlatform {
    pub platform: Named,
}

#[derive(Debug, Deserialize)]
pub struct RawgGame {
    pub id: i64,
    pub name: String,
    pub slug: String,
    /// "2022-02-25"
    pub released: Option<String>,
    pub background_image: Option<String>,
    /// Players' score, 0–5
    pub rating: Option<f32>,
    pub ratings_count: Option<i32>,
    /// How many RAWG players have it in their library
    pub added: Option<i32>,
    pub metacritic: Option<i32>,
    pub parent_platforms: Option<Vec<OnPlatform>>,
    pub platforms: Option<Vec<OnPlatform>>,
    pub genres: Option<Vec<Named>>,
    pub tags: Option<Vec<Named>>,
    pub esrb_rating: Option<Named>,
}

impl RawgGame {
    /// Mains is open from age 13, so porn games stay out. RAWG's "nsfw" tag also lands on ordinary
    /// games with adult scenes, so that one only counts when critics never reviewed the game.
    fn is_porn(&self) -> bool {
        let tag = |s: &str| self.tags.iter().flatten().any(|t| t.slug == s);
        self.esrb_rating.as_ref().is_some_and(|e| e.slug == "adults-only") || tag("hentai") || (tag("nsfw") && self.metacritic.is_none())
    }

    fn release_date(&self) -> Option<Date> {
        Date::parse(self.released.as_deref()?, time::macros::format_description!("[year]-[month]-[day]")).ok()
    }

    /// Ladder platforms, from RAWG's families ("PlayStation") or, without those, the single platforms ("PlayStation 5").
    fn ladders(&self) -> Vec<&'static str> {
        [("psn", "PlayStation"), ("xbox", "Xbox"), ("steam", "PC")]
            .into_iter()
            .filter(|(_, family)| {
                self.parent_platforms.iter().chain(&self.platforms).flatten().any(|p| p.platform.name.starts_with(family))
            })
            .map(|(ours, _)| ours)
            .collect()
    }
}

/// Turns their formatted description into plain text.
fn plain_text(html: &str) -> String {
    let html = html.replace("</p>", "\n").replace("<br />", "\n").replace("<br/>", "\n").replace("<br>", "\n");
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// RAWG sometimes appends the same text in other languages; keep the first one.
fn clean_description(text: &str) -> Option<String> {
    let cut = text.find("\nEspañol").unwrap_or(text.len());
    let t = text[..cut].trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// The extra facts on a game's own RAWG page.
#[derive(Deserialize)]
struct Details {
    /// Plain text. Not in their guide, so `description` is the fallback.
    description_raw: Option<String>,
    description: Option<String>,
    developers: Option<Vec<Named>>,
    publishers: Option<Vec<Named>>,
    website: Option<String>,
    /// Hours, on average
    playtime: Option<i32>,
    esrb_rating: Option<Named>,
    tags: Option<Vec<Tag>>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    #[serde(default)]
    slug: String,
    language: Option<String>,
}

#[derive(Deserialize)]
struct TeamMember {
    name: String,
    /// "director", "writer"...
    positions: Option<Vec<Named>>,
}

async fn save_details(db: &PgPool, game: Uuid, d: Option<Details>, team: Vec<TeamMember>) -> anyhow::Result<()> {
    let names = |v: Option<Vec<Named>>| v.unwrap_or_default().into_iter().map(|n| n.name).collect::<Vec<_>>();
    let mut tx = db.begin().await?;
    if let Some(d) = d {
        let text = d.description_raw.or_else(|| d.description.as_deref().map(plain_text)).as_deref().and_then(clean_description);
        let tags: Vec<String> = d
            .tags
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.language.as_deref().unwrap_or("eng") == "eng" && !["nsfw", "nudity", "sexual-content"].contains(&t.slug.as_str()) && !t.slug.starts_with("steam-"))
            .map(|t| t.name)
            .take(16)
            .collect();
        sqlx::query(
            "UPDATE games SET summary = COALESCE($2, summary), developers = $3, publishers = $4, website = $5, playtime_hours = $6, age_rating = $7, tags = $8 WHERE id = $1",
        )
        .bind(game)
        .bind(text)
        .bind(names(d.developers))
        .bind(names(d.publishers))
        .bind(d.website.filter(|w| w.starts_with("https://") || w.starts_with("http://")))
        .bind(d.playtime.filter(|h| *h > 0))
        .bind(d.esrb_rating.map(|e| e.name))
        .bind(tags)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM game_people WHERE game_id = $1 AND source = 'rawg'").bind(game).execute(&mut *tx).await?;
    for (i, p) in team.into_iter().enumerate() {
        let mut jobs = names(p.positions).join(", ");
        if let Some(first) = jobs.get(..1) {
            jobs = first.to_uppercase() + &jobs[1..];
        }
        sqlx::query("INSERT INTO game_people (game_id, source, kind, name, role, position) VALUES ($1, 'rawg', 'crew', $2, $3, $4) ON CONFLICT DO NOTHING")
            .bind(game)
            .bind(p.name)
            .bind(jobs)
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Clone)]
pub struct Rawg {
    db: PgPool,
    http: reqwest::Client,
    key: String,
    base: String,
}

impl Rawg {
    pub fn new(db: PgPool, key: String, base: String) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().expect("http client");
        Self { db, http, key, base }
    }

    /// Counts a request against this month's allowance. False when it's used up.
    async fn may_ask(&self) -> anyhow::Result<bool> {
        let now = OffsetDateTime::now_utc();
        let key = format!("rawg_requests_{}-{:02}", now.year(), now.month() as u8);
        let used: Option<String> = sqlx::query_scalar(
            "INSERT INTO sync_state AS s (key, value) VALUES ($1, '1')
             ON CONFLICT (key) DO UPDATE SET value = (s.value::bigint + 1)::text, updated_at = now()
             WHERE s.value::bigint < $2 RETURNING value",
        )
        .bind(key)
        .bind(MONTHLY_LIMIT)
        .fetch_optional(&self.db)
        .await?;
        Ok(used.is_some())
    }

    /// None when RAWG has no such page. The key travels in the address, so addresses never reach the log.
    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> anyhow::Result<Option<T>> {
        for attempt in 1..=3u64 {
            if !self.may_ask().await? {
                bail!("this month's RAWG requests are used up; it continues next month");
            }
            let res = self
                .http
                .get(format!("{}{path}", self.base))
                .query(&[("key", self.key.as_str())])
                .query(query)
                .send()
                .await
                .map_err(reqwest::Error::without_url)
                .context("couldn't reach RAWG")?;
            match res.status().as_u16() {
                200 => return Ok(Some(res.json().await.map_err(reqwest::Error::without_url).context("unexpected answer from RAWG")?)),
                404 => return Ok(None),
                401 | 403 => bail!("RAWG refused the key. Check RAWG_API_KEY in backend/.env"),
                429 | 500..=599 if attempt < 3 => tokio::time::sleep(Duration::from_secs(5 * attempt)).await,
                code => bail!("RAWG answered {code}"),
            }
        }
        bail!("RAWG kept refusing requests")
    }

    /// Imports a list, page by page. With a `cursor`, an interrupted import continues where it stopped.
    async fn import(&self, query: &[(&str, String)], pages: usize, cursor: Option<&str>) -> anyhow::Result<usize> {
        let mut first = 1;
        if let Some(c) = cursor {
            let done: Option<String> = sqlx::query_scalar("SELECT value FROM sync_state WHERE key = $1").bind(c).fetch_optional(&self.db).await?;
            first = done.and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) + 1;
        }
        let mut saved = 0;
        for page in first..=pages {
            let mut q = query.to_vec();
            q.extend([("page", page.to_string()), ("page_size", PAGE_SIZE.to_string()), ("exclude_additions", "true".into())]);
            let Some(list) = self.get::<PageOf<RawgGame>>("/games", &q).await? else { break };
            for g in list.results.iter().filter(|g| !g.is_porn()) {
                match upsert(&self.db, g).await {
                    Ok(_) => saved += 1,
                    Err(e) => tracing::warn!(error = ?e, "RAWG: skipped a game"),
                }
            }
            if let Some(c) = cursor {
                set_state(&self.db, c, &page.to_string()).await?;
            }
            if page % 25 == 0 {
                tracing::info!(page, saved, "RAWG: importing");
            }
            if list.next.is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if let Some(c) = cursor {
            set_state(&self.db, c, "0").await?;
        }
        Ok(saved)
    }

    pub async fn sync_popular(&self) -> anyhow::Result<usize> {
        let n = self.import(&[("ordering", "-added".into())], POPULAR_PAGES, Some("rawg_page")).await?;
        set_state(&self.db, "rawg_popular_done", "yes").await?;
        tracing::info!(games = n, "RAWG: popular games imported");
        Ok(n)
    }

    pub async fn sync_new(&self) -> anyhow::Result<usize> {
        let today = OffsetDateTime::now_utc().date();
        let dates = format!("{},{}", today - time::Duration::days(60), today + time::Duration::days(730));
        let n = self.import(&[("ordering", "-added".into()), ("dates", dates)], NEW_PAGES, None).await?;
        tracing::info!(games = n, "RAWG: new releases imported");
        Ok(n)
    }

    /// Fetches a game's description, facts and crew if we don't have them yet. Quick to give up: the page can do without.
    pub async fn fill_details(&self, game: Uuid) -> anyhow::Result<()> {
        // Claims the game first, so a crowd opening the same page causes one request, not hundreds.
        let claimed: Option<i64> = sqlx::query_scalar(
            "UPDATE games SET rawg_details_at = now() WHERE id = $1 AND rawg_id IS NOT NULL AND rawg_details_at IS NULL RETURNING rawg_id",
        )
        .bind(game)
        .fetch_optional(&self.db)
        .await?;
        let Some(rawg_id) = claimed else { return Ok(()) };
        let path = format!("/games/{rawg_id}");
        let team = format!("{path}/development-team");
        let team_size = [("page_size", PAGE_SIZE.to_string())];
        let result = tokio::try_join!(self.get::<Details>(&path, &[]), self.get::<PageOf<TeamMember>>(&team, &team_size));
        match result {
            Ok((details, team)) => save_details(&self.db, game, details, team.map(|t| t.results).unwrap_or_default()).await,
            Err(e) => {
                sqlx::query("UPDATE games SET rawg_details_at = NULL WHERE id = $1").bind(game).execute(&self.db).await?;
                Err(e)
            }
        }
    }

    /// Popular games weekly, new releases daily.
    pub async fn run(self) {
        loop {
            let fresh: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sync_state WHERE key = 'rawg_popular_done' AND updated_at > now() - interval '7 days')")
                .fetch_one(&self.db)
                .await
                .unwrap_or(false);
            let result = async {
                if !fresh {
                    self.sync_popular().await?;
                }
                self.sync_new().await
            };
            let wait = match result.await {
                Ok(_) => 24,
                Err(e) => {
                    tracing::warn!("RAWG sync stopped: {e:#}. Trying again in an hour");
                    1
                }
            };
            tokio::time::sleep(Duration::from_secs(wait * 3600)).await;
        }
    }
}

async fn set_state(db: &PgPool, key: &str, value: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO sync_state (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()")
        .bind(key)
        .bind(value)
        .execute(db)
        .await?;
    Ok(())
}

/// Saves one game and returns its id. A game we already have (sample games, or from IGDB) is linked
/// instead of duplicated, so its community, logs and reviews stay with it.
pub async fn upsert(db: &PgPool, g: &RawgGame) -> anyhow::Result<Uuid> {
    let mut tx = db.begin().await?;
    let known: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM games
         WHERE rawg_id = $1
            OR (rawg_id IS NULL AND (slug = $2
                OR ($3 <> '' AND regexp_replace(lower(title), '[^a-z0-9]', '', 'g') = $3
                    AND ($4::date IS NULL OR release_date IS NULL OR abs(release_date - $4::date) < 400))))
         ORDER BY (rawg_id IS NOT NULL) DESC, (slug = $2) DESC LIMIT 1",
    )
    .bind(g.id)
    .bind(&g.slug)
    .bind(normalize(&g.name))
    .bind(g.release_date())
    .fetch_optional(&mut *tx)
    .await?;
    let id = match known {
        Some(id) => id,
        None => {
            // Another game may already use this address.
            sqlx::query_scalar(
                "INSERT INTO games (title, slug) VALUES ($1, CASE WHEN EXISTS (SELECT 1 FROM games WHERE slug = $2) THEN $2 || '-' || $3::text ELSE $2 END) RETURNING id",
            )
            .bind(&g.name)
            .bind(&g.slug)
            .bind(g.id)
            .fetch_one(&mut *tx)
            .await?
        }
    };

    let genres: Vec<&str> = g.genres.iter().flatten().map(|x| x.name.as_str()).collect();
    let platforms: Vec<&str> = g.platforms.iter().flatten().map(|p| p.platform.name.as_str()).collect();
    let players = g.rating.filter(|_| g.ratings_count.unwrap_or(0) > 0).map(|r| r * 20.0);
    let critics = g.metacritic.map(|m| m as f32);
    let total = match (players, critics) {
        (Some(p), Some(c)) => Some((p + c) / 2.0),
        (p, c) => p.or(c),
    };
    // total_rating_count ranks search results; "added" does that best, also for games not out yet.
    sqlx::query(
        "UPDATE games SET rawg_id = $2, rawg_slug = $3, title = $4,
            release_date = COALESCE($5, release_date), cover_url = COALESCE($6, cover_url), genres = $7, platform_names = $8,
            user_rating = $9, user_rating_count = $10, critic_rating = $11, total_rating = $12, total_rating_count = $13
         WHERE id = $1",
    )
    .bind(id)
    .bind(g.id)
    .bind(&g.slug)
    .bind(&g.name)
    .bind(g.release_date())
    .bind(g.background_image.as_deref().filter(|u| u.starts_with("https://")))
    .bind(genres)
    .bind(platforms)
    .bind(players)
    .bind(g.ratings_count.unwrap_or(0))
    .bind(critics)
    .bind(total)
    .bind(g.added.unwrap_or(0))
    .execute(&mut *tx)
    .await?;
    // Only adds ladders: a gap in RAWG's data must never remove one people are already on.
    sqlx::query("INSERT INTO game_platforms (game_id, platform) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(g.ladders())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_porn_out_but_not_the_witcher() {
        let game = |extra: &str| serde_json::from_str::<RawgGame>(&format!(r#"{{"id":1,"name":"X","slug":"x",{extra}}}"#)).unwrap();
        assert!(game(r#""tags":[{"id":1,"name":"Hentai","slug":"hentai"}]"#).is_porn());
        assert!(game(r#""tags":[{"id":1,"name":"NSFW","slug":"nsfw"}],"metacritic":null"#).is_porn());
        assert!(game(r#""esrb_rating":{"id":5,"name":"Adults Only","slug":"adults-only"}"#).is_porn());
        assert!(!game(r#""tags":[{"id":1,"name":"NSFW","slug":"nsfw"}],"metacritic":92,"esrb_rating":{"id":4,"name":"Mature","slug":"mature"}"#).is_porn());
        assert!(!game(r#""tags":null,"platforms":null,"released":null"#).is_porn());
    }

    #[test]
    fn descriptions_stay_in_one_language() {
        assert_eq!(clean_description("A game.\nMore.\nEspañol\nUn juego.").as_deref(), Some("A game.\nMore."));
        assert_eq!(clean_description("  "), None);
        assert_eq!(clean_description(&plain_text("<p>Rise &amp; fall.<br />It&#39;s <b>hard</b>.</p>\n<p>Español<br />Difícil.</p>")).as_deref(), Some("Rise & fall.\nIt's hard."));
    }
}
