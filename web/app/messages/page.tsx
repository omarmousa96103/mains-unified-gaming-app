"use client";

// Direct messages: your conversations on the left, the open one on the right.
// /messages?to=username opens (or starts) a conversation with that player.
// New messages arrive by checking every 4 seconds while a conversation is open.

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useCallback, useEffect, useRef, useState } from "react";
import AppShell from "@/components/AppShell";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, timeAgo, type Author, type Conversation, type DirectMessage } from "@/lib/api";
import { useUnread } from "@/lib/unread";

function Messages() {
  const params = useSearchParams();
  const router = useRouter();
  const { refresh } = useUnread();
  const [list, setList] = useState<Conversation[] | null>(null);
  const [open, setOpen] = useState<{ id: string; with: Author } | null>(null);
  const [msgs, setMsgs] = useState<DirectMessage[]>([]);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const bottom = useRef<HTMLDivElement>(null);

  const loadList = useCallback(() => api<Conversation[]>("/conversations").then(setList).catch(() => {}), []);
  useEffect(() => {
    loadList();
  }, [loadList]);

  // Open from ?to=username or ?c=id
  const to = params.get("to");
  const cid = params.get("c");
  useEffect(() => {
    if (!to) return;
    setError(null);
    api<{ id: string; with: Author }>("/conversations", { method: "POST", body: { username: to } })
      .then((c) => setOpen((prev) => (prev?.id === c.id ? prev : c)))
      .catch((e) => setError(e instanceof ApiError ? e.message : "Couldn't open this conversation"));
  }, [to]);
  useEffect(() => {
    if (to) return;
    setError(null);
    if (!cid) {
      setOpen(null);
    } else if (list) {
      const c = list.find((x) => x.id === cid);
      setOpen((prev) => (c ? (prev?.id === c.id ? prev : { id: c.id, with: c.with }) : null));
    }
  }, [to, cid, list]);

  // Load and keep checking the open conversation.
  useEffect(() => {
    if (!open) return;
    let alive = true;
    let last: string | undefined;
    setMsgs([]);
    const pull = async (first: boolean) => {
      const q = !first && last ? `?after=${encodeURIComponent(last)}` : "";
      const got = await api<DirectMessage[]>(`/conversations/${open.id}/messages${q}`).catch(() => []);
      if (!alive) return;
      if (got.length) {
        last = got[got.length - 1].created_at;
        // Mark read first, so leaving the page right away can't leave it "unread".
        if (first || got.some((x) => !x.mine)) {
          await api(`/conversations/${open.id}/read`, { method: "POST" }).catch(() => {});
          refresh();
          loadList();
        }
        if (!alive) return;
        setMsgs((m) => {
          const seen = new Set(m.map((x) => x.id));
          return [...m, ...got.filter((x) => !seen.has(x.id))];
        });
      }
    };
    pull(true);
    const t = setInterval(() => pull(false), 4000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [open, refresh, loadList]);

  useEffect(() => {
    bottom.current?.scrollIntoView({ block: "end" });
  }, [msgs.length]);

  async function send(e: React.FormEvent) {
    e.preventDefault();
    const body = draft.trim();
    if (!body || !open) return;
    setDraft("");
    setError(null);
    try {
      const m = await api<DirectMessage>(`/conversations/${open.id}/messages`, { method: "POST", body: { body } });
      setMsgs((x) => [...x, m]);
      loadList();
    } catch (err) {
      setDraft(body);
      setError(err instanceof ApiError ? err.message : "Couldn't send");
    }
  }

  return (
    <div className="stack">
      <h1>Messages</h1>
      <div className={open || error ? "dm open" : "dm"}>
        <div className="card stack dm-list">
          {list === null ? (
            <p className="muted" style={{ padding: 10 }}>Loading…</p>
          ) : list.length === 0 ? (
            <p className="muted small" style={{ padding: 10 }}>
              No conversations yet. Open a player&apos;s profile and press Message.
            </p>
          ) : (
            list.map((c) => (
              <button
                key={c.id}
                className={open?.id === c.id ? "dm-item active" : "dm-item"}
                onClick={() => router.push(`/messages?c=${c.id}`)}
              >
                <Avatar name={c.with.display_name} url={c.with.avatar_url} size={40} />
                <span className="stack" style={{ gap: 2, minWidth: 0, flex: 1 }}>
                  <strong>{c.with.display_name}</strong>
                  <span className="muted small preview">{c.last_message}</span>
                </span>
                {c.unread && <span className="dot" aria-label="Unread" />}
              </button>
            ))
          )}
        </div>

        <div className="card dm-thread">
          {error ? (
            <div className="stack" style={{ padding: 24 }}>
              <p className="error">{error}</p>
              <Link className="btn" href="/messages" style={{ alignSelf: "flex-start" }}>
                Back to messages
              </Link>
            </div>
          ) : !open ? (
            <div className="center-page muted">Pick a conversation</div>
          ) : (
            <>
              <div className="dm-head">
                <Link href="/messages" className="btn" aria-label="Back to conversations">
                  ←
                </Link>
                <Avatar name={open.with.display_name} url={open.with.avatar_url} size={36} />
                <Link href={`/u/${open.with.username}`}>
                  <strong>{open.with.display_name}</strong> <span className="muted small">@{open.with.username}</span>
                </Link>
              </div>
              <div className="dm-messages" aria-live="polite">
                {msgs.length === 0 && <p className="muted small">Say hi to {open.with.display_name}.</p>}
                {msgs.map((m) => (
                  <div key={m.id} className={m.mine ? "bubble mine" : "bubble"}>
                    {m.body}
                    <div className="bubble-time">{timeAgo(m.created_at)}</div>
                  </div>
                ))}
                <div ref={bottom} />
              </div>
              <form className="dm-compose" onSubmit={send}>
                <input
                  className="input"
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  placeholder={`Message ${open.with.display_name}`}
                  maxLength={2000}
                  aria-label="Message"
                />
                <button className="btn btn-primary" disabled={!draft.trim()}>
                  Send
                </button>
              </form>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export default function MessagesPage() {
  return (
    <AppShell>
      <Suspense>
        <Messages />
      </Suspense>
    </AppShell>
  );
}
