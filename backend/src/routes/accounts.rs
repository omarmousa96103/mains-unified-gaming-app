//! Register, log in, log out and `GET /me`.

use axum::{extract::State, http::HeaderMap, http::header::USER_AGENT, Json};
use axum_extra::extract::cookie::CookieJar;
use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    auth::{self, CurrentUser, SESSION_COOKIE},
    error::{AppError, AppResult},
    AppState,
};

const MIN_AGE: i32 = 13;

// Dates travel as "YYYY-MM-DD" strings in JSON.
time::serde::format_description!(ymd, Date, "[year]-[month]-[day]");

#[derive(Deserialize)]
pub struct RegisterBody {
    pub email: String,
    pub password: String,
    pub username: String,
    pub display_name: Option<String>,
    /// "YYYY-MM-DD"
    #[serde(with = "ymd")]
    pub birth_date: Date,
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub email: String,
    pub password: String,
}

/// What `GET /me` returns. This is the signed-in user's own view, so it can include private fields.
#[derive(Serialize, sqlx::FromRow)]
pub struct Me {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub email: String,
    pub avatar_url: Option<String>,
    pub bio: String,
    pub pronouns: Option<String>,
    pub dm_privacy: String,
    pub activity_visibility: String,
    pub theme: String,
    /// The skin in use: 'default', 'cobalt' or 'jade'. Falls back to 'default' when Premium ends.
    pub skin: String,
    pub is_premium: bool,
    pub is_admin: bool,
    /// Moderates at least one community (shows the Moderation page).
    pub moderates: bool,
    pub notify_daily_rank: bool,
    pub notify_friend_online: bool,
    pub is_minor: bool,
    pub email_verified: bool,
    pub onboarding_completed: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers.get(USER_AGENT).and_then(|v| v.to_str().ok()).map(|s| s.chars().take(200).collect())
}

