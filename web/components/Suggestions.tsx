"use client";

// Fills an empty feed on Home: communities to join and players to follow.
// The API decides who is suggested (never anyone under 18, see backend/src/routes/suggestions.rs).

import Link from "next/link";
import { useEffect, useState } from "react";
import GameTile from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, type SuggestedPlayer, type Suggestions as Data } from "@/lib/api";

function why(p: SuggestedPlayer) {
  if (p.mains.length > 2) return `${p.mains.length} of the same mains as you`;
  if (p.mains.length > 0) return `Also mains ${p.mains.join(" and ")}`;
  if (p.communities > 0) return `In ${p.communities === 1 ? "one" : p.communities} of your communities`;
  return `@${p.username}`;
}

const INTRO = {
  all: "Nothing here yet. Join a community or follow someone, and their posts show up here.",
  friends: "Posts from players you follow show up here.",
  communities: "No posts in your communities yet. Start the conversation in one, or join another.",
};

export default function Suggestions({ show, onRefresh }: { show: keyof typeof INTRO; onRefresh: () => void }) {
  const [data, setData] = useState<Data | null>(null);
  const [done, setDone] = useState<Set<string>>(new Set()); // joined communities and followed players
  const [changed, setChanged] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api<Data>("/me/suggestions").then(setData).catch(() => {});
  }, []);

  async function toggle(key: string, path: string) {
    const on = done.has(key);
    setError(null);
    try {
      await api(path, { method: on ? "DELETE" : "POST" });
      setDone((d) => {
        const next = new Set(d);
        if (on) next.delete(key);
        else next.add(key);
        return next;
      });
      setChanged(true);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "That didn't work. Try again.");
    }
  }

  const communities = show === "friends" ? [] : (data?.communities ?? []);
  const players = show === "communities" ? [] : (data?.players ?? []);

  return (
    <div className="stack" style={{ gap: 20, paddingTop: 14 }}>
      <p className="muted">
        {INTRO[show]} {show !== "communities" && <Link href="/search">Find a friend</Link>}
      </p>
      {changed && (
        <button className="btn btn-primary" style={{ alignSelf: "flex-start" }} onClick={onRefresh}>
          Show my feed
        </button>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}

      {communities.length > 0 && (
        <section className="stack" style={{ gap: 10 }}>
          <h2>Communities to join</h2>
          <div className="posters suggested">
            {communities.map((c) => {
              const on = done.has(c.slug);
              return (
                <figure key={c.slug}>
                  <GameTile title={c.title} slug={c.slug} coverUrl={c.cover_url} href={`/g/${c.slug}`} />
                  <figcaption>{c.member_count > 0 ? `${c.member_count.toLocaleString()} ${c.member_count === 1 ? "member" : "members"}` : "Be the first"}</figcaption>
                  <button className="btn" aria-pressed={on} aria-label={`${on ? "Leave" : "Join"} ${c.title}`} onClick={() => toggle(c.slug, `/communities/${c.slug}/membership`)}>
                    {on ? "Joined" : "Join"}
                  </button>
                </figure>
              );
            })}
          </div>
        </section>
      )}

      {players.length > 0 && (
        <section>
          <h2 style={{ marginBottom: 4 }}>Players to follow</h2>
          {players.map((p) => {
            const key = `@${p.username}`;
            const on = done.has(key);
            return (
              <div key={p.username} className="member-row">
                <Link href={`/u/${p.username}`} className="dm-item">
                  <Avatar name={p.display_name} url={p.avatar_url} size={38} />
                  <span className="txt">
                    <strong className="preview">{p.display_name}</strong>
                    <span className="muted small preview">{why(p)}</span>
                  </span>
                </Link>
                <button className="btn" aria-pressed={on} aria-label={`${on ? "Unfollow" : "Follow"} ${p.display_name}`} onClick={() => toggle(key, `/users/${p.username}/follow`)}>
                  {on ? "Following" : "Follow"}
                </button>
              </div>
            );
          })}
        </section>
      )}
    </div>
  );
}
