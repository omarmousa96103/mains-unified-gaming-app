"use client";

// Browse and search every game. Each one opens its community.

import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import { api, type Game } from "@/lib/api";

export default function GamesPage() {
  return (
    <AppShell>
      <Games />
    </AppShell>
  );
}

function Games() {
  const [q, setQ] = useState("");
  const [games, setGames] = useState<Game[] | null>(null);

  useEffect(() => {
    const t = setTimeout(() => {
      api<Game[]>(`/games/search?q=${encodeURIComponent(q)}&limit=48`).then(setGames).catch(() => setGames([]));
    }, 200);
    return () => clearTimeout(t);
  }, [q]);

  return (
    <div className="stack">
      <input className="input" type="search" placeholder="Search every game" aria-label="Search every game" value={q} onChange={(e) => setQ(e.target.value)} />
      <div className="posters dense">
        {games?.map((g) => (
          <figure key={g.id}>
            <GameTile title={g.title} slug={g.slug} coverUrl={g.cover_url} href={`/g/${g.slug}`} />
            <figcaption>
              <b>{g.title}</b>
              {g.release_year}
            </figcaption>
          </figure>
        ))}
      </div>
      {games?.length === 0 && <p className="muted">No games match that search.</p>}
    </div>
  );
}
