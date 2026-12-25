"use client";

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import FriendsActivity from "@/components/FriendsActivity";
import DmStrip from "@/components/DmStrip";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import PostCard from "@/components/PostCard";
import { api, type MyCommunity, type Page, type Post, type TopGame } from "@/lib/api";
import { useAuth } from "@/lib/auth";

type Filter = "all" | "friends" | "communities";

export default function HomePage() {
  return (
    <AppShell>
      <Suspense>
        <Home />
      </Suspense>
    </AppShell>
  );
}

function Home() {
  const { me } = useAuth();
  const joined = Number(useSearchParams().get("joined") ?? 0);
  const [top4, setTop4] = useState<TopGame[] | null>(null);
  const [communities, setCommunities] = useState<MyCommunity[] | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [posts, setPosts] = useState<Post[] | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);

  useEffect(() => {
    api<TopGame[]>("/me/top4").then(setTop4);
    api<MyCommunity[]>("/me/communities").then(setCommunities);
  }, []);

  useEffect(() => {
    setPosts(null);
    api<Page<Post>>(`/feed?filter=${filter}`).then((p) => {
      setPosts(p.items);
      setCursor(p.next_cursor);
    });
  }, [filter]);

  async function more() {
    if (!cursor) return;
    const p = await api<Page<Post>>(`/feed?filter=${filter}&cursor=${encodeURIComponent(cursor)}`);
    setPosts([...(posts ?? []), ...p.items]);
    setCursor(p.next_cursor);
  }

  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 28, alignItems: "flex-start" }}>
      <section className="stack" style={{ flex: "999 1 480px", minWidth: 0 }}>
        <h1 className="desktop-only">Home</h1>
        <DmStrip />
        {joined > 0 && (
          <div className="card" role="status" style={{ borderColor: "var(--accent)" }}>
            You joined {joined} {joined === 1 ? "community" : "communities"}. Welcome in, {me?.display_name}!
          </div>
        )}

        <div className="row" role="tablist" aria-label="Feed filter" style={{ gap: 8 }}>
          {([
            ["all", "Everything"],
            ["friends", "People I follow"],
            ["communities", "My communities"],
          ] as [Filter, string][]).map(([id, label]) => (
            <button
              key={id}
              role="tab"
              aria-selected={filter === id}
              className={filter === id ? "btn btn-primary" : "btn"}
              style={{ borderRadius: 999, minHeight: 40 }}
              onClick={() => setFilter(id)}
            >
              {label}
            </button>
          ))}
        </div>

        {posts === null && <p className="muted">Loading…</p>}
        {posts?.length === 0 && (
          <div className="card stack" style={{ gap: 8 }}>
            <strong>Your feed is empty</strong>
            <span className="muted">
              Posts from your communities and from people you follow show up here.{" "}
              <Link href="/games">Find a game community</Link> or post in one of yours.
            </span>
          </div>
        )}
        {posts?.map((p) => (
          <PostCard key={p.id} post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
        ))}
        {cursor && (
          <button className="btn" onClick={more}>
            Load more
          </button>
        )}
      </section>

      <aside className="stack" style={{ flex: "1 1 280px", minWidth: 0 }}>
        <FriendsActivity />
        <div className="card stack" style={{ gap: 12 }}>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h2 style={{ fontSize: 15 }}>Your mains</h2>
            <Link href="/onboarding" className="small">
              Edit
            </Link>
          </div>
          {top4?.length === 0 && (
            <span className="muted small">
              No mains yet. <Link href="/onboarding">Pick your Top 4</Link>
            </span>
          )}
          <div style={{ display: "grid", gridTemplateColumns: "repeat(2, minmax(0, 1fr))", gap: 10 }}>
            {top4?.map((g) => (
              <GameTile key={g.game_id} title={g.title} slug={g.slug} label={`#${g.position}`} coverUrl={g.cover_url} href={`/g/${g.slug}`} />
            ))}
          </div>
        </div>
        <div className="card stack" style={{ gap: 12 }}>
          <h2 style={{ fontSize: 15 }}>Your communities</h2>
          {communities?.length === 0 && (
            <span className="muted small">
              None yet. <Link href="/games">Browse games</Link>
            </span>
          )}
          {communities?.map((c) => (
            <Link key={c.community_id} href={`/g/${c.game_slug}`} className="stack" style={{ gap: 0, color: "var(--text)" }}>
              <span style={{ fontWeight: 600 }}>{c.game_title}</span>
              <span className="muted small">
                {c.member_count.toLocaleString()} {c.member_count === 1 ? "member" : "members"}
              </span>
            </Link>
          ))}
        </div>
      </aside>
    </div>
  );
}
