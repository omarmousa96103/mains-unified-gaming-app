//! Moderation.
//!
//! - Players apply to moderate a community with a cover letter (adults who are members only).
//! - The site admin reviews applications against the applicant's PUBLIC history only:
//!   their posts and live-chat messages in that community, and past reports and bans.
//!   Direct messages are never shown.
//! - Anyone can report a post, comment, chat message or player.
//!   Community moderators see reports from their communities; the admin sees all.
//! - Moderators can remove content and ban players from their community.
//!   Only the admin can ban someone from the whole site.
//! - Every action is written to `mod_actions`.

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
    chat::ChatMessage,
    error::{AppError, AppResult},
    routes::{notifications::notify, posts::Author},
    AppState,
};

fn ts(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

async fn is_admin(state: &AppState, user: Uuid) -> AppResult<bool> {
    let (a,): (bool,) = sqlx::query_as("SELECT is_admin FROM users WHERE id = $1").bind(user).fetch_one(&state.db).await?;
    Ok(a)
}

async fn require_admin(state: &AppState, user: Uuid) -> AppResult<()> {
    if is_admin(state, user).await? { Ok(()) } else { Err(AppError::Forbidden("Only the admin can do this")) }
}

/// Site admin, or moderator/admin of that community.
pub async fn can_moderate(state: &AppState, user: Uuid, community: Uuid) -> AppResult<bool> {
    let (ok,): (bool,) = sqlx::query_as(
        "SELECT (SELECT is_admin FROM users WHERE id = $1)
             OR EXISTS (SELECT 1 FROM community_members WHERE community_id = $2 AND user_id = $1 AND role IN ('moderator', 'admin'))",
    )
    .bind(user)
    .bind(community)
    .fetch_one(&state.db)
    .await?;
    Ok(ok)
}

async fn log(state: &AppState, actor: Uuid, action: &str, community: Option<Uuid>, target_user: Option<Uuid>, target_id: Option<Uuid>, note: Option<&str>) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO mod_actions (actor_id, action, community_id, target_user, target_id, note) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor)
    .bind(action)
    .bind(community)
    .bind(target_user)
    .bind(target_id)
    .bind(note)
    .execute(&state.db)
    .await?;
    Ok(())
}

async fn community_id(state: &AppState, slug: &str) -> AppResult<Uuid> {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT c.id FROM communities c JOIN games g ON g.id = c.game_id WHERE g.slug = $1")
        .bind(slug)
        .fetch_optional(&state.db)
        .await?;
    row.map(|r| r.0).ok_or(AppError::NotFound("Community not found"))
}

async fn user_id(state: &AppState, username: &str) -> AppResult<Uuid> {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE username = lower($1)")
        .bind(username.trim_start_matches('@'))
        .fetch_optional(&state.db)
        .await?;
    row.map(|r| r.0).ok_or(AppError::NotFound("User not found"))
}

/// A notification about a player's role in a community, with the admin's note if there is one.
async fn tell(state: &AppState, player: Uuid, kind: &str, community: Uuid, by: Uuid, note: Option<&str>) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO notifications (user_id, kind, actor_id, data)
         SELECT $1, $2, $4, jsonb_strip_nulls(jsonb_build_object('game_slug', g.slug, 'game_title', g.title, 'note', $5::text))
         FROM communities c JOIN games g ON g.id = c.game_id WHERE c.id = $3",
    )
    .bind(player)
    .bind(kind)
    .bind(community)
    .bind(by)
    .bind(note)
    .execute(&state.db)
    .await?;
    Ok(())
}

#[derive(Serialize)]
pub struct ModeratorView {
    pub user: Author,
    pub game_slug: String,
    pub game_title: String,
    /// Reports handled and content removed in the last 30 days.
    pub actions: i64,
}

/// GET /admin/moderators: every community moderator.
pub async fn moderators(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<ModeratorView>>> {
    require_admin(&state, user.id).await?;
    let rows: Vec<(String, String, Option<String>, String, String, i64)> = sqlx::query_as(
        "SELECT u.username, u.display_name, u.avatar_url, g.slug, g.title,
                (SELECT count(*) FROM mod_actions a WHERE a.actor_id = u.id AND a.community_id = c.id AND a.created_at > now() - interval '30 days')
         FROM community_members m JOIN users u ON u.id = m.user_id
         JOIN communities c ON c.id = m.community_id JOIN games g ON g.id = c.game_id
         WHERE m.role = 'moderator' ORDER BY g.title, u.display_name",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(username, display_name, avatar_url, game_slug, game_title, actions)| ModeratorView {
                user: Author { username, display_name, avatar_url },
                game_slug,
                game_title,
                actions,
            })
            .collect(),
    ))
}

