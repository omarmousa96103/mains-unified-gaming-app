"use client";

// One post: author, community, text, like button, comments (opened on demand), delete.

import Link from "next/link";
import { useEffect, useState } from "react";
import { api, ApiError, isVideo, timeAgo, type Comment, type Post } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import ShareDialog from "@/components/ShareDialog";
import { CommentIcon, HeartIcon, SendIcon } from "@/components/Icons";
import MoreMenu from "@/components/MoreMenu";
import ReportButton from "@/components/ReportButton";

export function Avatar({ name, size = 44, url }: { name: string; size?: number; url?: string | null }) {
  if (url) {
    // eslint-disable-next-line @next/next/no-img-element
    return <img className="avatar" src={url} alt="" width={size} height={size} style={{ width: size, height: size, objectFit: "cover" }} />;
  }
  const colors = ["#F0B93A", "#7FC4B5", "#EE8C5A", "#D9CDB4", "#8DB4D9", "#E57B6B"];
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return (
    <span
      className="avatar"
      aria-hidden="true"
      style={{ width: size, height: size, fontSize: size / 2.1, background: colors[h % colors.length] }}
    >
      {name[0]?.toUpperCase()}
    </span>
  );
}

export default function PostCard({
  post,
  onDeleted,
  hideCommunity,
  startOpen,
}: {
  post: Post;
  onDeleted?: (id: string) => void;
  /** On a community's own page there's no need to repeat its name. */
  hideCommunity?: boolean;
  /** Show the comments right away (the post's own page). */
  startOpen?: boolean;
}) {
  const { me } = useAuth();
  const [p, setP] = useState(post);
  const [open, setOpen] = useState(false);
  const [comments, setComments] = useState<Comment[] | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [sharing, setSharing] = useState(false);
  useEffect(() => {
    if (startOpen) toggleComments();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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

  return (
    <article className="item">
      <Link href={`/u/${p.author.username}`} aria-label={p.author.display_name}>
        <Avatar name={p.author.display_name} url={p.author.avatar_url} size={36} />
      </Link>
      <div className="body">
        <div className="row nowrap" style={{ gap: 0, lineHeight: 1.25 }}>
          <span>
            <Link href={`/u/${p.author.username}`}>
              <strong>{p.author.display_name}</strong>
            </Link>
            {p.community && !hideCommunity && (
              <span className="muted">
                {" "}
                in{" "}
                <Link href={`/g/${p.community.slug}`} style={{ textDecoration: "none" }}>
                  {p.community.title}
                </Link>
              </span>
            )}{" "}
            <span className="muted small">{timeAgo(p.created_at)}</span>
          </span>
          {me && (
            <MoreMenu>
              {p.can_delete && (
                <button className="link-btn" onClick={remove}>
                  Delete
                </button>
              )}
              {me.username !== p.author.username && <ReportButton targetType="post" targetId={p.id} />}
            </MoreMenu>
          )}
        </div>
        {p.body.trim() && <p className="text">{p.body}</p>}
        {p.media.length > 0 && (
          <div className={`post-media n${p.media.length}`}>
            {p.media.map((src) =>
              isVideo(src) ? (
                <video key={src} src={src} controls playsInline preload="metadata" />
              ) : (
                <a key={src} href={src} target="_blank" rel="noreferrer">
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  <img src={src} alt="" loading="lazy" />
                </a>
              ),
            )}
          </div>
        )}
        <div className="actions">
          <button className={p.liked_by_me ? "act on" : "act"} aria-pressed={p.liked_by_me} aria-label={`Like, ${p.like_count}`} onClick={toggleLike} disabled={!me}>
            <HeartIcon /> {p.like_count || ""}
          </button>
          <button className="act" onClick={toggleComments} aria-expanded={open} aria-label={`Comments, ${p.comment_count}`}>
            <CommentIcon /> {p.comment_count || ""}
          </button>
          {me && (
            <button className="act" onClick={() => setSharing(true)} aria-label="Send to a friend">
              <SendIcon />
            </button>
          )}
          <ShareDialog postId={p.id} open={sharing} onClose={() => setSharing(false)} />
        </div>
        {open && (
          <div className="stack" style={{ gap: 8, paddingTop: 4 }}>
            {comments === null && <span className="muted small">Loading…</span>}
            {comments?.map((c) => (
              <div key={c.id} className="row nowrap" style={{ alignItems: "flex-start", gap: 9 }}>
                <Avatar name={c.author.display_name} url={c.author.avatar_url} size={26} />
                <div style={{ minWidth: 0, flex: 1, lineHeight: 1.3 }}>
                  <Link href={`/u/${c.author.username}`}>
                    <strong>{c.author.display_name}</strong>
                  </Link>{" "}
                  <span className="text">{c.body}</span> <span className="muted small">{timeAgo(c.created_at)}</span>
                </div>
                {me && (
                  <MoreMenu>
                    {c.can_delete && (
                      <button type="button" className="link-btn" onClick={() => removeComment(c.id)}>
                        Delete
                      </button>
                    )}
                    {me.username !== c.author.username && <ReportButton targetType="comment" targetId={c.id} />}
                  </MoreMenu>
                )}
              </div>
            ))}
            {me && (
              <form className="row nowrap" onSubmit={addComment}>
                <input className="input" maxLength={2000} placeholder="Write a comment" aria-label="Write a comment" value={draft} onChange={(e) => setDraft(e.target.value)} />
                <button className="btn" style={{ minHeight: 42 }} disabled={!draft.trim()}>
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
