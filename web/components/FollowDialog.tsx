"use client";

// Who follows a player, or who they follow. Opens from the counts on a profile.

import Link from "next/link";
import { useEffect, useState } from "react";
import Dialog from "@/components/Dialog";
import { Avatar } from "@/components/PostCard";
import { api, type Author, type Page } from "@/lib/api";

export default function FollowDialog({ username, which, onClose }: { username: string; which: "followers" | "following" | null; onClose: () => void }) {
  const [items, setItems] = useState<Author[] | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);

  async function load(after?: string) {
    const page = await api<Page<Author>>(`/users/${username}/${which}?limit=30${after ? `&cursor=${encodeURIComponent(after)}` : ""}`);
    setItems((old) => (after ? [...(old ?? []), ...page.items] : page.items));
    setCursor(page.next_cursor);
  }
  useEffect(() => {
    setItems(null);
    if (which) load().catch(() => setItems([]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [username, which]);

  return (
    <Dialog open={!!which} onClose={onClose} title={which === "following" ? "Following" : "Followers"}>
      <div className="list">
        {items === null && <p className="muted">Loading…</p>}
        {items?.length === 0 && <p className="muted">Nobody yet.</p>}
        {items?.map((p) => (
          <Link key={p.username} href={`/u/${p.username}`} className="dm-item" onClick={onClose}>
            <Avatar name={p.display_name} url={p.avatar_url} size={36} />
            <span className="txt">
              <strong>{p.display_name}</strong>
              <span className="muted small">@{p.username}</span>
            </span>
          </Link>
        ))}
        {cursor && (
          <button className="btn" style={{ marginTop: 12 }} onClick={() => load(cursor)}>
            Show more
          </button>
        )}
      </div>
    </Dialog>
  );
}
