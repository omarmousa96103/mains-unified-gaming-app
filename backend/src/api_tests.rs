//! Tests of the whole API: real requests, real Postgres. Every test gets its own empty database
//! (made by sqlx from `migrations/`), so they need DATABASE_URL and a role that may create databases.

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::{config::Config, mailer::Mailer, platform_stats, presence, routes, storage::Storage, AppState};

const SITE: &str = "http://localhost:3000";

struct App {
    router: Router,
    state: AppState,
    db: PgPool,
}

struct Player {
    name: String,
    cookie: String,
}

fn test_config() -> Config {
    Config {
        database_url: String::new(),
        bind_addr: String::new(),
        web_origin: SITE.into(),
        cookie_secure: false,
        cookie_same_site_none: false,
        public_api_url: "http://localhost:8080".into(),
        trust_proxy: true,
        rawg_api_key: None,
        rawg_api_url: String::new(),
        wikidata_url: None,
        igdb_client_id: None,
        igdb_client_secret: None,
        steam_api_key: None,
        r2: None,
        upload_dir: String::new(),
        resend_api_key: None,
        email_from: "Mains <test@example.com>".into(),
        token_encryption_key: None,
        psn_service_npsso: None,
        openxbl_api_key: None,
        faceit_api_key: None,
        fortnite_api_key: None,
        apex_api_key: None,
    }
}

impl App {
    async fn new(db: PgPool) -> Self {
        let dir = std::env::temp_dir().join(format!("mains-test-{}", Uuid::new_v4()));
        let config = Config { upload_dir: dir.to_string_lossy().into(), ..test_config() };
        sqlx::raw_sql(include_str!("../seeds/dev_games.sql")).execute(&db).await.expect("sample games");
        let state = AppState {
            db: db.clone(),
            storage: std::sync::Arc::new(Storage::from_config(&config)),
            mailer: std::sync::Arc::new(Mailer::new(None, config.email_from.clone())),
            config: std::sync::Arc::new(config),
            chat: Default::default(),
            limiter: Default::default(),
            filling: Default::default(),
        };
        App { router: routes::router(state.clone()), state, db }
    }

    async fn send(&self, req: Request<Body>) -> (StatusCode, Value, Option<String>) {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let cookie = res.headers().get(header::SET_COOKIE).map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null), cookie)
    }

    async fn call(&self, who: Option<&Player>, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(format!("/api/v1{path}")).header(header::ORIGIN, SITE);
        if let Some(p) = who {
            req = req.header(header::COOKIE, &p.cookie);
        }
        let body = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
        let (s, v, _) = self.send(req.header(header::CONTENT_TYPE, "application/json").body(body).unwrap()).await;
        (s, v)
    }
    async fn get(&self, who: &Player, path: &str) -> Value {
        let (s, v) = self.call(Some(who), "GET", path, Value::Null).await;
        assert!(s.is_success(), "GET {path}: {s} {v}");
        v
    }
    /// A change that must work.
    async fn ok(&self, who: &Player, method: &str, path: &str, body: Value) -> Value {
        let (s, v) = self.call(Some(who), method, path, body).await;
        assert!(s.is_success(), "{method} {path}: {s} {v}");
        v
    }
    /// A change that must be refused. Returns the error code.
    async fn no(&self, who: &Player, method: &str, path: &str, body: Value) -> String {
        let (s, v) = self.call(Some(who), method, path, body).await;
        assert!(s.is_client_error(), "{method} {path} should be refused, got {s} {v}");
        v["error"]["code"].as_str().unwrap_or_default().to_string()
    }

    async fn player(&self, name: &str) -> Player {
        self.player_born(name, "1995-05-05").await
    }
    async fn player_born(&self, name: &str, birth: &str) -> Player {
        let body = json!({"email": format!("{name}@example.com"), "password": "correct horse", "username": name, "display_name": name, "birth_date": birth});
        let req = Request::post("/api/v1/auth/register").header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap();
        let (s, v, cookie) = self.send(req).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        Player { name: name.into(), cookie: cookie.unwrap() }
    }
    async fn admin(&self, name: &str) -> Player {
        let p = self.player(name).await;
        self.sql(&format!("UPDATE users SET is_admin = true WHERE username = '{name}'")).await;
        p
    }
    async fn friends(&self, a: &Player, b: &Player) {
        self.ok(a, "POST", &format!("/users/{}/follow", b.name), Value::Null).await;
        self.ok(b, "POST", &format!("/users/{}/follow", a.name), Value::Null).await;
    }
    async fn join(&self, p: &Player) {
        self.ok(p, "POST", "/communities/elden-ring/membership", Value::Null).await;
    }
    async fn post(&self, p: &Player, body: Value) -> String {
        self.ok(p, "POST", "/posts", body).await["id"].as_str().unwrap().to_string()
    }
    async fn sql(&self, q: &str) {
        sqlx::raw_sql(q).execute(&self.db).await.unwrap();
    }
    async fn id(&self, q: &str) -> Uuid {
        sqlx::query_scalar(q).fetch_one(&self.db).await.unwrap()
    }
    async fn count(&self, q: &str) -> i64 {
        sqlx::query_scalar(q).fetch_one(&self.db).await.unwrap()
    }
    async fn upload(&self, p: &Player, purpose: &str, file: &[u8]) -> (StatusCode, Value) {
        let mut body = format!("--X\r\nContent-Disposition: form-data; name=\"purpose\"\r\n\r\n{purpose}\r\n--X\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\n\r\n").into_bytes();
        body.extend_from_slice(file);
        body.extend_from_slice(b"\r\n--X--\r\n");
        let req = Request::post("/api/v1/uploads").header(header::COOKIE, &p.cookie).header(header::CONTENT_TYPE, "multipart/form-data; boundary=X").body(Body::from(body)).unwrap();
        let (s, v, _) = self.send(req).await;
        (s, v)
    }
    async fn kinds(&self, p: &Player) -> Vec<String> {
        self.get(p, "/notifications").await.as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap().to_string()).collect()
    }
}

fn picture() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(640, 480, image::Rgb([200, 80, 40])).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

// ---------- Accounts ----------

