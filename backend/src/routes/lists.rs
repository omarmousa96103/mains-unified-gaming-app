//! Lists of games, like Letterboxd's. Public unless the owner makes them private.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::{CurrentUser, MaybeUser},
    error::{AppError, AppResult},
    routes::{
        games::{GameSummary, GAME_COLUMNS},
        posts::Author,
    },
    AppState,
};

const MAX_LISTS: i64 = 200;
const MAX_GAMES: usize = 500;

#[derive(Serialize)]
pub struct ListCard {
    pub id: Uuid,
    pub author: Author,
    pub title: String,
    pub description: String,
    pub ranked: bool,
    pub private: bool,
    pub like_count: i32,
    pub liked_by_me: bool,
    pub mine: bool,
    pub game_count: i64,
    /// The first five games, for the row of posters.
    pub preview: Vec<Preview>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize, Deserialize)]
pub struct Preview {
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    title: String,
    description: String,
    ranked: bool,
    private: bool,
    like_count: i32,
    liked_by_me: bool,
    mine: bool,
    game_count: i64,
    preview: sqlx::types::Json<Vec<Preview>>,
    updated_at: OffsetDateTime,
}

impl From<Row> for ListCard {
    fn from(r: Row) -> Self {
        ListCard {
            id: r.id,
            author: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
            title: r.title,
            description: r.description,
            ranked: r.ranked,
            private: r.private,
            like_count: r.like_count,
            liked_by_me: r.liked_by_me,
            mine: r.mine,
            game_count: r.game_count,
            preview: r.preview.0,
            updated_at: r.updated_at,
        }
    }
}

/// $1 = viewer (nil for visitors). Only lists they may see.
const SELECT: &str = "
    SELECT l.id, u.username, u.display_name, u.avatar_url, l.title, l.description, l.ranked, l.private, l.like_count, l.updated_at,
           EXISTS (SELECT 1 FROM game_list_likes k WHERE k.list_id = l.id AND k.user_id = $1) AS liked_by_me,
           (l.user_id = $1) AS mine,
           (SELECT count(*) FROM game_list_items i WHERE i.list_id = l.id) AS game_count,
           COALESCE((SELECT jsonb_agg(jsonb_build_object('title', x.title, 'slug', x.slug, 'cover_url', x.cover_url) ORDER BY x.position)
             FROM (SELECT g.title, g.slug, g.cover_url, i.position FROM game_list_items i JOIN games g ON g.id = i.game_id
                   WHERE i.list_id = l.id ORDER BY i.position LIMIT 5) x), '[]') AS preview
    FROM game_lists l JOIN users u ON u.id = l.user_id
    WHERE can_see_list($1, l.id)";

fn viewer_id(v: Option<CurrentUser>) -> Uuid {
    v.map(|v| v.id).unwrap_or(Uuid::nil())
}

async fn game_id(state: &AppState, slug: &str) -> AppResult<Uuid> {
    sqlx::query_scalar("SELECT id FROM games WHERE slug = $1").bind(slug).fetch_optional(&state.db).await?.ok_or(AppError::NotFound("Game not found"))
}

async fn card(state: &AppState, viewer: Uuid, id: Uuid) -> AppResult<ListCard> {
    let row = sqlx::query_as::<_, Row>(&format!("{SELECT} AND l.id = $2")).bind(viewer).bind(id).fetch_optional(&state.db).await?;
    Ok(row.ok_or(AppError::NotFound("List not found"))?.into())
}

/// GET /games/{slug}/lists: lists with this game in them, most liked first.
pub async fn with_game(State(state): State<AppState>, MaybeUser(v): MaybeUser, Path(slug): Path<String>) -> AppResult<Json<Vec<ListCard>>> {
    let game = game_id(&state, &slug).await?;
    let rows = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} AND EXISTS (SELECT 1 FROM game_list_items i WHERE i.list_id = l.id AND i.game_id = $2)
         ORDER BY (l.user_id = $1) DESC, l.like_count DESC, l.updated_at DESC LIMIT 60"
    ))
    .bind(viewer_id(v))
    .bind(game)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(ListCard::from).collect()))
}

