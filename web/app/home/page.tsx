"use client";

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import { api, type MyCommunity, type TopGame } from "@/lib/api";
import { useAuth } from "@/lib/auth";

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

  useEffect(() => {
    api<TopGame[]>("/me/top4").then(setTop4);
    api<MyCommunity[]>("/me/communities").then(setCommunities);
  }, []);

  async function leave(slug: string) {
    await api(`/communities/${slug}/membership`, { method: "DELETE" });
    setCommunities((c) => c?.filter((x) => x.game_slug !== slug) ?? null);
  }

  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 28, alignItems: "flex-start" }}>
      <section className="stack" style={{ flex: "999 1 480px", minWidth: 0 }}>
        <h1>Home</h1>
        {joined > 0 && (
          <div className="card" role="status" style={{ borderColor: "var(--accent)" }}>
            You joined {joined} {joined === 1 ? "community" : "communities"}. Welcome in!
          </div>
        )}
        <div className="card stack">
          <h2>Hey {me?.display_name}</h2>
          <p className="muted" style={{ margin: 0 }}>
            Your feed will show friends&apos; sessions, platinums, ladder moves and community posts. It arrives with the
            next build, once posts and platform linking are in.
          </p>
        </div>

        <div className="stack">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h2>Your mains</h2>
            <Link href="/onboarding" className="small">
              Edit
            </Link>
          </div>
          {top4 && top4.length === 0 && (
            <p className="muted">
              No mains yet. <Link href="/onboarding">Pick your Top 4</Link>
            </p>
          )}
          <div className="grid4">
            {top4?.map((g) => <GameTile key={g.game_id} title={g.title} slug={g.slug} label={`#${g.position}`} />)}
          </div>
        </div>
      </section>

      <aside className="stack" style={{ flex: "1 1 260px", minWidth: 0 }}>
        <div className="card stack" style={{ gap: 12 }}>
          <h2 style={{ fontSize: 15 }}>Your communities</h2>
          {communities?.length === 0 && <p className="muted small" style={{ margin: 0 }}>None yet.</p>}
          {communities?.map((c) => (
            <div key={c.community_id} className="row" style={{ justifyContent: "space-between", flexWrap: "nowrap" }}>
              <span className="stack" style={{ gap: 0, minWidth: 0 }}>
                <span style={{ fontWeight: 600 }}>{c.game_title}</span>
                <span className="muted small">
                  {c.member_count.toLocaleString()} {c.member_count === 1 ? "member" : "members"}
                  {c.source === "top4" ? " · from your Top 4" : ""}
                </span>
              </span>
              <button className="btn" style={{ minHeight: 34, padding: "0 10px", fontSize: 13 }} onClick={() => leave(c.game_slug)}>
                Leave
              </button>
            </div>
          ))}
        </div>
      </aside>
    </div>
  );
}
