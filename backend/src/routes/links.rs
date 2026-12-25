//! Linked platform accounts. Steam works now; PSN and Xbox plug into the same table next.

use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Redirect,
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    steam, AppState,
};

const STEAM_COOKIE: &str = "mains_steam";

#[derive(Serialize, sqlx::FromRow)]
pub struct LinkRow {
    pub id: Uuid,
    pub platform: String,
    pub gamertag: Option<String>,
    pub avatar_url: Option<String>,
    pub show_publicly: bool,
    #[serde(skip)]
    pub last_synced: Option<OffsetDateTime>,
    pub last_sync_error: Option<String>,
    pub link_method: String,
    /// PlayStation sign-in links expire after about 2 months: ask to link again in the last week.
    pub relink_soon: bool,
}

#[derive(Serialize)]
pub struct LinkView {
    #[serde(flatten)]
    pub link: LinkRow,
    pub last_synced_at: Option<String>,
}

#[derive(Serialize)]
pub struct LinksResponse {
    pub links: Vec<LinkView>,
    /// Which platforms this server can link right now (depends on configured keys).
    pub available: Vec<&'static str>,
}

/// GET /me/links
pub async fn my_links(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<LinksResponse>> {
    let rows = sqlx::query_as::<_, LinkRow>(
        "SELECT id, platform, gamertag, avatar_url, show_publicly, last_synced_at AS last_synced, last_sync_error, link_method,
                (link_method = 'psn_signin' AND refresh_expires_at < now() + interval '7 days') AS relink_soon
         FROM platform_accounts WHERE user_id = $1 ORDER BY platform",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    // Signing in through Steam works without a key; syncing playtime needs STEAM_API_KEY.
    let available = vec!["steam"];
    Ok(Json(LinksResponse {
        links: rows
            .into_iter()
            .map(|l| LinkView { last_synced_at: l.last_synced.and_then(|t| t.format(&Rfc3339).ok()), link: l })
            .collect(),
        available,
    }))
}

/// GET /links/steam/start: redirects to Steam's sign-in page.
/// A random value travels to Steam and back and must match a cookie in this browser, so nobody can
/// trick a signed-in player into linking someone else's Steam account.
pub async fn steam_start(State(state): State<AppState>, _user: CurrentUser, jar: CookieJar) -> (CookieJar, Redirect) {
    let nonce = Uuid::new_v4().simple().to_string();
    let cookie = Cookie::build((STEAM_COOKIE, nonce.clone()))
        .path("/api/v1/links/steam")
        .http_only(true)
        .secure(state.config.cookie_secure)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::minutes(15))
        .build();
    (jar.add(cookie), Redirect::to(&steam::login_url(&state.config.public_api_url, &nonce)))
}

/// GET /links/steam/callback: Steam sends the player back here after signing in.
pub async fn steam_callback(
    State(state): State<AppState>,
    user: CurrentUser,
    jar: CookieJar,
    Query(params): Query<HashMap<String, String>>,
) -> Redirect {
    let back = |result: &str| Redirect::to(&format!("{}/settings?steam={result}", state.config.web_origin));

    if params.get("openid.mode").map(String::as_str) != Some("id_res") {
        return back("cancelled");
    }
    let Some(nonce) = jar.get(STEAM_COOKIE).map(|c| c.value().to_string()) else { return back("failed") };
    let steam_id = match steam::verify_callback(&params, &state.config.public_api_url, &nonce).await {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(error = ?e, "Steam sign-in failed");
            return back("failed");
        }
    };

    // Name and avatar, if we have a key.
    let summary = match &state.config.steam_api_key {
        Some(key) => steam::player_summary(key, &steam_id).await.ok().flatten(),
        None => None,
    };

    let result = sqlx::query(
        "INSERT INTO platform_accounts (user_id, platform, external_id, gamertag, avatar_url, link_method)
         VALUES ($1, 'steam', $2, $3, $4, 'openid')
         ON CONFLICT (user_id, platform) DO UPDATE SET
           external_id = EXCLUDED.external_id, gamertag = EXCLUDED.gamertag, avatar_url = EXCLUDED.avatar_url,
           last_synced_at = NULL, last_sync_error = NULL",
    )
    .bind(user.id)
    .bind(&steam_id)
    .bind(summary.as_ref().map(|s| s.personaname.clone()))
    .bind(summary.as_ref().and_then(|s| s.avatarfull.clone()))
    .execute(&state.db)
    .await;

    match result {
        Ok(_) => {
            // Start the first sync right away instead of waiting for the background job.
            if let Some(key) = state.config.steam_api_key.clone() {
                let db = state.db.clone();
                tokio::spawn(async move {
                    let id: Option<(Uuid,)> =
                        sqlx::query_as("SELECT id FROM platform_accounts WHERE platform = 'steam' AND external_id = $1")
                            .bind(&steam_id)
                            .fetch_optional(&db)
                            .await
                            .ok()
                            .flatten();
                    if let Some((id,)) = id {
                        if let Err(e) = steam::sync_account(&db, &key, id).await {
                            tracing::warn!(error = ?e, "first Steam sync failed");
                        }
                    }
                });
            }
            back("linked")
        }
        // This Steam account is already linked to another Mains player.
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => back("taken"),
        Err(e) => {
            tracing::error!(error = ?e, "saving Steam link failed");
            back("failed")
        }
    }
}

