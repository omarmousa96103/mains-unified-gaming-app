"use client";

// "Add to a list": tick the lists this game belongs in, or start a new one with it.

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import Dialog from "@/components/Dialog";
import { api, ApiError, type MyList } from "@/lib/api";

export default function AddToList({ slug, open, onClose, onChange }: { slug: string; open: boolean; onClose: () => void; onChange?: () => void }) {
  const router = useRouter();
  const [lists, setLists] = useState<MyList[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    setError(null);
    api<MyList[]>(`/games/${slug}/my-lists`).then(setLists).catch(() => setLists([]));
  }, [open, slug]);

  async function toggle(l: MyList) {
    const flip = (on: boolean) => setLists((all) => all?.map((x) => (x.id === l.id ? { ...x, has_game: on } : x)) ?? null);
    flip(!l.has_game);
    setError(null);
    try {
      await api(`/lists/${l.id}/games/${slug}`, { method: l.has_game ? "DELETE" : "POST" });
      onChange?.();
    } catch (e) {
      flip(l.has_game);
      setError(e instanceof ApiError ? e.message : "Couldn't save");
    }
  }

  return (
    <Dialog open={open} onClose={onClose} title="Add to a list">
      <div className="stack" style={{ gap: 12 }}>
        {lists === null && <p className="muted">Loading…</p>}
        {lists?.length === 0 && <p className="muted">You have no lists yet. Start one with this game.</p>}
        <div className="list">
          {lists?.map((l) => (
            <label key={l.id} className="row nowrap" style={{ padding: "9px 0", borderBottom: "1px solid var(--border)", cursor: "pointer" }}>
              <input type="checkbox" checked={l.has_game} onChange={() => toggle(l)} />
              <span style={{ flex: 1, minWidth: 0 }}>{l.title}</span>
              {l.private && <span className="muted small">Private</span>}
            </label>
          ))}
        </div>
        {error && <p className="error" role="alert">{error}</p>}
        <button className="btn btn-primary" onClick={() => router.push(`/list/new?game=${encodeURIComponent(slug)}`)}>
          New list
        </button>
      </div>
    </Dialog>
  );
}
