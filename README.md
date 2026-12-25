# Mains

A social network for gamers: pick your Top 4 ("your mains"), join game communities, link PlayStation / Xbox / Steam, and climb monthly ladders.

- **backend/**: the API, written in Rust (Axum + Postgres)
- **web/**: the website, React + Next.js

Plans and decisions live in the Claude project "Mains" (app description, data model, API design).

## Run it on your computer

You need three things installed:

1. **Rust**: https://rustup.rs (one command; gives you `cargo`)
2. **Docker Desktop**: to run the database. Or install Postgres 16 directly.
3. **Node.js 22**: for the website later.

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

Run the tests: `cargo test`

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
| Games | `GET /games/search?q=`, `GET /games/{slug}` |
| Top 4 | `GET /me/top4`, `PUT /me/top4` (joins communities automatically) |
| Profiles | `GET /users/{username}`, `PATCH /me`, `POST /me/onboarding/complete` |
| Follows | `POST/DELETE /users/{username}/follow`, `GET /users/{username}/followers`, `/following` |
| Communities | `GET /me/communities`, `POST/DELETE /communities/{slug}/membership` |

Website pages: landing, sign up, log in, "Who are your mains?" (Top 4 picker), home, public profile (`/u/{username}`), settings (profile, privacy, theme). Dark and light mode.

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
