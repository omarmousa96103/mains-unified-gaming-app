//! Linking PlayStation and Xbox, and competitive accounts (Fortnite, Apex, CS2/FACEIT).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    auth::{CurrentUser, MaybeUser},
    competitive,
    error::{AppError, AppResult},
    psn, xbox, AppState,
};

#[derive(Serialize)]
pub struct Available {
    pub psn_signin: bool,
    pub psn_code: bool,
    pub xbox: bool,
    pub cs2: bool,
    pub fortnite: bool,
    pub apex: bool,
}

/// GET /links/available: which linking options this server has keys for.
pub async fn available(State(state): State<AppState>) -> Json<Available> {
    let c = &state.config;
    Json(Available {
        psn_signin: c.token_encryption_key.is_some(),
        psn_code: c.psn_service_npsso.is_some(),
        xbox: c.openxbl_api_key.is_some(),
        cs2: c.faceit_api_key.is_some(),
        fortnite: c.fortnite_api_key.is_some(),
        apex: c.apex_api_key.is_some(),
    })
}

async fn insert_link(
    state: &AppState,
    user: Uuid,
    platform: &str,
    external_id: &str,
    gamertag: &str,
    avatar: Option<String>,
    method: &str,
) -> AppResult<Uuid> {
    let taken: Option<(Uuid,)> = sqlx::query_as("SELECT user_id FROM platform_accounts WHERE platform = $1 AND external_id = $2")
        .bind(platform)
        .bind(external_id)
        .fetch_optional(&state.db)
        .await?;
    if taken.is_some_and(|(u,)| u != user) {
        return Err(AppError::bad("TAKEN", "That account is already linked to another Mains player"));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO platform_accounts (user_id, platform, external_id, gamertag, avatar_url, link_method)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (user_id, platform) DO UPDATE SET external_id = EXCLUDED.external_id, gamertag = EXCLUDED.gamertag,
             avatar_url = EXCLUDED.avatar_url, link_method = EXCLUDED.link_method, last_synced_at = NULL, last_sync_error = NULL
         RETURNING id",
    )
    .bind(user)
    .bind(platform)
    .bind(external_id)
    .bind(gamertag)
    .bind(avatar)
    .bind(method)
    .fetch_one(&state.db)
    .await?;
    Ok(id)
}

#[derive(Deserialize)]
pub struct NpssoBody {
    pub npsso: String,
}

/// POST /links/psn/signin: "Sign in with PlayStation". The player signs in on Sony's site,
/// copies their sign-in code (NPSSO) and pastes it here. It's used once and never stored.
pub async fn psn_signin(State(state): State<AppState>, user: CurrentUser, Json(b): Json<NpssoBody>) -> AppResult<StatusCode> {
    let key = state.config.token_encryption_key.ok_or(AppError::bad("NOT_CONFIGURED", "PlayStation linking isn't switched on yet"))?;
    let npsso = psn::clean_npsso(&b.npsso).ok_or(AppError::bad("INVALID_CODE", "That doesn't look like the code from Sony's page. Copy the whole line."))?;
    let tokens = psn::exchange_npsso(&npsso).await.map_err(|e| {
        tracing::warn!("PSN sign-in failed: {e}");
        if e.is::<reqwest::Error>() {
            AppError::bad("PSN_UNREACHABLE", "Couldn't reach PlayStation right now. Try again in a minute.")
        } else {
            AppError::bad("PSN_REFUSED", e.to_string())
        }
    })?;
    let account_id = psn::my_account_id(&tokens.access_token).await.map_err(|_| AppError::bad("PSN_REFUSED", "PlayStation didn't share your account. Try again."))?;
    let profile = psn::profile(&tokens.access_token, &account_id).await.map_err(|_| AppError::bad("PSN_REFUSED", "Couldn't read your PlayStation profile"))?;
    let id = insert_link(&state, user.id, "psn", &account_id, &profile.online_id, profile.avatar(), "psn_signin").await?;
    psn::save_tokens(&state.db, &key, id, &tokens).await?;
    let (db, service) = (state.db.clone(), state.config.psn_service_npsso.clone());
    tokio::spawn(async move {
        if let Err(e) = psn::sync_account(&db, Some(&key), service.as_deref(), id).await {
            tracing::warn!("first PSN sync failed: {e}");
        }
    });
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct HandleBody {
    pub handle: String,
}

#[derive(Serialize)]
pub struct CodeView {
    pub code: String,
    pub handle: String,
}

fn new_code() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // no 0/O or 1/I mix-ups
    let mut rng = rand::thread_rng();
    format!("MAINS-{}", (0..5).map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char).collect::<String>())
}

