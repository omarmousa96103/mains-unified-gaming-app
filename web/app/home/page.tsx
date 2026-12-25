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
    <div className="two">
      <div>
        <DmStrip />
        <FriendsActivity />
        {joined > 0 && (
          <p className="note" role="status">
            You joined {joined} {joined === 1 ? "community" : "communities"}. Say hi in the chat.
          </p>
        )}

        <div className="tabs" role="tablist" aria-label="Feed" style={{ marginTop: 4 }}>
          {([
            ["all", "All"],
            ["friends", "Following"],
            ["communities", "Communities"],
          ] as [Filter, string][]).map(([id, label]) => (
            <button key={id} role="tab" aria-selected={filter === id} onClick={() => setFilter(id)}>
              {label}
            </button>
          ))}
        </div>

        {posts === null && <p className="card muted">Loading…</p>}
        {posts?.length === 0 && (
          <p className="card muted">
            Nothing here yet. <Link href="/communities">Join a community</Link> or <Link href="/search">find a friend</Link> to fill
            your feed.
          </p>
        )}
        {posts?.map((p) => (
          <PostCard key={p.id} post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
        ))}
        {cursor && (
          <button className="btn" style={{ margin: "14px auto", display: "flex" }} onClick={more}>
            Show more
          </button>
        )}
      </div>

      {/* Computers only: on phones these live in the Profile and Communities tabs. */}
      <aside className="desktop-only stack" style={{ gap: 24 }}>
        <section>
          <div className="row between" style={{ marginBottom: 10 }}>
            <h2>Your mains</h2>
            <Link href="/onboarding" className="small muted">
              Edit
            </Link>
          </div>
          <div className="posters" style={{ gridTemplateColumns: "1fr 1fr", gap: 10 }}>
            {top4?.map((g) => <GameTile key={g.game_id} title={g.title} slug={g.slug} coverUrl={g.cover_url} href={`/g/${g.slug}`} />)}
          </div>
        </section>
        <section className="stack" style={{ gap: 7 }}>
          <h2>Your communities</h2>
          {communities?.map((c) => (
            <Link key={c.community_id} href={`/g/${c.game_slug}`} className="row between nowrap">
              <span className="preview">{c.game_title}</span>
              <span className="muted small">{c.member_count.toLocaleString()}</span>
            </Link>
          ))}
        </section>
      </aside>
    </div>
  );
}
