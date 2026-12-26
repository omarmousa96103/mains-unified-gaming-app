"use client";

// A game's reviews: rating spread, your own logs, then everyone's written reviews.

import { useParams } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import GameSubpage from "@/components/GameSubpage";
import LogCard from "@/components/LogCard";
import LogDialog from "@/components/LogDialog";
import { api, type GameLog, type GamePage, type ReviewsPage } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function GameReviewsPage() {
  return <GameSubpage title="Reviews">{(game) => <Reviews game={game} />}</GameSubpage>;
}

function Reviews({ game }: { game: GamePage }) {
  const { me } = useAuth();
  const [data, setData] = useState<ReviewsPage | null>(null);
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<GameLog | null>(null);
  const load = useCallback(() => {
    api<ReviewsPage>(`/games/${game.slug}/reviews`).then(setData).catch(() => {});
  }, [game.slug]);
  useEffect(load, [load]);
  const log = (l: GameLog | null) => {
    setEditing(l);
    setOpen(true);
  };
  return (
    <>
      <Spread data={data} onEdit={log} onChange={load} onLog={me ? () => log(null) : undefined} />
      <LogDialog
        open={open}
        onClose={() => setOpen(false)}
        gameSlug={game.slug}
        gameTitle={game.title}
        platforms={game.platforms}
        existing={editing}
        isReplayLikely={!!data?.my_logs.length}
        onSaved={load}
      />
    </>
  );
}

function Spread({
  data,
  onEdit,
  onChange,
  onLog,
}: {
  data: ReviewsPage | null;
  onEdit: (l: GameLog) => void;
  onChange: () => void;
  onLog?: () => void;
}) {
  const [sort, setSort] = useState<"recent" | "popular">("recent");
  const [items, setItems] = useState<GameLog[] | null>(null);
  const { slug } = useParams<{ slug: string }>();
  useEffect(() => {
    // Your own logs are listed above, so leave them out here.
    if (sort === "recent") setItems(data ? data.items.filter((l) => !l.mine) : null);
    else api<ReviewsPage>(`/games/${slug}/reviews?sort=popular`).then((r) => setItems(r.items.filter((l) => !l.mine)));
  }, [sort, data, slug]);
  if (!data) return <p className="muted">Loading…</p>;
  const max = Math.max(1, ...data.histogram);
  return (
    <div>
      <div className="card row nowrap" style={{ gap: 18, alignItems: "flex-end" }}>
        <div>
          <span className="num" style={{ fontSize: 36 }}>
            {data.average ? data.average.toFixed(1) : "–"}
          </span>
          <div className="muted small">
            {data.ratings} {data.ratings === 1 ? "rating" : "ratings"}
          </div>
        </div>
        <div className="hist" style={{ flex: 1, maxWidth: 260 }} role="img" aria-label="Ratings from half a star to five stars">
          {data.histogram.map((n, i) => (
            <span key={i} style={{ height: `${(n / max) * 100}%` }} title={`${(i + 1) / 2} stars: ${n}`} />
          ))}
        </div>
        <div className="seg" style={{ marginLeft: "auto" }}>
          {(["recent", "popular"] as const).map((x) => (
            <button key={x} aria-pressed={sort === x} onClick={() => setSort(x)}>
              {x === "recent" ? "New" : "Top"}
            </button>
          ))}
        </div>
      </div>
      {data.my_logs.map((l) => (
        <LogCard key={l.id + l.created_at} log={l} onEdit={onEdit} onDeleted={onChange} />
      ))}
      {items === null ? (
        <p className="card muted">Loading…</p>
      ) : (
        items.map((l) => <LogCard key={l.id} log={l} onEdit={onEdit} onDeleted={onChange} />)
      )}
      {items?.length === 0 && data.my_logs.length === 0 && (
        <p className="card muted">
          No reviews yet.{" "}
          {onLog && (
            <button className="link-btn inline-link" onClick={onLog}>
              Write the first one
            </button>
          )}
        </p>
      )}
    </div>
  );
}