/// POST /links/{platform}/code: start "put this code in your About Me (PSN) / bio (Xbox)".
pub async fn start_code(State(state): State<AppState>, user: CurrentUser, Path(platform): Path<String>, Json(b): Json<HandleBody>) -> AppResult<Json<CodeView>> {
    let ready = match platform.as_str() {
        "psn" => state.config.psn_service_npsso.is_some(),
        "xbox" => state.config.openxbl_api_key.is_some(),
        _ => return Err(AppError::bad("INVALID_PLATFORM", "Use psn or xbox")),
    };
    if !ready {
        return Err(AppError::bad("NOT_CONFIGURED", "This way of linking isn't switched on yet"));
    }
    let handle = b.handle.trim().to_string();
    if handle.is_empty() || handle.chars().count() > 32 {
        return Err(AppError::bad("INVALID_HANDLE", "Enter your online ID or gamertag"));
    }
    let code = new_code();
    sqlx::query(
        "INSERT INTO link_codes (user_id, platform, handle, code, expires_at) VALUES ($1, $2, $3, $4, now() + interval '1 hour')
         ON CONFLICT (user_id, platform) DO UPDATE SET handle = EXCLUDED.handle, code = EXCLUDED.code, expires_at = EXCLUDED.expires_at",
    )
    .bind(user.id)
    .bind(&platform)
    .bind(&handle)
    .bind(&code)
    .execute(&state.db)
    .await?;
    Ok(Json(CodeView { code, handle }))
}

/// POST /links/{platform}/verify: checks the code is in their About Me / bio, then links.
pub async fn verify_code(State(state): State<AppState>, user: CurrentUser, Path(platform): Path<String>) -> AppResult<StatusCode> {
    let row: Option<(String, String)> = sqlx::query_as("SELECT handle, code FROM link_codes WHERE user_id = $1 AND platform = $2 AND expires_at > now()")
        .bind(user.id)
        .bind(&platform)
        .fetch_optional(&state.db)
        .await?;
    let (handle, code) = row.ok_or(AppError::bad("NO_CODE", "Your code expired. Start again to get a new one."))?;
    let not_found = || AppError::bad("NOT_FOUND_ON_PLATFORM", "We couldn't find that player. Check the spelling.");
    let missing = |where_: &str| AppError::bad("CODE_NOT_FOUND", format!("We couldn't see {code} in your {where_} yet. Save it there, wait a minute and try again."));
    let id = match platform.as_str() {
        "psn" => {
            let npsso = state.config.psn_service_npsso.clone().ok_or(AppError::bad("NOT_CONFIGURED", "Not switched on yet"))?;
            let access = psn::service_access(&npsso).await.map_err(AppError::Internal)?;
            let account_id = psn::find_account(&access, &handle).await.map_err(AppError::Internal)?.ok_or_else(not_found)?;
            let profile = psn::profile(&access, &account_id).await.map_err(AppError::Internal)?;
            if !profile.about_me.to_uppercase().contains(&code) {
                return Err(missing("About Me"));
            }
            insert_link(&state, user.id, "psn", &account_id, &profile.online_id, profile.avatar(), "about_me_code").await?
        }
        "xbox" => {
            let key = state.config.openxbl_api_key.clone().ok_or(AppError::bad("NOT_CONFIGURED", "Not switched on yet"))?;
            let p = xbox::find(&key, &handle).await.map_err(|e| {
                tracing::warn!("Xbox lookup failed: {e:#}");
                AppError::bad("XBOX_UNREACHABLE", "Couldn't reach Xbox right now. Try again in a few minutes.")
            })?.ok_or_else(not_found)?;
            if !p.bio.to_uppercase().contains(&code) {
                return Err(missing("Xbox bio"));
            }
            insert_link(&state, user.id, "xbox", &p.xuid, &p.gamertag, p.avatar, "bio_code").await?
        }
        _ => return Err(AppError::bad("INVALID_PLATFORM", "Use psn or xbox")),
    };
    sqlx::query("DELETE FROM link_codes WHERE user_id = $1 AND platform = $2").bind(user.id).bind(&platform).execute(&state.db).await?;
    let (db, cfg) = (state.db.clone(), state.config.clone());
    tokio::spawn(async move {
        let r = match platform.as_str() {
            "psn" => psn::sync_account(&db, cfg.token_encryption_key.as_ref(), cfg.psn_service_npsso.as_deref(), id).await,
            _ => xbox::sync_account(&db, cfg.openxbl_api_key.as_deref().unwrap_or_default(), id).await,
        };
        if let Err(e) = r {
            tracing::warn!("first sync failed: {e}");
        }
    });
    Ok(StatusCode::NO_CONTENT)
}

