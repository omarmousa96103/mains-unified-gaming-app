// Monthly ladder badges on a profile: gold / silver / bronze for a game on a platform.

import Link from "next/link";
import { platformName, seasonName, type Badge } from "@/lib/api";

const PLACE = { 1: ["Gold", "var(--gold)"], 2: ["Silver", "var(--silver)"], 3: ["Bronze", "var(--bronze)"] } as const;

export default function Badges({ badges }: { badges: Badge[] }) {
  if (badges.length === 0) return null;
  return (
    <section className="section">
      <div className="head">
        <h2>Ladder badges</h2>
      </div>
      <div className="stack" style={{ gap: 10 }}>
        {badges.map((b) => {
          const [name, color] = PLACE[b.place];
          return (
            <Link key={`${b.game_slug}-${b.platform}-${b.season}`} href={`/ladders/${b.game_slug}?platform=${b.platform}`} className="row nowrap">
              <span className="medal" style={{ background: color }} aria-label={name}>
                {b.place}
              </span>
              <span style={{ flex: 1 }}>
                {b.game_title} <span className="muted">on {platformName(b.platform)}</span>
              </span>
              <span className="muted small">{seasonName(b.season)}</span>
            </Link>
          );
        })}
      </div>
    </section>
  );
}
