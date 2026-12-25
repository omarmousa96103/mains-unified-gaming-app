"use client";

// "Friends are playing" on Home: one poster per friend and game, with how long they played.
// A game they just completed says so. Verified data from linked platforms only.

import Link from "next/link";
import { useEffect, useState } from "react";
import { Poster } from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import { api, duration, timeAgo, type Activity, type Author, type GameRef } from "@/lib/api";

type Item = { player: Author; game: GameRef; line: string };

export default function FriendsActivity() {
  const [a, setA] = useState<Activity | null>(null);
  useEffect(() => {
    api<Activity>("/activity").then(setA).catch(() => {});
  }, []);
  if (!a) return null;

  // One entry per friend and game. Finishing a game beats having played it.
  const items: Item[] = [];
  const seen = new Set<string>();
  const add = (i: Item) => {
    const key = `${i.player.username}/${i.game.slug}`;
    if (!seen.has(key)) {
      seen.add(key);
      items.push(i);
    }
  };
  a.completions.forEach((c) => add({ ...c, line: `Completed ${timeAgo(c.at)}` }));
  a.sessions.forEach((s) => add({ ...s, line: `${duration(s.minutes)}, ${timeAgo(s.ended_at)}` }));
  if (items.length === 0) return null;

  return (
    <section className="section" style={{ borderTop: 0 }}>
      <div className="head">
        <h2>Friends are playing</h2>
      </div>
      <div className="reel">
        {items.slice(0, 12).map((i) => (
          <figure key={`${i.player.username}/${i.game.slug}`}>
            <span style={{ position: "relative", display: "block" }}>
              <Link href={`/g/${i.game.slug}`} aria-label={i.game.title}>
                <Poster title={i.game.title} slug={i.game.slug} url={i.game.cover_url} />
              </Link>
              <Link href={`/u/${i.player.username}`} className="who" aria-label={i.player.display_name}>
                <Avatar name={i.player.display_name} url={i.player.avatar_url} size={26} />
              </Link>
            </span>
            <figcaption>
              <b>{i.player.display_name.split(" ")[0]}</b>
              {i.line}
            </figcaption>
          </figure>
        ))}
      </div>
    </section>
  );
}
