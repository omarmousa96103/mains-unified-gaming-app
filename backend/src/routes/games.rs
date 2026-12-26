//! Game catalog: search and game pages.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::MaybeUser,
    error::{AppError, AppResult},
    AppState,
};

#[derive(Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub limit: Option<i64>,
    /// Only games of this genre, e.g. "RPG"
    pub genre: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct GameSummary {
    pub id: Uuid,
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
    /// Ladder platforms: ["psn", "steam", "xbox"]
    pub platforms: Vec<String>,
    pub release_year: Option<i32>,
    pub total_rating: Option<f32>,
}

// Dates travel as "YYYY-MM-DD" in JSON.
time::serde::format_description!(ymd, Date, "[year]-[month]-[day]");

#[derive(Serialize, sqlx::FromRow)]
pub struct GameDetails {
    pub summary: Option<String>,
    pub storyline: Option<String>,
    pub genres: Vec<String>,
    /// Every platform, e.g. "PlayStation 5", "Nintendo Switch"
    pub platform_names: Vec<String>,
    #[serde(with = "ymd::option")]
    pub release_date: Option<time::Date>,
    pub user_rating: Option<f32>,
    pub user_rating_count: i32,
    pub critic_rating: Option<f32>,
    pub critic_rating_count: i32,
    pub total_rating_count: i32,
    pub from_igdb: bool,
    /// Set when the info comes from RAWG: rawg.io/games/{slug}
    pub rawg_slug: Option<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub tags: Vec<String>,
    pub website: Option<String>,
    pub age_rating: Option<String>,
    pub playtime_hours: Option<i32>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Person {
    pub name: String,
    /// The character they play, or their job. May be empty.
    pub role: String,
}

#[derive(Serialize)]
pub struct GamePage {
    #[serde(flatten)]
    pub game: GameSummary,
    #[serde(flatten)]
    pub details: GameDetails,
    /// The description, crew or cast is still on its way: ask again with `?check=true`.
    pub filling: bool,
    pub community_id: Option<Uuid>,
    pub member_count: i32,
    /// Is the signed-in player a member? (false for visitors)
    pub is_member: bool,
    pub my_role: Option<String>,
    pub counts: super::lists::Counts,
    pub cast: Vec<Person>,
    pub crew: Vec<Person>,
}

pub const GAME_COLUMNS: &str = "g.id, g.title, g.slug, g.cover_url,
    COALESCE(ARRAY(SELECT platform FROM game_platforms gp WHERE gp.game_id = g.id ORDER BY platform), '{}') AS platforms,
    EXTRACT(YEAR FROM g.release_date)::int AS release_year, g.total_rating";

pub async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> AppResult<Json<Vec<GameSummary>>> {
    let limit = params.limit.unwrap_or(20).clamp(1, 50);
    let q = params.q.unwrap_or_default().trim().to_lowercase();

    // Matches anywhere in the title. Titles that start with the search come first,
    // then the games people rate most (a good stand-in for popularity).
    let sql = format!(
        "SELECT {GAME_COLUMNS} FROM games g
         WHERE ($1 = '' OR lower(g.title) LIKE '%' || $1 || '%') AND ($3::text IS NULL OR g.genres @> ARRAY[$3])
         ORDER BY (lower(g.title) = $1) DESC, (lower(g.title) LIKE $1 || '%') DESC,
                  g.total_rating_count DESC, g.title
         LIMIT $2"
    );
    let games = sqlx::query_as::<_, GameSummary>(&sql)
        .bind(escape_like(&q))
        .bind(limit)
        .bind(params.genre.filter(|g| !g.is_empty()))
        .fetch_all(&state.db)
        .await?;
    Ok(Json(games))
}

#[derive(Deserialize)]
pub struct GameParams {
    /// Only look whether the details have arrived; never start fetching them again.
    #[serde(default)]
    check: bool,
}

/// Fetches the description, crew and cast the first time a game is opened, in the background.
/// Nobody waits for it: the page shows what we have, and asks again while this returns true.
async fn fill_in(state: &AppState, id: Uuid, start: bool) -> Result<bool, sqlx::Error> {
    if state.filling.lock().unwrap().contains(&id) {
        return Ok(true);
    }
    if !start {
        return Ok(false);
    }
    let (rawg_key, wikidata) = (state.config.rawg_api_key.clone(), state.config.wikidata_url.clone());
    let missing: bool = sqlx::query_scalar(
        "SELECT ($2 AND rawg_id IS NOT NULL AND rawg_details_at IS NULL)
             OR ($3 AND (cast_at IS NULL OR cast_at < now() - interval '30 days')) FROM games WHERE id = $1",
    )
    .bind(id)
    .bind(rawg_key.is_some())
    .bind(wikidata.is_some())
    .fetch_one(&state.db)
    .await?;
    if !missing {
        return Ok(false);
    }
    // False when another visitor got here first: their fetch is ours too.
    if !state.filling.lock().unwrap().insert(id) {
        return Ok(true);
    }
    let state = state.clone();
    tokio::spawn(async move {
        let _done = Filling(state.clone(), id);
        let about = async {
            let Some(key) = rawg_key else { return };
            let rawg = crate::rawg::Rawg::new(state.db.clone(), key, state.config.rawg_api_url.clone());
            if let Err(e) = rawg.fill_details(id).await {
                tracing::warn!("RAWG details failed: {e:#}");
            }
        };
        let cast = async {
            let Some(url) = wikidata else { return };
            if let Err(e) = crate::wikidata::fill_cast(&state.db, &url, id).await {
                tracing::warn!("Wikidata cast failed: {e:#}");
            }
        };
        tokio::join!(about, cast);
    });
    Ok(true)
}

/// Takes the game off the list when the work ends, also if it crashes.
struct Filling(AppState, Uuid);
impl Drop for Filling {
    fn drop(&mut self) {
        self.0.filling.lock().unwrap().remove(&self.1);
    }
}

pub async fn get_game(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
    Query(params): Query<GameParams>,
) -> AppResult<Json<GamePage>> {
    let sql = format!("SELECT {GAME_COLUMNS} FROM games g WHERE g.slug = $1");
    let game = sqlx::query_as::<_, GameSummary>(&sql)
        .bind(&slug)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Game not found"))?;

    let filling = fill_in(&state, game.id, !params.check).await?;

    let details = sqlx::query_as::<_, GameDetails>(
        "SELECT summary, storyline, genres, platform_names, release_date, user_rating, user_rating_count,
                critic_rating, critic_rating_count, total_rating_count, (igdb_id IS NOT NULL AND rawg_id IS NULL) AS from_igdb, rawg_slug,
                developers, publishers, tags, website, age_rating, playtime_hours
         FROM games WHERE id = $1",
    )
    .bind(game.id)
    .fetch_one(&state.db)
    .await?;

    let community: Option<(Uuid, i32)> =
        sqlx::query_as("SELECT id, member_count FROM communities WHERE game_id = $1")
            .bind(game.id)
            .fetch_optional(&state.db)
            .await?;

    let my_role: Option<String> = match (&viewer, community) {
        (Some(v), Some((cid, _))) => {
            sqlx::query_as::<_, (String,)>("SELECT role FROM community_members WHERE community_id = $1 AND user_id = $2")
                .bind(cid)
                .bind(v.id)
                .fetch_optional(&state.db)
                .await?
                .map(|(r,)| r)
        }
        _ => None,
    };

    let counts = super::lists::counts(&state, viewer.as_ref().map(|v| v.id).unwrap_or(Uuid::nil()), game.id).await?;
    let cast = sqlx::query_as::<_, Person>("SELECT name, role FROM game_people WHERE game_id = $1 AND kind = 'cast' ORDER BY position")
        .bind(game.id)
        .fetch_all(&state.db)
        .await?;
    // RAWG's crew first; Wikidata adds only people RAWG doesn't have.
    let crew = sqlx::query_as::<_, Person>(
        "SELECT name, role FROM game_people p WHERE game_id = $1 AND kind = 'crew'
           AND (source = 'rawg' OR NOT EXISTS (SELECT 1 FROM game_people r WHERE r.game_id = $1 AND r.source = 'rawg' AND r.kind = 'crew' AND lower(r.name) = lower(p.name)))
         ORDER BY source, position",
    )
    .bind(game.id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(GamePage {
        filling,
        counts,
        cast,
        crew,
        community_id: community.map(|c| c.0),
        member_count: community.map(|c| c.1).unwrap_or(0),
        is_member: my_role.is_some(),
        my_role,
        game,
        details,
    }))
}

/// Stops `%` and `_` typed by the user from acting as wildcards.
fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