#[derive(Deserialize)]
pub struct UpdateLink {
    pub show_publicly: bool,
}

/// PATCH /me/links/{id}: show or hide the gamertag on the public profile.
pub async fn update_link(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateLink>,
) -> AppResult<StatusCode> {
    let n = sqlx::query("UPDATE platform_accounts SET show_publicly = $3 WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .bind(body.show_publicly)
        .execute(&state.db)
        .await?
        .rows_affected();
    if n == 0 { Err(AppError::NotFound("Link not found")) } else { Ok(StatusCode::NO_CONTENT) }
}

/// DELETE /me/links/{id}: disconnect. Stored tokens go with the row immediately.
/// Verified stats from that platform are removed too, so ladders stay honest.
pub async fn delete_link(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let mut tx = state.db.begin().await?;
    let platform: Option<(String,)> =
        sqlx::query_as("DELETE FROM platform_accounts WHERE id = $1 AND user_id = $2 RETURNING platform")
            .bind(id)
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((platform,)) = platform else { return Err(AppError::NotFound("Link not found")) };
    sqlx::query("DELETE FROM platform_game_stats WHERE user_id = $1 AND platform = $2")
        .bind(user.id)
        .bind(&platform)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM play_sessions WHERE user_id = $1 AND platform = $2")
        .bind(user.id)
        .bind(&platform)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM trophy_gains WHERE user_id = $1 AND platform = $2")
        .bind(user.id)
        .bind(&platform)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Details go to the server log; the player gets a message without technical addresses in it.
fn sync_failed(e: anyhow::Error) -> AppError {
    tracing::warn!("manual sync failed: {e:#}");
    AppError::bad("SYNC_FAILED", "Couldn't reach that platform right now. Try again later.")
}

/// POST /me/links/{id}/sync: "Sync now" (at most every 5 minutes).
pub async fn sync_now(State(state): State<AppState>, user: CurrentUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let row: Option<(String, bool)> = sqlx::query_as(
        "SELECT platform, (last_synced_at IS NOT NULL AND last_synced_at > now() - interval '5 minutes')
         FROM platform_accounts WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?;
    let Some((platform, too_soon)) = row else { return Err(AppError::NotFound("Link not found")) };
    if too_soon {
        return Err(AppError::bad("SLOW_DOWN", "Synced less than 5 minutes ago"));
    }
    match (platform.as_str(), &state.config.steam_api_key) {
        ("steam", Some(key)) => {
            steam::sync_account(&state.db, key, id).await.map_err(sync_failed)?;
            Ok(StatusCode::NO_CONTENT)
        }
        ("steam", None) => Err(AppError::bad("NOT_CONFIGURED", "Steam syncing needs STEAM_API_KEY on the server")),
        ("psn", _) => {
            crate::psn::sync_account(&state.db, state.config.token_encryption_key.as_ref(), state.config.psn_service_npsso.as_deref(), id)
                .await
                .map_err(sync_failed)?;
            Ok(StatusCode::NO_CONTENT)
        }
        ("xbox", _) => {
            let key = state.config.openxbl_api_key.as_deref().ok_or(AppError::bad("NOT_CONFIGURED", "Xbox syncing isn't switched on yet"))?;
            crate::xbox::sync_account(&state.db, key, id).await.map_err(sync_failed)?;
            Ok(StatusCode::NO_CONTENT)
        }
        _ => Err(AppError::bad("NOT_SUPPORTED", "Syncing this platform is coming soon")),
    }
}
