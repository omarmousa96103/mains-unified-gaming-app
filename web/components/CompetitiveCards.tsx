"use client";

// Competitive stats on a profile.

import { useEffect, useState } from "react";
import { api, type Competitive } from "@/lib/api";
import { GAMES } from "@/components/CompetitiveSettings";

function lines(c: Competitive): [string, string][] {
  const s = c.stats;
  const v = (k: string) => (s[k] === null || s[k] === undefined || s[k] === "" ? null : String(s[k]));
  const all: [string, string | null][] =
    c.game === "cs2"
      ? [["FACEIT level", v("level")], ["Elo", v("elo")], ["K/D", v("kd")], ["Win rate", v("win_rate") && `${v("win_rate")}%`], ["Matches", v("matches")]]
      : c.game === "fortnite"
        ? [["Wins", v("wins")], ["K/D", v("kd")], ["Win rate", v("win_rate") && `${v("win_rate")}%`], ["Matches", v("matches")]]
        : [["Rank", [v("rank"), v("division")].filter(Boolean).join(" ") || null], ["RP", v("rank_score")], ["Level", v("level")]];
  return all.filter((x): x is [string, string] => !!x[1]);
}

export default function CompetitiveCards({ username }: { username: string }) {
  const [items, setItems] = useState<Competitive[]>([]);
  useEffect(() => {
    api<Competitive[]>(`/users/${username}/competitive`).then(setItems).catch(() => {});
  }, [username]);
  if (items.length === 0) return null;
  return (
    <section className="stack" style={{ gap: 10 }}>
      <h2>Competitive</h2>
      <div className="row" style={{ gap: 10, alignItems: "stretch" }}>
        {items.map((c) => (
          <div key={c.game} className="card stack" style={{ gap: 6, flex: "1 1 220px" }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <strong>{GAMES.find((g) => g.id === c.game)?.name}</strong>
              <span className="chip" title={c.verified ? "Proven to be theirs" : "Name entered by the player; can't be proven"}>
                {c.verified ? "✓ Verified" : "Not verified"}
              </span>
            </div>
            <span className="muted small">{c.handle}</span>
            <div className="stat-row">
              {lines(c).map(([k, val]) => (
                <span key={k}>
                  <strong>{val}</strong> <span className="muted">{k}</span>
                </span>
              ))}
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}
