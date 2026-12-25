//! Community pages, posts, comments, likes, live chat and the home feed.
//!
//! Rules:
//! - Only members can post or chat in a community (joining is one tap, so this just
//!   keeps drive-by spam down).
//! - Authors can delete their own posts; community moderators/admins and site admins
//!   can delete any post in their community (soft delete, so reports can still be reviewed).
//! - Blocked players' posts don't show up for the person who blocked them.

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::StatusCode,
    response::Response,
    Json,
};
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::{
    auth::{CurrentUser, MaybeUser},
    chat::ChatMessage,
    error::{AppError, AppResult},
    AppState,
};

const PAGE: i64 = 20;

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Author {
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Serialize)]
pub struct PostView {
    pub id: Uuid,
    pub author: Author,
    /// None for profile posts.
    pub community: Option<CommunityRef>,
    pub body: String,
    pub like_count: i32,
    pub comment_count: i32,
    pub liked_by_me: bool,
    pub can_delete: bool,
    /// Picture addresses, in order (up to 4).
    pub media: Vec<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct CommunityRef {
    pub slug: String,
    pub title: String,
}

#[derive(sqlx::FromRow)]
struct PostRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    community_slug: Option<String>,
    community_title: Option<String>,
    body: String,
    like_count: i32,
    comment_count: i32,
    liked_by_me: bool,
    can_delete: bool,
    media: Vec<String>,
    created_at: OffsetDateTime,
}

impl From<PostRow> for PostView {
    fn from(r: PostRow) -> Self {
        PostView {
            id: r.id,
            author: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
            community: match (r.community_slug, r.community_title) {
                (Some(slug), Some(title)) => Some(CommunityRef { slug, title }),
                _ => None,
            },
            body: r.body,
            like_count: r.like_count,
            comment_count: r.comment_count,
            liked_by_me: r.liked_by_me,
            can_delete: r.can_delete,
            media: r.media,
            created_at: rfc3339(r.created_at),
        }
    }
}

#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Deserialize)]
pub struct CursorParams {
    pub cursor: Option<String>,
    pub filter: Option<String>,
}

fn rfc3339(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

fn parse_cursor(c: &Option<String>) -> AppResult<Option<OffsetDateTime>> {
    match c {
        Some(c) => Ok(Some(OffsetDateTime::parse(c, &Rfc3339).map_err(|_| AppError::bad("INVALID_CURSOR", "Bad cursor"))?)),
        None => Ok(None),
    }
}

/// The SELECT shared by every post list. `$1` is the viewer (nil UUID for visitors).
const POST_SELECT: &str = "
    SELECT p.id, u.username, u.display_name, u.avatar_url,
           g.slug AS community_slug, g.title AS community_title,
           p.body, p.like_count, p.comment_count, p.created_at,
           ARRAY(SELECT pm.url FROM post_media pm WHERE pm.post_id = p.id ORDER BY pm.position) AS media,
           EXISTS(SELECT 1 FROM post_likes l WHERE l.post_id = p.id AND l.user_id = $1) AS liked_by_me,
           (p.author_id = $1
             OR EXISTS(SELECT 1 FROM users a WHERE a.id = $1 AND a.is_admin)
             OR EXISTS(SELECT 1 FROM community_members m WHERE m.community_id = p.community_id
                        AND m.user_id = $1 AND m.role IN ('moderator', 'admin'))) AS can_delete
    FROM posts p
    JOIN users u ON u.id = p.author_id
    LEFT JOIN communities c ON c.id = p.community_id
    LEFT JOIN games g ON g.id = c.game_id
    WHERE p.deleted_at IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
      AND NOT hidden_from($1, p.author_id, p.community_id)";

fn page_of(rows: Vec<PostRow>) -> Page<PostView> {
    let next_cursor = if rows.len() as i64 == PAGE { rows.last().map(|r| rfc3339(r.created_at)) } else { None };
    Page { items: rows.into_iter().map(PostView::from).collect(), next_cursor }
}

async fn community_by_slug(state: &AppState, slug: &str) -> AppResult<(Uuid, String)> {
    let row: Option<(Option<Uuid>, Uuid, String)> = sqlx::query_as(
        "SELECT c.id, g.id, g.title FROM games g LEFT JOIN communities c ON c.game_id = g.id WHERE g.slug = $1",
    )
    .bind(slug)
    .fetch_optional(&state.db)
    .await?;
    match row {
        None => Err(AppError::NotFound("Game not found")),
        Some((Some(id), _, title)) => Ok((id, title)),
        Some((None, game_id, title)) => {
            // Every game has a community; create it the first time someone visits.
            let (id,): (Uuid,) = sqlx::query_as(
                "INSERT INTO communities (game_id) VALUES ($1)
                 ON CONFLICT (game_id) DO UPDATE SET game_id = EXCLUDED.game_id RETURNING id",
            )
            .bind(game_id)
            .fetch_one(&state.db)
            .await?;
            Ok((id, title))
        }
    }
}

async fn require_member(state: &AppState, community_id: Uuid, user_id: Uuid) -> AppResult<()> {
    let (member,): (bool,) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM community_members WHERE community_id = $1 AND user_id = $2)",
    )
    .bind(community_id)
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;
    if member { Ok(()) } else { Err(AppError::bad("NOT_A_MEMBER", "Join the community first")) }
}

