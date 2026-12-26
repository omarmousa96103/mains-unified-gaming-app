"use client";

// Who made the game and what it is: Cast, Crew, Details and Genres.

import Link from "next/link";
import { useState } from "react";
import { formatDay } from "@/components/LogCard";
import type { GamePage, Person } from "@/lib/api";

type Tab = "Cast" | "Crew" | "Details" | "Genres";
const FIRST = 8;

function People({ people, empty }: { people: Person[]; empty: string }) {
  const [all, setAll] = useState(false);
  if (people.length === 0) return <p className="muted" style={{ paddingTop: 12 }}>{empty}</p>;
  return (
    <>
      <dl className="credits">
        {(all ? people : people.slice(0, FIRST)).map((p) => (
          <div key={p.name + p.role}>
            <dt>{p.name}</dt>
            <dd>{p.role}</dd>
          </div>
        ))}
      </dl>
      {people.length > FIRST && (
        <button className="link-btn" style={{ marginTop: 10 }} onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `Show all ${people.length}`}
        </button>
      )}
    </>
  );
}

export default function GameInfo({ game }: { game: GamePage }) {
  // Open on Cast when we have it; an empty first tab helps nobody. Your own pick always stays.
  const [picked, setTab] = useState<Tab | null>(null);
  const tab = picked ?? (game.cast.length ? "Cast" : game.crew.length ? "Crew" : "Details");
  const facts: [string, React.ReactNode][] = [
    ["Developer", game.developers.join(", ")],
    ["Publisher", game.publishers.join(", ")],
    ["Released", game.release_date && formatDay(game.release_date)],
    ["Platforms", game.platform_names.join(", ")],
    ["Usually takes", game.playtime_hours && `${game.playtime_hours} h`],
    ["Age rating", game.age_rating],
    [
      "Website",
      game.website && (
        <a href={game.website} target="_blank" rel="noreferrer nofollow">
          {game.website.replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, "")}
        </a>
      ),
    ],
  ];
  const known = facts.filter(([, v]) => v);
  return (
    <section style={{ paddingTop: 10 }}>
      <div className="tabs" role="tablist" aria-label="About the game">
        {(["Cast", "Crew", "Details", "Genres"] as Tab[]).map((t) => (
          <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>
            {t}
          </button>
        ))}
      </div>
      <div key={tab} className="panel" style={{ paddingBottom: 18 }}>
        {tab === "Cast" && <People people={game.cast} empty={game.filling ? "Looking up the cast…" : "No voice cast listed for this game."} />}
        {tab === "Crew" && <People people={game.crew} empty={game.filling ? "Looking up the crew…" : "No crew listed for this game."} />}
        {tab === "Details" &&
          (known.length === 0 ? (
            <p className="muted" style={{ paddingTop: 12 }}>{game.filling ? "Looking up the details…" : "No details yet."}</p>
          ) : (
            <dl className="credits">
              {known.map(([k, v]) => (
                <div key={k}>
                  <dt className="muted">{k}</dt>
                  <dd>{v}</dd>
                </div>
              ))}
            </dl>
          ))}
        {tab === "Genres" && (
          <div className="stack" style={{ gap: 12, paddingTop: 12 }}>
            {game.genres.length === 0 && game.tags.length === 0 && <p className="muted">No genres yet.</p>}
            <div className="row" style={{ gap: 7 }}>
              {game.genres.map((g) => (
                <Link key={g} className="role pickable" href={`/games?genre=${encodeURIComponent(g)}`}>
                  {g}
                </Link>
              ))}
            </div>
            {game.tags.length > 0 && <p className="muted small">{game.tags.join(", ")}</p>}
          </div>
        )}
        {(tab === "Cast" || tab === "Crew") && (game.cast.length > 0 || game.crew.length > 0) && (
          <p className="muted small" style={{ marginTop: 10 }}>
            Credits from <a href="https://www.wikidata.org" target="_blank" rel="noreferrer">Wikidata</a>
            {game.rawg_slug && (
              <>
                {" "}and{" "}
                <a href={`https://rawg.io/games/${game.rawg_slug}`} target="_blank" rel="noreferrer">RAWG</a>
              </>
            )}
            . They may be incomplete.
          </p>
        )}
      </div>
    </section>
  );
}
