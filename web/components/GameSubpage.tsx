"use client";

// The top of a game's Reviews, Members and Lists pages: the game (press it to go back) and the page's name.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import { api, type GamePage } from "@/lib/api";

export default function GameSubpage({ title, children }: { title: string; children: (game: GamePage) => React.ReactNode }) {
  return (
    <AppShell>
      <Inside title={title}>{children}</Inside>
    </AppShell>
  );
}

function Inside({ title, children }: { title: string; children: (game: GamePage) => React.ReactNode }) {
  const { slug } = useParams<{ slug: string }>();
  const [game, setGame] = useState<GamePage | null | "gone">(null);
  useEffect(() => {
    api<GamePage>(`/games/${slug}`).then(setGame).catch(() => setGame("gone"));
  }, [slug]);
  if (game === "gone") return <p className="muted">We couldn&apos;t find that game.</p>;
  if (!game) return <p className="muted">Loading…</p>;
  return (
    <div className="narrow">
      <Link href={`/g/${slug}`} className="row nowrap subhead">
        <Cover title={game.title} slug={game.slug} url={game.cover_url} size={44} />
        <span style={{ minWidth: 0 }}>
          <h1>{title}</h1>
          <span className="muted small">{game.title}</span>
        </span>
      </Link>
      {children(game)}
    </div>
  );
}
