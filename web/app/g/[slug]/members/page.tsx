"use client";

// Everyone who played this game. People who keep their activity private are counted, not named.

import Link from "next/link";
import { useEffect, useState } from "react";
import GameSubpage from "@/components/GameSubpage";
import { Avatar } from "@/components/PostCard";
import { useAuth } from "@/lib/auth";
import { Stars } from "@/components/Stars";
import { api, duration, type GamePlayers } from "@/lib/api";

export default function MembersPage() {
  return <GameSubpage title="Members">{(game) => <Members slug={game.slug} />}</GameSubpage>;
}

function Members({ slug }: { slug: string }) {
  const { me } = useAuth();
  const [data, setData] = useState<GamePlayers | null>(null);
  useEffect(() => {
    api<GamePlayers>(`/games/${slug}/players`).then(setData).catch(() => setData({ items: [], total: 0, shown: 0 }));
  }, [slug]);
  if (!data) return <p className="muted">Loading…</p>;
  const played = data.items.some((p) => p.username === me?.username);
  const hidden = data.total - data.shown;
  async function more() {
    if (!data) return;
    const next = await api<GamePlayers>(`/games/${slug}/players?offset=${data.items.length}`);
    setData({ ...next, items: [...data.items, ...next.items] });
  }
  return (
    <>
      <p className="card muted">
        {data.total === 0 ? "Nobody has logged it yet." : `${data.total.toLocaleString()} ${data.total === 1 ? "person has" : "people have"} played it`}
      </p>
      {data.items.map((p) => (
        <div key={p.username} className="member-row">
        <Link href={`/u/${p.username}`} className="dm-item">
          <Avatar name={p.display_name} url={p.avatar_url} size={36} />
          <span className="txt">
            <strong>{p.display_name}</strong>
            <span className="muted small">{p.minutes ? `${duration(p.minutes)} played` : `@${p.username}`}</span>
          </span>
          <Stars rating={p.rating} size={15} />
        </Link>
          {played && p.username !== me?.username && (
            <Link href={`/u/${p.username}/head-2-head/${slug}`} className="btn" aria-label={`Head 2 Head with ${p.display_name}`}>
              H2H
            </Link>
          )}
        </div>
      ))}
      {data.items.length < data.shown && (
        <button className="btn" style={{ margin: "14px auto", display: "flex" }} onClick={more}>Show more</button>
      )}
      {hidden > 0 && (
        <p className="muted small" style={{ paddingTop: 12 }}>
          {hidden.toLocaleString()} {data.shown > 0 && "more "}{hidden === 1 ? "keeps" : "keep"} their activity private.
        </p>
      )}
    </>
  );
}