// ---------- Community page ----------

#[derive(Serialize)]
pub struct CommunityPage {
    pub slug: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub about: String,
    pub member_count: i32,
    pub in_chat: usize,
    pub moderators: Vec<Author>,
    pub is_member: bool,
    pub my_role: Option<String>,
    /// Moderator of this community, or the site admin.
    pub can_moderate: bool,
    pub application_pending: bool,
    pub banned: bool,
}

/// GET /communities/{slug}
pub async fn get_community(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
) -> AppResult<Json<CommunityPage>> {
    let (community_id, title) = community_by_slug(&state, &slug).await?;
    let (about, member_count, cover_url): (String, i32, Option<String>) = sqlx::query_as(
        "SELECT c.about, c.member_count, g.cover_url FROM communities c JOIN games g ON g.id = c.game_id WHERE c.id = $1",
    )
    .bind(community_id)
    .fetch_one(&state.db)
    .await?;
    let moderators = sqlx::query_as::<_, Author>(
        "SELECT u.username, u.display_name, u.avatar_url FROM community_members m JOIN users u ON u.id = m.user_id
         WHERE m.community_id = $1 AND m.role IN ('moderator', 'admin') AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL ORDER BY m.joined_at",
    )
    .bind(community_id)
    .fetch_all(&state.db)
    .await?;
    let my_role = match viewer {
        Some(ref v) => sqlx::query_as::<_, (String,)>("SELECT role FROM community_members WHERE community_id = $1 AND user_id = $2")
            .bind(community_id)
            .bind(v.id)
            .fetch_optional(&state.db)
            .await?
            .map(|(r,)| r),
        None => None,
    };
    let (can_moderate, application_pending, banned) = match viewer {
        Some(v) => sqlx::query_as::<_, (bool, bool, bool)>(
            "SELECT (SELECT is_admin FROM users WHERE id = $2) OR COALESCE($3 IN ('moderator', 'admin'), false),
                    EXISTS (SELECT 1 FROM mod_applications WHERE community_id = $1 AND user_id = $2 AND status = 'pending'),
                    is_community_banned($1, $2)",
        )
        .bind(community_id)
        .bind(v.id)
        .bind(&my_role)
        .fetch_one(&state.db)
        .await?,
        None => (false, false, false),
    };
    Ok(Json(CommunityPage {
        can_moderate,
        application_pending,
        banned,
        slug,
        title,
        cover_url,
        about,
        member_count,
        in_chat: state.chat.listeners(community_id),
        moderators,
        is_member: my_role.is_some(),
        my_role,
    }))
}

