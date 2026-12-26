"use client";

// Direct messages: your conversations on the left, the open one on the right.
// /messages?to=username opens (or starts) a conversation with that player.
// New messages arrive by checking every 4 seconds while a conversation is open.

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Fragment, Suspense, useCallback, useEffect, useRef, useState } from "react";
import AppShell from "@/components/AppShell";
import CantMessage from "@/components/CantMessage";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, isVideo, mergeMessages, timeAgo, type Author, type Conversation, type DirectMessage } from "@/lib/api";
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
  // Username of a player whose settings don't let you message them.
  const [locked, setLocked] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const bottom = useRef<HTMLDivElement>(null);
  const showing = useRef<string | null>(null); // the conversation on screen, for answers that come back late
  showing.current = open?.id ?? null;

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
    setLocked(null);
    api<{ id: string; with: Author }>("/conversations", { method: "POST", body: { username: to } })
      .then((c) => setOpen((prev) => (prev?.id === c.id ? prev : c)))
      .catch((e) => {
        if (e instanceof ApiError && e.code === "CANT_MESSAGE") setLocked(to);
        else setError(e instanceof ApiError ? e.message : "Couldn't open this conversation");
      });
  }, [to, attempt]);
  useEffect(() => {
    if (to) return;
    setError(null);
    setLocked(null);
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
        setMsgs((m) => mergeMessages(m, got));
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
      if (showing.current === open.id) setMsgs((x) => mergeMessages(x, [m]));
      loadList();
    } catch (err) {
      setDraft(body);
      if (err instanceof ApiError && err.code === "CANT_MESSAGE") setLocked(open.with.username);
      else setError(err instanceof ApiError ? err.message : "Couldn't send");
    }
  }

  return (
    <div>
      <h1 className={open || error || locked ? "hide-open" : undefined} style={{ marginBottom: 6 }}>
        Messages
      </h1>
      <div className={open || error || locked ? "dm open" : "dm"}>
        <div className="dm-list">
          {list === null ? (
            <p className="muted">Loading…</p>
          ) : list.length === 0 ? (
            <p className="muted">Open a player&apos;s profile and press Message to start.</p>
          ) : (
            list.map((c) => (
              <button key={c.id} className={open?.id === c.id ? "dm-item active" : "dm-item"} onClick={() => router.push(`/messages?c=${c.id}`)}>
                <Avatar name={c.with.display_name} url={c.with.avatar_url} size={42} />
                <span className="txt">
                  <span className="row between nowrap">
                    <strong className="preview">{c.with.display_name}</strong>
                    <span className="muted small" style={{ flex: "none" }}>{timeAgo(c.last_message_at)}</span>
                  </span>
                  <span className="muted small preview">{c.last_message}</span>
                </span>
                {c.unread && <span className="dot" aria-label="Unread" />}
              </button>
            ))
          )}
        </div>

        <div className="dm-thread">
          {locked ? (
            <CantMessage
              username={locked}
              onRetry={() => {
                if (to) setAttempt((n) => n + 1);
                else setLocked(null);
              }}
            />
          ) : error ? (
            <p>
              <span className="error">{error}.</span> <Link href="/messages">Back to messages</Link>
            </p>
          ) : !open ? (
            <p className="muted">Pick a conversation.</p>
          ) : (
            <>
              <div className="dm-head">
                <Link href="/messages" className="btn hide-desktop" aria-label="Back to conversations">
                  ‹
                </Link>
                <Link href={`/u/${open.with.username}`} className="row nowrap">
                  <Avatar name={open.with.display_name} url={open.with.avatar_url} size={32} />
                  <strong>{open.with.display_name}</strong>
                </Link>
              </div>
              <div className="dm-messages" aria-live="polite">
                {msgs.length === 0 && <p className="muted">Say hi to {open.with.display_name}.</p>}
                {msgs.map((m, i) => {
                  // The time shows once per run of messages, not under every bubble.
                  const next = msgs[i + 1];
                  const last = !next || next.mine !== m.mine || timeAgo(next.created_at) !== timeAgo(m.created_at);
                  return (
                    <Fragment key={m.id}>
                      {m.shared && <SharedPost shared={m.shared} mine={m.mine} />}
                      {m.body && <div className={m.mine ? "bubble mine" : "bubble"}>{m.body}</div>}
                      {last && <span className={m.mine ? "stamp mine" : "stamp"}>{timeAgo(m.created_at)}</span>}
                    </Fragment>
                  );
                })}
                <div ref={bottom} />
              </div>
              <form className="compose" onSubmit={send}>
                <input className="input" value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="Message" maxLength={2000} aria-label="Message" />
                <button className="btn btn-primary" style={{ minHeight: 42 }} disabled={!draft.trim()}>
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

function SharedPost({ shared, mine }: { shared: NonNullable<DirectMessage["shared"]>; mine: boolean }) {
  const style = { alignSelf: mine ? "flex-end" : "flex-start" } as const;
  if (shared.gone) return <span className="shared muted small" style={style}>This post isn&apos;t available to you.</span>;
  return (
    <Link href={`/p/${shared.id}`} className="shared" style={style}>
      <span className="muted small">
        {shared.author}
        {shared.community && ` in ${shared.community}`}
      </span>
      {shared.body.trim() && <span className="clamp">{shared.body}</span>}
      {shared.media &&
        (isVideo(shared.media) ? (
          <video src={shared.media} preload="metadata" muted playsInline />
        ) : (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={shared.media} alt="" />
        ))}
    </Link>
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
