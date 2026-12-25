"use client";

// Send a post to someone in a message. Lists people you already talk to, then people you follow.

import { useEffect, useState } from "react";
import Dialog from "@/components/Dialog";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, type Author, type Conversation, type Page } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function ShareDialog({ postId, open, onClose }: { postId: string; open: boolean; onClose: () => void }) {
  const { me } = useAuth();
  const [people, setPeople] = useState<Author[] | null>(null);
  const [sent, setSent] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !me) return;
    setSent([]);
    setError(null);
    Promise.all([api<Conversation[]>("/conversations"), api<Page<Author>>(`/users/${me.username}/following?limit=50`)])
      .then(([talks, following]) => {
        const all = [...talks.map((c) => c.with), ...following.items];
        setPeople(all.filter((p, i) => all.findIndex((x) => x.username === p.username) === i));
      })
      .catch(() => setPeople([]));
  }, [open, me]);

  async function send(p: Author) {
    setError(null);
    try {
      const c = await api<{ id: string }>("/conversations", { method: "POST", body: { username: p.username } });
      await api(`/conversations/${c.id}/messages`, { method: "POST", body: { shared_post_id: postId } });
      setSent((s) => [...s, p.username]);
    } catch (e) {
      setError(e instanceof ApiError ? `${p.display_name}: ${e.message}` : "Couldn't send it");
    }
  }

  return (
    <Dialog open={open} onClose={onClose} title="Send to">
      <div className="list">
        {people === null && <p className="muted">Loading…</p>}
        {people?.length === 0 && <p className="muted">Follow someone first, then you can send them posts.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        {people?.map((p) => (
          <div key={p.username} className="dm-item" style={{ cursor: "default" }}>
            <Avatar name={p.display_name} url={p.avatar_url} size={34} />
            <span className="txt">
              <strong>{p.display_name}</strong>
            </span>
            <button className="btn" disabled={sent.includes(p.username)} onClick={() => send(p)}>
              {sent.includes(p.username) ? "Sent" : "Send"}
            </button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