#[sqlx::test]
async fn signing_up_and_in(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    assert_eq!(app.get(&sam, "/me").await["username"], "sam");
    let child = json!({"email":"kid@example.com","password":"correct horse","username":"kid","birth_date":"2020-01-01"});
    let (_, v) = app.call(None, "POST", "/auth/register", child).await;
    assert_eq!(v["error"]["code"], "TOO_YOUNG");

    let login = |pw: &str| json!({"email":"sam@example.com","password":pw});
    for _ in 0..10 {
        assert_eq!(app.call(None, "POST", "/auth/login", login("wrong")).await.1["error"]["code"], "WRONG_CREDENTIALS");
    }
    assert_eq!(app.call(None, "POST", "/auth/login", login("correct horse")).await.1["error"]["code"], "TOO_MANY_ATTEMPTS");
    // An unknown email gets the same answer as a wrong password.
    assert_eq!(app.call(None, "POST", "/auth/login", json!({"email":"x@example.com","password":"y"})).await.1["error"]["code"], "WRONG_CREDENTIALS");

    app.ok(&sam, "POST", "/auth/logout", Value::Null).await;
    assert_eq!(app.call(Some(&sam), "GET", "/me", Value::Null).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn password_reset_works_once_and_signs_out(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    // Hash of "token".
    app.sql("INSERT INTO email_tokens (token_hash, user_id, purpose, expires_at) SELECT '3c469e9d6c5875d37a43f353d4f88e61fcf812c66eee3457465a40b0da4153e0', id, 'reset', now() + interval '1 hour' FROM users").await;
    let reset = |pw: &str| json!({"token":"token","password":pw});
    assert_eq!(app.call(None, "POST", "/auth/reset-password", reset("short")).await.1["error"]["code"], "WEAK_PASSWORD");
    assert!(app.call(None, "POST", "/auth/reset-password", reset("brand new one")).await.0.is_success(), "a too-short password must not use up the link");
    assert_eq!(app.call(None, "POST", "/auth/reset-password", reset("another one")).await.1["error"]["code"], "INVALID_LINK");
    assert_eq!(app.call(Some(&sam), "GET", "/me", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert!(app.call(None, "POST", "/auth/login", json!({"email":"sam@example.com","password":"brand new one"})).await.0.is_success());
}

#[sqlx::test]
async fn sign_in_is_limited_per_address_and_other_sites_are_refused(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    let attempt = |n: usize| {
        Request::post("/api/v1/auth/login")
            .header("x-forwarded-for", "6.6.6.6, 203.0.113.7")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"email": format!("guess{n}@example.com"), "password":"x"}).to_string()))
            .unwrap()
    };
    for n in 0..40 {
        assert_eq!(app.send(attempt(n)).await.1["error"]["code"], "WRONG_CREDENTIALS");
    }
    assert_eq!(app.send(attempt(41)).await.1["error"]["code"], "TOO_MANY_ATTEMPTS");

    let evil = Request::post("/api/v1/auth/logout").header(header::ORIGIN, "https://evil.example").header(header::COOKIE, &sam.cookie).body(Body::empty()).unwrap();
    assert_eq!(app.send(evil).await.0, StatusCode::FORBIDDEN);
    app.get(&sam, "/me").await;
}

#[sqlx::test]
async fn deleting_an_account_hides_then_erases_everything(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    app.join(&sam).await;
    let post = app.post(&sam, json!({"community_slug":"elden-ring","body":"bye"})).await;
    let up = app.upload(&sam, "avatar", &picture()).await.1;
    app.ok(&sam, "PUT", "/me/avatar", json!({"upload_id": up["id"]})).await;
    let file = std::path::Path::new(&app.state.config.upload_dir).join(up["url"].as_str().unwrap().split("/media/").nth(1).unwrap());
    assert!(file.exists());

    assert_eq!(app.no(&sam, "DELETE", "/me", json!({"password":"nope"})).await, "WRONG_CREDENTIALS");
    app.ok(&sam, "DELETE", "/me", json!({"password":"correct horse"})).await;
    app.no(&kai, "GET", "/users/sam", Value::Null).await;
    app.no(&kai, "GET", &format!("/posts/{post}"), Value::Null).await;
    assert!(app.get(&kai, "/communities/elden-ring/posts").await["items"].as_array().unwrap().is_empty(), "posts hide right away");

    assert_eq!(routes::erase_deleted_accounts(&app.state).await.unwrap(), 0, "30 days first");
    app.sql("UPDATE users SET deletion_requested_at = now() - interval '31 days' WHERE username = 'sam'").await;
    assert_eq!(routes::erase_deleted_accounts(&app.state).await.unwrap(), 1);
    assert!(!file.exists(), "uploaded files are erased too");
    assert_eq!(app.count("SELECT count(*) FROM posts").await, 0);
}

// ---------- Social ----------

#[sqlx::test]
async fn top_four_joins_communities(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    let games = app.get(&sam, "/games/search?q=&limit=5").await;
    let slot = |i: usize| json!({"position": i + 1, "game_id": games[i]["id"]});
    let r = app.ok(&sam, "PUT", "/me/top4", json!([slot(0), slot(1), slot(2), slot(3)])).await;
    assert_eq!(r["joined_communities"].as_array().unwrap().len(), 4);
    // Dropping a game keeps its community.
    app.ok(&sam, "PUT", "/me/top4", json!([slot(0)])).await;
    assert_eq!(app.get(&sam, "/me/communities").await.as_array().unwrap().len(), 4);
    app.no(&sam, "PUT", "/me/top4", json!([slot(0), {"position": 1, "game_id": games[1]["id"]}])).await;
}

#[sqlx::test]
async fn young_players_only_get_messages_from_friends(db: PgPool) {
    let app = App::new(db).await;
    let year = time::OffsetDateTime::now_utc().year() - 15;
    let (teen, adult) = (app.player_born("teen", &format!("{year}-01-01")).await, app.player("adult").await);
    assert_eq!(app.no(&teen, "PATCH", "/me", json!({"dm_privacy":"everyone"})).await, "MINOR_SAFETY");
    app.ok(&adult, "POST", "/users/teen/follow", Value::Null).await;
    assert_eq!(app.no(&adult, "POST", "/conversations", json!({"username":"teen"})).await, "CANT_MESSAGE");
    app.ok(&teen, "POST", "/users/adult/follow", Value::Null).await;
    let c = app.ok(&adult, "POST", "/conversations", json!({"username":"teen"})).await["id"].as_str().unwrap().to_string();
    app.ok(&adult, "POST", &format!("/conversations/{c}/messages"), json!({"body":"gg"})).await;
    // The rule is checked on every message, not only the first.
    app.ok(&teen, "DELETE", "/users/adult/follow", Value::Null).await;
    assert_eq!(app.no(&adult, "POST", &format!("/conversations/{c}/messages"), json!({"body":"hey"})).await, "CANT_MESSAGE");
    // Nobody else can read it.
    let other = app.player("other").await;
    app.no(&other, "GET", &format!("/conversations/{c}/messages"), Value::Null).await;
    // Date of birth never leaves the server.
    assert!(!app.get(&adult, "/users/teen").await.to_string().contains(&year.to_string()));
}

