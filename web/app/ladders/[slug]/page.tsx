"use client";

// Full ladder for one game: platform, this month or all-time, hours or trophies.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, platformName, type Ladder, type LadderEntry } from "@/lib/api";

export default function LadderPage() {
  return (
    <AppShell>
      <LadderView />
    </AppShell>
  );
}

function LadderView() {
  const { slug } = useParams<{ slug: string }>();
  // ?platform=steam opens that platform's ladder (used by badges and notifications).
  const [platform, setPlatform] = useState<string | null>(() =>
    typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("platform"),
  );
  const [period, setPeriod] = useState<"month" | "all">("month");
  const [metric, setMetric] = useState<"hours" | "trophies">("hours");
  const [ladder, setLadder] = useState<Ladder | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Monthly trophy ladders aren't available yet, so trophies means all-time.
  const effectivePeriod = metric === "trophies" ? "all" : period;

  useEffect(() => {
    const q = new URLSearchParams({ period: effectivePeriod, metric });
    if (platform) q.set("platform", platform);
    setError(null);
    api<Ladder>(`/ladders/${slug}?${q}`)
      .then((l) => {
        setLadder(l);
        if (!platform) setPlatform(l.platform);
      })
      .catch((e) => setError(e instanceof ApiError ? e.message : "Couldn't load the ladder"));
  }, [slug, platform, effectivePeriod, metric]);

  const fmt = (e: LadderEntry) => (metric === "hours" ? `${(e.value / 60).toFixed(1)} h` : `${e.value} trophies`);
  const pill = (on: boolean) => ({ className: on ? "btn btn-primary" : "btn", style: { minHeight: 36, padding: "0 12px", fontSize: 13 } });
  const medals = ["var(--gold)", "var(--silver)", "var(--bronze)"];

  return (
    <div className="stack" style={{ gap: 20, maxWidth: 900 }}>
      <div className="stack" style={{ gap: 4 }}>
        <h1>{ladder?.game_title ?? "Ladder"}</h1>
        <span className="muted">
          Verified stats from linked accounts only.{" "}
          {effectivePeriod === "month" && ladder?.season_ends_at && (
            <>Season ends {new Date(ladder.season_ends_at).toLocaleDateString("en", { month: "long", day: "numeric" })}. </>
          )}
          <Link href={`/g/${slug}`}>Back to the community</Link>
        </span>
      </div>

      <div className="card row" style={{ gap: 18 }}>
        <div className="row" style={{ gap: 6 }}>
          <span className="muted small">Platform</span>
          {ladder?.platforms.map((p) => (
            <button key={p} {...pill(p === ladder.platform)} aria-pressed={p === ladder.platform} onClick={() => setPlatform(p)}>
              {platformName(p)}
            </button>
          ))}
        </div>
        <div className="row" style={{ gap: 6 }}>
          <span className="muted small">Season</span>
          <button {...pill(effectivePeriod === "month")} aria-pressed={effectivePeriod === "month"} disabled={metric === "trophies"} onClick={() => setPeriod("month")}>
            This month
          </button>
          <button {...pill(effectivePeriod === "all")} aria-pressed={effectivePeriod === "all"} onClick={() => setPeriod("all")}>
            All-time
          </button>
        </div>
        <div className="row" style={{ gap: 6 }}>
          <span className="muted small">Rank by</span>
          <button {...pill(metric === "hours")} aria-pressed={metric === "hours"} onClick={() => setMetric("hours")}>
            Hours
          </button>
          <button {...pill(metric === "trophies")} aria-pressed={metric === "trophies"} onClick={() => setMetric("trophies")}>
            Trophies
          </button>
        </div>
      </div>

      {error && <p className="error">{error}</p>}

      {ladder && ladder.entries.length === 0 && (
        <div className="card muted">
          Nobody is on this ladder yet. Link your {platformName(ladder.platform)} account in Settings to get on it.
        </div>
      )}

      {ladder && ladder.entries.length > 0 && (
        <div className="card" style={{ padding: 0, overflowX: "auto" }}>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 14 }}>
            <thead>
              <tr style={{ textAlign: "left", color: "var(--muted)", fontSize: 12 }}>
                <th scope="col" style={{ padding: "12px 16px", width: "14%" }}>Rank</th>
                <th scope="col" style={{ padding: "12px 16px" }}>Player</th>
                <th scope="col" style={{ padding: "12px 16px", textAlign: "right", width: "25%" }}>
                  {metric === "hours" ? "Hours" : "Trophies"}
                </th>
              </tr>
            </thead>
            <tbody>
              {ladder.entries.map((e) => {
                const mine = ladder.me?.username === e.username;
                return (
                  <tr key={e.username} style={{ borderTop: "1px solid var(--border)", background: mine ? "var(--selected)" : undefined }}>
                    <td style={{ padding: "12px 16px", fontFamily: "Space Grotesk", fontWeight: 700, color: e.rank <= 3 ? medals[e.rank - 1] : undefined }}>
                      #{e.rank}
                    </td>
                    <th scope="row" style={{ padding: "12px 16px", textAlign: "left", fontWeight: 600 }}>
                      <Link href={`/u/${e.username}`} className="row" style={{ color: "var(--text)", flexWrap: "nowrap" }}>
                        <Avatar name={e.display_name} url={e.avatar_url} size={30} />
                        {e.display_name}
                        {mine && <span className="chip">You</span>}
                      </Link>
                    </th>
                    <td style={{ padding: "12px 16px", textAlign: "right" }}>{fmt(e)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {ladder?.me && !ladder.entries.some((e) => e.username === ladder.me?.username) && (
        <div className="card row" style={{ justifyContent: "space-between", background: "var(--selected)" }}>
          <strong>Your place: #{ladder.me.rank}</strong>
          <span>{fmt(ladder.me)}</span>
        </div>
      )}
      <p className="muted small" style={{ margin: 0 }}>
        The top 3 when a month ends win a gold, silver or bronze badge for this game and platform. Unusual jumps (more playtime
        than time passed) don&apos;t count.
      </p>
    </div>
  );
}