// ---------------- Competitive ----------------

#[derive(Deserialize)]
pub struct CompetitiveBody {
    pub game: String,
    pub handle: String,
    /// Apex: pc | psn | xbox (their API can't find Switch players by name). Fortnite: psn | xbox when the name is a console name, otherwise Epic
    pub platform: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct CompetitiveView {
    pub game: String,
    pub handle: String,
    pub verified: bool,
    pub stats: Value,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_synced_at: Option<time::OffsetDateTime>,
    pub last_sync_error: Option<String>,
}

/// POST /me/competitive: add or replace a competitive account (checks the player exists).
pub async fn add_competitive(State(state): State<AppState>, user: CurrentUser, Json(b): Json<CompetitiveBody>) -> AppResult<Json<CompetitiveView>> {
    if !["fortnite", "apex", "cs2"].contains(&b.game.as_str()) {
        return Err(AppError::bad("INVALID_GAME", "Fortnite, Apex Legends or CS2 for now"));
    }
    let handle = b.handle.trim();
    if handle.is_empty() || handle.chars().count() > 40 {
        return Err(AppError::bad("INVALID_HANDLE", "Enter your in-game name"));
    }
    let steam: Option<(String,)> = sqlx::query_as("SELECT external_id FROM platform_accounts WHERE user_id = $1 AND platform = 'steam'")
        .bind(user.id)
        .fetch_optional(&state.db)
        .await?;
    let fetched = competitive::fetch(&state.config, &b.game, handle, b.platform.as_deref(), steam.as_ref().map(|s| s.0.as_str()))
        .await
        .map_err(|e| if e.to_string() == "not configured" { AppError::bad("NOT_CONFIGURED", "Stats for this game aren't switched on yet") } else {
            tracing::warn!("{} stats lookup failed: {e:#}", b.game);
            AppError::bad("STATS_UNREACHABLE", "The stats service for this game isn't answering. Try again in a few minutes.")
        })?
        .ok_or(AppError::bad("PLAYER_NOT_FOUND", "We couldn't find that player, or their stats are private"))?;
    if b.game == "cs2" && !fetched.verified {
        return Err(AppError::bad(
            "NOT_VERIFIED",
            "That FACEIT account isn't connected to the Steam account you linked on Mains. Link your Steam account first (Settings → Linked accounts).",
        ));
    }
    let view = sqlx::query_as::<_, CompetitiveView>(
        "INSERT INTO competitive_accounts (user_id, game, handle, external_id, verified, stats, last_synced_at)
         VALUES ($1, $2, $3, $4, $5, $6, now())
         ON CONFLICT (user_id, game) DO UPDATE SET handle = EXCLUDED.handle, external_id = EXCLUDED.external_id,
             verified = EXCLUDED.verified, stats = EXCLUDED.stats, last_synced_at = now(), last_sync_error = NULL
         RETURNING game, handle, verified, stats, last_synced_at, last_sync_error",
    )
    .bind(user.id)
    .bind(&b.game)
    .bind(&fetched.handle)
    .bind(&fetched.external_id)
    .bind(fetched.verified)
    .bind(&fetched.stats)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(view))
}

/// DELETE /me/competitive/{game}
pub async fn remove_competitive(State(state): State<AppState>, user: CurrentUser, Path(game): Path<String>) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM competitive_accounts WHERE user_id = $1 AND game = $2").bind(user.id).bind(game).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /users/{username}/competitive
pub async fn user_competitive(State(state): State<AppState>, MaybeUser(_v): MaybeUser, Path(username): Path<String>) -> AppResult<Json<Vec<CompetitiveView>>> {
    Ok(Json(
        sqlx::query_as::<_, CompetitiveView>(
            "SELECT c.game, c.handle, c.verified, c.stats, c.last_synced_at, c.last_sync_error
             FROM competitive_accounts c JOIN users u ON u.id = c.user_id
             WHERE u.username = lower($1) AND u.banned_at IS NULL AND u.deletion_requested_at IS NULL
             ORDER BY c.game",
        )
        .bind(username.trim_start_matches('@'))
        .fetch_all(&state.db)
        .await?,
    ))
}
