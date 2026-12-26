# Mains

A social network for gamers: Top 4 games ("your mains"), a community per game with live chat, linked PlayStation / Xbox / Steam accounts, and monthly ladders. The website comes first; phone apps (Tauri) come later. The owner is Omar: he knows some React and is new to Rust, so explain things in plain words and do as much as possible without asking.

## Layout
- `backend/`: the API. Rust, Axum 0.8, sqlx 0.8 (queries checked at run time), Postgres 16. Database changes are new files in `backend/migrations/`; never edit one that is already committed.
- `web/`: the website. Next.js 16, React 19, TypeScript, client components only. Every API call goes through `web/lib/api.ts`. No data logic here: it lives in the API.
- `deploy/`: how to put the beta online. `README.md`: endpoints and settings.

## Commands
- Windows: `setup-windows.ps1` once, then `start-windows.ps1`, or Ctrl+Shift+B in VS Code ("Start Mains" in `.vscode/tasks.json`). In PowerShell use `npm.cmd`, not `npm`.
- API: `cargo run`, `cargo test` (needs the database running, ffmpeg, and `DATABASE_URL=postgres://mains:mains@localhost:5432/mains`).
- Admin tools, from `backend/`: `cargo run -- make-admin <username>`, `cargo run -- grant-premium <username> [days]`, `cargo run -- sync-games`.
- Website: `npm run dev`, `npm run typecheck`, `npm run build`.
- GitHub runs all tests on every push. Add a test to `backend/src/api_tests.rs` for every rule about safety, privacy or ladders.
- Open the site on `localhost`, not `127.0.0.1`, or sign-in won't work.

## Rules
- Keys go only in `backend/.env`. Never commit them, print them or ask for them in a chat. This repo is public.
- **Players under 18** (minimum age 13): messages and activity are friends-only. Nobody but the player and the admin may learn that someone is under 18, and a birth date is never shown. There is no public "under 18" role on purpose. They do appear on ladders.
- Moderators must be 18+, get Premium free, and never see private messages.
- Blocking works both ways. Privacy checks live in SQL functions (`hidden_from`, `can_see_post`, `can_see_activity`); use them for anything that shows a player's content.
- PlayStation tokens are encrypted, read-only, and deleted when a player disconnects.
- Never scrape other sites. Keep the RAWG link on every page that shows game info: their terms require it.
- No payments during the beta. Premium ($3 a month, $30 a year) only changes how a profile looks.

## Product decisions
- Following is one-way; two people who follow each other are friends. Messages are one-to-one; communities have live chat; no custom group chats.
- Picking a Top 4 game joins its community. Removing the game doesn't leave it.
- Game logs work like Letterboxd: first time or replay, half-star rating, review, spoilers hidden until tapped.
- A game's page never shows reviews right away: three boxes (Reviews, Members, Lists) open their own pages; then Cast, Crew, Details, Genres; then the community (Posts, Chat, Ladder). Voice cast comes from Wikidata, crew and details from RAWG.
- Members counts everyone who played, but names only people whose activity the viewer may see. Lists are public unless private.
- Head 2 Head (`backend/src/routes/head2head.rs`, `web/components/Head2Head.tsx`): you against another player, overall or on one game you both played. Only with players whose activity you may see; the refusal never says why. Missing hours are unknown, not zero, and don't score.
- An empty feed suggests communities to join and players to follow (`backend/src/routes/suggestions.rs`). Players under 18 are never suggested, and get no suggested players themselves.
- The first time anyone opens a game, the page shows right away and its description, crew and cast follow (`filling` in `routes/games.rs`). Never make a page wait for RAWG or Wikidata.
- The site is installable (`web/app/manifest.ts`, Settings > Install Mains). The address is mainsgg.com, with the API on api.mainsgg.com.
- Pressing someone in live chat opens a Discord-style profile (`web/components/ProfileSheet.tsx`). Pickable roles are listed in `backend/src/routes/roles.rs`.

## Design
Flat, compact and lively, like Letterboxd. Thin lines instead of cards. No purple anywhere. Warm charcoal `#1d1b19` or white, one yellow accent `#ffc636`. Barlow, with Barlow Condensed for titles and numbers. Rare actions go in the "..." menu. Short, plain wording. Motion answers a touch (a pressed poster grows into its page, hearts bounce, pop-ups rise); nothing moves on its own, and it's all off for people who ask for less motion (see "Motion" in `globals.css` and `lib/motion.ts`). Must work on a 390 px phone: five tabs at the bottom (Home, Search, Communities, Messages, Profile).

## Not tested against the real services yet
RAWG, Wikidata, Steam, PlayStation, Xbox, FACEIT, Fortnite, Apex, Cloudflare R2 and Resend need the owner's keys. Expect small fixes.
