"use client";

// Search players and games in one place.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import GameTile, { Cover } from "@/components/GameTile";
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
  const none = !searching && players.length === 0 && games.length === 0;
  return (
    <div className="narrow">
      <input
        className="input"
        type="search"
        autoFocus
        placeholder="Players or games"
        aria-label="Search players or games"
        value={q}
        onChange={(e) => setQ(e.target.value)}
      />
      {term.length < 2 ? (
        <Browse />
      ) : (
        <div style={{ paddingTop: 6 }}>
          {none && <p className="card muted">Nothing found for “{term}”.</p>}
          {games.map((g) => (
            <Link key={g.slug} href={`/g/${g.slug}`} className="dm-item">
              <Cover title={g.title} slug={g.slug} url={g.cover_url} size={36} />
              <span className="txt">
                <strong>{g.title}</strong>
                <span className="muted small">{g.release_year ?? "Not released yet"}</span>
              </span>
            </Link>
          ))}
          {players.map((p) => (
            <Link key={p.username} href={`/u/${p.username}`} className="dm-item">
              <Avatar name={p.display_name} url={p.avatar_url} size={36} />
              <span className="txt">
                <strong>{p.display_name}</strong>
                <span className="muted small">@{p.username}</span>
              </span>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}

// Before you type: popular games to tap on.
function Browse() {
  const [games, setGames] = useState<Game[]>([]);
  useEffect(() => {
    api<Game[]>("/games/search?q=&limit=12").then(setGames).catch(() => {});
  }, []);
  return (
    <section className="stack" style={{ gap: 10, paddingTop: 18 }}>
      <h2>Popular games</h2>
      <div className="posters">
        {games.map((g) => (
          <GameTile key={g.slug} title={g.title} slug={g.slug} coverUrl={g.cover_url} href={`/g/${g.slug}`} />
        ))}
      </div>
      <Link href="/games" className="nav-row">
        All games
      </Link>
    </section>
  );
}

export default function SearchPage() {
  return (
    <AppShell>
      <Search />
    </AppShell>
  );
}