#[derive(Serialize)]
pub struct SiteBanView {
    pub user: Author,
    pub reason: Option<String>,
    pub banned_at: String,
}

/// GET /admin/bans: players banned from all of Mains.
pub async fn site_bans(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<SiteBanView>>> {
    require_admin(&state, user.id).await?;
    let rows: Vec<(String, String, Option<String>, Option<String>, OffsetDateTime)> =
        sqlx::query_as("SELECT username, display_name, avatar_url, ban_reason, banned_at FROM users WHERE banned_at IS NOT NULL ORDER BY banned_at DESC LIMIT 500")
            .fetch_all(&state.db)
            .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(username, display_name, avatar_url, reason, at)| SiteBanView { user: Author { username, display_name, avatar_url }, reason, banned_at: ts(at) })
            .collect(),
    ))
}

// ---------------- Applications ----------------

#[derive(Deserialize)]
pub struct ApplyBody {
    pub cover_letter: String,
}

/// POST /communities/{slug}/mod-application
pub async fn apply(State(state): State<AppState>, user: CurrentUser, Path(slug): Path<String>, Json(body): Json<ApplyBody>) -> AppResult<StatusCode> {
    let letter = body.cover_letter.trim();
    let len = letter.chars().count();
    if !(50..=3000).contains(&len) {
        return Err(AppError::bad("INVALID_COVER_LETTER", "Cover letters are 50–3,000 characters"));
    }
    let community = community_id(&state, &slug).await?;
    let (adult, role, banned): (bool, Option<String>, bool) = sqlx::query_as(
        "SELECT (SELECT birth_date <= current_date - interval '18 years' FROM users WHERE id = $1),
                (SELECT role FROM community_members WHERE community_id = $2 AND user_id = $1),
                is_community_banned($2, $1)",
    )
    .bind(user.id)
    .bind(community)
    .fetch_one(&state.db)
    .await?;
    if !adult {
        return Err(AppError::bad("ADULTS_ONLY", "Moderators need to be 18 or older"));
    }
    match role.as_deref() {
        None => return Err(AppError::bad("NOT_A_MEMBER", "Join the community first")),
        Some("moderator") | Some("admin") => return Err(AppError::bad("ALREADY_MODERATOR", "You already moderate this community")),
        _ => {}
    }
    if banned {
        return Err(AppError::bad("BANNED", "You're banned from this community"));
    }
    let added = sqlx::query(
        "INSERT INTO mod_applications (community_id, user_id, cover_letter) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(community)
    .bind(user.id)
    .bind(letter)
    .execute(&state.db)
    .await?
    .rows_affected();
    if added == 0 {
        return Err(AppError::bad("ALREADY_APPLIED", "You already have an application waiting for review"));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct MyApplication {
    pub id: Uuid,
    pub game_slug: String,
    pub game_title: String,
    pub status: String,
    pub review_note: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// GET /me/mod-applications
pub async fn my_applications(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<MyApplication>>> {
    Ok(Json(
        sqlx::query_as::<_, MyApplication>(
            "SELECT a.id, g.slug AS game_slug, g.title AS game_title, a.status, a.review_note, a.created_at
             FROM mod_applications a JOIN communities c ON c.id = a.community_id JOIN games g ON g.id = c.game_id
             WHERE a.user_id = $1 ORDER BY a.created_at DESC",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}

/// DELETE /me/mod-applications/{id}: withdraw a pending application.
pub async fn withdraw(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    sqlx::query("UPDATE mod_applications SET status = 'withdrawn' WHERE id = $1 AND user_id = $2 AND status = 'pending'")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct HistoryItem {
    pub kind: &'static str, // "post" or "chat"
    pub body: String,
    pub created_at: String,
    pub removed: bool,
}

#[derive(Serialize)]
pub struct ApplicationReview {
    pub id: Uuid,
    pub applicant: Author,
    pub member_since: String,
    pub game_slug: String,
    pub game_title: String,
    pub cover_letter: String,
    pub status: String,
    pub created_at: String,
    /// Public activity in this community only. Never direct messages.
    pub posts_in_community: i64,
    pub chat_messages_in_community: i64,
    pub reports_against: i64,
    pub upheld_reports_against: i64,
    pub past_community_bans: i64,
    pub recent: Vec<HistoryItem>,
}

#[derive(Deserialize)]
pub struct StatusParams {
    pub status: Option<String>,
}

#[derive(sqlx::FromRow)]
struct AppRow {
    id: Uuid,
    user_id: Uuid,
    community_id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    member_since: OffsetDateTime,
    game_slug: String,
    game_title: String,
    cover_letter: String,
    status: String,
    created_at: OffsetDateTime,
}

/// GET /admin/mod-applications?status=pending
pub async fn review_list(State(state): State<AppState>, user: CurrentUser, Query(p): Query<StatusParams>) -> AppResult<Json<Vec<ApplicationReview>>> {
    require_admin(&state, user.id).await?;
    let status = p.status.unwrap_or_else(|| "pending".into());
    let rows = sqlx::query_as::<_, AppRow>(
        "SELECT a.id, a.user_id, a.community_id, u.username, u.display_name, u.avatar_url, u.created_at AS member_since,
                g.slug AS game_slug, g.title AS game_title, a.cover_letter, a.status, a.created_at
         FROM mod_applications a
         JOIN users u ON u.id = a.user_id
         JOIN communities c ON c.id = a.community_id JOIN games g ON g.id = c.game_id
         WHERE a.status = $1 ORDER BY a.created_at LIMIT 100",
    )
    .bind(&status)
    .fetch_all(&state.db)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let (posts, chats, reports, upheld, bans): (i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT
               (SELECT count(*) FROM posts WHERE author_id = $1 AND community_id = $2),
               (SELECT count(*) FROM community_chat_messages WHERE sender_id = $1 AND community_id = $2),
               (SELECT count(*) FROM reports WHERE reported_user = $1),
               (SELECT count(*) FROM reports WHERE reported_user = $1 AND status = 'resolved' AND action <> 'dismiss'),
               (SELECT count(*) FROM community_bans WHERE user_id = $1)",
        )
        .bind(r.user_id)
        .bind(r.community_id)
        .fetch_one(&state.db)
        .await?;
        let recent: Vec<(String, String, OffsetDateTime, bool)> = sqlx::query_as(
            "(SELECT 'post', body, created_at, deleted_at IS NOT NULL FROM posts WHERE author_id = $1 AND community_id = $2
              ORDER BY created_at DESC LIMIT 15)
             UNION ALL
             (SELECT 'chat', body, created_at, deleted_by IS NOT NULL FROM community_chat_messages WHERE sender_id = $1 AND community_id = $2
              ORDER BY created_at DESC LIMIT 25)
             ORDER BY 3 DESC",
        )
        .bind(r.user_id)
        .bind(r.community_id)
        .fetch_all(&state.db)
        .await?;
        out.push(ApplicationReview {
            id: r.id,
            applicant: Author { username: r.username, display_name: r.display_name, avatar_url: r.avatar_url },
            member_since: ts(r.member_since),
            game_slug: r.game_slug,
            game_title: r.game_title,
            cover_letter: r.cover_letter,
            status: r.status,
            created_at: ts(r.created_at),
            posts_in_community: posts,
            chat_messages_in_community: chats,
            reports_against: reports,
            upheld_reports_against: upheld,
            past_community_bans: bans,
            recent: recent
                .into_iter()
                .map(|(k, body, t, removed)| HistoryItem { kind: if k == "post" { "post" } else { "chat" }, body, created_at: ts(t), removed })
                .collect(),
        });
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct Decision {
    pub approve: bool,
    pub note: Option<String>,
}

/// POST /admin/mod-applications/{id}/decide
pub async fn decide(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>, Json(d): Json<Decision>) -> AppResult<StatusCode> {
    require_admin(&state, user.id).await?;
    let note = d.note.map(|n| n.trim().chars().take(1000).collect::<String>()).filter(|n| !n.is_empty());
    let mut tx = state.db.begin().await?;
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "UPDATE mod_applications SET status = $2, reviewed_by = $3, review_note = $4, reviewed_at = now()
         WHERE id = $1 AND status = 'pending' RETURNING user_id, community_id",
    )
    .bind(id)
    .bind(if d.approve { "approved" } else { "rejected" })
    .bind(user.id)
    .bind(&note)
    .fetch_optional(&mut *tx)
    .await?;
    let (applicant, community) = row.ok_or(AppError::NotFound("No pending application with that id"))?;
    if d.approve {
        // Becoming a moderator gives Premium free (see is_premium() in the database).
        // TODO when payments exist: cancel their paid subscription so they aren't charged.
        let changed = sqlx::query(
            "UPDATE community_members SET role = 'moderator' WHERE community_id = $1 AND user_id = $2 AND role = 'member'",
        )
        .bind(community)
        .bind(applicant)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if changed == 0 {
            return Err(AppError::bad("NOT_A_MEMBER", "The applicant left the community, so they can't become a moderator"));
        }
    }
    tx.commit().await?;
    log(&state, user.id, if d.approve { "approve_mod" } else { "reject_mod" }, Some(community), Some(applicant), Some(id), note.as_deref()).await?;
    tell(&state, applicant, if d.approve { "mod_approved" } else { "mod_rejected" }, community, user.id, note.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /admin/communities/{slug}/moderators/{username}
pub async fn remove_moderator(State(state): State<AppState>, user: CurrentUser, Path((slug, username)): Path<(String, String)>) -> AppResult<StatusCode> {
    require_admin(&state, user.id).await?;
    let community = community_id(&state, &slug).await?;
    let target = user_id(&state, &username).await?;
    let changed = sqlx::query("UPDATE community_members SET role = 'member' WHERE community_id = $1 AND user_id = $2 AND role = 'moderator'")
        .bind(community)
        .bind(target)
        .execute(&state.db)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(AppError::NotFound("They don't moderate this community"));
    }
    tell(&state, target, "mod_removed", community, user.id, None).await?;
    log(&state, user.id, "remove_mod", Some(community), Some(target), None, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------- Reports ----------------

#[derive(Deserialize)]
pub struct ReportBody {
    pub target_type: String,
    pub target_id: Option<Uuid>,
    /// For player reports.
    pub username: Option<String>,
    pub reason: String,
    pub details: Option<String>,
}

const REASONS: [&str; 9] = ["spam", "harassment", "hate", "sexual", "violence", "cheating", "impersonation", "underage", "other"];

/// POST /reports
pub async fn report(State(state): State<AppState>, user: CurrentUser, Json(b): Json<ReportBody>) -> AppResult<StatusCode> {
    if !REASONS.contains(&b.reason.as_str()) {
        return Err(AppError::bad("INVALID_REASON", "Pick a reason"));
    }
    let details = b.details.map(|d| d.trim().chars().take(1000).collect::<String>()).filter(|d| !d.is_empty());
    // Work out who and where, from the reported thing itself (never trust the client for this).
    let found: Option<(Uuid, Uuid, Option<Uuid>)> = match b.target_type.as_str() {
        "post" => sqlx::query_as("SELECT id, author_id, community_id FROM posts WHERE id = $1")
            .bind(b.target_id).fetch_optional(&state.db).await?,
        "comment" => sqlx::query_as(
            "SELECT c.id, c.author_id, p.community_id FROM comments c JOIN posts p ON p.id = c.post_id WHERE c.id = $1")
            .bind(b.target_id).fetch_optional(&state.db).await?,
        "chat_message" => sqlx::query_as(
            "SELECT id, sender_id, community_id FROM community_chat_messages WHERE id = $1")
            .bind(b.target_id).fetch_optional(&state.db).await?,
        "review" => sqlx::query_as(
            "SELECT l.id, l.user_id, c.id FROM game_logs l LEFT JOIN communities c ON c.game_id = l.game_id WHERE l.id = $1")
            .bind(b.target_id).fetch_optional(&state.db).await?,
        "list" => sqlx::query_as("SELECT id, user_id, NULL::uuid FROM game_lists WHERE id = $1 AND can_see_list($2, id)")
            .bind(b.target_id).bind(user.id).fetch_optional(&state.db).await?,
        "user" => {
            let name = b.username.as_deref().unwrap_or_default();
            sqlx::query_as("SELECT id, id, NULL::uuid FROM users WHERE username = lower($1)")
                .bind(name.trim_start_matches('@')).fetch_optional(&state.db).await?
        }
        _ => return Err(AppError::bad("INVALID_TARGET", "Unknown thing to report")),
    };
    let (target_id, reported_user, community) = found.ok_or(AppError::NotFound("Couldn't find what you're reporting"))?;
    if reported_user == user.id {
        return Err(AppError::bad("CANT_REPORT_SELF", "You can't report yourself"));
    }
    // At most 20 reports a day per player, so reports can't be used to flood moderators.
    let (today,): (i64,) = sqlx::query_as("SELECT count(*) FROM reports WHERE reporter_id = $1 AND created_at > now() - interval '1 day'")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if today >= 20 {
        return Err(AppError::bad("SLOW_DOWN", "You've sent a lot of reports today. Try again tomorrow."));
    }
    sqlx::query(
        "INSERT INTO reports (reporter_id, target_type, target_id, community_id, reported_user, reason, details)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(user.id)
    .bind(&b.target_type)
    .bind(target_id)
    .bind(community)
    .bind(reported_user)
    .bind(&b.reason)
    .bind(details)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct ReportView {
    pub id: Uuid,
    pub target_type: String,
    pub target_id: Uuid,
    pub reason: String,
    pub details: Option<String>,
    pub status: String,
    pub action: Option<String>,
    pub reporter: Author,
    pub reported: Option<Author>,
    pub game_slug: Option<String>,
    pub game_title: Option<String>,
    /// What was reported (post/comment/chat text), so mods can judge without hunting for it.
    pub content: Option<String>,
    pub content_removed: bool,
    /// Other open reports about the same thing.
    pub same_target_reports: i64,
    pub created_at: String,
}

#[derive(sqlx::FromRow)]
struct ReportRow {
    id: Uuid,
    target_type: String,
    target_id: Uuid,
    reason: String,
    details: Option<String>,
    status: String,
    action: Option<String>,
    r_username: String,
    r_display_name: String,
    r_avatar: Option<String>,
    t_username: Option<String>,
    t_display_name: Option<String>,
    t_avatar: Option<String>,
    game_slug: Option<String>,
    game_title: Option<String>,
    content: Option<String>,
    content_removed: Option<bool>,
    same_target_reports: i64,
    created_at: OffsetDateTime,
}

/// GET /moderation/reports?status=open
/// The admin sees every report; moderators see reports from communities they moderate.
pub async fn reports(State(state): State<AppState>, user: CurrentUser, Query(p): Query<StatusParams>) -> AppResult<Json<Vec<ReportView>>> {
    let admin = is_admin(&state, user.id).await?;
    let status = p.status.unwrap_or_else(|| "open".into());
    let rows = sqlx::query_as::<_, ReportRow>(
        "SELECT r.id, r.target_type, r.target_id, r.reason, r.details, r.status, r.action,
                ru.username AS r_username, ru.display_name AS r_display_name, ru.avatar_url AS r_avatar,
                tu.username AS t_username, tu.display_name AS t_display_name, tu.avatar_url AS t_avatar,
                g.slug AS game_slug, g.title AS game_title,
                CASE r.target_type
                  WHEN 'post' THEN (SELECT body FROM posts WHERE id = r.target_id)
                  WHEN 'comment' THEN (SELECT body FROM comments WHERE id = r.target_id)
                  WHEN 'chat_message' THEN (SELECT body FROM community_chat_messages WHERE id = r.target_id)
                  WHEN 'review' THEN (SELECT review FROM game_logs WHERE id = r.target_id)
                  WHEN 'list' THEN (SELECT title || E'\\n' || description FROM game_lists WHERE id = r.target_id)
                  ELSE (SELECT bio FROM users WHERE id = r.target_id) END AS content,
                CASE r.target_type
                  WHEN 'post' THEN (SELECT deleted_at IS NOT NULL FROM posts WHERE id = r.target_id)
                  WHEN 'comment' THEN (SELECT deleted_at IS NOT NULL FROM comments WHERE id = r.target_id)
                  WHEN 'chat_message' THEN (SELECT deleted_by IS NOT NULL FROM community_chat_messages WHERE id = r.target_id)
                  WHEN 'review' THEN (SELECT deleted_at IS NOT NULL FROM game_logs WHERE id = r.target_id)
                  WHEN 'list' THEN (SELECT deleted_at IS NOT NULL FROM game_lists WHERE id = r.target_id)
                  ELSE (SELECT banned_at IS NOT NULL FROM users WHERE id = r.target_id) END AS content_removed,
                (SELECT count(*) FROM reports o WHERE o.target_id = r.target_id AND o.status = 'open' AND o.id <> r.id) AS same_target_reports,
                r.created_at
         FROM reports r
         JOIN users ru ON ru.id = r.reporter_id
         LEFT JOIN users tu ON tu.id = r.reported_user
         LEFT JOIN communities c ON c.id = r.community_id
         LEFT JOIN games g ON g.id = c.game_id
         WHERE r.status = $1
           AND ($2 OR r.community_id IN (SELECT community_id FROM community_members
                                         WHERE user_id = $3 AND role IN ('moderator', 'admin')))
         ORDER BY r.created_at LIMIT 200",
    )
    .bind(&status)
    .bind(admin)
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| ReportView {
                id: r.id,
                target_type: r.target_type,
                target_id: r.target_id,
                reason: r.reason,
                details: r.details,
                status: r.status,
                action: r.action,
                reporter: Author { username: r.r_username, display_name: r.r_display_name, avatar_url: r.r_avatar },
                reported: match (r.t_username, r.t_display_name) {
                    (Some(username), Some(display_name)) => Some(Author { username, display_name, avatar_url: r.t_avatar }),
                    _ => None,
                },
                game_slug: r.game_slug,
                game_title: r.game_title,
                content: r.content,
                content_removed: r.content_removed.unwrap_or(false),
                same_target_reports: r.same_target_reports,
                created_at: ts(r.created_at),
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct Resolve {
    /// dismiss | remove | ban_community | ban_site
    pub action: String,
    /// For ban_community: how long. Omit for permanent.
    pub days: Option<i32>,
    pub note: Option<String>,
}

/// POST /moderation/reports/{id}/resolve
pub async fn resolve(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>, Json(r): Json<Resolve>) -> AppResult<StatusCode> {
    let row: Option<(String, Uuid, Option<Uuid>, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT target_type, target_id, community_id, reported_user, status FROM reports WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let (target_type, target_id, community, reported, status) = row.ok_or(AppError::NotFound("Report not found"))?;
    if status != "open" {
        return Err(AppError::bad("ALREADY_HANDLED", "Someone already handled this report"));
    }
    let admin = is_admin(&state, user.id).await?;
    let allowed = admin || match community { Some(c) => can_moderate(&state, user.id, c).await?, None => false };
    if !allowed {
        return Err(AppError::Forbidden("You don't moderate this community"));
    }
    let note = r.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    // Check everything before changing anything.
    if r.action == "ban_site" && !admin {
        return Err(AppError::Forbidden("Only the admin can ban from the whole site"));
    }
    if r.action == "ban_community" && (community.is_none() || reported.is_none()) {
        return Err(AppError::bad("NO_COMMUNITY", "This didn't happen in a community; only the admin can ban from the whole site"));
    }

    match r.action.as_str() {
        "dismiss" => {}
        "remove" | "ban_community" | "ban_site" => {
            if target_type != "user" {
                remove_content(&state, &target_type, target_id, user.id, community).await?;
                if let Some(u) = reported {
                    notify(&state.db, u, "content_removed", user.id, None).await?;
                }
            }
            if r.action == "ban_community" {
                let (Some(c), Some(u)) = (community, reported) else {
                    return Err(AppError::bad("NO_COMMUNITY", "This didn't happen in a community; only the admin can ban from the whole site"));
                };
                ban_from_community(&state, c, u, user.id, r.days, note).await?;
            }
            if r.action == "ban_site" {
                if !admin {
                    return Err(AppError::Forbidden("Only the admin can ban from the whole site"));
                }
                let u = reported.ok_or(AppError::bad("NO_PLAYER", "No player to ban"))?;
                ban_site(&state, u, user.id, note).await?;
            }
        }
        _ => return Err(AppError::bad("INVALID_ACTION", "Unknown action")),
    }

    // Close this report and any other open reports about the same thing.
    sqlx::query(
        "UPDATE reports SET status = CASE WHEN $3 = 'dismiss' THEN 'dismissed' ELSE 'resolved' END,
                            action = $3, resolved_by = $2, resolved_at = now()
         WHERE status = 'open' AND (id = $1 OR (target_type = $4 AND target_id = $5))",
    )
    .bind(id)
    .bind(user.id)
    .bind(&r.action)
    .bind(&target_type)
    .bind(target_id)
    .execute(&state.db)
    .await?;
    log(&state, user.id, &format!("report_{}", r.action), community, reported, Some(target_id), note).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_content(state: &AppState, target_type: &str, target_id: Uuid, by: Uuid, community: Option<Uuid>) -> AppResult<()> {
    match target_type {
        "post" => {
            sqlx::query("UPDATE posts SET deleted_at = COALESCE(deleted_at, now()), deleted_by = COALESCE(deleted_by, $2) WHERE id = $1")
                .bind(target_id).bind(by).execute(&state.db).await?;
        }
        "comment" => {
            let changed = sqlx::query("UPDATE comments SET deleted_at = now() WHERE id = $1 AND deleted_at IS NULL")
                .bind(target_id).execute(&state.db).await?.rows_affected();
            if changed == 1 {
                sqlx::query("UPDATE posts SET comment_count = GREATEST(comment_count - 1, 0) WHERE id = (SELECT post_id FROM comments WHERE id = $1)")
                    .bind(target_id).execute(&state.db).await?;
            }
        }
        "chat_message" => {
            sqlx::query("UPDATE community_chat_messages SET deleted_by = COALESCE(deleted_by, $2) WHERE id = $1")
                .bind(target_id).bind(by).execute(&state.db).await?;
            if let Some(c) = community {
                announce_chat_removal(state, c, target_id).await?;
            }
        }
        "review" => {
            sqlx::query("UPDATE game_logs SET deleted_at = COALESCE(deleted_at, now()) WHERE id = $1").bind(target_id).execute(&state.db).await?;
        }
        "list" => {
            sqlx::query("UPDATE game_lists SET deleted_at = COALESCE(deleted_at, now()) WHERE id = $1").bind(target_id).execute(&state.db).await?;
        }
        _ => {}
    }
    Ok(())
}

/// Tells open chat windows to drop a removed message.
async fn announce_chat_removal(state: &AppState, community: Uuid, message: Uuid) -> AppResult<()> {
    let (slug,): (String,) = sqlx::query_as("SELECT g.slug FROM communities c JOIN games g ON g.id = c.game_id WHERE c.id = $1")
        .bind(community)
        .fetch_one(&state.db)
        .await?;
    state.chat.publish(
        community,
        ChatMessage {
            id: message,
            community_slug: slug,
            sender: Author { username: String::new(), display_name: String::new(), avatar_url: None },
            body: String::new(),
            created_at: String::new(),
            deleted: true,
        },
    );
    Ok(())
}

async fn ban_from_community(state: &AppState, community: Uuid, target: Uuid, by: Uuid, days: Option<i32>, reason: Option<&str>) -> AppResult<()> {
    // Moderators can't ban other moderators or the admin; the admin handles those.
    let (target_is_staff,): (bool,) = sqlx::query_as(
        "SELECT (SELECT is_admin FROM users WHERE id = $2)
             OR EXISTS (SELECT 1 FROM community_members WHERE community_id = $1 AND user_id = $2 AND role IN ('moderator', 'admin'))",
    )
    .bind(community)
    .bind(target)
    .fetch_one(&state.db)
    .await?;
    if target_is_staff && !is_admin(state, by).await? {
        return Err(AppError::Forbidden("Moderators can't ban other moderators. Report it to the admin."));
    }
    let days = days.filter(|d| *d > 0).map(|d| d.min(3650));
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO community_bans (community_id, user_id, banned_by, reason, until)
         VALUES ($1, $2, $3, $4, CASE WHEN $5::int IS NULL THEN NULL ELSE now() + make_interval(days => $5) END)
         ON CONFLICT (community_id, user_id) DO UPDATE SET banned_by = EXCLUDED.banned_by, reason = EXCLUDED.reason,
                                                       until = EXCLUDED.until, created_at = now()",
    )
    .bind(community)
    .bind(target)
    .bind(by)
    .bind(reason)
    .bind(days)
    .execute(&mut *tx)
    .await?;
    let left = sqlx::query("DELETE FROM community_members WHERE community_id = $1 AND user_id = $2")
        .bind(community)
        .bind(target)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if left == 1 {
        sqlx::query("UPDATE communities SET member_count = GREATEST(member_count - 1, 0) WHERE id = $1")
            .bind(community)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    log(state, by, "ban_community", Some(community), Some(target), None, reason).await?;
    notify(&state.db, target, "community_ban", by, None).await?;
    Ok(())
}

async fn ban_site(state: &AppState, target: Uuid, by: Uuid, reason: Option<&str>) -> AppResult<()> {
    if target == by {
        return Err(AppError::bad("CANT_BAN_SELF", "You can't ban yourself"));
    }
    sqlx::query("UPDATE users SET banned_at = now(), ban_reason = $2 WHERE id = $1").bind(target).bind(reason).execute(&state.db).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(target).execute(&state.db).await?;
    log(state, by, "ban_site", None, Some(target), None, reason).await?;
    Ok(())
}

// ---------------- Direct mod tools ----------------

#[derive(Deserialize)]
pub struct BanBody {
    pub username: String,
    pub days: Option<i32>,
    pub reason: Option<String>,
}

/// POST /communities/{slug}/bans
pub async fn ban(State(state): State<AppState>, user: CurrentUser, Path(slug): Path<String>, Json(b): Json<BanBody>) -> AppResult<StatusCode> {
    let community = community_id(&state, &slug).await?;
    if !can_moderate(&state, user.id, community).await? {
        return Err(AppError::Forbidden("You don't moderate this community"));
    }
    let target = user_id(&state, &b.username).await?;
    if target == user.id {
        return Err(AppError::bad("CANT_BAN_SELF", "You can't ban yourself"));
    }
    ban_from_community(&state, community, target, user.id, b.days, b.reason.as_deref().map(str::trim).filter(|r| !r.is_empty())).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct BanView {
    pub user: Author,
    pub reason: Option<String>,
    pub until: Option<String>,
    pub created_at: String,
}

/// GET /communities/{slug}/bans
pub async fn bans(State(state): State<AppState>, user: CurrentUser, Path(slug): Path<String>) -> AppResult<Json<Vec<BanView>>> {
    let community = community_id(&state, &slug).await?;
    if !can_moderate(&state, user.id, community).await? {
        return Err(AppError::Forbidden("You don't moderate this community"));
    }
    let rows: Vec<(String, String, Option<String>, Option<String>, Option<OffsetDateTime>, OffsetDateTime)> = sqlx::query_as(
        "SELECT u.username, u.display_name, u.avatar_url, b.reason, b.until, b.created_at
         FROM community_bans b JOIN users u ON u.id = b.user_id
         WHERE b.community_id = $1 AND (b.until IS NULL OR b.until > now()) ORDER BY b.created_at DESC",
    )
    .bind(community)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(username, display_name, avatar_url, reason, until, created_at)| BanView {
                user: Author { username, display_name, avatar_url },
                reason,
                until: until.map(ts),
                created_at: ts(created_at),
            })
            .collect(),
    ))
}

/// DELETE /communities/{slug}/bans/{username}
pub async fn unban(State(state): State<AppState>, user: CurrentUser, Path((slug, username)): Path<(String, String)>) -> AppResult<StatusCode> {
    let community = community_id(&state, &slug).await?;
    if !can_moderate(&state, user.id, community).await? {
        return Err(AppError::Forbidden("You don't moderate this community"));
    }
    let target = user_id(&state, &username).await?;
    sqlx::query("DELETE FROM community_bans WHERE community_id = $1 AND user_id = $2").bind(community).bind(target).execute(&state.db).await?;
    log(&state, user.id, "unban_community", Some(community), Some(target), None, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /comments/{id}: the author, a moderator of that community, or the admin.
pub async fn delete_comment(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT c.author_id, p.community_id FROM comments c JOIN posts p ON p.id = c.post_id WHERE c.id = $1 AND c.deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let (author, community) = row.ok_or(AppError::NotFound("Comment not found"))?;
    let allowed = author == user.id
        || is_admin(&state, user.id).await?
        || match community { Some(c) => can_moderate(&state, user.id, c).await?, None => false };
    if !allowed {
        return Err(AppError::Forbidden("You can't delete this comment"));
    }
    remove_content(&state, "comment", id, user.id, community).await?;
    if author != user.id {
        log(&state, user.id, "remove_comment", community, Some(author), Some(id), None).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /chat/{id}: the sender, a moderator of that community, or the admin.
pub async fn delete_chat(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT sender_id, community_id FROM community_chat_messages WHERE id = $1 AND deleted_by IS NULL",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let (sender, community) = row.ok_or(AppError::NotFound("Message not found"))?;
    if sender != user.id && !can_moderate(&state, user.id, community).await? {
        return Err(AppError::Forbidden("You can't delete this message"));
    }
    remove_content(&state, "chat_message", id, user.id, Some(community)).await?;
    if sender != user.id {
        log(&state, user.id, "remove_chat", Some(community), Some(sender), Some(id), None).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------- Site bans (admin) ----------------

#[derive(Deserialize)]
pub struct SiteBan {
    pub reason: Option<String>,
}

/// POST /admin/users/{username}/ban
pub async fn admin_ban(State(state): State<AppState>, user: CurrentUser, Path(username): Path<String>, Json(b): Json<SiteBan>) -> AppResult<StatusCode> {
    require_admin(&state, user.id).await?;
    let target = user_id(&state, &username).await?;
    ban_site(&state, target, user.id, b.reason.as_deref().map(str::trim).filter(|r| !r.is_empty())).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /admin/users/{username}/ban
pub async fn admin_unban(State(state): State<AppState>, user: CurrentUser, Path(username): Path<String>) -> AppResult<StatusCode> {
    require_admin(&state, user.id).await?;
    let target = user_id(&state, &username).await?;
    sqlx::query("UPDATE users SET banned_at = NULL, ban_reason = NULL WHERE id = $1").bind(target).execute(&state.db).await?;
    log(&state, user.id, "unban_site", None, Some(target), None, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct ModeratedCommunity {
    pub game_slug: String,
    pub game_title: String,
    pub open_reports: i64,
}

/// GET /me/moderating: communities I moderate (all for the admin is too many; admins see their own mod roles here).
pub async fn moderating(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Vec<ModeratedCommunity>>> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT g.slug, g.title,
                (SELECT count(*) FROM reports r WHERE r.community_id = m.community_id AND r.status = 'open')
         FROM community_members m JOIN communities c ON c.id = m.community_id JOIN games g ON g.id = c.game_id
         WHERE m.user_id = $1 AND m.role IN ('moderator', 'admin') ORDER BY g.title",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(|(game_slug, game_title, open_reports)| ModeratedCommunity { game_slug, game_title, open_reports }).collect()))
}
