"use client";

// A game's page and its community: details, join/leave, posts, live chat, top players.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import PostCard, { Avatar } from "@/components/PostCard";
import {
  api, ApiError, platformName, timeAgo, wsUrl,
  uploadPicture, type Uploaded, type GameLog, type ReviewsPage,
  type ChatMessage, type CommunityPage, type GamePage, type Ladder, type Page, type Post,
} from "@/lib/api";
import { useAuth } from "@/lib/auth";
import Dialog from "@/components/Dialog";
import LogDialog from "@/components/LogDialog";
import LogCard from "@/components/LogCard";
import ReportButton from "@/components/ReportButton";

type Tab = "posts" | "reviews" | "chat" | "top";

export default function GameCommunityPage() {
  return (
    <AppShell>
      <GameCommunity />
    </AppShell>
  );
}

function GameCommunity() {
  const { slug } = useParams<{ slug: string }>();
  const [game, setGame] = useState<GamePage | null>(null);
  const [community, setCommunity] = useState<CommunityPage | null>(null);
  const [notFound, setNotFound] = useState(false);
  const [tab, setTab] = useState<Tab>("posts");
  const [busy, setBusy] = useState(false);
  const [showMore, setShowMore] = useState(false);
  const [reviews, setReviews] = useState<ReviewsPage | null>(null);
  const [logOpen, setLogOpen] = useState(false);
  const [editing, setEditing] = useState<GameLog | null>(null);
  const { me } = useAuth();
  const loadReviews = useCallback(() => {
    api<ReviewsPage>(`/games/${slug}/reviews`).then(setReviews).catch(() => {});
  }, [slug]);
  useEffect(() => {
    loadReviews();
  }, [loadReviews]);

  const load = useCallback(async () => {
    try {
      const [g, c] = await Promise.all([api<GamePage>(`/games/${slug}`), api<CommunityPage>(`/communities/${slug}`)]);
      setGame(g);
      setCommunity(c);
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) setNotFound(true);
    }
  }, [slug]);

  useEffect(() => {
    load();
  }, [load]);

  async function toggleJoin() {
    if (!community) return;
    setBusy(true);
    await api(`/communities/${slug}/membership`, { method: community.is_member ? "DELETE" : "POST" });
    await load();
    setBusy(false);
  }

  if (notFound) return <p className="muted">We couldn&apos;t find that game.</p>;
  if (!game || !community) return <p className="muted">Loading…</p>;

  const year = game.release_year ?? null;
  const description = game.summary ?? "";
  const longDescription = description.length > 320;

  return (
    <div className="stack" style={{ gap: 24, maxWidth: 1100 }}>
      <section className="card" style={{ display: "flex", gap: 24, flexWrap: "wrap", alignItems: "flex-start" }}>
        <Cover title={game.title} slug={game.slug} url={game.cover_url} size={132} />
        <div className="stack" style={{ gap: 10, flex: "1 1 320px", minWidth: 0 }}>
          <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-start" }}>
            <div className="stack" style={{ gap: 4 }}>
              <h1>{game.title}</h1>
              <span className="muted small">
                {[year ? String(year) : null, game.genres.slice(0, 3).join(", ") || null].filter(Boolean).join(" · ")}
              </span>
            </div>
            <div className="row" style={{ gap: 8 }}>
            {me && (
              <button
                className="btn"
                onClick={() => {
                  setEditing(null);
                  setLogOpen(true);
                }}
              >
                {reviews?.my_logs.length ? "Log again" : "Log it"}
              </button>
            )}
            {community.banned ? (
              <span className="chip">You&apos;re banned from this community</span>
            ) : (
              <button
                className={community.is_member ? "btn" : "btn btn-primary"}
                onClick={toggleJoin}
                disabled={busy}
                aria-pressed={community.is_member}
              >
                {community.is_member ? "Joined ✓" : "Join community"}
              </button>
            )}
            </div>
          </div>
          <div className="row small" style={{ gap: 16 }}>
            <span>
              <strong>{community.member_count.toLocaleString()}</strong> <span className="muted">members</span>
            </span>
            {community.in_chat > 0 && (
              <span>
                <strong>{community.in_chat}</strong> <span className="muted">in chat</span>
              </span>
            )}
            {game.critic_rating != null && (
              <span>
                <strong>{Math.round(game.critic_rating)}</strong>
                <span className="muted">/100 critics</span>
              </span>
            )}
            {reviews && reviews.ratings > 0 && (
              <button className="link-btn" style={{ fontSize: 14, color: "var(--text)" }} onClick={() => setTab("reviews")}>
                <span className="stars">★</span> <strong>{reviews.average?.toFixed(1)}</strong>
                <span className="muted"> /5 on Mains ({reviews.ratings})</span>
              </button>
            )}
            {game.user_rating != null && (
              <span>
                <strong>{Math.round(game.user_rating)}</strong>
                <span className="muted">/100 players ({game.user_rating_count.toLocaleString()})</span>
              </span>
            )}
          </div>
          {description && (
            <p style={{ margin: 0, maxWidth: 720, color: "var(--text-2)" }}>
              {longDescription && !showMore ? description.slice(0, 320).trimEnd() + "…" : description}{" "}
              {longDescription && (
                <button
                  className="small"
                  style={{ background: "none", border: 0, color: "var(--link)", cursor: "pointer", padding: 0 }}
                  onClick={() => setShowMore(!showMore)}
                >
                  {showMore ? "Show less" : "Read more"}
                </button>
              )}
            </p>
          )}
          {game.platform_names.length > 0 && (
            <div className="row" style={{ gap: 6 }}>
              {game.platform_names.map((p) => (
                <span key={p} className="chip">
                  {p}
                </span>
              ))}
            </div>
          )}
          {community.moderators.length > 0 && (
            <span className="small muted">
              Moderators:{" "}
              {community.moderators.map((m, i) => (
                <span key={m.username}>
                  {i > 0 && ", "}
                  <Link href={`/u/${m.username}`}>{m.display_name}</Link>
                </span>
              ))}
            </span>
          )}
          <ModRow community={community} onChange={load} />
          {game.from_igdb && <span className="muted" style={{ fontSize: 12 }}>Game info from IGDB.com</span>}
        </div>
      </section>

      <div className="row" role="tablist" aria-label="Community sections" style={{ gap: 8 }}>
        {([
          ["posts", "Posts"],
          ["reviews", reviews?.logs ? `Reviews` : "Reviews"],
          ["chat", "Live chat"],
          ["top", "Top players"],
        ] as [Tab, string][]).map(([id, label]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            className={tab === id ? "btn btn-primary" : "btn"}
            style={{ borderRadius: 999, minHeight: 40 }}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "posts" && <Posts slug={slug} isMember={community.is_member} onJoin={toggleJoin} />}
      {tab === "reviews" && (
        <Reviews
          data={reviews}
          onEdit={(l) => {
            setEditing(l);
            setLogOpen(true);
          }}
          onChange={loadReviews}
          onLog={me ? () => { setEditing(null); setLogOpen(true); } : undefined}
        />
      )}
      <LogDialog
        open={logOpen}
        onClose={() => setLogOpen(false)}
        gameSlug={slug}
        gameTitle={game.title}
        platforms={game.platforms}
        existing={editing}
        isReplayLikely={!!reviews?.my_logs.length}
        onSaved={() => {
          loadReviews();
          setTab("reviews");
        }}
      />
      {tab === "chat" && <Chat slug={slug} isMember={community.is_member} canModerate={community.can_moderate} />}
      {tab === "top" && <TopPlayers slug={slug} platforms={game.platforms} />}
    </div>
  );
}

function Posts({ slug, isMember, onJoin }: { slug: string; isMember: boolean; onJoin: () => void }) {
  const [posts, setPosts] = useState<Post[] | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [pics, setPics] = useState<Uploaded[]>([]);
  const [uploading, setUploading] = useState(false);

  async function addPictures(files: FileList | null) {
    if (!files) return;
    setError(null);
    setUploading(true);
    try {
      for (const f of Array.from(files).slice(0, 4 - pics.length)) {
        const up = await uploadPicture(f, "post");
        setPics((p) => [...p, up]);
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't upload");
    } finally {
      setUploading(false);
    }
  }

  useEffect(() => {
    api<Page<Post>>(`/communities/${slug}/posts`).then((p) => {
      setPosts(p.items);
      setCursor(p.next_cursor);
    });
  }, [slug]);

  async function more() {
    if (!cursor) return;
    const p = await api<Page<Post>>(`/communities/${slug}/posts?cursor=${encodeURIComponent(cursor)}`);
    setPosts([...(posts ?? []), ...p.items]);
    setCursor(p.next_cursor);
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!draft.trim() && pics.length === 0) return;
    setError(null);
    try {
      const post = await api<Post>("/posts", {
        method: "POST",
        body: { body: draft, community_slug: slug, media_ids: pics.map((p) => p.id) },
      });
      setPosts([post, ...(posts ?? [])]);
      setDraft("");
      setPics([]);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't post");
    }
  }

  return (
    <div className="stack">
      {isMember ? (
        <form className="card stack" style={{ gap: 10 }} onSubmit={submit}>
          <label className="field">
            <span style={{ position: "absolute", left: -9999 }}>New post</span>
            <textarea
              className="input"
              maxLength={5000}
              placeholder="Share a tip, a win or a question…"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              style={{ minHeight: 80 }}
            />
          </label>
          {pics.length > 0 && (
            <div className="thumbs">
              {pics.map((p) => (
                <div key={p.id} className="thumb">
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  <img src={p.url} alt="" />
                  <button type="button" aria-label="Remove picture" onClick={() => setPics(pics.filter((x) => x.id !== p.id))}>
                    ✕
                  </button>
                </div>
              ))}
            </div>
          )}
          <div className="row" style={{ justifyContent: "space-between" }}>
            <label className="btn" style={{ cursor: pics.length >= 4 ? "not-allowed" : "pointer", opacity: pics.length >= 4 ? 0.5 : 1 }}>
              {uploading ? "Uploading…" : "Add pictures"}
              <input
                type="file"
                accept="image/jpeg,image/png,image/webp,image/gif"
                multiple
                hidden
                disabled={pics.length >= 4 || uploading}
                onChange={(e) => {
                  addPictures(e.target.files);
                  e.target.value = "";
                }}
              />
            </label>
            <button className="btn btn-primary" disabled={(!draft.trim() && pics.length === 0) || uploading}>
              Post
            </button>
          </div>
          {error && <span className="error">{error}</span>}
        </form>
      ) : (
        <div className="card row" style={{ justifyContent: "space-between" }}>
          <span className="muted">Join the community to post and chat.</span>
          <button className="btn btn-primary" onClick={onJoin}>
            Join
          </button>
        </div>
      )}
      {posts === null && <p className="muted">Loading…</p>}
      {posts?.length === 0 && <p className="muted">No posts yet. Be the first!</p>}
      {posts?.map((p) => (
        <PostCard key={p.id} post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
      ))}
      {cursor && (
        <button className="btn" onClick={more}>
          Load more
        </button>
      )}
    </div>
  );
}

function Chat({ slug, isMember, canModerate }: { slug: string; isMember: boolean; canModerate: boolean }) {
  const { me } = useAuth();
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [draft, setDraft] = useState("");
  const [status, setStatus] = useState<"connecting" | "live" | "offline">("connecting");
  const [error, setError] = useState<string | null>(null);
  const bottom = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let socket: WebSocket | null = null;
    let closed = false;
    let retry: ReturnType<typeof setTimeout>;

    api<ChatMessage[]>(`/communities/${slug}/chat`).then(setMessages);

    // Live updates. Reconnects by itself if the connection drops.
    function connect() {
      socket = new WebSocket(wsUrl(`/communities/${slug}/chat/ws`));
      socket.onopen = () => setStatus("live");
      socket.onmessage = (e) => {
        const msg = JSON.parse(e.data) as ChatMessage;
        if (msg.deleted) {
          setMessages((m) => m.filter((x) => x.id !== msg.id)); // a moderator removed it
          return;
        }
        setMessages((m) => (m.some((x) => x.id === msg.id) ? m : [...m, msg].slice(-200)));
      };
      socket.onclose = () => {
        setStatus("offline");
        if (!closed) retry = setTimeout(connect, 3000);
      };
    }
    connect();
    return () => {
      closed = true;
      clearTimeout(retry);
      socket?.close();
    };
  }, [slug]);

  useEffect(() => {
    bottom.current?.scrollIntoView({ block: "nearest" });
  }, [messages.length]);

  async function removeMessage(id: string) {
    try {
      await api(`/chat/${id}`, { method: "DELETE" });
      setMessages((m) => m.filter((x) => x.id !== id));
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't remove it");
    }
  }

  async function send(e: React.FormEvent) {
    e.preventDefault();
    if (!draft.trim()) return;
    setError(null);
    try {
      const msg = await api<ChatMessage>(`/communities/${slug}/chat`, { method: "POST", body: { body: draft } });
      setMessages((m) => (m.some((x) => x.id === msg.id) ? m : [...m, msg]));
      setDraft("");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't send");
    }
  }

  return (
    <div className="card" style={{ padding: 0, display: "flex", flexDirection: "column" }}>
      <div className="row small" style={{ justifyContent: "space-between", padding: "12px 18px", borderBottom: "1px solid var(--border)" }}>
        <strong>Live chat</strong>
        <span className="muted" aria-live="polite">
          {status === "live" ? "● Live" : status === "connecting" ? "Connecting…" : "Reconnecting…"}
        </span>
      </div>
      <div className="stack" style={{ gap: 12, padding: "16px 18px", maxHeight: 460, overflowY: "auto" }}>
        {messages.length === 0 && <span className="muted small">No messages yet. Say hi!</span>}
        {messages.map((m) => (
          <div key={m.id} className="row" style={{ alignItems: "flex-start", flexWrap: "nowrap" }}>
            <Avatar name={m.sender.display_name} url={m.sender.avatar_url} size={32} />
            <div className="small" style={{ minWidth: 0 }}>
              <Link href={`/u/${m.sender.username}`} style={{ color: "var(--text)", fontWeight: 700 }}>
                {m.sender.display_name}
              </Link>{" "}
              <span className="muted">{timeAgo(m.created_at)}</span>
              <div style={{ fontSize: 14, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{m.body}</div>
              {me && (
                <div className="row" style={{ gap: 12 }}>
                  {(canModerate || m.sender.username === me.username) && (
                    <button type="button" className="link-btn danger" onClick={() => removeMessage(m.id)}>
                      {m.sender.username === me.username ? "Delete" : "Remove"}
                    </button>
                  )}
                  {m.sender.username !== me.username && <ReportButton targetType="chat_message" targetId={m.id} />}
                </div>
              )}
            </div>
          </div>
        ))}
        <div ref={bottom} />
      </div>
      {me && isMember ? (
        <form className="row" onSubmit={send} style={{ padding: "12px 18px", borderTop: "1px solid var(--border)", flexWrap: "nowrap" }}>
          <label style={{ flex: 1 }}>
            <span style={{ position: "absolute", left: -9999 }}>Message</span>
            <input
              className="input"
              style={{ width: "100%" }}
              maxLength={1000}
              placeholder="Message the community"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
            />
          </label>
          <button className="btn btn-primary">Send</button>
        </form>
      ) : (
        <p className="muted small" style={{ margin: 0, padding: "12px 18px", borderTop: "1px solid var(--border)" }}>
          Join the community to chat.
        </p>
      )}
      {error && (
        <p className="error" style={{ margin: 0, padding: "0 18px 12px" }}>
          {error}
        </p>
      )}
    </div>
  );
}

function TopPlayers({ slug, platforms }: { slug: string; platforms: string[] }) {
  const [platform, setPlatform] = useState(platforms[0]);
  const [ladder, setLadder] = useState<Ladder | null>(null);

  useEffect(() => {
    if (platform) api<Ladder>(`/ladders/${slug}?platform=${platform}`).then(setLadder);
  }, [slug, platform]);

  if (!platform) return <p className="muted">This game has no ladders (it&apos;s not on PlayStation, Xbox or PC).</p>;

  return (
    <div className="card stack">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div className="row" style={{ gap: 6 }}>
          {platforms.map((p) => (
            <button
              key={p}
              className={p === platform ? "btn btn-primary" : "btn"}
              style={{ minHeight: 36, padding: "0 12px", fontSize: 13 }}
              aria-pressed={p === platform}
              onClick={() => setPlatform(p)}
            >
              {platformName(p)}
            </button>
          ))}
        </div>
        <Link href={`/ladders/${slug}`} className="small">
          Full ladder →
        </Link>
      </div>
      <span className="muted small">Hours played this month (verified)</span>
      {ladder?.entries.length === 0 && <p className="muted small" style={{ margin: 0 }}>Nobody on this ladder yet this month.</p>}
      {ladder?.entries.slice(0, 10).map((e) => (
        <Link key={e.username} href={`/u/${e.username}`} className="row" style={{ color: "var(--text)", flexWrap: "nowrap" }}>
          <strong style={{ width: 36, fontFamily: "Space Grotesk" }}>#{e.rank}</strong>
          <Avatar name={e.display_name} url={e.avatar_url} size={30} />
          <span style={{ flex: 1, fontWeight: 600 }}>{e.display_name}</span>
          <span className="muted">{(e.value / 60).toFixed(1)} h</span>
        </Link>
      ))}
      {ladder?.season_ends_at && (
        <span className="muted small">Season ends {timeAgoFuture(ladder.season_ends_at)}</span>
      )}
    </div>
  );
}

function timeAgoFuture(iso: string) {
  const days = Math.ceil((new Date(iso).getTime() - Date.now()) / 86400000);
  return days <= 1 ? "today" : `in ${days} days`;
}

// "Apply to moderate" for members, "Moderation tools" for moderators.
function ModRow({ community, onChange }: { community: CommunityPage; onChange: () => void }) {
  const { me } = useAuth();
  const [open, setOpen] = useState(false);
  const [letter, setLetter] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  if (!me) return null;
  if (community.can_moderate) {
    return (
      <span className="small">
        <Link href={`/moderation?c=${community.slug}`}>Moderation tools →</Link>
      </span>
    );
  }
  if (!community.is_member) return null;
  if (community.application_pending) return <span className="small muted">Your moderator application is waiting for review.</span>;
  if (me.is_minor) return null; // moderators are 18+

  async function apply(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api(`/communities/${community.slug}/mod-application`, { method: "POST", body: { cover_letter: letter } });
      setOpen(false);
      onChange();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't send it");
    } finally {
      setBusy(false);
    }
  }

  const len = letter.trim().length;
  return (
    <>
      <button type="button" className="link-btn" style={{ fontSize: 13, alignSelf: "flex-start" }} onClick={() => setOpen(true)}>
        Apply to moderate this community
      </button>
      <Dialog open={open} onClose={() => setOpen(false)} title={`Moderate ${community.title}`}>
        <form className="stack" onSubmit={apply} style={{ gap: 12 }}>
          <p className="small muted" style={{ margin: 0 }}>
            Moderators keep the posts and live chat friendly: they remove rule-breaking content and can ban players from this
            community. Moderators get Premium free while they moderate. The admin reviews your letter and your public posts and
            chat in this community (never your direct messages).
          </p>
          <label className="field">
            Why do you want to moderate, and why would you be good at it?
            <textarea
              className="input"
              style={{ minHeight: 160 }}
              maxLength={3000}
              value={letter}
              onChange={(e) => setLetter(e.target.value)}
            />
          </label>
          <span className="small muted">{len < 50 ? `At least ${50 - len} more characters` : `${len}/3000`}</span>
          {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
          <button className="btn btn-primary" disabled={len < 50 || busy}>
            Send application
          </button>
        </form>
      </Dialog>
    </>
  );
}

// Reviews tab: rating spread, your own logs, then everyone's written reviews.
function Reviews({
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
    <div className="stack" style={{ gap: 14 }}>
      <div className="card row" style={{ gap: 24, alignItems: "flex-end" }}>
        <div className="stack" style={{ gap: 2 }}>
          <span style={{ fontSize: 34, fontWeight: 800, fontFamily: "Space Grotesk" }}>{data.average ? data.average.toFixed(1) : "–"}</span>
          <span className="muted small">
            {data.ratings} {data.ratings === 1 ? "rating" : "ratings"} · {data.logs} {data.logs === 1 ? "log" : "logs"}
          </span>
        </div>
        <div className="stack" style={{ gap: 4, flex: "1 1 200px", maxWidth: 320 }}>
          <div className="hist" aria-label="Ratings from half a star to five stars">
            {data.histogram.map((n, i) => (
              <span key={i} style={{ height: `${(n / max) * 100}%` }} title={`${(i + 1) / 2} stars: ${n}`} />
            ))}
          </div>
          <div className="row muted" style={{ justifyContent: "space-between", fontSize: 11 }}>
            <span>½★</span>
            <span>5★</span>
          </div>
        </div>
        {onLog && (
          <button className="btn btn-primary" onClick={onLog} style={{ marginLeft: "auto" }}>
            {data.my_logs.length ? "Log a replay" : "Log it"}
          </button>
        )}
      </div>
      {data.my_logs.length > 0 && (
        <section className="stack" style={{ gap: 10 }}>
          <h2>Your logs</h2>
          {data.my_logs.map((l) => (
            <LogCard key={l.id + l.created_at} log={l} onEdit={onEdit} onDeleted={onChange} />
          ))}
        </section>
      )}
      <section className="stack" style={{ gap: 10 }}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <h2>Reviews</h2>
          <div className="row" style={{ gap: 6 }}>
            {(["recent", "popular"] as const).map((s) => (
              <button key={s} className={sort === s ? "chip chip-accent" : "chip"} style={{ cursor: "pointer" }} onClick={() => setSort(s)}>
                {s === "recent" ? "Newest" : "Most liked"}
              </button>
            ))}
          </div>
        </div>
        {items === null ? (
          <p className="muted">Loading…</p>
        ) : items.length === 0 ? (
          <div className="card muted">No written reviews yet. Finished it? Log it and say what you thought.</div>
        ) : (
          items.map((l) => <LogCard key={l.id} log={l} onEdit={onEdit} onDeleted={onChange} />)
        )}
      </section>
    </div>
  );
}