fn age_on(birth: Date, today: Date) -> i32 {
    let mut age = today.year() - birth.year();
    if (today.month() as u8, today.day()) < (birth.month() as u8, birth.day()) {
        age -= 1;
    }
    age
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<RegisterBody>,
) -> AppResult<(CookieJar, Json<Me>)> {
    let email = body.email.trim().to_lowercase();
    let username = body.username.trim().to_lowercase();

    if !email.contains('@') || email.len() > 254 {
        return Err(AppError::bad("INVALID_EMAIL", "Enter a valid email address"));
    }
    if body.display_name.as_deref().is_some_and(|d| d.trim().chars().count() > 40) {
        return Err(AppError::bad("INVALID_DISPLAY_NAME", "Display names are 1–40 characters"));
    }
    let username_ok = (3..=20).contains(&username.len())
        && username.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !username_ok {
        return Err(AppError::bad(
            "INVALID_USERNAME",
            "Usernames are 3–20 characters: letters, numbers and underscores",
        ));
    }
    let today = OffsetDateTime::now_utc().date();
    let age = age_on(body.birth_date, today);
    if age < MIN_AGE {
        return Err(AppError::bad("TOO_YOUNG", "You must be at least 13 to use Mains"));
    }
    // Players under 18 start with the safer settings: DMs and activity for friends only.
    let (dm_privacy, activity_visibility) = if age < 18 { ("friends", "friends") } else { ("people_i_follow", "followers") };

    let password_hash = auth::new_password(body.password).await?;
    let display_name = body.display_name.filter(|d| !d.trim().is_empty()).unwrap_or_else(|| username.clone());

    let inserted: Result<(Uuid,), sqlx::Error> = sqlx::query_as(
        "INSERT INTO users (username, display_name, email, password_hash, birth_date, dm_privacy, activity_visibility)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(&username)
    .bind(display_name.trim())
    .bind(&email)
    .bind(&password_hash)
    .bind(body.birth_date)
    .bind(dm_privacy)
    .bind(activity_visibility)
    .fetch_one(&state.db)
    .await;

    let (user_id,) = match inserted {
        Ok(row) => row,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            return Err(if db.constraint() == Some("users_username_key") {
                AppError::conflict("USERNAME_TAKEN", "That username is taken")
            } else {
                AppError::conflict("EMAIL_TAKEN", "An account with that email already exists")
            });
        }
        Err(e) => return Err(e.into()),
    };

    crate::routes::send_verification(&state, user_id).await?;

    let cookie = auth::create_session(&state, user_id, user_agent(&headers)).await?;
    let me = load_me(&state, user_id).await?;
    Ok((jar.add(cookie), Json(me)))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<LoginBody>,
) -> AppResult<(CookieJar, Json<Me>)> {
    let email = body.email.trim().to_lowercase();

    // Slow down password guessing: at most 10 wrong tries per email per 15 minutes.
    let (fails,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM login_failures WHERE email = $1 AND created_at > now() - interval '15 minutes'",
    )
    .bind(&email)
    .fetch_one(&state.db)
    .await?;
    if fails >= 10 {
        return Err(AppError::bad("TOO_MANY_ATTEMPTS", "Too many wrong tries. Wait 15 minutes and try again."));
    }

    let row: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "SELECT id, password_hash, banned_at IS NOT NULL FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;

    // Same message whether the email or the password is wrong, so attackers can't tell which.
    let wrong = || AppError::bad("WRONG_CREDENTIALS", "Wrong email or password");
    let ok = auth::check_password(body.password, row.as_ref().and_then(|r| r.1.clone())).await;
    if !ok {
        sqlx::query("INSERT INTO login_failures (email) VALUES ($1)").bind(&email).execute(&state.db).await?;
        return Err(wrong());
    }
    let (user_id, _, banned) = row.expect("checked above");
    // Only say "suspended" after the right password, so this can't be used to probe accounts.
    if banned {
        return Err(AppError::Forbidden("This account is suspended for breaking the rules"));
    }
    sqlx::query("DELETE FROM login_failures WHERE email = $1").bind(&email).execute(&state.db).await?;

    // Logging in during the 30-day deletion window cancels the deletion.
    sqlx::query("UPDATE users SET deletion_requested_at = NULL WHERE id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await?;

    let cookie = auth::create_session(&state, user_id, user_agent(&headers)).await?;
    let me = load_me(&state, user_id).await?;
    Ok((jar.add(cookie), Json(me)))
}

pub async fn logout(State(state): State<AppState>, jar: CookieJar) -> AppResult<CookieJar> {
    if let Some(c) = jar.get(SESSION_COOKIE) {
        auth::delete_session(&state, c.value()).await?;
    }
    // Overwrite the cookie with an expired one so the browser drops it.
    let expired = auth::session_cookie(String::new(), state.config.cookie_secure, Duration::ZERO);
    Ok(jar.add(expired))
}

pub async fn me(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Me>> {
    Ok(Json(load_me(&state, user.id).await?))
}

async fn load_me(state: &AppState, user_id: Uuid) -> AppResult<Me> {
    let me = sqlx::query_as::<_, Me>(
        "SELECT id, username, display_name, email, avatar_url, bio, pronouns,
                dm_privacy, activity_visibility, theme,
                CASE WHEN is_premium(id) THEN skin ELSE 'default' END AS skin,
                is_premium(id) AS is_premium, is_admin,
                EXISTS (SELECT 1 FROM community_members m WHERE m.user_id = users.id AND m.role IN ('moderator', 'admin')) AS moderates, notify_daily_rank, notify_friend_online,
                (birth_date > (current_date - interval '18 years')) AS is_minor,
                (email_verified_at IS NOT NULL) AS email_verified,
                (onboarding_completed_at IS NOT NULL) AS onboarding_completed,
                created_at
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("User not found"))?;
    Ok(me)
}

#[cfg(test)]
mod tests {
    use super::age_on;
    use time::macros::date;

    #[test]
    fn age_counts_birthdays_correctly() {
        assert_eq!(age_on(date!(2013 - 12 - 25), date!(2026 - 12 - 25)), 13);
        assert_eq!(age_on(date!(2013 - 12 - 26), date!(2026 - 12 - 25)), 12);
        assert_eq!(age_on(date!(2008 - 02 - 29), date!(2026 - 02 - 28)), 17);
    }
}

#[derive(Deserialize)]
pub struct DeleteBody {
    pub password: String,
}

/// DELETE /me: asks to delete the account. Signs out everywhere and hides the profile.
/// Everything is erased after 30 days; logging in again before then cancels it.
pub async fn request_deletion(
    State(state): State<AppState>,
    user: crate::auth::CurrentUser,
    jar: CookieJar,
    Json(body): Json<DeleteBody>,
) -> AppResult<CookieJar> {
    let (hash,): (Option<String>,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if !auth::check_password(body.password, hash).await {
        return Err(AppError::bad("WRONG_CREDENTIALS", "Wrong password"));
    }
    sqlx::query("UPDATE users SET deletion_requested_at = now() WHERE id = $1").bind(user.id).execute(&state.db).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(user.id).execute(&state.db).await?;
    let expired = auth::session_cookie(String::new(), state.config.cookie_secure, Duration::ZERO);
    Ok(jar.add(expired))
}

/// Erases accounts whose 30 days are up, including their uploaded files.
pub async fn erase_deleted_accounts(state: &AppState) -> Result<u64, sqlx::Error> {
    let due: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE deletion_requested_at < now() - interval '30 days' LIMIT 200")
        .fetch_all(&state.db)
        .await?;
    let mut gone = 0;
    for (user,) in due {
        let files: Vec<(String,)> = sqlx::query_as("SELECT storage_key FROM uploads WHERE user_id = $1").bind(user).fetch_all(&state.db).await?;
        let mut all_deleted = true;
        for (key,) in files {
            if let Err(e) = state.storage.delete(&key).await {
                tracing::warn!("couldn't delete {key}: {e}");
                all_deleted = false; // keep the account row and try again next hour
            }
        }
        if all_deleted {
            // Communities they were in lose a member.
            sqlx::query("UPDATE communities SET member_count = GREATEST(member_count - 1, 0) WHERE id IN (SELECT community_id FROM community_members WHERE user_id = $1)")
                .bind(user).execute(&state.db).await?;
            gone += sqlx::query("DELETE FROM users WHERE id = $1").bind(user).execute(&state.db).await?.rows_affected();
        }
    }
    Ok(gone)
}

/// Runs every hour: erases accounts 30 days after deletion was asked for, expired sessions,
/// and old failed-login records.
pub async fn cleanup_loop(state: AppState) {
    let db = state.db.clone();
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let r = async {
            let gone = erase_deleted_accounts(&state).await?;
            sqlx::query("DELETE FROM sessions WHERE expires_at < now()").execute(&db).await?;
            sqlx::query("DELETE FROM login_failures WHERE created_at < now() - interval '1 day'").execute(&db).await?;
            sqlx::query("DELETE FROM notifications WHERE created_at < now() - interval '90 days'").execute(&db).await?;
            Ok::<u64, sqlx::Error>(gone)
        }.await;
        match r {
            Ok(n) if n > 0 => tracing::info!("erased {n} deleted accounts"),
            Ok(_) => {}
            Err(e) => tracing::warn!("cleanup failed: {e}"),
        }
    }
}
