//! Roles players pick for their profile: "Healer", "Middle East", "18+"...
//!
//! Safety: there is deliberately no public "under 18" role. A label like that would let anyone in a
//! chat find the children. "18+" can be picked only when the birth date agrees, players under 18
//! aren't offered it, and only the player and the admin see the under-18 mark (see profiles.rs).

use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    AppState,
};

pub const ADULT: &str = "adult";

/// (id, title, how many can be picked, [(role id, label)])
type Group = (&'static str, &'static str, usize, &'static [(&'static str, &'static str)]);

/// Shown on profiles in this order. Ids are saved in the database: labels may change, ids may not.
const GROUPS: &[Group] = &[
    ("gender", "Gender", 1, &[("male", "Male"), ("female", "Female"), ("nonbinary", "Nonbinary")]),
    ("age", "Age", 1, &[(ADULT, "18+")]),
    ("server", "Servers you main", 3, &[
        ("eu_west", "EU West"), ("eu_east", "EU East"), ("middle_east", "Middle East"), ("na_east", "NA East"), ("na_west", "NA West"),
        ("south_america", "South America"), ("africa", "Africa"), ("asia", "Asia"), ("oceania", "Oceania"),
    ]),
    ("plays_on", "Plays on", 5, &[("on_playstation", "PlayStation"), ("on_xbox", "Xbox"), ("on_pc", "PC"), ("on_switch", "Switch"), ("on_mobile", "Mobile")]),
    ("position", "In a team", 3, &[("tank", "Tank"), ("healer", "Healer"), ("damage", "Damage"), ("support", "Support"), ("sniper", "Sniper"), ("shot_caller", "Shot caller")]),
    ("style", "Play style", 3, &[
        ("casual", "Casual"), ("competitive", "Competitive"), ("completionist", "Completionist"), ("trophy_hunter", "Trophy hunter"),
        ("story_first", "Story first"), ("speedrunner", "Speedrunner"),
    ]),
    ("squad", "Playing together", 3, &[("needs_squad", "Looking for a squad"), ("solo", "Plays solo"), ("mic_on", "Mic on"), ("no_mic", "No mic"), ("night_owl", "Night owl"), ("weekends", "Weekends")]),
];

#[derive(Serialize)]
pub struct Role {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Serialize)]
pub struct RoleGroup {
    id: &'static str,
    title: &'static str,
    max: usize,
    options: Vec<Role>,
}

#[derive(Serialize)]
pub struct MyRoles {
    groups: Vec<RoleGroup>,
    picked: Vec<Role>,
}

async fn is_adult(db: &PgPool, user: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT birth_date <= (current_date - interval '18 years') FROM users WHERE id = $1").bind(user).fetch_one(db).await
}

/// The roles a player picked, in the order of the list above.
pub async fn picked(db: &PgPool, user: Uuid) -> Result<Vec<Role>, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT role FROM user_roles WHERE user_id = $1").bind(user).fetch_all(db).await?;
    Ok(GROUPS.iter().flat_map(|g| g.3).filter(|(id, _)| ids.iter().any(|x| x == id)).map(|&(id, label)| Role { id, label }).collect())
}

/// GET /me/roles: everything there is to pick, and what you picked.
pub async fn mine(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<MyRoles>> {
    let adult = is_adult(&state.db, user.id).await?;
    let groups = GROUPS
        .iter()
        .filter(|g| adult || g.0 != "age")
        .map(|&(id, title, max, options)| RoleGroup { id, title, max, options: options.iter().map(|&(id, label)| Role { id, label }).collect() })
        .collect();
    Ok(Json(MyRoles { groups, picked: picked(&state.db, user.id).await? }))
}

#[derive(Deserialize)]
pub struct PickRoles {
    roles: Vec<String>,
}

/// PUT /me/roles: replaces the whole selection.
pub async fn set(State(state): State<AppState>, user: CurrentUser, Json(body): Json<PickRoles>) -> AppResult<StatusCode> {
    let mut roles = body.roles;
    roles.sort();
    roles.dedup();
    if let Some(unknown) = roles.iter().find(|r| !GROUPS.iter().any(|g| g.3.iter().any(|(id, _)| id == r))) {
        tracing::debug!("unknown role {unknown}");
        return Err(AppError::bad("UNKNOWN_ROLE", "That role doesn't exist"));
    }
    for (_, title, max, options) in GROUPS {
        if options.iter().filter(|(id, _)| roles.iter().any(|r| r == id)).count() > *max {
            return Err(AppError::bad("TOO_MANY_ROLES", format!("{title}: pick up to {max}")));
        }
    }
    if roles.iter().any(|r| r == ADULT) && !is_adult(&state.db, user.id).await? {
        return Err(AppError::bad("NOT_ADULT", "Your birth date says you're under 18"));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1").bind(user.id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO user_roles (user_id, role) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING").bind(user.id).bind(&roles).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
