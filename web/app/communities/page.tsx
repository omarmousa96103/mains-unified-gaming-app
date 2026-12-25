"use client";

// Your communities, and popular ones to discover.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import { api, type MyCommunity } from "@/lib/api";

type Popular = { game_title: string; game_slug: string; cover_url: string | null; member_count: number; posts_this_week: number };

function Communities() {
  const [mine, setMine] = useState<MyCommunity[] | null>(null);
  const [popular, setPopular] = useState<Popular[] | null>(null);
  useEffect(() => {
    api<MyCommunity[]>("/me/communities").then(setMine);
    api<Popular[]>("/communities/popular").then(setPopular);
  }, []);
  const joined = new Set(mine?.map((c) => c.game_slug));

  const row = (slug: string, title: string, cover: string | null, sub: string, extra?: React.ReactNode) => (
    <Link key={slug} href={`/g/${slug}`} className="dm-item" style={{ color: "var(--text)" }}>
      <Cover title={title} slug={slug} url={cover} size={48} />
      <span className="stack" style={{ gap: 0, flex: 1, minWidth: 0 }}>
        <strong>{title}</strong>
        <span className="muted small">{sub}</span>
      </span>
      {extra}
    </Link>
  );

  return (
    <div className="stack" style={{ gap: 20, maxWidth: 760 }}>
      <h1>Communities</h1>
      <section className="stack" style={{ gap: 8 }}>
        <h2>Yours</h2>
        {mine === null ? (
          <span className="muted">Loading…</span>
        ) : mine.length === 0 ? (
          <div className="card muted small">
            You haven&apos;t joined any yet. Pick your <Link href="/onboarding">Top 4</Link> to join their communities, or explore below.
          </div>
        ) : (
          <div className="card stack" style={{ gap: 4, padding: 8 }}>
            {mine.map((c) =>
              row(
                c.game_slug,
                c.game_title,
                c.cover_url,
                `${c.member_count.toLocaleString()} members`,
                c.role !== "member" ? <span className="chip">Mod</span> : c.source === "top4" ? <span className="chip">Top 4</span> : null,
              ),
            )}
          </div>
        )}
      </section>
      <section className="stack" style={{ gap: 8 }}>
        <h2>Popular</h2>
        {popular === null ? (
          <span className="muted">Loading…</span>
        ) : (
          <div className="card stack" style={{ gap: 4, padding: 8 }}>
            {popular.map((c) =>
              row(
                c.game_slug,
                c.game_title,
                c.cover_url,
                `${c.member_count.toLocaleString()} members${c.posts_this_week ? ` · ${c.posts_this_week} posts this week` : ""}`,
                joined.has(c.game_slug) ? <span className="chip">Joined</span> : null,
              ),
            )}
          </div>
        )}
        <span className="small">
          Looking for another game? <Link href="/search">Search</Link> — every game has a community.
        </span>
      </section>
    </div>
  );
}

export default function CommunitiesPage() {
  return (
    <AppShell>
      <Communities />
    </AppShell>
  );
}
