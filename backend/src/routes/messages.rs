//! One-to-one direct messages.
//!
//! Who can message whom (checked on every message, not just the first):
//! - Nobody, if either player blocked the other.
//! - If either player is under 18: only friends (they follow each other).
//! - Otherwise the receiver's setting decides: everyone / people they follow / friends.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    routes::{notifications::notify, posts::Author},
    AppState,
};

/// The pure rule, so it's easy to test. `receiver_follows_sender` and `sender_follows_receiver`
/// together mean "friends".
pub fn may_message(
    blocked_either_way: bool,
    sender_is_minor: bool,
    receiver_is_minor: bool,
    receiver_dm_privacy: &str,
    receiver_follows_sender: bool,
    sender_follows_receiver: bool,
) -> bool {
    if blocked_either_way {
        return false;
    }
    let friends = receiver_follows_sender && sender_follows_receiver;
    if sender_is_minor || receiver_is_minor {
        return friends;
    }
    match receiver_dm_privacy {
        "everyone" => true,
        "people_i_follow" => receiver_follows_sender,
        _ => friends,
    }
}

async fn check_may_message(state: &AppState, sender: Uuid, receiver: Uuid) -> AppResult<()> {
    let row: (bool, bool, bool, String, bool, bool) = sqlx::query_as(
        "SELECT
           EXISTS(SELECT 1 FROM blocks WHERE (blocker_id = $1 AND blocked_id = $2) OR (blocker_id = $2 AND blocked_id = $1)),
           (SELECT birth_date > current_date - interval '18 years' FROM users WHERE id = $1),
           (SELECT birth_date > current_date - interval '18 years' FROM users WHERE id = $2),
           (SELECT dm_privacy FROM users WHERE id = $2),
           EXISTS(SELECT 1 FROM follows WHERE follower_id = $2 AND followee_id = $1),
           EXISTS(SELECT 1 FROM follows WHERE follower_id = $1 AND followee_id = $2)",
    )
    .bind(sender)
    .bind(receiver)
    .fetch_one(&state.db)
    .await?;
    if may_message(row.0, row.1, row.2, &row.3, row.4, row.5) {
        Ok(())
    } else {
        Err(AppError::bad("CANT_MESSAGE", "This player's settings don't allow messages from you"))
    }
}

#[derive(Serialize)]
pub struct ConversationView {
    pub id: Uuid,
    pub with: Author,
    pub last_message: Option<String>,
    pub last_message_at: String,
    pub unread: bool,
}

#[derive(sqlx::FromRow)]
struct ConversationRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    last_message: Option<String>,
    last_message_at: OffsetDateTime,
    unread: bool,
}

/// GET /conversations
pub async fn list(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<ConversationView>>> {
    let rows = sqlx::query_as::<_, ConversationRow>(
        "SELECT c.id, u.username, u.display_name, u.avatar_url,
                (SELECT COALESCE(NULLIF(body, ''), 'Sent a post') FROM messages m WHERE m.conversation_id = c.id ORDER BY created_at DESC LIMIT 1) AS last_message,
                c.last_message_at,
                EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND m.sender_id <> $1
                          AND m.created_at > COALESCE((SELECT last_read_at FROM conversation_reads r
                                                        WHERE r.conversation_id = c.id AND r.user_id = $1), 'epoch')) AS unread
         FROM conversations c
         JOIN users u ON u.id = CASE WHEN c.user_a = $1 THEN c.user_b ELSE c.user_a END
         WHERE (c.user_a = $1 OR c.user_b = $1) AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL AND NOT hidden_from($1, u.id, NULL)
           AND EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = c.id)
         ORDER BY c.last_message_at DESC LIMIT 100",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| ConversationView {
                id: r.id,
                with: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
                last_message: r.last_message,
                last_message_at: r.last_message_at.format(&Rfc3339).unwrap_or_default(),
                unread: r.unread,
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct StartBody {
    pub username: String,
}

#[derive(Serialize)]
pub struct Started {
    pub id: Uuid,
    pub with: Author,
}

/// POST /conversations: open (or reuse) the conversation with a player.
pub async fn start(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<StartBody>,
) -> AppResult<Json<Started>> {
    let other: (Uuid, String, String, Option<String>) = sqlx::query_as(
        "SELECT id, username, display_name, avatar_url FROM users
         WHERE username = lower($1) AND banned_at IS NULL AND deletion_requested_at IS NULL",
    )
    .bind(body.username.trim_start_matches('@'))
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("User not found"))?;
    if other.0 == user.id {
        return Err(AppError::bad("CANT_MESSAGE_SELF", "You can't message yourself"));
    }
    check_may_message(&state, user.id, other.0).await?;
    let (a, b) = if user.id < other.0 { (user.id, other.0) } else { (other.0, user.id) };
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO conversations (user_a, user_b) VALUES ($1, $2)
         ON CONFLICT (user_a, user_b) DO UPDATE SET user_a = EXCLUDED.user_a RETURNING id",
    )
    .bind(a)
    .bind(b)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Started { id, with: Author { username: other.1, display_name: other.2, avatar_url: other.3 } }))
}

