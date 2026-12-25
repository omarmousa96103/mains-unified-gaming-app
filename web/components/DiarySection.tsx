"use client";

// A player's diary on their profile: games they finished (or dropped), newest first.

import { useEffect, useState } from "react";
import LogCard from "@/components/LogCard";
import { api, type Diary } from "@/lib/api";

export default function DiarySection({ username }: { username: string }) {
  const [diary, setDiary] = useState<Diary | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  useEffect(() => {
    api<Diary>(`/users/${username}/logs`).then(setDiary).catch(() => {});
  }, [username]);
  if (!diary) return null;

  async function more() {
    if (!diary?.next_cursor) return;
    setLoadingMore(true);
    const next = await api<Diary>(`/users/${username}/logs?before=${encodeURIComponent(diary.next_cursor)}`);
    setDiary({ ...next, items: [...diary.items, ...next.items] });
    setLoadingMore(false);
  }

  return (
    <section className="stack" style={{ gap: 10 }}>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>Diary</h2>
        {diary.total > 0 && (
          <span className="muted small">
            {diary.total} {diary.total === 1 ? "game" : "games"} finished · {diary.this_year} this year
          </span>
        )}
      </div>
      {diary.items.length === 0 ? (
        <p className="muted">No games logged yet. Log a game from its page when you finish it.</p>
      ) : (
        diary.items.map((l) => (
          <LogCard key={l.id} log={l} showGame onDeleted={(id) => setDiary({ ...diary, items: diary.items.filter((x) => x.id !== id) })} />
        ))
      )}
      {diary.next_cursor && (
        <button className="btn" onClick={more} disabled={loadingMore} style={{ alignSelf: "center" }}>
          {loadingMore ? "Loading…" : "Show older"}
        </button>
      )}
    </section>
  );
}
