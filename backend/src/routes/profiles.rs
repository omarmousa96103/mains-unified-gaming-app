//! Public profiles, editing your own profile, and follows.
//!
//! Privacy rules from the app description:
//! - Date of birth and "is a minor" are never shown to other users.
//! - Gender shows only if the player turned `show_gender` on.
//! - If someone blocked you, their profile looks like it doesn't exist.
//! - Players under 18 can only allow DMs from friends, and show activity to friends at most.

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
    AppState,
};

#[derive(Serialize)]
pub struct Profile {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub bio: String,
    pub pronouns: Option<String>,
    pub gender: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub member_since: OffsetDateTime,
    pub roles: Roles,
    /// The owner's Premium skin, shown to everyone who opens the profile.
    pub skin: String,
    pub banner_url: Option<String>,
    /// Monthly ladder badges, newest first.
    pub badges: Vec<Badge>,
    pub top4: Vec<ProfileGame>,
    /// Linked platforms. `gamertag` is only filled in if the player chose to show it.
    pub linked: Vec<LinkedPlatform>,
    pub followers_count: i64,
    pub following_count: i64,
    /// Relationship to the person looking at the profile (all false for visitors).
    pub is_self: bool,
    pub is_following: bool,
    pub follows_you: bool,
    pub blocked_by_me: bool,
    /// Roles the player picked (see roles.rs).
    pub picked_roles: Vec<super::roles::Role>,
    /// Only sent to the player and the admin: other players must never learn who is a minor.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub under_18: bool,
    /// Communities you are both in.
    pub mutual: Vec<SharedCommunity>,
    /// When they joined the community you're looking from (`?community=slug`).
    pub community: Option<Joined>,
    /// Online right now, if the viewer may see this player's activity.
    pub online: Option<Online>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Online {
    pub platform: String,
    pub game_name: Option<String>,
    /// When the game started, if we saw it start.
    #[serde(with = "time::serde::rfc3339::option")]
    pub since: Option<OffsetDateTime>,
    /// The game's page here, if we know the game.
    pub slug: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SharedCommunity {
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
    /// The profile's owner moderates it.
    pub moderator: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Joined {
    pub title: String,
    #[serde(with = "time::serde::rfc3339")]
    pub joined_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct ProfileParams {
    pub community: Option<String>,
}

#[derive(Serialize)]
pub struct Roles {
    pub admin: bool,
    /// Communities this player moderates, e.g. ["Elden Ring"].
    pub moderator_of: Vec<String>,
    /// Filled in once subscriptions and platform linking are built.
    pub premium: bool,
    pub verified: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct LinkedPlatform {
    pub platform: String,
    pub gamertag: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ProfileGame {
    pub position: i16,
    pub title: String,
    pub slug: String,
    pub cover_url: Option<String>,
    /// Premium custom poster (shown instead of the cover while Premium lasts).
    pub poster_url: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    bio: String,
    pronouns: Option<String>,
    gender: Option<String>,
    show_gender: bool,
    is_admin: bool,
    is_minor: bool,
    is_premium: bool,
    skin: String,
    banner_url: Option<String>,
    created_at: OffsetDateTime,
}

/// GET /users/{username}
pub async fn get_profile(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(username): Path<String>,
    Query(params): Query<ProfileParams>,
) -> AppResult<Json<Profile>> {
    let row = find_user(&state, &username).await?;
    let viewer_id = viewer.map(|v| v.id);

    if let Some(v) = viewer_id {
        if is_blocked_by(&state, row.id, v).await? {
            return Err(AppError::NotFound("User not found"));
        }
    }

    let top4 = sqlx::query_as::<_, ProfileGame>(
        "SELECT t.position, g.title, g.slug, g.cover_url,
                CASE WHEN is_premium(t.user_id) THEN t.poster_url END AS poster_url
         FROM top_games t JOIN games g ON g.id = t.game_id
         WHERE t.user_id = $1 ORDER BY t.position",
    )
    .bind(row.id)
    .fetch_all(&state.db)
    .await?;

    let linked = sqlx::query_as::<_, LinkedPlatform>(
        "SELECT platform, CASE WHEN show_publicly THEN gamertag END AS gamertag
         FROM platform_accounts WHERE user_id = $1 ORDER BY platform",
    )
    .bind(row.id)
    .fetch_all(&state.db)
    .await?;

    let moderator_of: Vec<(String,)> = sqlx::query_as(
        "SELECT g.title FROM community_members m
         JOIN communities c ON c.id = m.community_id JOIN games g ON g.id = c.game_id
         WHERE m.user_id = $1 AND m.role IN ('moderator', 'admin') ORDER BY g.title",
    )
    .bind(row.id)
    .fetch_all(&state.db)
    .await?;

    let (followers_count, following_count): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM follows WHERE followee_id = $1),
                (SELECT count(*) FROM follows WHERE follower_id = $1)",
    )
    .bind(row.id)
    .fetch_one(&state.db)
    .await?;

    let (is_following, follows_you) = match viewer_id {
        Some(v) if v != row.id => sqlx::query_as::<_, (bool, bool)>(
            "SELECT EXISTS(SELECT 1 FROM follows WHERE follower_id = $1 AND followee_id = $2),
                    EXISTS(SELECT 1 FROM follows WHERE follower_id = $2 AND followee_id = $1)",
        )
        .bind(v)
        .bind(row.id)
        .fetch_one(&state.db)
        .await?,
        _ => (false, false),
    };

    let viewer_or_nil = viewer_id.unwrap_or(Uuid::nil());
    let blocked_by_me = is_blocked_by(&state, viewer_or_nil, row.id).await?;
    let online = sqlx::query_as::<_, Online>(
        "SELECT a.platform, p.game_name, p.game_since AS since, g.slug, g.cover_url
         FROM presence p JOIN platform_accounts a ON a.id = p.platform_account_id
         LEFT JOIN LATERAL (SELECT slug, cover_url FROM games WHERE lower(title) = lower(p.game_name) LIMIT 1) g ON true
         WHERE a.user_id = $1 AND p.online AND p.checked_at > now() - interval '30 minutes' AND can_see_activity($2, $1)
         ORDER BY (p.game_name IS NOT NULL) DESC LIMIT 1",
    )
    .bind(row.id)
    .bind(viewer_or_nil)
    .fetch_optional(&state.db)
    .await?;

    let mutual = match viewer_id {
        Some(v) if v != row.id => sqlx::query_as::<_, SharedCommunity>(
            "SELECT g.title, g.slug, g.cover_url, a.role IN ('moderator', 'admin') AS moderator FROM community_members a JOIN community_members b USING (community_id)
             JOIN communities c ON c.id = a.community_id JOIN games g ON g.id = c.game_id
             WHERE a.user_id = $1 AND b.user_id = $2 ORDER BY moderator DESC, g.title LIMIT 50",
        )
        .bind(row.id)
        .bind(v)
        .fetch_all(&state.db)
        .await?,
        _ => vec![],
    };
    let community = match (&params.community, viewer_id) {
        (Some(slug), Some(_)) => sqlx::query_as::<_, Joined>(
            "SELECT g.title, m.joined_at FROM community_members m
             JOIN communities c ON c.id = m.community_id JOIN games g ON g.id = c.game_id
             WHERE m.user_id = $1 AND g.slug = $2",
        )
        .bind(row.id)
        .bind(slug)
        .fetch_optional(&state.db)
        .await?,
        _ => None,
    };
    let viewer_is_admin = match viewer_id {
        Some(v) => sqlx::query_scalar::<_, bool>("SELECT is_admin FROM users WHERE id = $1").bind(v).fetch_one(&state.db).await?,
        None => false,
    };
    let picked_roles = super::roles::picked(&state.db, row.id).await?;

    let badges = sqlx::query_as::<_, Badge>(
        "SELECT g.slug AS game_slug, g.title AS game_title, b.platform, b.place, to_char(b.season, 'YYYY-MM') AS season, b.minutes
         FROM ladder_badges b JOIN games g ON g.id = b.game_id
         WHERE b.user_id = $1 ORDER BY b.season DESC, b.place LIMIT 60",
    )
    .bind(row.id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(Profile {
        id: row.id,
        username: row.username,
        display_name: row.display_name,
        avatar_url: row.avatar_url,
        bio: row.bio,
        pronouns: row.pronouns,
        gender: if row.show_gender { row.gender } else { None },
        member_since: row.created_at,
        skin: row.skin,
        banner_url: row.banner_url,
        badges,
        roles: Roles {
            admin: row.is_admin,
            moderator_of: moderator_of.into_iter().map(|(t,)| t).collect(),
            premium: row.is_premium,
            verified: !linked.is_empty(),
        },
        top4,
        linked,
        followers_count,
        following_count,
        is_self: viewer_id == Some(row.id),
        is_following,
        follows_you,
        blocked_by_me,
        picked_roles,
        under_18: row.is_minor && (viewer_is_admin || viewer_id == Some(row.id)),
        mutual,
        community,
        online,
    }))
}

pub const SKINS: [&str; 3] = ["default", "cobalt", "jade"];

#[derive(Serialize, sqlx::FromRow)]
pub struct Badge {
    pub game_slug: String,
    pub game_title: String,
    pub platform: String,
    /// 1 = gold, 2 = silver, 3 = bronze
    pub place: i16,
    /// "2026-12"
    pub season: String,
    pub minutes: i32,
}

#[derive(Deserialize)]
pub struct UpdateMe {
    pub display_name: Option<String>,
    pub bio: Option<String>,
    /// Send an empty string to clear.
    pub pronouns: Option<String>,
    pub gender: Option<String>,
    pub show_gender: Option<bool>,
    pub dm_privacy: Option<String>,
    pub activity_visibility: Option<String>,
    pub theme: Option<String>,
    pub skin: Option<String>,
    pub notify_daily_rank: Option<bool>,
    pub notify_friend_online: Option<bool>,
}

/// PATCH /me: change only the fields that were sent.
pub async fn update_me(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<UpdateMe>,
) -> AppResult<StatusCode> {
    let (is_minor,): (bool,) =
        sqlx::query_as("SELECT birth_date > (current_date - interval '18 years') FROM users WHERE id = $1")
            .bind(user.id)
            .fetch_one(&state.db)
            .await?;

    if let Some(name) = &body.display_name {
        let len = name.trim().chars().count();
        if len == 0 || len > 40 {
            return Err(AppError::bad("INVALID_DISPLAY_NAME", "Display names are 1–40 characters"));
        }
    }
    if let Some(bio) = &body.bio {
        if bio.chars().count() > 300 {
            return Err(AppError::bad("BIO_TOO_LONG", "Bios are up to 300 characters"));
        }
    }
    for value in [&body.pronouns, &body.gender].into_iter().flatten() {
        if value.chars().count() > 30 {
            return Err(AppError::bad("TOO_LONG", "Pronouns and gender are up to 30 characters"));
        }
    }
    if let Some(dm) = &body.dm_privacy {
        if !["everyone", "people_i_follow", "friends"].contains(&dm.as_str()) {
            return Err(AppError::bad("INVALID_DM_PRIVACY", "Unknown DM setting"));
        }
        if is_minor && dm != "friends" {
            return Err(AppError::bad("MINOR_SAFETY", "Players under 18 can only get DMs from friends"));
        }
    }
    if let Some(av) = &body.activity_visibility {
        if !["everyone", "followers", "friends", "nobody"].contains(&av.as_str()) {
            return Err(AppError::bad("INVALID_ACTIVITY_VISIBILITY", "Unknown activity setting"));
        }
        if is_minor && !["friends", "nobody"].contains(&av.as_str()) {
            return Err(AppError::bad("MINOR_SAFETY", "Players under 18 can share activity with friends only"));
        }
    }
    if let Some(theme) = &body.theme {
        match theme.as_str() {
            "system" | "dark" | "light" => {}
            "custom" => return Err(AppError::bad("PREMIUM_REQUIRED", "Custom themes are a Premium feature")),
            _ => return Err(AppError::bad("INVALID_THEME", "Unknown theme")),
        }
    }

    if let Some(skin) = &body.skin {
        if !SKINS.contains(&skin.as_str()) {
            return Err(AppError::bad("INVALID_SKIN", "Unknown skin"));
        }
        if skin != "default" {
            let (premium,): (bool,) = sqlx::query_as("SELECT is_premium($1)").bind(user.id).fetch_one(&state.db).await?;
            if !premium {
                return Err(AppError::bad("PREMIUM_REQUIRED", "The PlayStation and Xbox skins come with Premium"));
            }
        }
    }

    // COALESCE keeps the current value when a field wasn't sent.
    // NULLIF turns an empty string into NULL, so "" clears pronouns or gender.
    sqlx::query(
        "UPDATE users SET
            display_name        = COALESCE(trim($2), display_name),
            bio                 = COALESCE($3, bio),
            pronouns            = CASE WHEN $4::text IS NULL THEN pronouns ELSE NULLIF(trim($4), '') END,
            gender              = CASE WHEN $5::text IS NULL THEN gender ELSE NULLIF(trim($5), '') END,
            show_gender         = COALESCE($6, show_gender),
            dm_privacy          = COALESCE($7, dm_privacy),
            activity_visibility = COALESCE($8, activity_visibility),
            theme               = COALESCE($9, theme),
            skin                = COALESCE($10, skin),
            notify_daily_rank   = COALESCE($11, notify_daily_rank),
            notify_friend_online = COALESCE($12, notify_friend_online)
         WHERE id = $1",
    )
    .bind(user.id)
    .bind(body.display_name)
    .bind(body.bio)
    .bind(body.pronouns)
    .bind(body.gender)
    .bind(body.show_gender)
    .bind(body.dm_privacy)
    .bind(body.activity_visibility)
    .bind(body.theme)
    .bind(body.skin)
    .bind(body.notify_daily_rank)
    .bind(body.notify_friend_online)
    .execute(&state.db)
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /me/onboarding/complete: called when the player finishes (or skips) onboarding.
pub async fn complete_onboarding(State(state): State<AppState>, user: CurrentUser) -> AppResult<StatusCode> {
    sqlx::query("UPDATE users SET onboarding_completed_at = COALESCE(onboarding_completed_at, now()) WHERE id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /users/{username}/follow
pub async fn follow(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(username): Path<String>,
) -> AppResult<StatusCode> {
    let target = find_user(&state, &username).await?;
    if target.id == user.id {
        return Err(AppError::bad("CANNOT_FOLLOW_SELF", "You can't follow yourself"));
    }
    if is_blocked_by(&state, target.id, user.id).await? || is_blocked_by(&state, user.id, target.id).await? {
        return Err(AppError::bad("BLOCKED", "You can't follow this player"));
    }
    let added = sqlx::query("INSERT INTO follows (follower_id, followee_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(user.id)
        .bind(target.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if added == 1 {
        crate::routes::notifications::notify(&state.db, target.id, "follow", user.id, None).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /users/{username}/follow
pub async fn unfollow(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(username): Path<String>,
) -> AppResult<StatusCode> {
    let target = find_user(&state, &username).await?;
    sqlx::query("DELETE FROM follows WHERE follower_id = $1 AND followee_id = $2")
        .bind(user.id)
        .bind(target.id)
        .execute(&state.db)
        .await?;
    crate::routes::notifications::retract(&state.db, "follow", user.id, None, target.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct PageParams {
    pub limit: Option<i64>,
    /// Opaque cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct UserCard {
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    #[serde(skip)]
    pub followed_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

/// GET /users/{username}/followers
pub async fn followers(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(username): Path<String>,
    Query(params): Query<PageParams>,
) -> AppResult<Json<Page<UserCard>>> {
    follow_list(&state, viewer.map(|v| v.id), &username, params, true).await
}

/// GET /users/{username}/following
pub async fn following(
    State(state): State<AppState>,
    MaybeUser(viewer): MaybeUser,
    Path(username): Path<String>,
    Query(params): Query<PageParams>,
) -> AppResult<Json<Page<UserCard>>> {
    follow_list(&state, viewer.map(|v| v.id), &username, params, false).await
}

async fn follow_list(
    state: &AppState,
    viewer: Option<Uuid>,
    username: &str,
    params: PageParams,
    followers: bool,
) -> AppResult<Json<Page<UserCard>>> {
    let target = find_user(state, username).await?;
    let viewer = viewer.unwrap_or(Uuid::nil());
    if is_blocked_by(state, target.id, viewer).await? {
        return Err(AppError::NotFound("User not found"));
    }
    let limit = params.limit.unwrap_or(20).clamp(1, 50);
    // The cursor is the follow time of the last item shown, newest first.
    let before = match params.cursor {
        Some(c) => Some(
            OffsetDateTime::parse(&c, &time::format_description::well_known::Rfc3339)
                .map_err(|_| AppError::bad("INVALID_CURSOR", "Bad cursor"))?,
        ),
        None => None,
    };

    let (join_col, filter_col) = if followers { ("follower_id", "followee_id") } else { ("followee_id", "follower_id") };
    let sql = format!(
        "SELECT u.username, u.display_name, u.avatar_url, f.created_at AS followed_at
         FROM follows f JOIN users u ON u.id = f.{join_col}
         WHERE f.{filter_col} = $1 AND ($2::timestamptz IS NULL OR f.created_at < $2)
           AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL AND NOT hidden_from($4, u.id, NULL)
         ORDER BY f.created_at DESC LIMIT $3"
    );
    let items = sqlx::query_as::<_, UserCard>(&sql)
        .bind(target.id)
        .bind(before)
        .bind(limit)
        .bind(viewer)
        .fetch_all(&state.db)
        .await?;

    let next_cursor = if items.len() as i64 == limit {
        items.last().and_then(|u| u.followed_at.format(&time::format_description::well_known::Rfc3339).ok())
    } else {
        None
    };
    Ok(Json(Page { items, next_cursor }))
}

async fn find_user(state: &AppState, username: &str) -> AppResult<ProfileRow> {
    sqlx::query_as::<_, ProfileRow>(
        "SELECT id, username, display_name, avatar_url, bio, pronouns, gender, show_gender, is_admin,
                birth_date > (current_date - interval '18 years') AS is_minor,
                is_premium(id) AS is_premium,
                CASE WHEN is_premium(id) THEN skin ELSE 'default' END AS skin,
                -- Animated GIF banners are Premium; a lapsed account keeps static ones only.
                CASE WHEN banner_url LIKE '%.gif' AND NOT is_premium(id) THEN NULL ELSE banner_url END AS banner_url,
                created_at
         FROM users
         WHERE username = lower($1) AND banned_at IS NULL AND deletion_requested_at IS NULL",
    )
    .bind(username.trim_start_matches('@'))
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("User not found"))
}

/// Has `blocker` blocked `blocked`?
async fn is_blocked_by(state: &AppState, blocker: Uuid, blocked: Uuid) -> AppResult<bool> {
    let (b,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2)")
            .bind(blocker)
            .bind(blocked)
            .fetch_one(&state.db)
            .await?;
    Ok(b)
}

#[derive(Deserialize)]
pub struct SearchParams {
    pub q: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PlayerResult {
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub followers: i64,
}

/// GET /users/search?q=: players by username or display name (exact matches first).
pub async fn search_users(State(state): State<AppState>, MaybeUser(viewer): MaybeUser, Query(p): Query<SearchParams>) -> AppResult<Json<Vec<PlayerResult>>> {
    let q = p.q.trim().trim_start_matches('@').to_lowercase();
    if q.chars().count() < 2 {
        return Ok(Json(vec![]));
    }
    let like = format!("%{}%", q.replace('\\', "").replace('%', "").replace('_', "\\_"));
    let rows = sqlx::query_as::<_, PlayerResult>(
        "SELECT u.username, u.display_name, u.avatar_url,
                (SELECT count(*) FROM follows f WHERE f.followee_id = u.id) AS followers
         FROM users u
         WHERE (u.username LIKE $1 OR lower(u.display_name) LIKE $1)
           AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = u.id AND b.blocked_id = $3)
         ORDER BY (u.username = $2) DESC, (u.username LIKE $2 || '%') DESC, followers DESC
         LIMIT 20",
    )
    .bind(like)
    .bind(&q)
    .bind(viewer.map(|v| v.id).unwrap_or(Uuid::nil()))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}
