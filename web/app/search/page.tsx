"use client";

// Search players and games in one place.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import { api, type Author, type Game } from "@/lib/api";

type Player = Author & { followers: number };

function Search() {
  const [q, setQ] = useState("");
  const [players, setPlayers] = useState<Player[]>([]);
  const [games, setGames] = useState<Game[]>([]);
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    const term = q.trim();
    if (term.length < 2) {
      setPlayers([]);
      setGames([]);
      return;
    }
    setSearching(true);
    // Wait until typing pauses, so we don't search on every key press.
    const t = setTimeout(async () => {
      const [p, g] = await Promise.all([
        api<Player[]>(`/users/search?q=${encodeURIComponent(term)}`).catch(() => []),
        api<Game[]>(`/games/search?q=${encodeURIComponent(term)}`).catch(() => []),
      ]);
      setPlayers(p);
      setGames(g);
      setSearching(false);
    }, 250);
    return () => clearTimeout(t);
  }, [q]);

  const term = q.trim();
  return (
    <div className="stack" style={{ gap: 18, maxWidth: 760 }}>
      <h1>Search</h1>
      <input
        className="input"
        type="search"
        autoFocus
        placeholder="Players or games…"
        aria-label="Search players or games"
        value={q}
        onChange={(e) => setQ(e.target.value)}
      />
      {term.length < 2 ? (
        <p className="muted small">
          Find friends by name or @username, or look up any game. Or <Link href="/games">browse all games</Link>.
        </p>
      ) : (
        <>
          <section className="stack" style={{ gap: 8 }}>
            <h2>Players</h2>
            {players.length === 0 ? (
              <span className="muted small">{searching ? "Searching…" : "No players found."}</span>
            ) : (
              <div className="card stack" style={{ gap: 4, padding: 8 }}>
                {players.map((p) => (
                  <Link key={p.username} href={`/u/${p.username}`} className="dm-item" style={{ color: "var(--text)" }}>
                    <Avatar name={p.display_name} url={p.avatar_url} size={40} />
                    <span className="stack" style={{ gap: 0 }}>
                      <strong>{p.display_name}</strong>
                      <span className="muted small">
                        @{p.username} · {p.followers} {p.followers === 1 ? "follower" : "followers"}
                      </span>
                    </span>
                  </Link>
                ))}
              </div>
            )}
          </section>
          <section className="stack" style={{ gap: 8 }}>
            <h2>Games</h2>
            {games.length === 0 ? (
              <span className="muted small">{searching ? "Searching…" : "No games found."}</span>
            ) : (
              <div className="card stack" style={{ gap: 4, padding: 8 }}>
                {games.map((g) => (
                  <Link key={g.slug} href={`/g/${g.slug}`} className="dm-item" style={{ color: "var(--text)" }}>
                    <Cover title={g.title} slug={g.slug} url={g.cover_url} size={44} />
                    <span className="stack" style={{ gap: 0 }}>
                      <strong>{g.title}</strong>
                      <span className="muted small">{g.release_year ?? ""}</span>
                    </span>
                  </Link>
                ))}
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
}

export default function SearchPage() {
  return (
    <AppShell>
      <Search />
    </AppShell>
  );
}
