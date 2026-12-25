//! Protection for the public edges of the API: a per-address limit on sign-in endpoints, a check
//! that changes only come from our own website, and safe response headers.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderMap, HeaderValue, Method},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{error::AppError, AppState};

const WINDOW: Duration = Duration::from_secs(300);
/// Sign-ups, log-ins, resets... per address per 5 minutes. High enough for a shared home or school network.
const MAX_PER_WINDOW: u32 = 40;

#[derive(Default)]
pub struct AuthLimiter(Mutex<HashMap<IpAddr, (Instant, u32)>>);

impl AuthLimiter {
    pub fn allow(&self, ip: IpAddr, now: Instant) -> bool {
        let mut map = self.0.lock().expect("limiter lock");
        if map.len() > 10_000 {
            map.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
        }
        let e = map.entry(ip).or_insert((now, 0));
        if now.duration_since(e.0) >= WINDOW {
            *e = (now, 0);
        }
        e.1 += 1;
        e.1 <= MAX_PER_WINDOW
    }
}

/// The visitor's address. The X-Forwarded-For header can be faked, so it's only believed when
/// TRUST_PROXY=true (the API is behind Caddy), and then only its last entry, which Caddy wrote.
fn client_ip(headers: &HeaderMap, peer: Option<IpAddr>, trust_proxy: bool) -> Option<IpAddr> {
    if trust_proxy {
        if let Some(ip) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).and_then(|v| v.trim().parse().ok()) {
            return Some(ip);
        }
    }
    peer
}

pub async fn limit_auth(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
    if let Some(ip) = client_ip(req.headers(), peer, state.config.trust_proxy) {
        if !state.limiter.allow(ip, Instant::now()) {
            return AppError::bad("TOO_MANY_ATTEMPTS", "Too many tries from your network. Wait 5 minutes and try again.").into_response();
        }
    }
    next.run(req).await
}

/// Browsers always say which site a change comes from. Refuse other sites, so a malicious page
/// can't act as a signed-in player (cross-site request forgery).
pub async fn same_site_only(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let changes = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let foreign = req.headers().get(header::ORIGIN).is_some_and(|o| o.as_bytes() != state.config.web_origin.as_bytes());
    if changes && foreign {
        return AppError::Forbidden("This request came from another site").into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    // Files and JSON only: nothing served by the API may run scripts.
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; media-src 'self'; img-src 'self'; frame-ancestors 'none'"));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_and_forgets() {
        let l = AuthLimiter::default();
        let ip: IpAddr = "203.0.113.5".parse().unwrap();
        let t = Instant::now();
        assert!((0..MAX_PER_WINDOW).all(|_| l.allow(ip, t)));
        assert!(!l.allow(ip, t));
        assert!(l.allow("203.0.113.6".parse().unwrap(), t));
        assert!(l.allow(ip, t + WINDOW));
    }

    #[test]
    fn forwarded_address_needs_trust() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "1.1.1.1, 203.0.113.9".parse().unwrap());
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        assert_eq!(client_ip(&h, Some(peer), false), Some(peer));
        assert_eq!(client_ip(&h, Some(peer), true), Some("203.0.113.9".parse().unwrap()));
    }
}
