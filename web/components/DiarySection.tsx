"use client";

// A player's diary: games they finished (or dropped), newest first.

import { useState } from "react";
import LogCard from "@/components/LogCard";
import { api, type Diary } from "@/lib/api";

export default function DiarySection({
  username,
  diary,
  setDiary,
}: {
  username: string;
  diary: Diary | null;
  setDiary: (d: Diary) => void;
}) {
  const [loadingMore, setLoadingMore] = useState(false);
  if (!diary) return <p className="card muted">Loading…</p>;

  async function more() {
    if (!diary?.next_cursor) return;
    setLoadingMore(true);
    const next = await api<Diary>(`/users/${username}/logs?before=${encodeURIComponent(diary.next_cursor)}`);
    setDiary({ ...next, items: [...diary.items, ...next.items] });
    setLoadingMore(false);
  }

  return (
    <section>
      {diary.items.length === 0 ? (
        <p className="card muted">Nothing logged yet. Open a game you finished and press Log.</p>
      ) : (
        diary.items.map((l) => (
          <LogCard key={l.id} log={l} showGame onDeleted={(id) => setDiary({ ...diary, items: diary.items.filter((x) => x.id !== id) })} />
        ))
      )}
      {diary.next_cursor && (
        <button className="btn" onClick={more} disabled={loadingMore} style={{ margin: "14px auto", display: "flex" }}>
          {loadingMore ? "Loading…" : "Show older"}
        </button>
      )}
    </section>
  );
}