/// GET /communities/{slug}/posts
pub async fn community_posts(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
    Query(params): Query<CursorParams>,
) -> AppResult<Json<Page<PostView>>> {
    let (community_id, _) = community_by_slug(&state, &slug).await?;
    let before = parse_cursor(&params.cursor)?;
    let sql = format!(
        "{POST_SELECT} AND p.community_id = $2 AND p.visibility = 'public'
           AND ($3::timestamptz IS NULL OR p.created_at < $3)
         ORDER BY p.created_at DESC LIMIT {PAGE}"
    );
    let rows = sqlx::query_as::<_, PostRow>(&sql)
        .bind(viewer.map(|v| v.id).unwrap_or(Uuid::nil()))
        .bind(community_id)
        .bind(before)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(page_of(rows)))
}

/// GET /feed?filter=all|friends|communities
/// Posts from your communities, from people you follow, and your own.
pub async fn feed(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(params): Query<CursorParams>,
) -> AppResult<Json<Page<PostView>>> {
    let before = parse_cursor(&params.cursor)?;
    let from_follows = "EXISTS(SELECT 1 FROM follows f WHERE f.follower_id = $1 AND f.followee_id = p.author_id)";
    let from_my_communities =
        "EXISTS(SELECT 1 FROM community_members m WHERE m.user_id = $1 AND m.community_id = p.community_id)";
    let which = match params.filter.as_deref() {
        Some("friends") => format!("({from_follows})"),
        Some("communities") => format!("({from_my_communities})"),
        _ => format!("(p.author_id = $1 OR {from_follows} OR {from_my_communities})"),
    };
    let sql = format!(
        "{POST_SELECT} AND {which}
           AND (p.visibility = 'public' OR p.author_id = $1 OR {from_follows})
           AND ($2::timestamptz IS NULL OR p.created_at < $2)
         ORDER BY p.created_at DESC LIMIT {PAGE}"
    );
    let rows = sqlx::query_as::<_, PostRow>(&sql).bind(user.id).bind(before).fetch_all(&state.db).await?;
    Ok(Json(page_of(rows)))
}

/// GET /users/{username}/posts
pub async fn user_posts(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(username): Path<String>,
    Query(params): Query<CursorParams>,
) -> AppResult<Json<Page<PostView>>> {
    let before = parse_cursor(&params.cursor)?;
    let sql = format!(
        "{POST_SELECT} AND u.username = lower($2)
           AND (p.visibility = 'public' OR p.author_id = $1
                OR EXISTS(SELECT 1 FROM follows f WHERE f.follower_id = $1 AND f.followee_id = p.author_id))
           AND ($3::timestamptz IS NULL OR p.created_at < $3)
         ORDER BY p.created_at DESC LIMIT {PAGE}"
    );
    let rows = sqlx::query_as::<_, PostRow>(&sql)
        .bind(viewer.map(|v| v.id).unwrap_or(Uuid::nil()))
        .bind(username.trim_start_matches('@'))
        .bind(before)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(page_of(rows)))
}

// ---------- Writing posts ----------

#[derive(Deserialize)]
pub struct NewPost {
    pub body: String,
    /// Post into this game's community. Leave out for a profile post.
    pub community_slug: Option<String>,
    pub visibility: Option<String>,
    /// Pictures uploaded with purpose "post" (up to 4).
    #[serde(default)]
    pub media_ids: Vec<Uuid>,
}

