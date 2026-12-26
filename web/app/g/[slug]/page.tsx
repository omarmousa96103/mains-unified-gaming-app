"use client";

// A game's page: scores, the three boxes (reviews, members, lists), cast and details, then its community.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell from "@/components/AppShell";
import { Poster } from "@/components/GameTile";
import PostCard, { Avatar } from "@/components/PostCard";
import {
  api,
  ApiError,
  platformName,
  timeAgo,
  wsUrl,
  uploadPicture, isVideo, mergeMessages, type Author,
  type Uploaded,
  type GameLog,
  type ReviewsPage,
  type ChatMessage,
  type CommunityPage,
  type GamePage,
  type Ladder,
  type Page,
  type Post,
} from "@/lib/api";
import { useAuth } from "@/lib/auth";
import Dialog from "@/components/Dialog";
import LogDialog from "@/components/LogDialog";
import AddToList from "@/components/AddToList";
import GameInfo from "@/components/GameInfo";
import { gameHint } from "@/lib/motion";
import ReportButton from "@/components/ReportButton";
import ProfileSheet from "@/components/ProfileSheet";
import MoreMenu from "@/components/MoreMenu";
import LadderList from "@/components/LadderList";

type Tab = "posts" | "chat" | "top";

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
  const [listOpen, setListOpen] = useState(false);
  const [logged, setLogged] = useState<GameLog | null>(null);
  const { me } = useAuth();
  const loadReviews = useCallback(() => {
    api<ReviewsPage>(`/games/${slug}/reviews`)
      .then(setReviews)
      .catch(() => {});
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

  // The first time anyone opens a game, its description, crew and cast are still on their way.
  // Show the page without them and add them when they arrive (or give up after a while).
  const filling = game?.filling ?? false;
  useEffect(() => {
    if (!filling) return;
    let alive = true;
    let tries = 0;
    const t = setInterval(async () => {
      tries += 1;
      const g = await api<GamePage>(`/games/${slug}?check=true`).catch(() => null);
      if (!alive) return;
      if (g && !g.filling) setGame(g);
      else if (tries >= 15) setGame((old) => old && { ...old, filling: false });
    }, 1000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [slug, filling]);

  async function toggleJoin() {
    if (!community) return;
    setBusy(true);
    await api(`/communities/${slug}/membership`, { method: community.is_member ? "DELETE" : "POST" });
    await load();
    setBusy(false);
  }

  if (notFound) return <p className="muted">We couldn&apos;t find that game.</p>;
  if (!game || !community) {
    // We usually know the poster already (it was just pressed), so show it while the rest loads.
    const hint = gameHint(slug);
    if (!hint) return <p className="muted">Loading…</p>;
    return (
      <div className="narrow">
        <section className="game-head">
          <span className="grown">
            <Poster title={hint.title} slug={slug} url={hint.cover_url} />
          </span>
          <h1>{hint.title}</h1>
        </section>
      </div>
    );
  }

  const facts = [game.release_year, game.developers[0]].filter(Boolean).join(", ");
  const description = game.summary ?? "";
  const boxes: [string, string, number][] = [
    ["reviews", game.counts.reviews === 1 ? "Review" : "Reviews", game.counts.reviews],
    ["members", game.counts.players === 1 ? "Member" : "Members", game.counts.players],
    ["lists", game.counts.lists === 1 ? "List" : "Lists", game.counts.lists],
  ];

  return (
    <div className="narrow">
      <section className="game-head">
        <span className="grown">
          <Poster title={game.title} slug={game.slug} url={game.cover_url} />
        </span>
        <div className="stack" style={{ gap: 10 }}>
          <div>
            <h1>{game.title}</h1>
            <span className="muted small">{facts}</span>
          </div>
          <div className="scores">
            {reviews && reviews.ratings > 0 && (
              <span>
                <span className="num">
                  {reviews.average?.toFixed(1)}
                  <span className="stars" style={{ fontSize: 17, marginLeft: 2 }}>
                    ★
                  </span>
                </span>
                Mains
              </span>
            )}
            {game.critic_rating != null && (
              <span>
                <span className="num">{Math.round(game.critic_rating)}</span>critics
              </span>
            )}
            {game.user_rating != null && (
              <span>
                <span className="num">{Math.round(game.user_rating)}</span>players
              </span>
            )}
          </div>
          {me && (
            <div className="row" style={{ gap: 8 }}>
              <button className="btn btn-primary" onClick={() => setLogOpen(true)}>
                {reviews?.my_logs.length ? "Log again" : "Log it"}
              </button>
              <button className="btn" onClick={() => setListOpen(true)}>
                Add to list
              </button>
            </div>
          )}
        </div>
      </section>

      {logged && (
        <p className="note panel" role="status" style={{ marginTop: 14 }}>
          Logged. It&apos;s in <Link href={`/u/${me?.username}`}>your diary</Link>
          {logged.review ? (
            <>
              {" "}and in <Link href={`/g/${slug}/reviews`}>Reviews</Link>
            </>
          ) : null}
          .
        </p>
      )}

      {!description && game.filling && <p className="muted waiting">Getting the description…</p>}
      {description && (
        <div className="stack" style={{ gap: 6, paddingTop: 14, alignItems: "flex-start" }}>
          <p className={showMore ? undefined : "clamp"} style={{ color: "var(--text-2)" }}>
            {description}
          </p>
          {description.length > 160 && (
            <button className="link-btn" onClick={() => setShowMore(!showMore)} aria-expanded={showMore}>
              {showMore ? "Less" : "More"}
            </button>
          )}
        </div>
      )}

      <nav className="boxes" aria-label="Reviews, members and lists">
        {boxes.map(([page, label, n]) => (
          <Link key={page} href={`/g/${slug}/${page}`} className={page}>
            <span className="num">{n.toLocaleString()}</span>
            {label}
          </Link>
        ))}
      </nav>

      <GameInfo key={game.slug} game={game} />

      <section className="section" style={{ paddingBottom: 0 }}>
        <div className="row between nowrap" style={{ alignItems: "flex-start" }}>
          <div>
            <h2>Community</h2>
            <span className="muted small">
              {community.member_count.toLocaleString()} joined
              {community.in_chat > 0 && `, ${community.in_chat} in chat now`}
            </span>
          </div>
          {community.banned ? (
            <span className="muted small">You&apos;re banned from this community.</span>
          ) : (
            <button className={community.is_member ? "btn" : "btn btn-primary"} onClick={toggleJoin} disabled={busy} aria-pressed={community.is_member}>
              {community.is_member ? "Joined" : "Join"}
            </button>
          )}
        </div>
        <div className="row small muted" style={{ gap: "4px 16px", paddingTop: 4 }}>
          {community.moderators.length > 0 && (
            <span>
              Moderated by{" "}
              {community.moderators.map((m, i) => (
                <span key={m.username}>
                  {i > 0 && ", "}
                  <Link href={`/u/${m.username}`}>{m.display_name}</Link>
                </span>
              ))}
            </span>
          )}
          <ModRow community={community} onChange={load} />
        </div>
        <div className="tabs" role="tablist" aria-label="Community sections">
          {(
            [
              ["posts", "Posts"],
              ["chat", "Chat"],
              ["top", "Ladder"],
            ] as [Tab, string][]
          ).map(([id, label]) => (
            <button key={id} role="tab" aria-selected={tab === id} onClick={() => setTab(id)}>
              {label}
            </button>
          ))}
        </div>
        <div key={tab} className="panel">
          {tab === "posts" && <Posts slug={slug} isMember={community.is_member} onJoin={toggleJoin} />}
          {tab === "chat" && <Chat slug={slug} isMember={community.is_member} canModerate={community.can_moderate} />}
          {tab === "top" && <TopPlayers slug={slug} platforms={game.platforms} />}
        </div>
      </section>

      <p className="muted small" style={{ paddingTop: 18 }}>
        {game.from_igdb && "Game info from IGDB.com"}
        {game.rawg_slug && (
          <>
            Game info and picture from{" "}
            <a href={`https://rawg.io/games/${game.rawg_slug}`} target="_blank" rel="noreferrer">
              RAWG
            </a>
          </>
        )}
      </p>

      <LogDialog
        open={logOpen}
        onClose={() => setLogOpen(false)}
        gameSlug={slug}
        gameTitle={game.title}
        platforms={game.platforms}
        isReplayLikely={!!reviews?.my_logs.length}
        // Stay here: the reviews are behind their own box.
        onSaved={(l) => {
          setLogged(l);
          loadReviews();
          load();
        }}
      />
      <AddToList slug={slug} open={listOpen} onClose={() => setListOpen(false)} onChange={load} />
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
  const [writing, setWriting] = useState(false); // the box grows when you tap it

  async function addPictures(files: FileList | null) {
    if (!files) return;
    setError(null);
    setUploading(true);
    try {
      for (const f of Array.from(files).slice(0, 4 - pics.length)) {
        const up = await uploadPicture(f, f.type.startsWith("video/") ? "clip" : "post");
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
      setWriting(false);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't post");
    }
  }

  return (
    <div>
      {isMember ? (
        <form className="card stack" style={{ gap: 8 }} onSubmit={submit}>
          <label className="field">
            <span className="sr">New post</span>
            <textarea
              className="input"
              maxLength={5000}
              placeholder="Share a tip, a win or a question"
              rows={1}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onFocus={() => setWriting(true)}
              style={{ minHeight: writing ? 84 : 42, resize: writing ? "vertical" : "none" }}
            />
          </label>
          {pics.length > 0 && (
            <div className="thumbs">
              {pics.map((p) => (
                <div key={p.id} className="thumb">
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  {isVideo(p.url) ? <video src={p.url} muted preload="metadata" /> : <img src={p.url} alt="" />}
                  <button type="button" aria-label="Remove picture" onClick={() => setPics(pics.filter((x) => x.id !== p.id))}>
                    ✕
                  </button>
                </div>
              ))}
            </div>
          )}
          {writing && (
            <div className="row" style={{ justifyContent: "space-between" }}>
              <label
                className="link-btn"
                style={{ cursor: pics.length >= 4 ? "not-allowed" : "pointer", opacity: pics.length >= 4 ? 0.5 : 1 }}
              >
                {uploading ? "Uploading…" : "Add pictures or a clip"}
                <input
                  type="file"
                  accept="image/jpeg,image/png,image/webp,image/gif,video/mp4,video/quicktime,video/webm"
                  multiple
                  hidden
                  disabled={pics.length >= 4 || uploading}
                  onChange={(e) => {
                    addPictures(e.target.files);
                    e.target.value = "";
                  }}
                />
              </label>
              <button className="btn" disabled={(!draft.trim() && pics.length === 0) || uploading}>
                Post
              </button>
            </div>
          )}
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
      {posts?.length === 0 && <p className="card muted">No posts yet. Start the conversation.</p>}
      {posts?.map((p) => (
        <PostCard key={p.id} hideCommunity post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
      ))}
      {cursor && (
        <button className="btn" style={{ margin: "14px auto", display: "flex" }} onClick={more}>
          Show more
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
  const [viewing, setViewing] = useState<string | null>(null);
  const blockedNow = useRef(new Set<string>());
  const fresh = useRef(new Set<string>()); // arrived while you watch: these slide in

  useEffect(() => {
    let socket: WebSocket | null = null;
    let closed = false;
    let retry: ReturnType<typeof setTimeout>;
    // Live messages go to everyone at once, so people you blocked are filtered out here.
    const blocked = blockedNow.current;
    api<Author[]>("/me/blocks").then((l) => l.forEach((p) => blocked.add(p.username))).catch(() => {});

    setMessages([]);
    // Added to what's there, not put in its place: live messages may have arrived first.
    const history = () =>
      api<ChatMessage[]>(`/communities/${slug}/chat`)
        .then((old) => !closed && setMessages((m) => mergeMessages(old, m)))
        .catch(() => {});
    history();
    let connected = false;

    // Live updates. Reconnects by itself if the connection drops.
    function connect() {
      socket = new WebSocket(wsUrl(`/communities/${slug}/chat/ws`));
      socket.onopen = () => {
        setStatus("live");
        if (connected) history(); // back after a dropped connection: get what we missed
        connected = true;
      };
      socket.onmessage = (e) => {
        const msg = JSON.parse(e.data) as ChatMessage;
        if (blocked.has(msg.sender.username)) return;
        if (msg.deleted) {
          setMessages((m) => m.filter((x) => x.id !== msg.id)); // a moderator removed it
          return;
        }
        fresh.current.add(msg.id);
        setMessages((m) => mergeMessages(m, [msg]).slice(-200));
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
      fresh.current.add(msg.id);
      setMessages((m) => mergeMessages(m, [msg]));
      setDraft("");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't send");
    }
  }

  return (
    <div>
      <ProfileSheet
        username={viewing}
        community={slug}
        onClose={() => setViewing(null)}
        onBlocked={(u) => {
          blockedNow.current.add(u);
          setMessages((m) => m.filter((x) => x.sender.username !== u));
        }}
      />
      <div className="chat-log">
        {messages.length === 0 && <p className="muted">No messages yet. Say hi.</p>}
        {messages.map((m) => (
          <div key={m.id} className={fresh.current.has(m.id) ? "chat-line fresh" : "chat-line"}>
            <button type="button" className="plain" onClick={() => setViewing(m.sender.username)} aria-label={`${m.sender.display_name}'s profile`}>
              <Avatar name={m.sender.display_name} url={m.sender.avatar_url} size={28} />
            </button>
            <div style={{ minWidth: 0, flex: 1, lineHeight: 1.3 }}>
              <button type="button" className="plain" onClick={() => setViewing(m.sender.username)}>
                <strong>{m.sender.display_name}</strong>
              </button>{" "}
              <span className="muted small">{timeAgo(m.created_at)}</span>
              <div className="text">{m.body}</div>
            </div>
            {me && (
              <MoreMenu>
                {(canModerate || m.sender.username === me.username) && (
                  <button type="button" className="link-btn" onClick={() => removeMessage(m.id)}>
                    Delete
                  </button>
                )}
                {m.sender.username !== me.username && <ReportButton targetType="chat_message" targetId={m.id} />}
              </MoreMenu>
            )}
          </div>
        ))}
        <div ref={bottom} />
      </div>
      {me && isMember ? (
        <form className="compose" onSubmit={send}>
          <input
            className="input"
            maxLength={1000}
            placeholder="Message everyone"
            aria-label="Message everyone"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
          />
          <button className="btn btn-primary" style={{ minHeight: 42 }} disabled={!draft.trim()}>
            Send
          </button>
        </form>
      ) : (
        <p className="card muted">Join to chat.</p>
      )}
      <span className="muted small" aria-live="polite">
        {status === "live" ? (
          <>
            <i className="live" />
            Live
          </>
        ) : status === "connecting" ? (
          "Connecting…"
        ) : (
          "Reconnecting…"
        )}
      </span>
      {error && <p className="error">{error}</p>}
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
    <div className="stack" style={{ gap: 10, paddingTop: 14 }}>
      <div className="row between">
        <div className="seg">
          {platforms.map((p) => (
            <button key={p} aria-pressed={p === platform} onClick={() => setPlatform(p)}>
              {platformName(p)}
            </button>
          ))}
        </div>
        <span className="muted small">Hours this month</span>
      </div>
      {ladder?.entries.length === 0 ? (
        <p className="muted">Nobody here yet this month. Link your account in Settings to be first.</p>
      ) : (
        <LadderList
          entries={ladder?.entries.slice(0, 10) ?? []}
          me={ladder?.me?.username}
          format={(e) => `${(e.value / 60).toFixed(1)} h`}
        />
      )}
      <Link href={`/ladders/${slug}?platform=${platform}`} className="nav-row" style={{ borderTop: 0 }}>
        <span>
          Full ladder
          {ladder?.season_ends_at && <span className="muted small"> (season ends {timeAgoFuture(ladder.season_ends_at)})</span>}
        </span>
      </Link>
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
        <Link href={`/moderation?c=${community.slug}`}>Moderation tools</Link>
      </span>
    );
  }
  if (!community.is_member) return null;
  if (community.application_pending)
    return <span className="small muted">Your moderator application is waiting for review.</span>;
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
      <button type="button" className="link-btn" style={{ alignSelf: "flex-start" }} onClick={() => setOpen(true)}>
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
          {error && (
            <p className="error" style={{ margin: 0 }}>
              {error}
            </p>
          )}
          <button className="btn btn-primary" disabled={len < 50 || busy}>
            Send application
          </button>
        </form>
      </Dialog>
    </>
  );
}
