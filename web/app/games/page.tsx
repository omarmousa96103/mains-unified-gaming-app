"use client";

// Browse and search every game. Each one opens its community.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import { api, platformName, type Game } from "@/lib/api";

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
    <div className="stack" style={{ gap: 20, maxWidth: 1100 }}>
      <h1>Games</h1>
      <label className="field" style={{ fontWeight: 400 }}>
        <span style={{ position: "absolute", left: -9999 }}>Search games</span>
        <input className="input" type="search" placeholder="Search every game…" value={q} onChange={(e) => setQ(e.target.value)} />
      </label>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", gap: 12 }}>
        {games?.map((g) => (
          <Link key={g.id} href={`/g/${g.slug}`} className="card row" style={{ padding: 12, color: "var(--text)", flexWrap: "nowrap", textDecoration: "none" }}>
            <Cover title={g.title} slug={g.slug} url={g.cover_url} />
            <span className="stack" style={{ gap: 4, minWidth: 0 }}>
              <span style={{ fontWeight: 600 }}>{g.title}</span>
              <span className="muted small">
                {[g.release_year, g.platforms.map(platformName).join(" · ")].filter(Boolean).join(" · ")}
              </span>
              {g.total_rating != null && <span className="small">★ {Math.round(g.total_rating)}/100</span>}
            </span>
          </Link>
        ))}
      </div>
      {games?.length === 0 && <p className="muted">No games match that search.</p>}
    </div>
  );
}
