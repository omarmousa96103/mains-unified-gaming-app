"use client";

// Your communities, and popular ones to discover.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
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
  const discover = popular?.filter((c) => !joined.has(c.game_slug));

  const tile = (slug: string, title: string, cover: string | null, sub: string) => (
    <figure key={slug}>
      <GameTile title={title} slug={slug} coverUrl={cover} href={`/g/${slug}`} />
      <figcaption>{sub}</figcaption>
    </figure>
  );
  const members = (n: number) => `${n.toLocaleString()} ${n === 1 ? "member" : "members"}`;

  return (
    <div className="stack" style={{ gap: 22 }}>
      <section className="stack" style={{ gap: 10 }}>
        <h2>Your communities</h2>
        {mine?.length === 0 && (
          <p className="muted">
            None yet. Pick your <Link href="/onboarding">Top 4</Link> and you&apos;ll join theirs, or start with one below.
          </p>
        )}
        <div className="posters dense">
          {mine?.map((c) => tile(c.game_slug, c.game_title, c.cover_url, c.role !== "member" ? "You moderate" : members(c.member_count)))}
        </div>
      </section>
      {!!discover?.length && (
        <section className="stack" style={{ gap: 10 }}>
          <h2>Popular on Mains</h2>
          <div className="posters dense">{discover.map((c) => tile(c.game_slug, c.game_title, c.cover_url, members(c.member_count)))}</div>
        </section>
      )}
      <Link href="/games" className="nav-row">
        All games
      </Link>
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
