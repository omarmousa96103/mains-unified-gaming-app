# Putting the free beta online

Cost: $0 (plus a domain, ~$10–30/year, strongly recommended — see "Why a domain" below).

| Part | Where | Free plan |
|---|---|---|
| Website | Vercel Hobby | personal/non-commercial: fine for a free beta |
| API + background jobs + live chat | Oracle Cloud Always Free (Arm VM) | 2 cores / 12 GB |
| Database | Neon Free | 0.5–1 GB |
| Pictures | Cloudflare R2 | 10 GB |
| Emails | Resend | 3,000 / month |

## Why a domain

The login cookie is only sent reliably when the website and the API share a domain
(`mainsgg.com` and `api.mainsgg.com`). With a free `*.vercel.app` website and an API on another
address, Safari and some other browsers block the cookie and people get logged out.
So: buy the domain first, then point `mainsgg.com` at Vercel and `api.mainsgg.com` at the VM.
(If you must test without a domain, set `COOKIE_SAME_SITE=none` — it works in Chrome only.)

## 1. Database (Neon)

1. Create a project at neon.tech (region: Frankfurt is closest to Beirut).
2. Copy the connection string (it looks like `postgres://...neon.tech/neondb?sslmode=require`).
   That's `DATABASE_URL`. The API creates all tables itself on first start.

## 2. API server (Oracle Cloud)

1. Create an "Always Free" VM: Ubuntu 24.04, shape `VM.Standard.A1.Flex` (Arm), 2 OCPU / 12 GB.
   Save the SSH key it gives you.
2. In the VM's network settings ("Security List"), allow incoming TCP 80 and 443.
3. On the VM:
   ```bash
   sudo apt update && sudo apt install -y build-essential pkg-config git caddy ffmpeg
   curl https://sh.rustup.rs -sSf | sh -s -- -y && source ~/.cargo/env
   git clone https://github.com/omarmousa96103/mains-unified-gaming-app.git
   cd mains-unified-gaming-app/backend && cargo build --release
   sudo useradd --system --home /opt/mains mains
   sudo mkdir -p /opt/mains/uploads && sudo cp target/release/mains-api /opt/mains/
   sudo cp .env.example /opt/mains/.env && sudo nano /opt/mains/.env   # fill it in (below)
   sudo chown -R mains /opt/mains && sudo chmod 600 /opt/mains/.env
   sudo cp ../deploy/mains-api.service /etc/systemd/system/
   sudo systemctl daemon-reload && sudo systemctl enable --now mains-api
   sudo cp ../deploy/Caddyfile /etc/caddy/Caddyfile   # edit the address first
   sudo systemctl reload caddy
   sudo iptables -I INPUT -p tcp --dport 80 -j ACCEPT && sudo iptables -I INPUT -p tcp --dport 443 -j ACCEPT
   sudo netfilter-persistent save
   ```
4. At your domain registrar, add an `A` record: `api` → the VM's public IP.
5. Check: `https://api.mainsgg.com/api/v1/health` → `{"status":"ok"}`

`/opt/mains/.env` for production:
```
DATABASE_URL=postgres://...neon.tech/neondb?sslmode=require
BIND_ADDR=127.0.0.1:8080
WEB_ORIGIN=https://mainsgg.com
PUBLIC_API_URL=https://api.mainsgg.com
COOKIE_SECURE=true
TRUST_PROXY=true        # the API sits behind Caddy; needed for the sign-in limits
TOKEN_ENCRYPTION_KEY=   # openssl rand -hex 32 — back it up somewhere safe, never change it
# plus the keys from your Notion list: RAWG, Steam, R2, Resend, OpenXBL, FACEIT, ...
```

To update later: `git pull && cargo build --release && sudo cp target/release/mains-api /opt/mains/ && sudo systemctl restart mains-api`

## 3. Website (Vercel)

1. vercel.com → Add New Project → import the GitHub repo.
2. **Root Directory:** `web`. Framework: Next.js (detected).
3. Environment variable: `NEXT_PUBLIC_API_URL` = `https://api.mainsgg.com/api/v1`
4. Deploy, then Settings → Domains → add `mainsgg.com` and follow the DNS instructions.

## 4. After it's live

- Sign up on the site, then on the VM: `cd ~/mains-unified-gaming-app/backend && sudo -u mains /opt/mains/mains-api make-admin <you>`
  (run it with the same .env: `sudo -u mains env $(cat /opt/mains/.env | xargs) /opt/mains/mains-api make-admin <you>`)
- Give testers Premium: same way with `grant-premium <username> 30`.
- Steam: change the Steam API key's domain from `localhost` to `mainsgg.com`.
- Backups: Neon keeps 24 hours of history on the free plan; also run a weekly
  `pg_dump "$DATABASE_URL" > backup.sql` from your computer.
