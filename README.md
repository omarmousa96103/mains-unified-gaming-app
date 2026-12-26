# Mains

A social network for gamers: pick your Top 4 ("your mains"), join game communities, link PlayStation / Xbox / Steam, and climb monthly ladders.

- **backend/**: the API, written in Rust (Axum + Postgres)
- **web/**: the website, React + Next.js

Plans and decisions live in the Claude project "Mains" (app description, data model, API design).

## Run it on your computer

**On Windows**, with the tools below installed and Docker Desktop open, two scripts do everything:

```powershell
powershell -ExecutionPolicy Bypass -File .\setup-windows.ps1   # once
powershell -ExecutionPolicy Bypass -File .\start-windows.ps1   # every time
```

In VS Code: open this folder and press **Ctrl+Shift+B** to start everything in its terminal.

The steps by hand:

You need these installed:

1. **Rust**: https://rustup.rs (one command; gives you `cargo`)
2. **Docker Desktop**: to run the database. Or install Postgres 16 directly.
3. **Node.js 22**: for the website.
4. **ffmpeg**: only for video clips in posts (everything else works without it).

Then:

```bash
# 1. Start the database
docker compose up -d

# 2. Configure the API
cd backend
cp .env.example .env

# 3. Run the API (first build takes a few minutes; later ones are fast)
cargo run
# → "Mains API listening on http://127.0.0.1:8080"
# The database tables are created automatically on start.

# 4. In another terminal, add sample games
psql postgres://mains:mains@localhost:5432/mains -f seeds/dev_games.sql
```

Check it works: open http://localhost:8080/api/v1/health → `{"status":"ok"}`

Run the tests: `cargo test` (needs the database running, ffmpeg, and `DATABASE_URL` set as in `.env`; each test makes its own temporary database).
GitHub also runs them on every push, see `.github/workflows/tests.yml`.

### Run the website

With the API running, in a third terminal:

```bash
cd web
cp .env.example .env.local
npm install
npm run dev
# → open http://localhost:3000
```

Use `localhost` (not `127.0.0.1`) in the browser, so the login cookie works between the website and the API.

## Try the API

```bash
B=http://127.0.0.1:8080/api/v1
# Create an account (saves the session cookie in ./jar)
curl -c jar -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com","password":"supersecret","username":"you","birth_date":"2000-01-01"}' \
  $B/auth/register

curl "$B/games/search?q=elden"           # find a game id
curl -b jar $B/me                         # who am I?
curl -b jar -X PUT -H 'Content-Type: application/json' \
  -d '[{"position":1,"game_id":"<id from search>"}]' $B/me/top4
```

## What's built so far

| Area | Endpoints |
|---|---|
| Accounts | `POST /auth/register`, `POST /auth/login`, `POST /auth/logout`, `GET /me` |
| Games | `GET /games/search?q=`, `GET /games/{slug}` (`filling: true` = details still on their way, ask again with `?check=true`) |
| Suggestions | `GET /me/suggestions` |
| Top 4 | `GET /me/top4`, `PUT /me/top4` (joins communities automatically) |
| Profiles | `GET /users/{username}`, `PATCH /me`, `POST /me/onboarding/complete` |
| Follows | `POST/DELETE /users/{username}/follow`, `GET /users/{username}/followers`, `/following` |
| Communities | `GET /me/communities`, `POST/DELETE /communities/{slug}/membership`, `GET /communities/{slug}` |
| Posts | `GET /feed`, `GET /communities/{slug}/posts`, `POST /posts`, `GET/DELETE /posts/{id}`, likes, comments |
| Live chat | `GET/POST /communities/{slug}/chat`, WebSocket `/communities/{slug}/chat/ws` |
| Linked accounts | `GET /me/links`, Steam sign-in (`/links/steam/start`), sync now, show/hide, disconnect |
| Notifications | `GET /notifications`, `POST /notifications/read`, `GET /me/unread` |
| Direct messages | `GET/POST /conversations`, `GET/POST /conversations/{id}/messages`, `POST /conversations/{id}/read` |
| Account | `DELETE /me` (needs password; 30-day grace, logging in cancels) |
| Moderation | `POST /communities/{slug}/mod-application`, `POST /reports`, `GET /moderation/reports`, `POST /moderation/reports/{id}/resolve`, community bans, `DELETE /comments/{id}`, `DELETE /chat/{id}` |
| Admin | `GET /admin/mod-applications`, `POST /admin/mod-applications/{id}/decide`, `GET /admin/moderators`, `GET /admin/bans`, remove moderators, ban and lift bans |
| Lists | `POST /lists`, `GET/PUT/DELETE /lists/{id}`, `POST/DELETE /lists/{id}/games/{slug}`, likes, `GET /users/{username}/lists`, `GET /games/{slug}/lists`, `GET /games/{slug}/my-lists` |
| Who played it | `GET /games/{slug}/players` (counts everyone, names only people who share their activity) |
| Roles | `GET/PUT /me/roles`; profiles take `?community=slug` (the pop-up in live chat) |
| Blocking | `POST/DELETE /users/{username}/block`, `GET /me/blocks` |
| Pictures and clips | `POST /uploads` (avatar, banner, post, poster, clip), `PUT /me/avatar`, `PUT /me/banner`, `PUT /me/top4/{position}/poster` |
| Email | `POST /auth/verify-email`, `POST /auth/resend-verification`, `POST /auth/forgot-password`, `POST /auth/reset-password` |
| Discover | `GET /users/search?q=`, `GET /communities/popular`, `GET /activity` |
| Game logs & reviews | `POST /games/{slug}/logs`, `GET /games/{slug}/reviews`, `PATCH/DELETE /logs/{id}`, `POST/DELETE /logs/{id}/like`, `GET /users/{username}/logs` |
| PlayStation / Xbox | `GET /links/available`, `POST /links/psn/signin`, `POST /links/{psn\|xbox}/code`, `POST /links/{psn\|xbox}/verify` |
| Head 2 Head | `GET /users/{username}/head-2-head`, `GET /users/{username}/head-2-head/{slug}` (a game both played) |
| Competitive | `POST /me/competitive`, `DELETE /me/competitive/{game}`, `GET /users/{username}/competitive` |
| Ladders | `GET /ladders/{slug}?platform=&period=month\|all&metric=hours\|trophies` |

Website pages: landing, sign up, log in, "Who are your mains?" (Top 4 picker), home feed, games browser (`/games`), game + community page with posts, live chat and top players (`/g/{slug}`), full ladders (`/ladders/{slug}`), public profiles with posts (`/u/{username}`), messages (`/messages`), notifications (`/notifications`), a single post (`/p/{id}`), Premium (`/premium`), moderation (`/moderation`), settings (profile, linked accounts, privacy, theme, delete account). Dark and light mode, works on phones.

## Optional keys

Add these to `backend/.env` to switch features on (see the Notion to-do list for how to get them):

| Key | Turns on |
|---|---|
| `RAWG_API_KEY` | The game library from [RAWG](https://rawg.io/apidocs): the 10,000 most popular games plus new and upcoming ones, with pictures, scores and descriptions. Starts by itself when the API runs, or run `cargo run -- sync-games`. Stays under the free 20,000 requests a month. Their terms need the RAWG link on our pages to stay. |
| `IGDB_CLIENT_ID`, `IGDB_CLIENT_SECRET` | Used instead when there is no RAWG key. The full game catalog: descriptions, release dates, platforms, ratings, cover art. Imports in the background on start and daily; or run `cargo run -- sync-games` once. |
| `STEAM_API_KEY` | Steam playtime and achievements sync (linking works without it). |
| `TOKEN_ENCRYPTION_KEY` | "Sign in with PlayStation". Make one with `openssl rand -hex 32`; never change or share it. |
| `PSN_SERVICE_NPSSO` | PlayStation linking with an About Me code (no sign-in), using a Mains-owned PSN account. |
| `OPENXBL_API_KEY` | Xbox linking (code in the Xbox bio) and achievements/playtime sync. |
| `FACEIT_API_KEY`, `FORTNITE_API_KEY`, `APEX_API_KEY` | Competitive stats on profiles. |

## Put it online

See [deploy/DEPLOY.md](deploy/DEPLOY.md) for the free beta setup (Oracle Cloud, Neon, Vercel, Cloudflare R2, Resend).

## Make yourself the admin

After signing up on the site, run once:

```bash
cd backend
cargo run -- make-admin <your-username>
```

The admin reviews moderator applications and can ban players from the whole site (Moderation page).

## Premium for testers

There are no payments in the free beta. To give a tester Premium (Cobalt and Jade skins):

```bash
cd backend
cargo run -- grant-premium <username> 30   # 30 days; use 0 to take it away
```

Moderators and admins have Premium automatically.

Pictures and emails also work without keys: pictures are saved in `backend/uploads/` and emails are printed in the API's log (copy the link from there). Add the R2 and Resend keys to switch to the real services.

Without keys the app still runs with the sample games from `seeds/dev_games.sql`.

## A map of the Rust code (for React developers)

| File | What it is | React-world comparison |
|---|---|---|
| `backend/Cargo.toml` | Dependencies | `package.json` |
| `src/main.rs` | Starts the server, connects the database | `index.js` / server entry |
| `src/routes/mod.rs` | Which URL goes to which function | a router (`app.get('/x', handler)`) |
| `src/routes/*.rs` | The handlers: read the request, query the database, return JSON | API route handlers |
| `src/auth.rs` | Passwords, sessions, and `CurrentUser` (a handler that takes `user: CurrentUser` only runs for signed-in users) | auth middleware |
| `src/error.rs` | One error type → consistent JSON errors | an error-handling middleware |
| `migrations/*.sql` | Database tables, applied in order on start | Prisma/Knex migrations |

Rust things you'll see a lot:
- `async fn` / `.await`: same idea as JavaScript.
- `Result<T, AppError>` and `?`: a function returns either a value or an error; `?` means "if this failed, return the error now" (like `throw`, but visible in the type).
- `#[derive(Serialize, Deserialize)]`: makes a struct convertible to/from JSON automatically.
- `Option<T>`: a value that might be missing (instead of `null`/`undefined`).
