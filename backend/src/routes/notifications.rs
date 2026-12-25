//! Notifications: "Lina followed you", "Omar liked your post", "Sami commented", new messages.

use axum::{extract::State, http::StatusCode, Json};
use serde::Serialize;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::{auth::CurrentUser, error::AppResult, routes::posts::Author, AppState};

/// Creates a notification. Does nothing when someone acts on their own content,
/// or when the receiver has blocked the actor.
pub async fn notify(
    db: &sqlx::PgPool,
    user_id: Uuid,
    kind: &str,
    actor_id: Uuid,
    post_id: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    if user_id == actor_id {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO notifications (user_id, kind, actor_id, post_id)
         SELECT $1, $2, $3, $4
         WHERE NOT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $3)",
    )
    .bind(user_id)
    .bind(kind)
    .bind(actor_id)
    .bind(post_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Removes a notification that no longer makes sense (e.g. after an unlike or unfollow).
pub async fn retract(db: &sqlx::PgPool, kind: &str, actor_id: Uuid, post_id: Option<Uuid>, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM notifications WHERE kind = $1 AND actor_id = $2 AND user_id = $4
           AND (post_id = $3 OR ($3::uuid IS NULL AND post_id IS NULL)) AND read_at IS NULL",
    )
    .bind(kind)
    .bind(actor_id)
    .bind(post_id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Serialize)]
pub struct NotificationView {
    pub id: Uuid,
    pub kind: String,
    pub actor: Option<Author>,
    pub post_id: Option<Uuid>,
    /// First words of the post, for "liked your post: …"
    pub post_snippet: Option<String>,
    /// Extra details for some kinds (badge won: game, platform, place, season; daily rank: before/now).
    pub data: serde_json::Value,
    pub read: bool,
    pub created_at: String,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    kind: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    post_id: Option<Uuid>,
    post_body: Option<String>,
    data: serde_json::Value,
    read_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
}

/// GET /notifications: the latest 50.
pub async fn list(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<NotificationView>>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT n.id, n.kind, u.username, u.display_name, u.avatar_url, n.post_id, p.body AS post_body, n.data,
                n.read_at, n.created_at
         FROM notifications n
         LEFT JOIN users u ON u.id = n.actor_id AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
         LEFT JOIN posts p ON p.id = n.post_id AND p.deleted_at IS NULL
         WHERE n.user_id = $1 AND n.kind <> 'message'
           AND (n.actor_id IS NULL OR u.id IS NOT NULL)  -- hide ones from banned or deleted players
         ORDER BY n.created_at DESC LIMIT 50",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                let kind = r.kind.clone();
                NotificationView {
                id: r.id,
                kind: kind.clone(),
                // Which moderator acted stays private, so nobody goes after them.
                actor: match (r.username.filter(|_| !matches!(kind.as_str(), "content_removed" | "community_ban")), r.display_name) {
                    (Some(username), Some(display_name)) => Some(Author { username, display_name, avatar_url: r.avatar_url }),
                    _ => None,
                },
                post_id: r.post_id,
                post_snippet: r.post_body.map(|b| {
                    let s: String = b.chars().take(80).collect();
                    if b.chars().count() > 80 { format!("{s}…") } else { s }
                }),
                data: r.data,
                read: r.read_at.is_some(),
                created_at: r.created_at.format(&Rfc3339).unwrap_or_default(),
                }
            })
            .collect(),
    ))
}

#[derive(Serialize)]
pub struct Counts {
    pub notifications: i64,
    pub messages: i64,
}

/// GET /me/unread: badge numbers for the menu.
pub async fn unread(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Counts>> {
    let (notifications, messages): (i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM notifications n LEFT JOIN users a ON a.id = n.actor_id
              WHERE n.user_id = $1 AND n.read_at IS NULL AND n.kind <> 'message'
                AND (n.actor_id IS NULL OR (a.banned_at IS NULL AND a.deletion_requested_at IS NULL))),
           (SELECT count(*) FROM conversations c
              JOIN users u ON u.id = CASE WHEN c.user_a = $1 THEN c.user_b ELSE c.user_a END
              WHERE (c.user_a = $1 OR c.user_b = $1) AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL AND NOT hidden_from($1, u.id, NULL)
                AND EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND m.sender_id <> $1
                              AND m.created_at > COALESCE((SELECT last_read_at FROM conversation_reads r
                                                            WHERE r.conversation_id = c.id AND r.user_id = $1), 'epoch')))",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Counts { notifications, messages }))
}

/// POST /notifications/read: mark everything read.
pub async fn mark_read(State(state): State<AppState>, user: CurrentUser) -> AppResult<StatusCode> {
    sqlx::query("UPDATE notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