/// GET /users/{username}/lists
pub async fn by_user(State(state): State<AppState>, MaybeUser(v): MaybeUser, Path(username): Path<String>) -> AppResult<Json<Vec<ListCard>>> {
    let rows = sqlx::query_as::<_, Row>(&format!("{SELECT} AND u.username = lower($2) ORDER BY l.updated_at DESC LIMIT 200"))
        .bind(viewer_id(v))
        .bind(username.trim_start_matches('@'))
        .fetch_all(&state.db)
        .await?;
    Ok(Json(rows.into_iter().map(ListCard::from).collect()))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct MyList {
    id: Uuid,
    title: String,
    private: bool,
    has_game: bool,
}

/// GET /games/{slug}/my-lists: your lists, and which already have this game ("Add to a list").
pub async fn mine_for_game(State(state): State<AppState>, user: CurrentUser, Path(slug): Path<String>) -> AppResult<Json<Vec<MyList>>> {
    let game = game_id(&state, &slug).await?;
    let lists = sqlx::query_as::<_, MyList>(
        "SELECT l.id, l.title, l.private, EXISTS (SELECT 1 FROM game_list_items i WHERE i.list_id = l.id AND i.game_id = $2) AS has_game
         FROM game_lists l WHERE l.user_id = $1 AND l.deleted_at IS NULL ORDER BY l.updated_at DESC",
    )
    .bind(user.id)
    .bind(game)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(lists))
}

#[derive(Serialize)]
pub struct ListPage {
    #[serde(flatten)]
    list: ListCard,
    games: Vec<GameSummary>,
}

/// GET /lists/{id}
pub async fn get(State(state): State<AppState>, MaybeUser(v): MaybeUser, Path(id): Path<Uuid>) -> AppResult<Json<ListPage>> {
    let list = card(&state, viewer_id(v), id).await?;
    let games = sqlx::query_as::<_, GameSummary>(&format!(
        "SELECT {GAME_COLUMNS} FROM game_list_items i JOIN games g ON g.id = i.game_id WHERE i.list_id = $1 ORDER BY i.position"
    ))
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(ListPage { list, games }))
}

#[derive(Deserialize)]
pub struct ListBody {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    ranked: bool,
    #[serde(default)]
    private: bool,
    /// Every game, in order.
    game_ids: Vec<Uuid>,
}

fn validate(b: &mut ListBody) -> AppResult<()> {
    b.title = b.title.trim().to_string();
    b.description = b.description.trim().to_string();
    if b.title.is_empty() || b.title.chars().count() > 100 {
        return Err(AppError::bad("INVALID_TITLE", "Give your list a name, up to 100 characters"));
    }
    if b.description.chars().count() > 1000 {
        return Err(AppError::bad("DESCRIPTION_TOO_LONG", "Descriptions are up to 1,000 characters"));
    }
    let mut seen = std::collections::HashSet::new();
    b.game_ids.retain(|g| seen.insert(*g));
    if b.game_ids.len() > MAX_GAMES {
        return Err(AppError::bad("LIST_FULL", "A list holds up to 500 games"));
    }
    Ok(())
}

