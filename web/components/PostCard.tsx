"use client";

// One post: author, community, text, like button, comments (opened on demand), delete.

import Link from "next/link";
import { useState } from "react";
import { api, ApiError, timeAgo, type Comment, type Post } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import ReportButton from "@/components/ReportButton";

export function Avatar({ name, size = 44, url }: { name: string; size?: number; url?: string | null }) {
  if (url) {
    // eslint-disable-next-line @next/next/no-img-element
    return <img className="avatar" src={url} alt="" width={size} height={size} style={{ width: size, height: size, objectFit: "cover" }} />;
  }
  const colors = ["#F5C451", "#7FD4C1", "#FF9F6B", "#B4A9FF", "#8FB8FF", "#FF7A93"];
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return (
    <span
      className="avatar"
      aria-hidden="true"
      style={{ width: size, height: size, fontSize: size / 2.6, background: colors[h % colors.length] }}
    >
      {name[0]?.toUpperCase()}
    </span>
  );
}

export default function PostCard({ post, onDeleted }: { post: Post; onDeleted?: (id: string) => void }) {
  const { me } = useAuth();
  const [p, setP] = useState(post);
  const [open, setOpen] = useState(false);
  const [comments, setComments] = useState<Comment[] | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);

  async function toggleLike() {
    if (!me) return;
    const liked = !p.liked_by_me;
    setP({ ...p, liked_by_me: liked, like_count: p.like_count + (liked ? 1 : -1) }); // update right away
    try {
      await api(`/posts/${p.id}/like`, { method: liked ? "POST" : "DELETE" });
    } catch {
      setP(p); // undo if it failed
    }
  }

  async function toggleComments() {
    const next = !open;
    setOpen(next);
    if (next && comments === null) setComments(await api<Comment[]>(`/posts/${p.id}/comments`));
  }

  async function addComment(e: React.FormEvent) {
    e.preventDefault();
    if (!draft.trim()) return;
    setError(null);
    try {
      const c = await api<Comment>(`/posts/${p.id}/comments`, { method: "POST", body: { body: draft } });
      setComments([...(comments ?? []), c]);
      setP({ ...p, comment_count: p.comment_count + 1 });
      setDraft("");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't comment");
    }
  }

  async function remove() {
    if (!confirm("Delete this post?")) return;
    await api(`/posts/${p.id}`, { method: "DELETE" });
    onDeleted?.(p.id);
  }

  async function removeComment(id: string) {
    if (!confirm("Remove this comment?")) return;
    try {
      await api(`/comments/${id}`, { method: "DELETE" });
      setComments((cs) => (cs ?? []).filter((c) => c.id !== id));
      setP((x) => ({ ...x, comment_count: Math.max(0, x.comment_count - 1) }));
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't remove it");
    }
  }

  const small = { minHeight: 36, padding: "0 12px", fontSize: 13 };

  return (
    <article className="card" style={{ display: "flex", gap: 14 }}>
      <Link href={`/u/${p.author.username}`} aria-label={p.author.display_name}>
        <Avatar name={p.author.display_name} url={p.author.avatar_url} />
      </Link>
      <div className="stack" style={{ gap: 8, flex: 1, minWidth: 0 }}>
        <div className="small">
          <Link href={`/u/${p.author.username}`} style={{ color: "var(--text)", fontWeight: 700 }}>
            {p.author.display_name}
          </Link>
          {p.community && (
            <>
              <span className="muted"> in </span>
              <Link href={`/g/${p.community.slug}`} style={{ fontWeight: 600 }}>
                {p.community.title}
              </Link>
            </>
          )}
          <span className="muted"> · {timeAgo(p.created_at)}</span>
        </div>
        {p.body.trim() && <p style={{ margin: 0, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{p.body}</p>}
        {p.media.length > 0 && (
          <div className={`post-media n${p.media.length}`}>
            {p.media.map((src) => (
              <a key={src} href={src} target="_blank" rel="noreferrer">
                {/* eslint-disable-next-line @next/next/no-img-element */}
                <img src={src} alt="" loading="lazy" />
              </a>
            ))}
          </div>
        )}
        <div className="row" style={{ gap: 8 }}>
          <button
            className="btn"
            style={{ ...small, color: p.liked_by_me ? "var(--bad)" : "var(--muted)" }}
            aria-pressed={p.liked_by_me}
            onClick={toggleLike}
            disabled={!me}
          >
            {p.liked_by_me ? "♥" : "♡"} {p.like_count}
          </button>
          <button className="btn" style={{ ...small, color: "var(--muted)" }} onClick={toggleComments} aria-expanded={open}>
            {p.comment_count} {p.comment_count === 1 ? "comment" : "comments"}
          </button>
          {p.can_delete && (
            <button className="btn" style={{ ...small, color: "var(--muted)" }} onClick={remove}>
              Delete
            </button>
          )}
          {me && me.username !== p.author.username && <ReportButton targetType="post" targetId={p.id} />}
        </div>
        {open && (
          <div className="stack" style={{ gap: 10, borderTop: "1px solid var(--border)", paddingTop: 12 }}>
            {comments === null && <span className="muted small">Loading…</span>}
            {comments?.map((c) => (
              <div key={c.id} className="row" style={{ alignItems: "flex-start", flexWrap: "nowrap" }}>
                <Avatar name={c.author.display_name} url={c.author.avatar_url} size={30} />
                <div className="small" style={{ minWidth: 0 }}>
                  <Link href={`/u/${c.author.username}`} style={{ color: "var(--text)", fontWeight: 700 }}>
                    {c.author.display_name}
                  </Link>{" "}
                  <span className="muted">{timeAgo(c.created_at)}</span>
                  <div style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{c.body}</div>
                  <div className="row" style={{ gap: 12, marginTop: 2 }}>
                    {c.can_delete && (
                      <button type="button" className="link-btn danger" onClick={() => removeComment(c.id)}>
                        {me?.username === c.author.username ? "Delete" : "Remove"}
                      </button>
                    )}
                    {me && me.username !== c.author.username && <ReportButton targetType="comment" targetId={c.id} />}
                  </div>
                </div>
              </div>
            ))}
            {me && (
              <form className="row" onSubmit={addComment} style={{ flexWrap: "nowrap" }}>
                <label style={{ flex: 1 }}>
                  <span style={{ position: "absolute", left: -9999 }}>Write a comment</span>
                  <input
                    className="input"
                    style={{ width: "100%", minHeight: 40 }}
                    maxLength={2000}
                    placeholder="Write a comment…"
                    value={draft}
                    onChange={(e) => setDraft(e.target.value)}
                  />
                </label>
                <button className="btn btn-primary" style={{ minHeight: 40 }}>
                  Reply
                </button>
              </form>
            )}
            {error && <span className="error">{error}</span>}
          </div>
        )}
      </div>
    </article>
  );
}
