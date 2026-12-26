"use client";

// Public profile: who they are, their four mains, what they finished lately. Diary and posts in tabs.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import ReportButton from "@/components/ReportButton";
import Badges from "@/components/Badges";
import DiarySection from "@/components/DiarySection";
import CompetitiveCards from "@/components/CompetitiveCards";
import { useAuth } from "@/lib/auth";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import FollowDialog from "@/components/FollowDialog";
import { Roles } from "@/components/ProfileSheet";
import ListRow from "@/components/ListRow";
import MoreMenu from "@/components/MoreMenu";
import PostCard, { Avatar } from "@/components/PostCard";
import { ReplayIcon, ReviewIcon } from "@/components/Icons";
import { Stars } from "@/components/Stars";
import { api, ApiError, onlineOn, platformName, uploadPicture, type Diary, type GameList, type Page, type Post, type Profile } from "@/lib/api";

type Tab = "Profile" | "Diary" | "Lists" | "Posts";

export default function ProfilePage() {
  return (
    <AppShell>
      <ProfileView />
    </AppShell>
  );
}

function ProfileView() {
  const { username } = useParams<{ username: string }>();
  const [profile, setProfile] = useState<Profile | null>(null);
  const [notFound, setNotFound] = useState(false);
  const [busy, setBusy] = useState(false);
  const [posts, setPosts] = useState<Post[] | null>(null);
  const [editPosters, setEditPosters] = useState(false);
  const [diary, setDiary] = useState<Diary | null>(null);
  const [list, setList] = useState<"followers" | "following" | null>(null);
  const [tab, setTab] = useState<Tab>("Profile");
  const { me } = useAuth();
  const reload = () => api<Profile>(`/users/${username}`).then(setProfile);

  useEffect(() => {
    setProfile(null);
    setNotFound(false);
    setDiary(null);
    api<Diary>(`/users/${username}/logs`).then(setDiary).catch(() => {});
    api<Profile>(`/users/${username}`)
      .then(setProfile)
      .catch((e) => e instanceof ApiError && e.status === 404 && setNotFound(true));
    api<Page<Post>>(`/users/${username}/posts`).then((p) => setPosts(p.items)).catch(() => setPosts([]));
  }, [username]);

  async function toggleFollow() {
    if (!profile) return;
    setBusy(true);
    const following = profile.is_following;
    await api(`/users/${profile.username}/follow`, { method: following ? "DELETE" : "POST" });
    setProfile({
      ...profile,
      is_following: !following,
      followers_count: profile.followers_count + (following ? -1 : 1),
    });
    setBusy(false);
  }

  async function setBlocked(on: boolean) {
    if (!profile) return;
    if (on && !confirm(`Block ${profile.display_name}? You won't see each other's posts or be able to message. They aren't told.`)) return;
    await api(`/users/${profile.username}/block`, { method: on ? "POST" : "DELETE" });
    await reload();
    api<Page<Post>>(`/users/${username}/posts`).then((p) => setPosts(p.items));
    api<Diary>(`/users/${username}/logs`).then(setDiary);
  }

  if (notFound) return <p className="muted">That player doesn&apos;t exist.</p>;
  if (!profile) return <p className="muted">Loading…</p>;

  const joined = new Date(profile.member_since).toLocaleDateString("en", { month: "long", year: "numeric" });
  const roles = [
    profile.roles.admin && "Admin",
    profile.roles.premium && "Premium",
    ...profile.roles.moderator_of.map((g) => `${g} mod`),
  ].filter(Boolean) as string[];
  const recent = diary?.items.slice(0, 4) ?? [];

  return (
    // data-skin: visitors see the owner's skin on their profile.
    <div className="profile" data-skin={profile.skin}>
      <div className="narrow">
        {profile.banner_url && (
          <div className="banner" role="img" aria-label={`${profile.display_name}'s banner`} style={{ backgroundImage: `url(${profile.banner_url})` }} />
        )}
        <header className="who-head">
          <Avatar name={profile.display_name} url={profile.avatar_url} size={84} />
          <div>
            <h1>{profile.display_name}</h1>
            <span className="muted small">
              @{profile.username}
              {profile.pronouns && `, ${profile.pronouns}`}
              {profile.gender && `, ${profile.gender}`}
            </span>
          </div>
          {profile.online && (
            <span className="small online">
              {profile.online.game_name ? `Playing ${profile.online.game_name}` : "Online"} on {onlineOn(profile.online.platform)}
            </span>
          )}
          {profile.bio && <p style={{ maxWidth: 420 }}>{profile.bio}</p>}
          {roles.length > 0 && (
            <div className="row" style={{ gap: 5, justifyContent: "center" }}>
              {roles.map((r) => (
                <span key={r} className={r === "Premium" ? "chip chip-accent" : "chip"}>
                  {r}
                </span>
              ))}
            </div>
          )}
          <Roles p={profile} center />
          <div className="counts small">
            <button onClick={() => setList("followers")}>
              <strong>{profile.followers_count}</strong> <span className="muted">{profile.followers_count === 1 ? "follower" : "followers"}</span>
            </button>
            <button onClick={() => setList("following")}>
              <strong>{profile.following_count}</strong> <span className="muted">following</span>
            </button>
            {diary && (
              <span>
                <strong>{diary.total}</strong> <span className="muted">finished</span>
              </span>
            )}
          </div>
          <FollowDialog username={profile.username} which={list} onClose={() => setList(null)} />
          {profile.blocked_by_me && (
            <div className="stack" style={{ gap: 8, alignItems: "center" }}>
              <span className="muted small">You blocked {profile.display_name}. Neither of you sees the other&apos;s posts.</span>
              <button className="btn" onClick={() => setBlocked(false)}>
                Unblock
              </button>
            </div>
          )}
          {!profile.is_self && !profile.blocked_by_me && (
            <div className="row" style={{ gap: 8, justifyContent: "center" }}>
              <button
                className={profile.is_following ? "btn" : "btn btn-primary"}
                onClick={toggleFollow}
                disabled={busy}
                aria-pressed={profile.is_following}
              >
                {profile.is_following ? (profile.follows_you ? "Friends" : "Following") : profile.follows_you ? "Follow back" : "Follow"}
              </button>
              <Link className="btn" href={`/messages?to=${profile.username}`}>
                Message
              </Link>
              {me && (
                <Link className="btn" href={`/u/${profile.username}/head-2-head`}>
                  Head 2 Head
                </Link>
              )}
              {me && (
                <MoreMenu>
                  <button className="link-btn" onClick={() => setBlocked(true)}>
                    Block
                  </button>
                  <ReportButton targetType="user" username={profile.username} label="Report player" />
                </MoreMenu>
              )}
            </div>
          )}
        </header>

        <div className="tabs center" role="tablist" aria-label="Profile sections">
          {(["Profile", "Diary", "Lists", "Posts"] as Tab[]).map((t) => (
            <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>
              {t}
            </button>
          ))}
        </div>

        {tab === "Profile" && (
          <>
            <section className="section" style={{ borderTop: 0 }}>
              <div className="head">
                <h2>Mains</h2>
                {profile.is_self && (
                  <span className="row" style={{ gap: 16 }}>
                    {me?.is_premium && profile.top4.length > 0 && (
                      <button className="link-btn" onClick={() => setEditPosters(!editPosters)}>
                        {editPosters ? "Done" : "Change posters"}
                      </button>
                    )}
                    <Link href="/onboarding?from=profile">Edit Top 4</Link>
                  </span>
                )}
              </div>
              {profile.top4.length === 0 && !profile.is_self ? (
                <p className="muted">{profile.display_name} hasn&apos;t picked any yet.</p>
              ) : (
                <div className="posters">
                  {[1, 2, 3, 4].map((pos) => {
                    const g = profile.top4.find((x) => x.position === pos);
                    if (!g)
                      return profile.is_self ? (
                        <Link key={pos} className="slot" href="/onboarding?from=profile" aria-label="Pick a game">
                          +
                        </Link>
                      ) : null;
                    return (
                      <div key={pos} className="stack" style={{ gap: 6 }}>
                        <GameTile title={g.title} slug={g.slug} coverUrl={g.poster_url ?? g.cover_url} href={editPosters ? undefined : `/g/${g.slug}`} />
                        {editPosters && <PosterControls position={g.position} hasPoster={!!g.poster_url} onDone={reload} />}
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {recent.length > 0 && (
              <section className="section" style={{ paddingBottom: 0 }}>
                <div className="head">
                  <h2>Recently logged</h2>
                </div>
                <div className="posters">
                  {recent.map((l) => (
                    <figure key={l.id}>
                      <GameTile title={l.game.title} slug={l.game.slug} coverUrl={l.game.cover_url} href={`/g/${l.game.slug}`} />
                      <figcaption className="row nowrap" style={{ gap: 5 }}>
                        <Stars rating={l.rating} size={12} />
                        {l.playthrough === "replay" && <ReplayIcon />}
                        {l.review && <ReviewIcon />}
                      </figcaption>
                    </figure>
                  ))}
                </div>
                <button className="nav-row" style={{ marginTop: 14 }} onClick={() => setTab("Diary")}>
                  Full diary
                </button>
              </section>
            )}

            <Badges badges={profile.badges} />
            <CompetitiveCards username={profile.username} />

            <p className="section muted small">
              Joined {joined}
              {profile.linked.length > 0 &&
                `. Verified on ${profile.linked.map((l) => platformName(l.platform) + (l.gamertag ? ` as ${l.gamertag}` : "")).join(", ")}`}
              .
            </p>
          </>
        )}

        {tab === "Diary" && <DiarySection username={profile.username} diary={diary} setDiary={setDiary} />}

        {tab === "Lists" && <UserLists username={profile.username} mine={profile.is_self} />}

        {tab === "Posts" && (
          <>
            {posts?.length === 0 && <p className="card muted">No posts yet.</p>}
            {posts?.map((p) => (
              <PostCard key={p.id} post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
            ))}
          </>
        )}
      </div>
    </div>
  );
}

function UserLists({ username, mine }: { username: string; mine: boolean }) {
  const [lists, setLists] = useState<GameList[] | null>(null);
  useEffect(() => {
    api<GameList[]>(`/users/${username}/lists`).then(setLists).catch(() => setLists([]));
  }, [username]);
  return (
    <div className="panel">
      {mine && (
        <div className="card row between nowrap">
          <span className="muted">{lists?.length ? "Your lists" : "Best co-op games, worst endings, your backlog…"}</span>
          <Link className="btn btn-primary" href="/list/new">
            New list
          </Link>
        </div>
      )}
      {!mine && lists?.length === 0 && <p className="card muted">No lists yet.</p>}
      {lists?.map((l) => <ListRow key={l.id} list={l} showAuthor={false} />)}
    </div>
  );
}

// Premium: upload or remove the custom poster for one Top 4 slot.
function PosterControls({ position, hasPoster, onDone }: { position: number; hasPoster: boolean; onDone: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function set(file: File | null) {
    setBusy(true);
    setError(null);
    try {
      const upload_id = file ? (await uploadPicture(file, "poster")).id : null;
      await api(`/me/top4/${position}/poster`, { method: "PUT", body: { upload_id } });
      onDone();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't save the poster");
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="stack" style={{ gap: 4 }}>
      <label className="link-btn">
        {busy ? "Saving…" : hasPoster ? "Replace" : "Upload"}
        <input type="file" accept="image/jpeg,image/png,image/webp" hidden disabled={busy} onChange={(e) => e.target.files?.[0] && set(e.target.files[0])} />
      </label>
      {hasPoster && (
        <button className="link-btn" disabled={busy} onClick={() => set(null)}>
          Use cover
        </button>
      )}
      {error && <span className="error small">{error}</span>}
    </div>
  );
}