async fn put_games(tx: &mut sqlx::PgConnection, list: Uuid, games: &[Uuid]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM game_list_items WHERE list_id = $1").bind(list).execute(&mut *tx).await?;
    // The join quietly drops ids that aren't games.
    sqlx::query(
        "INSERT INTO game_list_items (list_id, game_id, position)
         SELECT $1, g.id, x.n FROM unnest($2::uuid[]) WITH ORDINALITY AS x(id, n) JOIN games g ON g.id = x.id",
    )
    .bind(list)
    .bind(games)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// POST /lists
pub async fn create(State(state): State<AppState>, user: CurrentUser, Json(mut b): Json<ListBody>) -> AppResult<Json<ListCard>> {
    validate(&mut b)?;
    let have: i64 = sqlx::query_scalar("SELECT count(*) FROM game_lists WHERE user_id = $1 AND deleted_at IS NULL").bind(user.id).fetch_one(&state.db).await?;
    if have >= MAX_LISTS {
        return Err(AppError::bad("TOO_MANY_LISTS", "You can have up to 200 lists"));
    }
    let mut tx = state.db.begin().await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO game_lists (user_id, title, description, ranked, private) VALUES ($1, $2, $3, $4, $5) RETURNING id")
        .bind(user.id)
        .bind(&b.title)
        .bind(&b.description)
        .bind(b.ranked)
        .bind(b.private)
        .fetch_one(&mut *tx)
        .await?;
    put_games(&mut tx, id, &b.game_ids).await?;
    tx.commit().await?;
    Ok(Json(card(&state, user.id, id).await?))
}

/// PUT /lists/{id}: the owner saves the whole list again.
pub async fn update(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>, Json(mut b): Json<ListBody>) -> AppResult<Json<ListCard>> {
    validate(&mut b)?;
    let mut tx = state.db.begin().await?;
    let changed = sqlx::query(
        "UPDATE game_lists SET title = $3, description = $4, ranked = $5, private = $6, updated_at = now() WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .bind(&b.title)
    .bind(&b.description)
    .bind(b.ranked)
    .bind(b.private)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(AppError::NotFound("List not found"));
    }
    put_games(&mut tx, id, &b.game_ids).await?;
    tx.commit().await?;
    Ok(Json(card(&state, user.id, id).await?))
}

/// DELETE /lists/{id}: the owner, or the site admin.
pub async fn delete(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let changed = sqlx::query(
        "UPDATE game_lists SET deleted_at = now() WHERE id = $1 AND deleted_at IS NULL AND (user_id = $2 OR (SELECT is_admin FROM users WHERE id = $2))",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(AppError::NotFound("List not found"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Locks your list for a change, or says it doesn't exist.
async fn own(tx: &mut sqlx::PgConnection, user: Uuid, list: Uuid) -> AppResult<()> {
    let found: Option<Uuid> = sqlx::query_scalar("UPDATE game_lists SET updated_at = now() WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL RETURNING id")
        .bind(list)
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?;
    found.map(|_| ()).ok_or(AppError::NotFound("List not found"))
}

/// POST /lists/{id}/games/{slug}: adds a game at the end.
pub async fn add_game(State(state): State<AppState>, user: CurrentUser, Path((id, slug)): Path<(Uuid, String)>) -> AppResult<StatusCode> {
    let game = game_id(&state, &slug).await?;
    let mut tx = state.db.begin().await?;
    own(&mut tx, user.id, id).await?;
    let (n, last): (i64, i32) = sqlx::query_as("SELECT count(*), COALESCE(max(position), 0) FROM game_list_items WHERE list_id = $1").bind(id).fetch_one(&mut *tx).await?;
    if n as usize >= MAX_GAMES {
        return Err(AppError::bad("LIST_FULL", "A list holds up to 500 games"));
    }
    sqlx::query("INSERT INTO game_list_items (list_id, game_id, position) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING").bind(id).bind(game).bind(last + 1).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /lists/{id}/games/{slug}
pub async fn remove_game(State(state): State<AppState>, user: CurrentUser, Path((id, slug)): Path<(Uuid, String)>) -> AppResult<StatusCode> {
    let game = game_id(&state, &slug).await?;
    let mut tx = state.db.begin().await?;
    own(&mut tx, user.id, id).await?;
    sqlx::query("DELETE FROM game_list_items WHERE list_id = $1 AND game_id = $2").bind(id).bind(game).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /lists/{id}/like
pub async fn like(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let added = sqlx::query("INSERT INTO game_list_likes (list_id, user_id) SELECT $1, $2 WHERE can_see_list($2, $1) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if added == 1 {
        sqlx::query("UPDATE game_lists SET like_count = like_count + 1 WHERE id = $1").bind(id).execute(&state.db).await?;
        sqlx::query(
            "INSERT INTO notifications (user_id, kind, actor_id, data)
             SELECT user_id, 'list_like', $2, jsonb_build_object('list_id', id, 'title', title) FROM game_lists WHERE id = $1 AND user_id <> $2",
        )
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /lists/{id}/like
pub async fn unlike(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let removed = sqlx::query("DELETE FROM game_list_likes WHERE list_id = $1 AND user_id = $2").bind(id).bind(user.id).execute(&state.db).await?.rows_affected();
    if removed == 1 {
        sqlx::query("UPDATE game_lists SET like_count = GREATEST(like_count - 1, 0) WHERE id = $1").bind(id).execute(&state.db).await?;
        sqlx::query("DELETE FROM notifications WHERE kind = 'list_like' AND actor_id = $1 AND data->>'list_id' = $2::text AND read_at IS NULL")
            .bind(user.id)
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Who played it ----------

#[derive(Serialize, sqlx::FromRow)]
pub struct PlayerRow {
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    /// From their latest log with a rating, 1–10 (half stars).
    rating: Option<i16>,
    logged: bool,
    /// Verified playtime from linked accounts.
    minutes: Option<i64>,
    i_follow: bool,
}

/// Everyone who logged $2 or has verified playtime in it. Only for counting: never name people from this alone.
const PLAYED: &str = "
    (SELECT user_id FROM game_logs WHERE game_id = $2 AND deleted_at IS NULL
     UNION SELECT user_id FROM platform_game_stats WHERE game_id = $2 AND minutes_played > 0) x
    JOIN users u ON u.id = x.user_id AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL";

/// Goes after PLAYED: the ones viewer $1 may see by name. A written review is public, everything else
/// follows the player's activity setting (under-18s: friends only).
const SHOWN: &str = "
    CROSS JOIN LATERAL (SELECT can_see_activity($1, u.id) AS open) a
    WHERE NOT hidden_from($1, u.id, NULL)
      AND (a.open OR EXISTS (SELECT 1 FROM game_logs r WHERE r.user_id = u.id AND r.game_id = $2 AND r.review IS NOT NULL AND r.deleted_at IS NULL))";

#[derive(Deserialize)]
pub struct PlayersParams {
    offset: Option<i64>,
}

#[derive(Serialize)]
pub struct Players {
    items: Vec<PlayerRow>,
    /// Everyone who played it, including people who keep that private.
    total: i64,
    /// How many of them you can see by name.
    shown: i64,
}

/// GET /games/{slug}/players: people you follow first, then the most hours.
pub async fn players(State(state): State<AppState>, MaybeUser(v): MaybeUser, Path(slug): Path<String>, Query(p): Query<PlayersParams>) -> AppResult<Json<Players>> {
    let game = game_id(&state, &slug).await?;
    let viewer = viewer_id(v);
    let rows = sqlx::query_as::<_, PlayerRow>(&format!(
        "SELECT y.*, l.rating, (l.id IS NOT NULL) AS logged FROM (
            SELECT u.id, u.username, u.display_name, u.avatar_url, a.open,
                   CASE WHEN a.open THEN (SELECT sum(minutes_played)::bigint FROM platform_game_stats s WHERE s.user_id = u.id AND s.game_id = $2 AND s.minutes_played > 0) END AS minutes,
                   EXISTS (SELECT 1 FROM follows f WHERE f.follower_id = $1 AND f.followee_id = u.id) AS i_follow
            FROM {PLAYED} {SHOWN}) y
         LEFT JOIN LATERAL (SELECT id, rating FROM game_logs r WHERE r.user_id = y.id AND r.game_id = $2 AND r.deleted_at IS NULL AND (y.open OR r.review IS NOT NULL)
                            ORDER BY (r.rating IS NULL), r.created_at DESC LIMIT 1) l ON true
         ORDER BY (y.id = $1) DESC, y.i_follow DESC, y.minutes DESC NULLS LAST, y.username LIMIT 50 OFFSET $3"
    ))
    .bind(viewer)
    .bind(game)
    .bind(p.offset.unwrap_or(0).max(0))
    .fetch_all(&state.db)
    .await?;
    let (total, shown): (i64, i64) = sqlx::query_as(&format!("SELECT (SELECT count(*) FROM {PLAYED}), (SELECT count(*) FROM {PLAYED} {SHOWN})"))
        .bind(viewer)
        .bind(game)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(Players { items: rows, total, shown }))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Counts {
    pub reviews: i64,
    pub players: i64,
    pub lists: i64,
}

/// The three boxes on a game page. Reviews and lists count what this viewer would find inside; players
/// counts everyone, because a number names nobody.
pub async fn counts(state: &AppState, viewer: Uuid, game: Uuid) -> Result<Counts, sqlx::Error> {
    sqlx::query_as(&format!(
        "SELECT (SELECT count(*) FROM game_logs l JOIN users u ON u.id = l.user_id
                 WHERE l.game_id = $2 AND l.review IS NOT NULL AND l.deleted_at IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
                   AND NOT hidden_from($1, l.user_id, NULL)) AS reviews,
                (SELECT count(*) FROM {PLAYED}) AS players,
                (SELECT count(*) FROM game_list_items i WHERE i.game_id = $2 AND can_see_list($1, i.list_id)) AS lists"
    ))
    .bind(viewer)
    .bind(game)
    .fetch_one(&state.db)
    .await
}