#[sqlx::test]
async fn blocking_works_both_ways(db: PgPool) {
    let app = App::new(db).await;
    let (sam, troll) = (app.player("sam").await, app.player("troll").await);
    app.friends(&sam, &troll).await;
    app.join(&sam).await;
    app.join(&troll).await;
    let mine = app.post(&sam, json!({"community_slug":"elden-ring","body":"my post"})).await;
    let theirs = app.post(&troll, json!({"community_slug":"elden-ring","body":"troll post"})).await;
    app.ok(&troll, "POST", &format!("/posts/{mine}/comments"), json!({"body":"rude"})).await;
    app.ok(&troll, "POST", "/communities/elden-ring/chat", json!({"body":"rude chat"})).await;
    app.ok(&troll, "POST", "/games/elden-ring/logs", json!({"playthrough":"first","review":"troll review"})).await;
    let c = app.ok(&troll, "POST", "/conversations", json!({"username":"sam"})).await["id"].as_str().unwrap().to_string();
    app.ok(&troll, "POST", &format!("/conversations/{c}/messages"), json!({"body":"hi"})).await;

    assert_eq!(app.no(&sam, "POST", "/users/sam/block", Value::Null).await, "CANT_BLOCK_SELF");
    app.ok(&sam, "POST", "/users/troll/block", Value::Null).await;

    for path in ["/communities/elden-ring/posts", "/communities/elden-ring/chat", "/games/elden-ring/reviews", "/conversations", "/notifications"] {
        let seen = app.get(&sam, path).await.to_string();
        assert!(!seen.contains("troll") && !seen.contains("rude"), "{path} still shows them: {seen}");
    }
    assert!(!app.get(&sam, &format!("/posts/{mine}/comments")).await.to_string().contains("rude"));
    assert_eq!(app.get(&sam, "/me/unread").await["messages"], 0);
    // And the other way round.
    app.no(&troll, "GET", "/users/sam", Value::Null).await;
    app.no(&troll, "GET", &format!("/posts/{mine}"), Value::Null).await;
    app.no(&troll, "POST", &format!("/posts/{mine}/comments"), json!({"body":"again"})).await;
    app.ok(&troll, "POST", &format!("/posts/{mine}/like"), Value::Null).await;
    assert_eq!(app.count("SELECT count(*) FROM post_likes").await, 0);
    assert_eq!(app.no(&troll, "POST", "/users/sam/follow", Value::Null).await, "BLOCKED");
    assert_eq!(app.no(&troll, "POST", &format!("/conversations/{c}/messages"), json!({"body":"hi"})).await, "CANT_MESSAGE");
    assert_eq!(app.count("SELECT count(*) FROM follows").await, 0);

    // A moderator still sees posts by someone who blocked them.
    app.ok(&troll, "POST", "/users/sam/block", Value::Null).await;
    app.ok(&sam, "DELETE", "/users/troll/block", Value::Null).await;
    app.no(&sam, "GET", &format!("/posts/{theirs}"), Value::Null).await;
    app.sql("UPDATE community_members SET role = 'moderator' WHERE user_id = (SELECT id FROM users WHERE username = 'sam')").await;
    app.get(&sam, &format!("/posts/{theirs}")).await;
}

#[sqlx::test]
async fn followers_only_posts_stay_private(db: PgPool) {
    let app = App::new(db).await;
    let (sam, fan, stranger) = (app.player("sam").await, app.player("fan").await, app.player("stranger").await);
    app.ok(&fan, "POST", "/users/sam/follow", Value::Null).await;
    let p = app.post(&sam, json!({"body":"just for followers","visibility":"followers"})).await;
    app.get(&fan, &format!("/posts/{p}")).await;
    app.ok(&fan, "POST", &format!("/posts/{p}/comments"), json!({"body":"nice"})).await;
    app.no(&stranger, "GET", &format!("/posts/{p}"), Value::Null).await;
    app.no(&stranger, "POST", &format!("/posts/{p}/comments"), json!({"body":"hm"})).await;
    assert_eq!(app.get(&stranger, &format!("/posts/{p}/comments")).await, json!([]));

    // Shared in a message, it only shows to people who may see it.
    app.friends(&stranger, &sam).await;
    app.ok(&stranger, "DELETE", "/users/sam/follow", Value::Null).await;
    app.ok(&fan, "PATCH", "/me", json!({"dm_privacy":"everyone"})).await;
    app.ok(&stranger, "PATCH", "/me", json!({"dm_privacy":"everyone"})).await;
    let c = app.ok(&fan, "POST", "/conversations", json!({"username":"stranger"})).await["id"].as_str().unwrap().to_string();
    let sent = app.ok(&fan, "POST", &format!("/conversations/{c}/messages"), json!({"shared_post_id": p})).await;
    assert_eq!(sent["shared"]["body"], "just for followers");
    assert_eq!(app.get(&stranger, &format!("/conversations/{c}/messages")).await[0]["shared"], json!({"gone": true}));
    assert_eq!(app.get(&stranger, "/conversations").await[0]["last_message"], "Sent a post");
    app.no(&stranger, "POST", &format!("/conversations/{c}/messages"), json!({"shared_post_id": p})).await;
    app.no(&fan, "POST", &format!("/conversations/{c}/messages"), json!({"body":" "})).await;
}

