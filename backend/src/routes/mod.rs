//! All API routes, mounted under `/api/v1`.

mod accounts;
mod activity;
mod blocks;
pub mod roles;
mod communities;
mod email_auth;
pub use email_auth::send_verification;
mod games;
mod head2head;
pub mod ladders;
mod links;
mod lists;
mod logs;
mod messages;
mod platforms;
mod moderation;
pub mod notifications;
pub mod posts;
mod profiles;
mod suggestions;
mod top4;
pub mod uploads;
pub use uploads::cleanup_loop as uploads_cleanup;

use axum::{
    http::{header, HeaderValue, Method},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;

use crate::{limits, AppState};

pub use accounts::cleanup_loop;
#[cfg(test)]
pub use accounts::erase_deleted_accounts;

pub fn router(state: AppState) -> Router {
    // Let the website (another origin in development) call the API with cookies.
    let cors = CorsLayer::new()
        .allow_origin(state.config.web_origin.parse::<HeaderValue>().expect("WEB_ORIGIN must be a valid origin"))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(true);

    // Sign-in endpoints get a stricter limit per network address.
    let auth = Router::new()
        .route("/auth/register", post(accounts::register))
        .route("/auth/login", post(accounts::login))
        .route("/auth/verify-email", post(email_auth::verify))
        .route("/auth/resend-verification", post(email_auth::resend))
        .route("/auth/forgot-password", post(email_auth::forgot))
        .route("/auth/reset-password", post(email_auth::reset))
        .route_layer(middleware::from_fn_with_state(state.clone(), limits::limit_auth));

    let api = Router::new()
        .merge(auth)
        .route("/health", get(health))
        // Accounts
        .route("/auth/logout", post(accounts::logout))
        // Pictures
        .route("/uploads", post(uploads::upload).layer(axum::extract::DefaultBodyLimit::max(61 * 1024 * 1024)))
        .route("/me/avatar", axum::routing::put(uploads::set_avatar))
        .route("/me/banner", axum::routing::put(uploads::set_banner))
        .route("/me/top4/{position}/poster", axum::routing::put(uploads::set_poster))
        .route("/me", get(accounts::me).patch(profiles::update_me).delete(accounts::request_deletion))
        .route("/me/onboarding/complete", post(profiles::complete_onboarding))
        // Profiles and follows
        .route("/users/search", get(profiles::search_users))
        .route("/communities/popular", get(communities::popular))
        .route("/users/{username}", get(profiles::get_profile))
        .route("/users/{username}/follow", post(profiles::follow).delete(profiles::unfollow))
        .route("/users/{username}/block", post(blocks::block).delete(blocks::unblock))
        .route("/me/blocks", get(blocks::mine))
        .route("/me/suggestions", get(suggestions::mine))
        .route("/me/roles", get(roles::mine).put(roles::set))
        .route("/users/{username}/followers", get(profiles::followers))
        .route("/users/{username}/following", get(profiles::following))
        // Communities
        .route("/me/communities", get(communities::my_communities))
        .route("/communities/{slug}/membership", post(communities::join).delete(communities::leave))
        .route("/communities/{slug}", get(posts::get_community))
        .route("/communities/{slug}/posts", get(posts::community_posts))
        .route("/communities/{slug}/chat", get(posts::chat_history).post(posts::send_chat))
        .route("/communities/{slug}/chat/ws", get(posts::chat_socket))
        // Posts and the feed
        .route("/feed", get(posts::feed))
        .route("/activity", get(activity::activity))
        .route("/posts", post(posts::create_post))
        .route("/posts/{id}", get(posts::get_post).delete(posts::delete_post))
        .route("/posts/{id}/like", post(posts::like).delete(posts::unlike))
        .route("/posts/{id}/comments", get(posts::comments).post(posts::add_comment))
        .route("/users/{username}/posts", get(posts::user_posts))
        // Linked accounts
        .route("/me/links", get(links::my_links))
        .route("/me/links/{id}", axum::routing::patch(links::update_link).delete(links::delete_link))
        .route("/me/links/{id}/sync", post(links::sync_now))
        .route("/links/available", get(platforms::available))
        .route("/links/psn/signin", post(platforms::psn_signin))
        .route("/links/{platform}/code", post(platforms::start_code))
        .route("/links/{platform}/verify", post(platforms::verify_code))
        .route("/me/competitive", post(platforms::add_competitive))
        .route("/me/competitive/{game}", axum::routing::delete(platforms::remove_competitive))
        .route("/users/{username}/competitive", get(platforms::user_competitive))
        .route("/users/{username}/head-2-head", get(head2head::overall))
        .route("/users/{username}/head-2-head/{slug}", get(head2head::on_game))
        .route("/links/steam/start", get(links::steam_start))
        .route("/links/steam/callback", get(links::steam_callback))
        // Notifications and direct messages
        .route("/notifications", get(notifications::list))
        .route("/notifications/read", post(notifications::mark_read))
        .route("/me/unread", get(notifications::unread))
        .route("/conversations", get(messages::list).post(messages::start))
        .route("/conversations/{id}/messages", get(messages::messages).post(messages::send))
        .route("/conversations/{id}/read", post(messages::mark_read))
        // Moderation
        .route("/communities/{slug}/mod-application", post(moderation::apply))
        .route("/me/mod-applications", get(moderation::my_applications))
        .route("/me/mod-applications/{id}", axum::routing::delete(moderation::withdraw))
        .route("/me/moderating", get(moderation::moderating))
        .route("/reports", post(moderation::report))
        .route("/moderation/reports", get(moderation::reports))
        .route("/moderation/reports/{id}/resolve", post(moderation::resolve))
        .route("/communities/{slug}/bans", get(moderation::bans).post(moderation::ban))
        .route("/communities/{slug}/bans/{username}", axum::routing::delete(moderation::unban))
        .route("/comments/{id}", axum::routing::delete(moderation::delete_comment))
        .route("/chat/{id}", axum::routing::delete(moderation::delete_chat))
        .route("/admin/mod-applications", get(moderation::review_list))
        .route("/admin/mod-applications/{id}/decide", post(moderation::decide))
        .route("/admin/moderators", get(moderation::moderators))
        .route("/admin/bans", get(moderation::site_bans))
        .route("/admin/communities/{slug}/moderators/{username}", axum::routing::delete(moderation::remove_moderator))
        .route("/admin/users/{username}/ban", post(moderation::admin_ban).delete(moderation::admin_unban))
        // Ladders
        .route("/ladders/{slug}", get(ladders::get_ladder))
        // Games and Top 4
        .route("/games/search", get(games::search))
        .route("/games/{slug}", get(games::get_game))
        .route("/games/{slug}/players", get(lists::players))
        // Lists
        .route("/games/{slug}/lists", get(lists::with_game))
        .route("/games/{slug}/my-lists", get(lists::mine_for_game))
        .route("/users/{username}/lists", get(lists::by_user))
        .route("/lists", post(lists::create))
        .route("/lists/{id}", get(lists::get).put(lists::update).delete(lists::delete))
        .route("/lists/{id}/games/{slug}", post(lists::add_game).delete(lists::remove_game))
        .route("/lists/{id}/like", post(lists::like).delete(lists::unlike))
        // Game logs and reviews
        .route("/games/{slug}/logs", post(logs::create))
        .route("/games/{slug}/reviews", get(logs::game_reviews))
        .route("/logs/{id}", axum::routing::patch(logs::update).delete(logs::delete))
        .route("/logs/{id}/like", post(logs::like).delete(logs::unlike))
        .route("/users/{username}/logs", get(logs::diary))
        .route("/me/top4", get(top4::get_top4).put(top4::put_top4));

    // Without R2, uploaded pictures are served from the local folder at /media.
    let media = tower_http::services::ServeDir::new(&state.config.upload_dir);
    Router::new().nest("/api/v1", api).nest_service("/media", media)
        .layer(middleware::from_fn_with_state(state.clone(), limits::same_site_only))
        .layer(cors).with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