/// Returns the other member, or 404 if you're not in this conversation.
async fn other_member(state: &AppState, conversation: Uuid, me: Uuid) -> AppResult<Uuid> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT CASE WHEN user_a = $2 THEN user_b ELSE user_a END FROM conversations
         WHERE id = $1 AND (user_a = $2 OR user_b = $2)",
    )
    .bind(conversation)
    .bind(me)
    .fetch_optional(&state.db)
    .await?;
    row.map(|r| r.0).ok_or(AppError::NotFound("Conversation not found"))
}

#[derive(Serialize)]
pub struct MessageView {
    pub id: Uuid,
    pub mine: bool,
    pub sender: Author,
    pub body: String,
    /// A shared post: { id, author, body, community, media } or { gone: true } if you can't see it.
    pub shared: Option<serde_json::Value>,
    pub created_at: String,
}

/// The shared post as the reader ($3) may see it.
const SHARED: &str = "(SELECT CASE WHEN can_see_post($3, p.id) THEN jsonb_build_object(
        'id', p.id, 'author', a.display_name, 'body', left(p.body, 280), 'community', g.title,
        'media', (SELECT url FROM post_media pm WHERE pm.post_id = p.id ORDER BY position LIMIT 1))
      ELSE jsonb_build_object('gone', true) END
    FROM posts p JOIN users a ON a.id = p.author_id
    LEFT JOIN communities c ON c.id = p.community_id LEFT JOIN games g ON g.id = c.game_id
    WHERE p.id = m.shared_post_id)";

