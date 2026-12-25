//! All API routes, mounted under `/api/v1`.

mod accounts;
mod communities;
mod games;
mod profiles;
mod top4;

use axum::{
    http::{header, HeaderValue, Method},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;

use crate::AppState;

pub fn router(state: AppState) -> Router {
    // Let the website (another origin in development) call the API with cookies.
    let cors = CorsLayer::new()
        .allow_origin(state.config.web_origin.parse::<HeaderValue>().expect("WEB_ORIGIN must be a valid origin"))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(true);

    let api = Router::new()
        .route("/health", get(health))
        // Accounts
        .route("/auth/register", post(accounts::register))
        .route("/auth/login", post(accounts::login))
        .route("/auth/logout", post(accounts::logout))
        .route("/me", get(accounts::me).patch(profiles::update_me))
        .route("/me/onboarding/complete", post(profiles::complete_onboarding))
        // Profiles and follows
        .route("/users/{username}", get(profiles::get_profile))
        .route("/users/{username}/follow", post(profiles::follow).delete(profiles::unfollow))
        .route("/users/{username}/followers", get(profiles::followers))
        .route("/users/{username}/following", get(profiles::following))
        // Communities
        .route("/me/communities", get(communities::my_communities))
        .route("/communities/{slug}/membership", post(communities::join).delete(communities::leave))
        // Games and Top 4
        .route("/games/search", get(games::search))
        .route("/games/{slug}", get(games::get_game))
        .route("/me/top4", get(top4::get_top4).put(top4::put_top4));

    Router::new().nest("/api/v1", api).layer(cors).with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
