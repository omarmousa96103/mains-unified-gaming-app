// Monthly ladder badges on a profile: gold / silver / bronze for a game on a platform.

import Link from "next/link";
import { platformName, seasonName, type Badge } from "@/lib/api";

const PLACE = { 1: ["Gold", "var(--gold)"], 2: ["Silver", "var(--silver)"], 3: ["Bronze", "var(--bronze)"] } as const;

export default function Badges({ badges }: { badges: Badge[] }) {
  if (badges.length === 0) return null;
  return (
    <section className="stack" style={{ gap: 10 }}>
      <h2>Ladder badges</h2>
      <div className="row" style={{ gap: 8 }}>
        {badges.map((b) => {
          const [name, color] = PLACE[b.place];
          return (
            <Link
              key={`${b.game_slug}-${b.platform}-${b.season}`}
              href={`/ladders/${b.game_slug}?platform=${b.platform}`}
              className="badge-chip"
              title={`${name}: #${b.place} on the ${b.game_title} ${platformName(b.platform)} ladder, ${seasonName(b.season)} (${Math.round(b.minutes / 60)} h)`}
            >
              <span className="medal" style={{ background: color }} aria-hidden="true">
                {b.place}
              </span>
              <span className="stack" style={{ gap: 0 }}>
                <strong>{b.game_title}</strong>
                <span className="muted" style={{ fontSize: 12 }}>
                  {name} · {platformName(b.platform)} · {seasonName(b.season)}
                </span>
              </span>
            </Link>
          );
        })}
      </div>
    </section>
  );
}