#[sqlx::test]
async fn follower_lists(db: PgPool) {
    let app = App::new(db).await;
    let (sam, a, b) = (app.player("sam").await, app.player("aaa").await, app.player("bbb").await);
    app.ok(&a, "POST", "/users/sam/follow", Value::Null).await;
    app.ok(&b, "POST", "/users/sam/follow", Value::Null).await;
    let first = app.get(&sam, "/users/sam/followers?limit=1").await;
    assert_eq!(first["items"][0]["username"], "bbb");
    let next = app.get(&sam, &format!("/users/sam/followers?limit=1&cursor={}", first["next_cursor"].as_str().unwrap())).await;
    assert_eq!(next["items"][0]["username"], "aaa");
    assert_eq!(app.get(&a, "/users/aaa/following").await["items"][0]["username"], "sam");
    app.sql("UPDATE users SET banned_at = now() WHERE username = 'bbb'").await;
    assert_eq!(app.get(&sam, "/users/sam/followers").await["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn reviews_and_diary(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    let l = app.ok(&sam, "POST", "/games/elden-ring/logs", json!({"playthrough":"first","rating":9,"review":"The ending...","spoilers":true})).await;
    app.ok(&sam, "POST", "/games/elden-ring/logs", json!({"playthrough":"replay","rating":10})).await;
    let r = app.get(&kai, "/games/elden-ring/reviews").await;
    assert_eq!((r["average"].as_f64(), r["logs"].as_i64(), r["items"][0]["spoilers"].as_bool()), (Some(4.75), Some(2), Some(true)));
    let id = l["id"].as_str().unwrap();
    app.no(&kai, "DELETE", &format!("/logs/{id}"), Value::Null).await;
    app.no(&kai, "PATCH", &format!("/logs/{id}"), json!({"playthrough":"first"})).await;
    assert_eq!(app.get(&kai, "/users/sam/logs").await["total"], 2);
}

// ---------- Moderation ----------

#[sqlx::test]
async fn moderation_from_application_to_ban(db: PgPool) {
    let app = App::new(db).await;
    let (boss, mia, bad) = (app.admin("boss").await, app.player("mia").await, app.player("bad").await);
    app.join(&mia).await;
    app.join(&bad).await;
    let letter = "I have played this for years and want to keep the chat friendly and free of spam.";
    app.ok(&mia, "POST", "/communities/elden-ring/mod-application", json!({"cover_letter": letter})).await;
    app.no(&mia, "GET", "/admin/mod-applications", Value::Null).await;
    let a = app.get(&boss, "/admin/mod-applications").await[0]["id"].as_str().unwrap().to_string();
    app.ok(&boss, "POST", &format!("/admin/mod-applications/{a}/decide"), json!({"approve":true,"note":"Welcome aboard"})).await;
    let n = app.get(&mia, "/notifications").await;
    assert_eq!((n[0]["kind"].as_str(), n[0]["data"]["note"].as_str(), n[0]["data"]["game_title"].as_str()), (Some("mod_approved"), Some("Welcome aboard"), Some("Elden Ring")));
    assert_eq!(app.get(&mia, "/me").await["is_premium"], true);

    let p = app.post(&bad, json!({"community_slug":"elden-ring","body":"cheap runes"})).await;
    let other = app.post(&mia, json!({"community_slug":"elden-ring","body":"rules"})).await;
    app.ok(&boss, "POST", "/reports", json!({"target_type":"post","target_id":p,"reason":"spam"})).await;
    let r = app.get(&mia, "/moderation/reports").await[0]["id"].as_str().unwrap().to_string();
    app.no(&bad, "POST", &format!("/moderation/reports/{r}/resolve"), json!({"action":"dismiss"})).await;
    app.no(&mia, "POST", &format!("/moderation/reports/{r}/resolve"), json!({"action":"ban_site"})).await;
    app.ok(&mia, "POST", &format!("/moderation/reports/{r}/resolve"), json!({"action":"ban_community","days":7})).await;
    app.no(&boss, "GET", &format!("/posts/{p}"), Value::Null).await;
    assert_eq!(app.no(&bad, "POST", "/communities/elden-ring/membership", Value::Null).await, "BANNED");
    assert_eq!(app.no(&bad, "POST", &format!("/posts/{other}/comments"), json!({"body":"still here"})).await, "BANNED");

    // The admin's lists, removing a moderator, and lifting a site-wide ban.
    app.no(&mia, "GET", "/admin/moderators", Value::Null).await;
    assert_eq!(app.get(&boss, "/admin/moderators").await[0]["user"]["username"], "mia");
    app.ok(&boss, "DELETE", "/admin/communities/elden-ring/moderators/mia", Value::Null).await;
    app.no(&boss, "DELETE", "/admin/communities/elden-ring/moderators/mia", Value::Null).await;
    assert_eq!(app.get(&mia, "/me").await["is_premium"], false);
    assert!(app.kinds(&mia).await.contains(&"mod_removed".to_string()));
    app.no(&mia, "POST", "/admin/users/bad/ban", json!({})).await;
    app.ok(&boss, "POST", "/admin/users/bad/ban", json!({"reason":"scams"})).await;
    assert_eq!(app.call(Some(&bad), "GET", "/me", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(app.get(&boss, "/admin/bans").await[0]["reason"], "scams");
    app.ok(&boss, "DELETE", "/admin/users/bad/ban", Value::Null).await;
    assert!(app.call(None, "POST", "/auth/login", json!({"email":"bad@example.com","password":"correct horse"})).await.0.is_success());
}

// ---------- Platforms and ladders ----------

async fn link(app: &App, p: &Player, external: &str) -> (Uuid, Uuid) {
    app.sql(&format!(
        "INSERT INTO platform_accounts (user_id, platform, external_id, link_method) SELECT id, 'steam', '{external}', 'openid' FROM users WHERE username = '{}'
         ON CONFLICT (user_id, platform) DO UPDATE SET external_id = EXCLUDED.external_id, last_synced_at = NULL", p.name)).await;
    (app.id(&format!("SELECT a.id FROM platform_accounts a JOIN users u ON u.id = a.user_id WHERE u.username = '{}'", p.name)).await,
     app.id(&format!("SELECT id FROM users WHERE username = '{}'", p.name)).await)
}

async fn sync(app: &App, (account, user): (Uuid, Uuid), elapsed: Option<i64>, minutes: i32, trophies: i32) {
    let game_id = app.id("SELECT id FROM games WHERE slug = 'elden-ring'").await;
    let stat = platform_stats::Stat { game_id, minutes: Some(minutes), trophies: Some((trophies, 42)), last_played: None };
    platform_stats::record(&app.db, account, user, "steam", elapsed, &stat).await.unwrap();
}

#[sqlx::test]
async fn ladders_count_only_new_verified_play(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    let acc = link(&app, &sam, "1").await;
    let ladder = |metric: &'static str| format!("/ladders/elden-ring?platform=steam&period=month&metric={metric}");
    sync(&app, acc, None, 9000, 20).await;
    assert_eq!(app.get(&sam, &ladder("hours")).await["entries"], json!([]), "lifetime hours aren't this month's");
    assert_eq!(app.get(&sam, &ladder("trophies")).await["entries"], json!([]));
    sync(&app, acc, Some(60), 9050, 23).await;
    assert_eq!(app.get(&sam, &ladder("hours")).await["entries"][0]["value"], 50);
    assert_eq!(app.get(&sam, &ladder("trophies")).await["entries"][0]["value"], 3);
    sync(&app, acc, Some(60), 9999, 23).await;
    assert_eq!(app.get(&sam, &ladder("hours")).await["entries"][0]["value"], 50, "impossible jumps don't count");
}

#[sqlx::test]
async fn switching_linked_accounts_cannot_fake_playtime(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    let small = link(&app, &sam, "small").await;
    sync(&app, small, None, 10, 1).await;
    let big = link(&app, &sam, "big").await;
    assert_eq!(app.count("SELECT count(*) FROM platform_game_stats").await, 0, "a new account starts from zero");
    sync(&app, big, None, 90000, 42).await;
    for metric in ["hours", "trophies"] {
        let l = app.get(&sam, &format!("/ladders/elden-ring?platform=steam&period=month&metric={metric}")).await;
        assert_eq!(l["entries"], json!([]), "{metric}");
    }
}

#[sqlx::test]
async fn friends_hear_when_you_come_online(db: PgPool) {
    let app = App::new(db).await;
    let (sam, pal, fan) = (app.player("sam").await, app.player("pal").await, app.player("fan").await);
    app.friends(&sam, &pal).await;
    app.ok(&fan, "POST", "/users/sam/follow", Value::Null).await;
    let (acc, _) = link(&app, &sam, "1").await;
    let on = presence::Status { online: true, game: Some("Elden Ring".into()) };
    let off = presence::Status { online: false, game: None };
    assert_eq!(presence::record(&app.db, acc, &on).await.unwrap(), 0, "the first check only learns the state");
    presence::record(&app.db, acc, &off).await.unwrap();
    assert_eq!(presence::record(&app.db, acc, &on).await.unwrap(), 1, "friends only, not every follower");
    let n = app.get(&pal, "/notifications").await;
    assert_eq!((n[0]["kind"].as_str(), n[0]["data"]["game"].as_str()), (Some("friend_online"), Some("Elden Ring")));
    presence::record(&app.db, acc, &off).await.unwrap();
    assert_eq!(presence::record(&app.db, acc, &on).await.unwrap(), 0, "at most once every 4 hours");
    assert_eq!(app.get(&pal, "/users/sam").await["online"]["game_name"], "Elden Ring");

    app.sql("UPDATE presence SET notified_at = NULL, online = false").await;
    app.ok(&pal, "PATCH", "/me", json!({"notify_friend_online": false})).await;
    assert_eq!(presence::record(&app.db, acc, &on).await.unwrap(), 0, "switched off");
    app.ok(&sam, "PATCH", "/me", json!({"activity_visibility": "nobody"})).await;
    assert_eq!(app.get(&pal, "/users/sam").await["online"], Value::Null);
}

#[sqlx::test]
async fn roles_and_the_chat_profile(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kid, boss) = (app.player("sam").await, app.player_born("kid", "2012-01-01").await, app.admin("boss").await);
    app.ok(&sam, "PUT", "/me/roles", json!({"roles": ["healer", "adult", "middle_east", "male"]})).await;
    let p = app.get(&kid, "/users/sam").await;
    let labels: Vec<&str> = p["picked_roles"].as_array().unwrap().iter().map(|r| r["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Male", "18+", "Middle East", "Healer"]);
    assert_eq!(app.no(&sam, "PUT", "/me/roles", json!({"roles": ["male", "female"]})).await, "TOO_MANY_ROLES");
    assert_eq!(app.no(&sam, "PUT", "/me/roles", json!({"roles": ["<b>boss</b>"]})).await, "UNKNOWN_ROLE");
    assert_eq!(app.get(&sam, "/me/roles").await["picked"].as_array().unwrap().len(), 4, "a refused change keeps the old roles");

    // A minor can't claim 18+, isn't offered it, and nobody but them and the admin can tell.
    assert_eq!(app.no(&kid, "PUT", "/me/roles", json!({"roles": ["adult"]})).await, "NOT_ADULT");
    assert!(!app.get(&kid, "/me/roles").await.to_string().contains("18+"));
    app.friends(&sam, &kid).await;
    assert!(!app.get(&sam, "/users/kid").await.to_string().contains("under_18"), "not even friends");
    assert!(!app.call(None, "GET", "/users/kid", Value::Null).await.1.to_string().contains("under_18"));
    assert_eq!(app.get(&kid, "/users/kid").await["under_18"], true);
    assert_eq!(app.get(&boss, "/users/kid").await["under_18"], true);

    app.join(&sam).await;
    app.join(&kid).await;
    let p = app.get(&kid, "/users/sam?community=elden-ring").await;
    assert_eq!(p["mutual"][0]["slug"], "elden-ring");
    assert_eq!(p["community"]["title"], "Elden Ring");
    assert_eq!(p["mutual"][0]["moderator"], false);
    app.sql("UPDATE community_members SET role = 'moderator' WHERE user_id = (SELECT id FROM users WHERE username = 'sam')").await;
    assert_eq!(app.get(&kid, "/users/sam").await["mutual"][0]["moderator"], true);

    // Play time is shown only when we saw the game start.
    let (acc, _) = link(&app, &sam, "1").await;
    let on = presence::Status { online: true, game: Some("Elden Ring".into()) };
    let off = presence::Status { online: false, game: None };
    presence::record(&app.db, acc, &on).await.unwrap();
    assert_eq!(app.get(&kid, "/users/sam").await["online"]["since"], Value::Null);
    presence::record(&app.db, acc, &off).await.unwrap();
    presence::record(&app.db, acc, &on).await.unwrap();
    let first = app.get(&kid, "/users/sam").await["online"].clone();
    assert!(first["since"].is_string() && first["slug"] == "elden-ring");
    presence::record(&app.db, acc, &on).await.unwrap();
    assert_eq!(app.get(&kid, "/users/sam").await["online"]["since"], first["since"]);
}

#[sqlx::test]
async fn lists_of_games(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai, boss) = (app.player("sam").await, app.player("kai").await, app.admin("boss").await);
    let game = |slug: &'static str| { let app = &app; async move { app.id(&format!("SELECT id FROM games WHERE slug = '{slug}'")).await } };
    let (er, mc) = (game("elden-ring").await, game("minecraft").await);
    let body = |title: &str, private: bool| json!({"title": title, "private": private, "ranked": true, "game_ids": [mc, er, mc, Uuid::new_v4()]});
    assert_eq!(app.no(&sam, "POST", "/lists", body("  ", false)).await, "INVALID_TITLE");
    let list = app.ok(&sam, "POST", "/lists", body("Rage quits", false)).await["id"].as_str().unwrap().to_string();
    let secret = app.ok(&sam, "POST", "/lists", body("Guilty pleasures", true)).await["id"].as_str().unwrap().to_string();

    let l = app.get(&kai, &format!("/lists/{list}")).await;
    let slugs: Vec<&str> = l["games"].as_array().unwrap().iter().map(|g| g["slug"].as_str().unwrap()).collect();
    assert_eq!(slugs, ["minecraft", "elden-ring"], "in order, no doubles, no made-up games");
    // A private list is the owner's alone, everywhere.
    app.no(&kai, "GET", &format!("/lists/{secret}"), Value::Null).await;
    app.no(&kai, "POST", "/reports", json!({"target_type": "list", "target_id": secret, "reason": "spam"})).await;
    app.ok(&kai, "POST", &format!("/lists/{secret}/like"), Value::Null).await;
    assert_eq!(app.count("SELECT count(*) FROM game_list_likes").await, 0);
    assert_eq!(app.get(&kai, "/users/sam/lists").await.as_array().unwrap().len(), 1);
    assert_eq!(app.get(&kai, "/games/elden-ring/lists").await.as_array().unwrap().len(), 1);
    assert_eq!(app.get(&kai, "/games/elden-ring").await["counts"]["lists"], 1);
    assert_eq!(app.get(&sam, "/games/elden-ring").await["counts"]["lists"], 2);

    // Only the owner changes it.
    app.no(&kai, "PUT", &format!("/lists/{list}"), body("Hacked", false)).await;
    app.no(&kai, "POST", &format!("/lists/{list}/games/hades"), Value::Null).await;
    app.no(&kai, "DELETE", &format!("/lists/{list}"), Value::Null).await;
    app.ok(&sam, "DELETE", &format!("/lists/{list}/games/minecraft"), Value::Null).await;
    app.ok(&sam, "POST", &format!("/lists/{list}/games/fortnite"), Value::Null).await;
    app.ok(&sam, "POST", &format!("/lists/{list}/games/fortnite"), Value::Null).await;
    assert_eq!(app.get(&sam, &format!("/lists/{list}")).await["game_count"], 2);
    assert_eq!(app.get(&sam, "/games/fortnite/my-lists").await.as_array().unwrap().iter().filter(|l| l["has_game"] == true).count(), 1);

    app.ok(&kai, "POST", &format!("/lists/{list}/like"), Value::Null).await;
    app.ok(&kai, "POST", &format!("/lists/{list}/like"), Value::Null).await;
    assert_eq!(app.get(&kai, &format!("/lists/{list}")).await["like_count"], 1);
    assert!(app.kinds(&sam).await.contains(&"list_like".to_string()));

    // Reported lists go to the admin, who can remove them.
    app.ok(&kai, "POST", "/reports", json!({"target_type": "list", "target_id": list, "reason": "hate"})).await;
    let reports = app.get(&boss, "/moderation/reports").await;
    let r = &reports.as_array().unwrap_or_else(|| reports["items"].as_array().unwrap())[0];
    assert!(r["content"].as_str().unwrap().starts_with("Rage quits"));
    app.ok(&kai, "POST", "/users/sam/block", Value::Null).await;
    app.no(&kai, "GET", &format!("/lists/{list}"), Value::Null).await;
    app.ok(&kai, "DELETE", "/users/sam/block", Value::Null).await;
    app.ok(&boss, "POST", &format!("/moderation/reports/{}/resolve", r["id"].as_str().unwrap()), json!({"action": "remove"})).await;
    app.no(&kai, "GET", &format!("/lists/{list}"), Value::Null).await;
}

#[sqlx::test]
async fn who_played_it_respects_privacy(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    let kid = app.player_born("kid", "2012-01-01").await;
    let names = |v: Value| { let mut n: Vec<String> = v["items"].as_array().unwrap().iter().map(|p| p["username"].as_str().unwrap().to_string()).collect(); n.sort(); n };
    app.ok(&sam, "PATCH", "/me", json!({"activity_visibility": "everyone"})).await;
    let log = json!({"playthrough": "first", "rating": 9});
    app.ok(&sam, "POST", "/games/elden-ring/logs", log.clone()).await;
    app.ok(&sam, "POST", "/games/elden-ring/logs", log.clone()).await;
    app.ok(&kid, "POST", "/games/elden-ring/logs", log.clone()).await;
    assert_eq!(names(app.get(&kai, "/games/elden-ring/players").await), ["sam"], "once each; a minor's activity is for friends only");
    assert_eq!(app.get(&kai, "/games/elden-ring").await["counts"], json!({"reviews": 0, "players": 2, "lists": 0}), "the number counts everyone and names nobody");
    let p = app.get(&kai, "/games/elden-ring/players").await;
    assert_eq!((&p["total"], &p["shown"]), (&json!(2), &json!(1)));
    assert_eq!(app.get(&kai, "/users/kid/logs").await["items"], json!([]), "their diary too");
    assert_eq!(app.get(&kid, "/users/kid/logs").await["items"].as_array().unwrap().len(), 1);
    assert_eq!(app.get(&kai, "/users/sam/logs").await["items"].as_array().unwrap().len(), 2);
    app.friends(&kai, &kid).await;
    assert_eq!(app.get(&kai, "/users/kid/logs").await["items"].as_array().unwrap().len(), 1);
    assert_eq!(names(app.get(&kai, "/games/elden-ring/players").await), ["kid", "sam"]);

    // Someone who hides their activity shows up only once they publish a review.
    app.ok(&sam, "PATCH", "/me", json!({"activity_visibility": "nobody"})).await;
    assert_eq!(names(app.get(&kai, "/games/elden-ring/players").await), ["kid"]);
    app.ok(&sam, "POST", "/games/elden-ring/logs", json!({"playthrough": "replay", "rating": 6, "review": "Still hard"})).await;
    let p = app.get(&kai, "/games/elden-ring/players").await;
    assert_eq!(p["items"].as_array().unwrap().iter().find(|p| p["username"] == "sam").unwrap()["rating"], 6);
    assert_eq!(app.get(&kai, "/games/elden-ring").await["counts"], json!({"reviews": 1, "players": 2, "lists": 0}));
    app.ok(&sam, "POST", "/users/kai/block", Value::Null).await;
    assert_eq!(names(app.get(&kai, "/games/elden-ring/players").await), ["kid"]);
}

/// A stand-in for RAWG, with answers shaped like theirs. Counts the description requests.
async fn fake_rawg() -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use axum::{extract::{Path, Query}, routing::get, Json};
    use std::{collections::HashMap, sync::{atomic::{AtomicUsize, Ordering}, Arc}};
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let app = Router::new()
        .route("/games", get(|Query(q): Query<HashMap<String, String>>| async move {
            if q.get("key").map(String::as_str) != Some("test-key") {
                return Err(StatusCode::UNAUTHORIZED);
            }
            let game = |id: i64, name: &str, slug: &str, extra: Value| {
                let mut g = json!({"id": id, "name": name, "slug": slug, "released": null, "tba": false, "background_image": null, "rating": 0, "rating_top": 0,
                    "ratings_count": 0, "added": 1, "metacritic": null, "esrb_rating": null, "tags": [], "genres": [], "platforms": null, "parent_platforms": null});
                g.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                g
            };
            let page = q.get("page").map(String::as_str).unwrap_or("1");
            Ok(Json(match page {
                "1" => json!({"count": 5, "next": "http://x/?page=2", "previous": null, "results": [
                    game(326243, "Elden Ring", "elden-ring", json!({"released": "2022-02-25", "background_image": "https://media.rawg.io/media/games/b29/x.jpg",
                        "rating": 4.4, "ratings_count": 1300, "added": 6000, "metacritic": 95, "genres": [{"id": 4, "name": "Action", "slug": "action"}],
                        "parent_platforms": [{"platform": {"id": 1, "name": "PC", "slug": "pc"}}],
                        "platforms": [{"platform": {"id": 187, "name": "PlayStation 5", "slug": "playstation5"}, "released_at": "2022-02-25", "requirements": null}]})),
                    game(7, "Smut", "smut", json!({"tags": [{"id": 1, "name": "Hentai", "slug": "hentai", "language": "eng"}]})),
                ]}),
                "2" => json!({"count": 5, "next": null, "previous": null, "results": [
                    game(8, "Hades", "hades", json!({"added": 5000})),
                    game(9, "Mortal Kombat 1", "mortal-kombat-1-2", json!({"released": "2023-09-19"})),
                    game(10, "Mortal Kombat (1992)", "mortal-kombat-1", json!({"released": "1992-08-01"})),
                ]}),
                _ => return Err(StatusCode::NOT_FOUND),
            }))
        }))
        .route("/games/{id}", get(move |Path(id): Path<i64>| async move {
            count.fetch_add(1, Ordering::SeqCst);
            Json(json!({"id": id, "description": "<p>Rise</p>", "description_raw": "Rise, Tarnished.\nEspañol\nLevántate.", "website": "javascript:alert(1)", "playtime": 40,
                "developers": [{"id": 1, "name": "FromSoftware", "slug": "f"}], "publishers": [{"id": 2, "name": "Bandai Namco", "slug": "b"}], "esrb_rating": {"id": 4, "name": "Mature", "slug": "mature"},
                "tags": [{"id": 1, "name": "Souls-like", "slug": "souls-like", "language": "eng"}, {"id": 2, "name": "Для одного игрока", "slug": "x", "language": "rus"}, {"id": 3, "name": "Nudity", "slug": "nudity", "language": "eng"}]}))
        }))
        .route("/games/{id}/development-team", get(|| async {
            Json(json!({"count": 2, "next": null, "previous": null, "results": [
                {"id": 1, "name": "Hidetaka Miyazaki", "slug": "m", "positions": [{"id": 1, "name": "director", "slug": "director"}, {"id": 2, "name": "writer", "slug": "writer"}]},
                {"id": 2, "name": "Yui Tanimura", "slug": "t"}]}))
        }))
        // Wikidata's stand-in lives here too.
        .route("/sparql", get(|Query(q): Query<HashMap<String, String>>| async move {
            assert!(q["query"].contains("\"elden-ring\"") && q["query"].contains("\"Elden Ring\"@en"));
            let c = |v: &str| json!({"type": "literal", "value": v});
            Json(json!({"head": {}, "results": {"bindings": [
                {"job": c("cast"), "personLabel": c("Q999")},
                {"job": c("cast"), "personLabel": c("Joe Extra")},
                {"job": c("cast"), "personLabel": c("Aimee-Ffion Edwards"), "roleLabel": c("Ranni")},
                {"job": c("cast"), "personLabel": c("Aimee-Ffion Edwards"), "roleLabel": c("Renna")},
                {"job": c("Director"), "personLabel": c("Hidetaka Miyazaki")},
                {"job": c("Composer"), "personLabel": c("Tsukasa Saitoh")}]}}))
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, asked)
}

#[sqlx::test]
async fn the_game_library_comes_from_rawg(db: PgPool) {
    let mut app = App::new(db).await;
    let sam = app.player("sam").await;
    app.join(&sam).await;
    let before = app.id("SELECT id FROM games WHERE slug = 'elden-ring'").await;
    let games = app.count("SELECT count(*) FROM games").await;
    let (url, asked) = fake_rawg().await;

    let wrong = crate::rawg::Rawg::new(app.db.clone(), "secret-wrong-key".into(), url.clone()).sync_popular().await.unwrap_err();
    assert!(!format!("{wrong:?}").contains("secret-wrong-key"));
    let rawg = crate::rawg::Rawg::new(app.db.clone(), "test-key".into(), url.clone());
    assert_eq!(rawg.sync_popular().await.unwrap(), 4);
    assert_eq!(rawg.sync_popular().await.unwrap(), 4, "running it again changes nothing");
    assert_eq!(app.count("SELECT count(*) FROM games").await, games + 2, "known games are linked, not doubled; porn is skipped");
    assert_eq!(app.id("SELECT id FROM games WHERE rawg_id = 326243").await, before);
    assert_eq!(app.id("SELECT id FROM games WHERE rawg_id = 9").await, app.id("SELECT id FROM games WHERE slug = 'mortal-kombat-1'").await, "same name and year");
    assert_eq!(app.count("SELECT count(*) FROM games WHERE slug = 'mortal-kombat-1-10'").await, 1, "a taken address gets a number");

    let mut config = crate::config::Config { rawg_api_key: Some("test-key".into()), wikidata_url: Some(format!("{url}/sparql")), rawg_api_url: url, ..test_config() };
    config.upload_dir = app.state.config.upload_dir.clone();
    app.state.config = std::sync::Arc::new(config);
    app.router = routes::router(app.state.clone());
    let first = app.get(&sam, "/games/elden-ring").await;
    assert_eq!((&first["filling"], &first["title"]), (&json!(true), &json!("Elden Ring")), "the first visitor sees the page right away");
    let mut g = first;
    for _ in 0..200 {
        if g["filling"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        g = app.get(&sam, "/games/elden-ring?check=true").await;
    }
    assert_eq!(g["filling"], false);
    assert_eq!(g["summary"], "Rise, Tarnished.");
    assert_eq!((g["critic_rating"].as_f64(), g["user_rating"].as_f64().map(f64::round)), (Some(95.0), Some(88.0)));
    assert_eq!((g["rawg_slug"].as_str(), g["from_igdb"].as_bool(), g["is_member"].as_bool()), (Some("elden-ring"), Some(false), Some(true)));
    assert_eq!(g["platforms"], json!(["psn", "steam", "xbox"]), "an existing ladder stays");
    assert_eq!((&g["developers"], &g["tags"], &g["website"]), (&json!(["FromSoftware"]), &json!(["Souls-like"]), &Value::Null), "only real web links");
    assert_eq!(g["cast"], json!([{"name": "Aimee-Ffion Edwards", "role": "Ranni, Renna"}, {"name": "Joe Extra", "role": ""}]));
    assert_eq!(g["crew"], json!([{"name": "Hidetaka Miyazaki", "role": "Director, writer"}, {"name": "Yui Tanimura", "role": ""}, {"name": "Tsukasa Saitoh", "role": "Composer"}]));
    let action: Vec<Value> = app.get(&sam, "/games/search?genre=Action").await.as_array().unwrap().clone();
    assert!(action.iter().any(|g| g["slug"] == "elden-ring") && action.iter().all(|g| g["slug"] != "hades"));
    assert_eq!(app.get(&sam, "/games/elden-ring").await["filling"], false);
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1, "a description is fetched once");
    // Asking whether it's done never starts another fetch, so a slow RAWG can't eat the monthly allowance.
    app.sql("UPDATE games SET rawg_details_at = NULL WHERE slug = 'elden-ring'").await;
    assert_eq!(app.get(&sam, "/games/elden-ring?check=true").await["filling"], false);
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);

    // The monthly allowance is a hard stop.
    app.sql("UPDATE sync_state SET value = '18000' WHERE key LIKE 'rawg_requests_%'").await;
    assert!(rawg.sync_new().await.unwrap_err().to_string().contains("used up"));
}

// ---------- Uploads ----------

#[sqlx::test]
async fn pictures_and_clips(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    app.join(&sam).await;
    let (s, up) = app.upload(&sam, "post", &picture()).await;
    assert_eq!(s, StatusCode::OK, "{up}");
    app.no(&kai, "POST", "/posts", json!({"body":"stolen","media_ids":[up["id"]]})).await;
    assert_eq!(app.count("SELECT count(*) FROM posts").await, 0, "a refused post must not be left behind");
    app.post(&sam, json!({"body":"","media_ids":[up["id"]]})).await;
    assert!(app.upload(&sam, "post", b"<svg onload=alert(1)>").await.0.is_client_error());
    assert_eq!(app.upload(&sam, "poster", &picture()).await.1["error"]["code"], "PREMIUM_REQUIRED");
    assert_eq!(app.upload(&sam, "clip", b"#EXTM3U\nfile:///etc/passwd\n").await.1["error"]["code"], "BAD_CLIP");

    // A phone-style clip with a location in it.
    let file = std::env::temp_dir().join(format!("{}.mov", Uuid::new_v4()));
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=1920x1080:rate=30:duration=1", "-metadata", "location=+33.8938+035.5018/", "-metadata", "comment=secret-place"])
        .arg(&file)
        .status()
        .expect("these tests need ffmpeg");
    assert!(made.success());
    let raw = std::fs::read(&file).unwrap();
    assert!(raw.windows(12).any(|w| w == b"secret-place"));
    let (s, clip) = app.upload(&sam, "clip", &raw).await;
    assert_eq!(s, StatusCode::OK, "{clip}");
    assert_eq!((clip["width"].as_i64(), clip["height"].as_i64()), (Some(1280), Some(720)));
    let saved = std::fs::read(std::path::Path::new(&app.state.config.upload_dir).join(clip["url"].as_str().unwrap().split("/media/").nth(1).unwrap())).unwrap();
    assert!(!saved.windows(12).any(|w| w == b"secret-place") && !saved.windows(8).any(|w| w == b"+33.8938"), "hidden data must be gone");
    let p = app.ok(&sam, "POST", "/posts", json!({"body":"clip","media_ids":[clip["id"]]})).await;
    assert!(p["media"][0].as_str().unwrap().ends_with(".mp4"));
}

// ---------- Head 2 Head ----------

#[sqlx::test]
async fn head_2_head_compares_real_numbers(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    app.friends(&sam, &kai).await;
    let (a, b) = (link(&app, &sam, "1").await, link(&app, &kai, "2").await);
    sync(&app, a, None, 6000, 21).await;
    sync(&app, b, None, 3000, 30).await;
    sync(&app, b, Some(60), 3050, 30).await;
    app.ok(&sam, "POST", "/games/elden-ring/logs", json!({"playthrough": "first", "rating": 9, "review": "Great"})).await;
    app.ok(&sam, "POST", "/games/minecraft/logs", json!({"playthrough": "first"})).await;

    let v = app.get(&sam, "/users/kai/head-2-head").await;
    let row = |v: &Value, key: &str| { let r = v["rounds"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap().clone(); (r["mine"].clone(), r["theirs"].clone(), r["winner"].clone()) };
    assert_eq!(row(&v, "hours"), (json!(6000), json!(3050), json!("me")));
    assert_eq!(row(&v, "month_hours"), (json!(0), json!(50), json!("them")));
    assert_eq!(row(&v, "trophies"), (json!(21), json!(30), json!("them")));
    assert_eq!(row(&v, "games"), (json!(2), json!(1), json!("me")));
    assert_eq!(row(&v, "finished"), (json!(2), json!(0), json!("me")));
    assert_eq!(row(&v, "reviews"), (json!(1), json!(0), json!("me")));
    assert_eq!(v["score"], json!({"me": 4, "them": 2}));
    assert_eq!(v["shared"].as_array().unwrap().len(), 1, "only games both played");
    assert_eq!(v["shared"][0]["slug"], "elden-ring");
    assert_eq!(app.get(&kai, "/users/sam/head-2-head").await["score"], json!({"me": 2, "them": 4}), "the other side sees the mirror image");

    let g = app.get(&sam, "/users/kai/head-2-head/elden-ring").await;
    assert_eq!(row(&g, "progress"), (json!(50), json!(71), json!("them")));
    assert_eq!(row(&g, "times_finished"), (json!(1), json!(0), json!("me")));
    assert_eq!(app.no(&sam, "GET", "/users/kai/head-2-head/minecraft", Value::Null).await, "HEAD2HEAD_NOT_SHARED");
    assert_eq!(app.no(&sam, "GET", "/users/sam/head-2-head", Value::Null).await, "HEAD2HEAD_SELF");
}

#[sqlx::test]
async fn head_2_head_respects_privacy(db: PgPool) {
    let app = App::new(db).await;
    let (sam, kai) = (app.player("sam").await, app.player("kai").await);
    let kid = app.player_born("kid", "2012-01-01").await;
    let path = |who: &str| format!("/users/{who}/head-2-head");
    assert_eq!(app.call(None, "GET", &path("kai"), Value::Null).await.0, StatusCode::UNAUTHORIZED);

    app.ok(&kai, "PATCH", "/me", json!({"activity_visibility": "nobody"})).await;
    app.friends(&sam, &kai).await;
    let hidden = app.call(Some(&sam), "GET", &path("kai"), Value::Null).await;
    app.ok(&sam, "POST", "/users/kid/follow", Value::Null).await;
    assert_eq!(app.call(Some(&sam), "GET", &path("kid"), Value::Null).await, hidden, "a minor is refused in exactly the same words");
    app.ok(&kid, "POST", "/users/sam/follow", Value::Null).await;
    let v = app.get(&sam, &path("kid")).await;
    assert_eq!(v["rounds"][0]["mine"], Value::Null, "no linked account means unknown, not zero");
    assert_eq!(v["rounds"][0]["winner"], Value::Null);
    assert!(!v.to_string().contains("under_18") && !v.to_string().contains("birth"));

    app.ok(&kai, "PATCH", "/me", json!({"activity_visibility": "everyone"})).await;
    app.get(&sam, &path("kai")).await;
    app.ok(&kai, "POST", "/users/sam/block", Value::Null).await;
    assert_eq!(app.no(&sam, "GET", &path("kai"), Value::Null).await, "NOT_FOUND");
    assert_eq!(app.no(&kai, "GET", &path("sam"), Value::Null).await, "HEAD2HEAD_PRIVATE");
}

// ---------- Suggestions ----------

#[sqlx::test]
async fn suggestions_keep_minors_and_private_players_out(db: PgPool) {
    let app = App::new(db).await;
    let sam = app.player("sam").await;
    let kid = app.player_born("kid", "2012-01-01").await;
    let game = app.id("SELECT id FROM games WHERE slug = 'elden-ring'").await;
    let mut others = vec![];
    for name in ["main", "member", "far", "quiet", "friendly", "blocker", "blocked", "followed", "banned", "newbie"] {
        others.push(app.player(name).await);
    }
    let by = |n: &str| others.iter().find(|p| p.name == n).unwrap();
    app.sql("UPDATE users SET onboarding_completed_at = now() WHERE username <> 'newbie'").await;
    for p in [&sam, &kid, by("main"), by("quiet"), by("friendly"), by("blocker"), by("blocked"), by("followed"), by("banned"), by("newbie")] {
        app.ok(p, "PUT", "/me/top4", json!([{"position": 1, "game_id": game}])).await;
    }
    app.join(by("member")).await;
    app.ok(by("quiet"), "PATCH", "/me", json!({"activity_visibility": "nobody"})).await;
    app.ok(by("friendly"), "PATCH", "/me", json!({"activity_visibility": "friends"})).await;
    app.ok(by("blocker"), "POST", "/users/sam/block", Value::Null).await;
    app.ok(&sam, "POST", "/users/blocked/block", Value::Null).await;
    app.ok(&sam, "POST", "/users/followed/follow", Value::Null).await;
    app.sql("UPDATE users SET banned_at = now() WHERE username = 'banned'").await;

    let v = app.get(&sam, "/me/suggestions").await;
    let names: Vec<&str> = v["players"].as_array().unwrap().iter().map(|p| p["username"].as_str().unwrap()).collect();
    assert_eq!(names, ["main", "member", "far"], "same mains first, then same communities, then everyone else");
    assert_eq!((&v["players"][0]["mains"], &v["players"][1]["communities"]), (&json!(["Elden Ring"]), &json!(1)));
    let games = v["communities"].as_array().unwrap();
    assert!(games.len() == 4 && games.iter().all(|c| c["slug"] != "elden-ring"), "only communities you haven't joined");

    let k = app.get(&kid, "/me/suggestions").await;
    assert_eq!(k["players"], json!([]), "minors aren't pointed at adults they don't know");
    assert_eq!(k["communities"].as_array().unwrap().len(), 4);
    assert_eq!(app.call(None, "GET", "/me/suggestions", Value::Null).await.0, StatusCode::UNAUTHORIZED);
}
