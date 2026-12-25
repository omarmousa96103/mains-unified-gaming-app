"use client";

// "Friends' activity" on the home page: what people you follow played lately, the most played
// game this week, and games they just completed. Verified data from linked platforms only.

import Link from "next/link";
import { useEffect, useState } from "react";
import { Avatar } from "@/components/PostCard";
import { api, duration, platformName, timeAgo, type Activity } from "@/lib/api";

export default function FriendsActivity() {
  const [a, setA] = useState<Activity | null>(null);
  useEffect(() => {
    api<Activity>("/activity").then(setA).catch(() => {});
  }, []);
  if (!a) return null;

  // Latest session per player and game, so one long evening doesn't fill the list.
  const seen = new Set<string>();
  const sessions = a.sessions.filter((s) => {
    const key = `${s.player.username}/${s.game.slug}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  const empty = sessions.length === 0 && a.completions.length === 0 && a.weekly_players.length === 0;

  return (
    <div className="card stack" style={{ gap: 12 }}>
      <h2 style={{ fontSize: 15 }}>Friends&apos; activity</h2>
      {empty ? (
        <span className="muted small">
          When people you follow link their platforms and play, you&apos;ll see their sessions and weekly top games here.
        </span>
      ) : (
        <>
          {a.top_game && (
            <Link href={`/g/${a.top_game.game.slug}`} className="small" style={{ color: "var(--text)" }}>
              🔥 <strong>{a.top_game.game.title}</strong> was your people&apos;s most played game this week
              <span className="muted">
                {" "}
                · {duration(a.top_game.minutes)} by {a.top_game.players} {a.top_game.players === 1 ? "player" : "players"}
              </span>
            </Link>
          )}
          {a.completions.map((c) => (
            <div key={`c-${c.player.username}-${c.game.slug}`} className="row small" style={{ gap: 10, flexWrap: "nowrap" }}>
              <Avatar name={c.player.display_name} url={c.player.avatar_url} size={30} />
              <span>
                <Link href={`/u/${c.player.username}`}><strong>{c.player.display_name}</strong></Link> just completed{" "}
                <Link href={`/g/${c.game.slug}`}>{c.game.title}</Link>
                <span className="muted"> · all {c.trophies} {c.platform === "psn" ? "trophies" : "achievements"} · {timeAgo(c.at)}</span>
              </span>
            </div>
          ))}
          {a.weekly_players.slice(0, 3).map((w) => (
            <div key={`w-${w.player.username}`} className="row small" style={{ gap: 10, flexWrap: "nowrap" }}>
              <Avatar name={w.player.display_name} url={w.player.avatar_url} size={30} />
              <span>
                <Link href={`/u/${w.player.username}`}><strong>{w.player.display_name}</strong></Link> played{" "}
                <Link href={`/g/${w.game.slug}`}>{w.game.title}</Link> the most this week
                <span className="muted"> · {duration(w.minutes)}</span>
              </span>
            </div>
          ))}
          {sessions.length > 0 && (
            <div className="stack" style={{ gap: 8, borderTop: "1px solid var(--border)", paddingTop: 10 }}>
              <span className="muted" style={{ fontSize: 12 }}>Latest sessions</span>
              {sessions.slice(0, 5).map((s) => (
                <div key={`s-${s.player.username}-${s.game.slug}`} className="row small" style={{ gap: 10, flexWrap: "nowrap" }}>
                  <Avatar name={s.player.display_name} url={s.player.avatar_url} size={30} />
                  <span>
                    <Link href={`/u/${s.player.username}`}><strong>{s.player.display_name}</strong></Link> played{" "}
                    <Link href={`/g/${s.game.slug}`}>{s.game.title}</Link>
                    <span className="muted">
                      {" "}
                      · {duration(s.minutes)} on {platformName(s.platform)} · {timeAgo(s.ended_at)}
                    </span>
                  </span>
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}