/// POST /posts
pub async fn create_post(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<NewPost>,
) -> AppResult<Json<PostView>> {
    let text = body.body.trim();
    if text.chars().count() > 5000 || (text.is_empty() && body.media_ids.is_empty()) {
        return Err(AppError::bad("INVALID_POST", "Write something or add a picture (up to 5,000 characters)"));
    }
    if body.media_ids.len() > 4 {
        return Err(AppError::bad("TOO_MANY_PICTURES", "Up to 4 pictures per post"));
    }
    let visibility = body.visibility.unwrap_or_else(|| "public".into());
    if !["public", "followers"].contains(&visibility.as_str()) {
        return Err(AppError::bad("INVALID_VISIBILITY", "Unknown visibility"));
    }
    let community_id = match &body.community_slug {
        Some(slug) => {
            let (id, _) = community_by_slug(&state, slug).await?;
            require_member(&state, id, user.id).await?;
            Some(id)
        }
        None => None,
    };
    let (recent,): (i64,) = sqlx::query_as("SELECT count(*) FROM posts WHERE author_id = $1 AND created_at > now() - interval '10 minutes'")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if recent >= 10 {
        return Err(AppError::bad("SLOW_DOWN", "That's a lot of posts. Take a short break and try again."));
    }
    // Claim the pictures first, so a bad one doesn't leave a half-made post behind.
    let mut media = Vec::new();
    for upload in &body.media_ids {
        media.push(crate::routes::uploads::claim_media(&state, user.id, *upload).await?);
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO posts (author_id, community_id, body, visibility) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(user.id)
    .bind(community_id)
    .bind(if text.is_empty() { " " } else { text })
    .bind(&visibility)
    .fetch_one(&state.db)
    .await?;
    for (i, (url, kind)) in media.into_iter().enumerate() {
        sqlx::query("INSERT INTO post_media (post_id, kind, url, position) VALUES ($1, $4, $2, $3)")
            .bind(id)
            .bind(url)
            .bind(i as i16)
            .bind(kind)
            .execute(&state.db)
            .await?;
    }
    let sql = format!("{POST_SELECT} AND p.id = $2");
    let row = sqlx::query_as::<_, PostRow>(&sql).bind(user.id).bind(id).fetch_one(&state.db).await?;
    Ok(Json(row.into()))
}

/// DELETE /posts/{id}
pub async fn delete_post(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let sql = format!("SELECT can_delete FROM ({POST_SELECT} AND p.id = $2) x");
    let can: Option<(bool,)> = sqlx::query_as(&sql).bind(user.id).bind(id).fetch_optional(&state.db).await?;
    match can {
        None => Err(AppError::NotFound("Post not found")),
        Some((false,)) => Err(AppError::bad("NOT_ALLOWED", "You can't delete this post")),
        Some((true,)) => {
            sqlx::query("UPDATE posts SET deleted_at = now(), deleted_by = $2 WHERE id = $1")
                .bind(id)
                .bind(user.id)
                .execute(&state.db)
                .await?;
            // Its pictures and clips are deleted by the upload clean-up a day later.
            sqlx::query("UPDATE uploads SET used_at = NULL, created_at = now() WHERE url IN (SELECT url FROM post_media WHERE post_id = $1)")
                .bind(id)
                .execute(&state.db)
                .await?;
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

/// GET /posts/{id}: one post on its own page.
pub async fn get_post(State(state): State<AppState>, MaybeUser(viewer): MaybeUser, Path(id): Path<Uuid>) -> AppResult<Json<PostView>> {
    let viewer = viewer.map(|v| v.id).unwrap_or(Uuid::nil());
    let row = sqlx::query_as::<_, PostRow>(&format!("{POST_SELECT} AND p.id = $2 AND can_see_post($1, $2)"))
        .bind(viewer)
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("Post not found"))?;
    Ok(Json(row.into()))
}

/// POST /posts/{id}/like
pub async fn like(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let added = sqlx::query(
        "INSERT INTO post_likes (post_id, user_id)
         SELECT id, $2 FROM posts WHERE id = $1 AND can_see_post($2, $1)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if added == 1 {
        sqlx::query("UPDATE posts SET like_count = like_count + 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if added == 1 {
        if let Some(owner) = post_author(&state, id).await? {
            crate::routes::notifications::notify(&state.db, owner, "post_like", user.id, Some(id)).await?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /posts/{id}/like
pub async fn unlike(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let removed = sqlx::query("DELETE FROM post_likes WHERE post_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if removed == 1 {
        sqlx::query("UPDATE posts SET like_count = GREATEST(like_count - 1, 0) WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    if removed == 1 {
        if let Some(owner) = post_author(&state, id).await? {
            crate::routes::notifications::retract(&state.db, "post_like", user.id, Some(id), owner).await?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Comments ----------

#[derive(Serialize)]
pub struct CommentView {
    pub id: Uuid,
    pub author: Author,
    pub parent_id: Option<Uuid>,
    pub body: String,
    pub created_at: String,
    /// The viewer wrote it, moderates the community, or is the admin.
    pub can_delete: bool,
}

#[derive(sqlx::FromRow)]
struct CommentRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    parent_id: Option<Uuid>,
    body: String,
    created_at: OffsetDateTime,
    can_delete: bool,
}

/// GET /posts/{id}/comments (oldest first, up to 200)
pub async fn comments(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<CommentView>>> {
    let rows = sqlx::query_as::<_, CommentRow>(
        "SELECT c.id, u.username, u.display_name, u.avatar_url, c.parent_id, c.body, c.created_at,
                (c.author_id = $2
                 OR COALESCE((SELECT is_admin FROM users WHERE id = $2), false)
                 OR EXISTS (SELECT 1 FROM posts p JOIN community_members m ON m.community_id = p.community_id
                            WHERE p.id = c.post_id AND m.user_id = $2 AND m.role IN ('moderator', 'admin'))) AS can_delete
         FROM comments c JOIN users u ON u.id = c.author_id
         WHERE c.post_id = $1 AND c.deleted_at IS NULL AND u.banned_at IS NULL
           AND u.deletion_requested_at IS NULL AND can_see_post($2, $1)
           AND NOT hidden_from($2, c.author_id, (SELECT community_id FROM posts WHERE id = $1))
         ORDER BY c.created_at LIMIT 200",
    )
    .bind(id)
    .bind(viewer.map(|v| v.id).unwrap_or(Uuid::nil()))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| CommentView {
                id: r.id,
                author: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
                parent_id: r.parent_id,
                body: r.body,
                created_at: rfc3339(r.created_at),
                can_delete: r.can_delete,
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct NewComment {
    pub body: String,
    pub parent_id: Option<Uuid>,
}

/// POST /posts/{id}/comments
pub async fn add_comment(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(body): Json<NewComment>,
) -> AppResult<Json<CommentView>> {
    let text = body.body.trim();
    if text.is_empty() || text.chars().count() > 2000 {
        return Err(AppError::bad("INVALID_COMMENT", "Comments are 1–2,000 characters"));
    }
    let mut tx = state.db.begin().await?;
    let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM posts WHERE id = $1 AND can_see_post($2, $1)")
        .bind(id)
        .bind(user.id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Post not found"));
    }
    let (banned, bad_parent, recent): (bool, bool, i64) = sqlx::query_as(
        "SELECT COALESCE(is_community_banned((SELECT community_id FROM posts WHERE id = $1), $2), false),
                ($3::uuid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM comments WHERE id = $3 AND post_id = $1)),
                (SELECT count(*) FROM comments WHERE author_id = $2 AND created_at > now() - interval '1 minute')",
    )
    .bind(id)
    .bind(user.id)
    .bind(body.parent_id)
    .fetch_one(&mut *tx)
    .await?;
    if banned {
        return Err(AppError::bad("BANNED", "You're banned from this community"));
    }
    if bad_parent {
        return Err(AppError::NotFound("Comment not found"));
    }
    if recent >= 10 {
        return Err(AppError::bad("SLOW_DOWN", "You're commenting too fast"));
    }
    let (cid, created_at): (Uuid, OffsetDateTime) = sqlx::query_as(
        "INSERT INTO comments (post_id, author_id, parent_id, body) VALUES ($1, $2, $3, $4) RETURNING id, created_at",
    )
    .bind(id)
    .bind(user.id)
    .bind(body.parent_id)
    .bind(text)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE posts SET comment_count = comment_count + 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
    let author = sqlx::query_as::<_, Author>("SELECT username, display_name, avatar_url FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    if let Some(owner) = post_author(&state, id).await? {
        crate::routes::notifications::notify(&state.db, owner, "comment", user.id, Some(id)).await?;
    }
    Ok(Json(CommentView { id: cid, author, parent_id: body.parent_id, body: text.to_string(), created_at: rfc3339(created_at), can_delete: true }))
}

async fn post_author(state: &AppState, post: Uuid) -> AppResult<Option<Uuid>> {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT author_id FROM posts WHERE id = $1").bind(post).fetch_optional(&state.db).await?;
    Ok(row.map(|r| r.0))
}

// ---------- Live chat ----------

#[derive(Deserialize)]
pub struct ChatParams {
    pub before: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ChatRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    body: String,
    created_at: OffsetDateTime,
}

/// GET /communities/{slug}/chat?before= : the last 50 messages, oldest first.
pub async fn chat_history(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(slug): Path<String>,
    Query(params): Query<ChatParams>,
) -> AppResult<Json<Vec<ChatMessage>>> {
    let (community_id, _) = community_by_slug(&state, &slug).await?;
    let before = parse_cursor(&params.before)?;
    let mut rows = sqlx::query_as::<_, ChatRow>(
        "SELECT m.id, u.username, u.display_name, u.avatar_url, m.body, m.created_at
         FROM community_chat_messages m JOIN users u ON u.id = m.sender_id
         WHERE m.community_id = $1 AND m.deleted_by IS NULL AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = $3 AND b.blocked_id = m.sender_id)
           AND ($2::timestamptz IS NULL OR m.created_at < $2)
         ORDER BY m.created_at DESC LIMIT 50",
    )
    .bind(community_id)
    .bind(before)
    .bind(viewer.map(|v| v.id).unwrap_or(Uuid::nil()))
    .fetch_all(&state.db)
    .await?;
    rows.reverse();
    Ok(Json(
        rows.into_iter()
            .map(|r| ChatMessage {
                id: r.id,
                community_slug: slug.clone(),
                sender: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
                body: r.body,
                created_at: rfc3339(r.created_at),
                deleted: false,
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct NewChat {
    pub body: String,
}

/// POST /communities/{slug}/chat (members only)
pub async fn send_chat(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(slug): Path<String>,
    Json(body): Json<NewChat>,
) -> AppResult<Json<ChatMessage>> {
    let text = body.body.trim();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(AppError::bad("INVALID_MESSAGE", "Messages are 1–1,000 characters"));
    }
    let (community_id, _) = community_by_slug(&state, &slug).await?;
    require_member(&state, community_id, user.id).await?;

    // Simple flood protection: at most 5 messages per 10 seconds per player.
    let (recent,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM community_chat_messages
         WHERE sender_id = $1 AND created_at > now() - interval '10 seconds'",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    if recent >= 5 {
        return Err(AppError::bad("SLOW_DOWN", "You're sending messages too fast"));
    }

    let (id, created_at): (Uuid, OffsetDateTime) = sqlx::query_as(
        "INSERT INTO community_chat_messages (community_id, sender_id, body) VALUES ($1, $2, $3) RETURNING id, created_at",
    )
    .bind(community_id)
    .bind(user.id)
    .bind(text)
    .fetch_one(&state.db)
    .await?;
    let sender = sqlx::query_as::<_, Author>("SELECT username, display_name, avatar_url FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    let msg = ChatMessage { id, community_slug: slug, sender, body: text.to_string(), created_at: rfc3339(created_at), deleted: false };
    state.chat.publish(community_id, msg.clone());
    Ok(Json(msg))
}

/// GET /communities/{slug}/chat/ws : a WebSocket that receives new messages as they're sent.
/// Anyone can watch; sending goes through POST /communities/{slug}/chat.
pub async fn chat_socket(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let (community_id, _) = community_by_slug(&state, &slug).await?;
    let rx = state.chat.subscribe(community_id);
    // Watchers only listen, so anything bigger than a ping is refused.
    let ws = ws.max_message_size(1024);
    Ok(ws.on_upgrade(move |socket| relay(socket, rx)))
}

async fn relay(mut socket: WebSocket, mut rx: tokio::sync::broadcast::Receiver<ChatMessage>) {
    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                Ok(m) => {
                    let Ok(json) = serde_json::to_string(&m) else { continue };
                    if socket.send(Message::Text(json.into())).await.is_err() { break; }
                }
                // Too slow to keep up: skip missed messages rather than disconnecting.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {} // ignore pings and anything else the browser sends
            },
        }
    }
}