#[derive(sqlx::FromRow)]
struct MessageRow {
    id: Uuid,
    sender_id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    body: String,
    shared: Option<serde_json::Value>,
    created_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct MessagesParams {
    /// Only messages newer than this (used for polling).
    pub after: Option<String>,
}

/// GET /conversations/{id}/messages: the last 100, or only newer ones with `after`.
pub async fn messages(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Query(params): Query<MessagesParams>,
) -> AppResult<Json<Vec<MessageView>>> {
    other_member(&state, id, user.id).await?;
    let after = match params.after {
        Some(a) => Some(OffsetDateTime::parse(&a, &Rfc3339).map_err(|_| AppError::bad("INVALID_CURSOR", "Bad time"))?),
        None => None,
    };
    let mut rows = sqlx::query_as::<_, MessageRow>(
        &format!("SELECT m.id, m.sender_id, u.username, u.display_name, u.avatar_url, m.body, {SHARED} AS shared, m.created_at
         FROM messages m JOIN users u ON u.id = m.sender_id
         WHERE m.conversation_id = $1 AND ($2::timestamptz IS NULL OR m.created_at > $2)
         ORDER BY m.created_at DESC LIMIT 100"),
    )
    .bind(id)
    .bind(after)
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    rows.reverse();
    Ok(Json(rows.into_iter().map(|r| to_view(r, user.id)).collect()))
}

fn to_view(r: MessageRow, me: Uuid) -> MessageView {
    MessageView {
        id: r.id,
        mine: r.sender_id == me,
        sender: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
        body: r.body,
        shared: r.shared,
        created_at: r.created_at.format(&Rfc3339).unwrap_or_default(),
    }
}

#[derive(Deserialize)]
pub struct SendBody {
    #[serde(default)]
    pub body: String,
    pub shared_post_id: Option<Uuid>,
}

/// POST /conversations/{id}/messages
pub async fn send(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(body): Json<SendBody>,
) -> AppResult<Json<MessageView>> {
    let text = body.body.trim();
    if (text.is_empty() && body.shared_post_id.is_none()) || text.chars().count() > 2000 {
        return Err(AppError::bad("INVALID_MESSAGE", "Messages are 1–2,000 characters"));
    }
    let other = other_member(&state, id, user.id).await?;
    check_may_message(&state, user.id, other).await?;

    if let Some(post) = body.shared_post_id {
        let (ok,): (bool,) = sqlx::query_as("SELECT can_see_post($1, $2)").bind(user.id).bind(post).fetch_one(&state.db).await?;
        if !ok {
            return Err(AppError::NotFound("Post not found"));
        }
    }

    let (recent,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM messages WHERE sender_id = $1 AND created_at > now() - interval '10 seconds'",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    if recent >= 8 {
        return Err(AppError::bad("SLOW_DOWN", "You're sending messages too fast"));
    }

    let mut tx = state.db.begin().await?;
    let row = sqlx::query_as::<_, MessageRow>(
        &format!("WITH m AS (
           INSERT INTO messages (conversation_id, sender_id, body, shared_post_id) VALUES ($1, $3, $2, $4)
           RETURNING id, sender_id, body, shared_post_id, created_at
         )
         SELECT m.id, m.sender_id, u.username, u.display_name, u.avatar_url, m.body, {SHARED} AS shared, m.created_at
         FROM m JOIN users u ON u.id = m.sender_id"),
    )
    .bind(id)
    .bind(text)
    .bind(user.id)
    .bind(body.shared_post_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE conversations SET last_message_at = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    // Sending counts as having read the conversation.
    sqlx::query(
        "INSERT INTO conversation_reads (conversation_id, user_id) VALUES ($1, $2)
         ON CONFLICT (conversation_id, user_id) DO UPDATE SET last_read_at = now()",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    notify(&state.db, other, "message", user.id, None).await?;
    Ok(Json(to_view(row, user.id)))
}

/// POST /conversations/{id}/read
pub async fn mark_read(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let other = other_member(&state, id, user.id).await?;
    sqlx::query(
        "INSERT INTO conversation_reads (conversation_id, user_id) VALUES ($1, $2)
         ON CONFLICT (conversation_id, user_id) DO UPDATE SET last_read_at = now()",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.db)
    .await?;
    sqlx::query("UPDATE notifications SET read_at = now() WHERE user_id = $1 AND kind = 'message' AND actor_id = $2 AND read_at IS NULL")
        .bind(user.id)
        .bind(other)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::may_message;

    #[test]
    fn dm_rules() {
        // blocked: never
        assert!(!may_message(true, false, false, "everyone", true, true));
        // adults, receiver allows everyone
        assert!(may_message(false, false, false, "everyone", false, false));
        // people I follow: receiver must follow the sender
        assert!(!may_message(false, false, false, "people_i_follow", false, true));
        assert!(may_message(false, false, false, "people_i_follow", true, false));
        // friends only: both ways
        assert!(!may_message(false, false, false, "friends", true, false));
        assert!(may_message(false, false, false, "friends", true, true));
        // any minor involved: friends only, whatever the setting
        assert!(!may_message(false, false, true, "everyone", true, false));
        assert!(!may_message(false, true, false, "everyone", false, false));
        assert!(may_message(false, true, false, "everyone", true, true));
    }
}
