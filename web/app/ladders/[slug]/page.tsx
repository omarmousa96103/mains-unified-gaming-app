"use client";

// Full ladder for one game: platform, this month or all-time, hours or trophies.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import LadderList from "@/components/LadderList";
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

  const fmt = (e: LadderEntry) => (metric === "hours" ? `${(e.value / 60).toFixed(1)} h` : String(e.value));

  return (
    <div className="narrow stack">
      <div>
        <h1>{ladder?.game_title ?? "Ladder"}</h1>
        <span className="muted small">
          <Link href={`/g/${slug}`}>Community</Link>
          {effectivePeriod === "month" &&
            ladder?.season_ends_at &&
            `, season ends ${new Date(ladder.season_ends_at).toLocaleDateString("en", { month: "long", day: "numeric" })}`}
        </span>
      </div>

      <div className="row" style={{ gap: 8 }}>
        <div className="seg" aria-label="Platform">
          {ladder?.platforms.map((p) => (
            <button key={p} aria-pressed={p === ladder.platform} onClick={() => setPlatform(p)}>
              {platformName(p)}
            </button>
          ))}
        </div>
        <div className="seg" aria-label="Season">
          <button aria-pressed={effectivePeriod === "month"} disabled={metric === "trophies"} onClick={() => setPeriod("month")}>
            Month
          </button>
          <button aria-pressed={effectivePeriod === "all"} onClick={() => setPeriod("all")}>
            All time
          </button>
        </div>
        <div className="seg" aria-label="Rank by">
          <button aria-pressed={metric === "hours"} onClick={() => setMetric("hours")}>
            Hours
          </button>
          <button aria-pressed={metric === "trophies"} onClick={() => setMetric("trophies")}>
            Trophies
          </button>
        </div>
      </div>

      {error && <p className="error">{error}</p>}
      {ladder && ladder.entries.length === 0 && (
        <p className="muted">
          Nobody is on this ladder yet. Link your {platformName(ladder.platform)} account in <Link href="/settings">Settings</Link> to be
          first.
        </p>
      )}
      {ladder && ladder.entries.length > 0 && <LadderList entries={ladder.entries} me={ladder.me?.username} format={fmt} />}
      {ladder?.me && !ladder.entries.some((e) => e.username === ladder.me?.username) && <LadderList entries={[ladder.me]} me={ladder.me.username} format={fmt} />}
      <p className="muted small">
        Only verified playtime from linked accounts counts, and impossible jumps are left out. The top three each month win a badge.
      </p>
    </div>
  );
}
