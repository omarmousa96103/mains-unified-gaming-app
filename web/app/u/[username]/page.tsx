"use client";

// Public profile: name, bio, joined date, roles, Top 4, followers, follow button.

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
import PostCard from "@/components/PostCard";
import { api, ApiError, platformName, uploadPicture, type Page, type Post, type Profile } from "@/lib/api";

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
  const { me } = useAuth();
  const reload = () => api<Profile>(`/users/${username}`).then(setProfile);

  useEffect(() => {
    setProfile(null);
    setNotFound(false);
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

  if (notFound) return <p className="muted">That player doesn&apos;t exist.</p>;
  if (!profile) return <p className="muted">Loading…</p>;

  const joined = new Date(profile.member_since).toLocaleDateString("en", { month: "long", year: "numeric" });
  const subtitle = ["@" + profile.username, profile.pronouns, profile.gender, `Member since ${joined}`].filter(Boolean);
  const friends = profile.is_following && profile.follows_you;

  return (
    // data-skin: visitors see the owner's skin on their profile.
    <div className="stack" style={{ gap: 24, maxWidth: 1000 }} data-skin={profile.skin}>
      <section className="card" style={{ padding: 0, overflow: "hidden" }}>
        <div
          role={profile.banner_url ? "img" : undefined}
          aria-label={profile.banner_url ? `${profile.display_name}'s banner` : undefined}
          style={{
            height: 180,
            background: profile.banner_url ? `url(${profile.banner_url}) center / cover` : "var(--accent)",
            opacity: profile.banner_url ? 1 : 0.85,
          }}
        />
        <div className="stack" style={{ padding: "0 24px 24px", gap: 14 }}>
          <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-end", marginTop: -44, position: "relative" }}>
            {profile.avatar_url ? (
              // eslint-disable-next-line @next/next/no-img-element
              <img
                className="avatar"
                src={profile.avatar_url}
                alt=""
                style={{ width: 96, height: 96, border: "5px solid var(--surface)", objectFit: "cover" }}
              />
            ) : (
              <div
                className="avatar"
                style={{ width: 96, height: 96, fontSize: 38, border: "5px solid var(--surface)", fontFamily: "Space Grotesk" }}
                aria-hidden="true"
              >
                {profile.display_name[0]?.toUpperCase()}
              </div>
            )}
            {profile.is_self ? (
              <Link className="btn" href="/settings">
                Edit profile
              </Link>
            ) : (
              <div className="row" style={{ gap: 8 }}>
                <Link className="btn" href={`/messages?to=${profile.username}`}>
                  Message
                </Link>
                <button
                  className={profile.is_following ? "btn" : "btn btn-primary"}
                  onClick={toggleFollow}
                  disabled={busy}
                  aria-pressed={profile.is_following}
                >
                  {profile.is_following ? "Following" : profile.follows_you ? "Follow back" : "Follow"}
                </button>
              </div>
            )}
          </div>
          <div className="stack" style={{ gap: 4 }}>
            <h1>{profile.display_name}</h1>
            <span className="muted small">{subtitle.join(" · ")}</span>
          </div>
          <div className="row" style={{ gap: 8 }}>
            {profile.roles.admin && <span className="chip">Admin</span>}
            {profile.roles.premium && <span className="chip chip-accent">Premium</span>}
            {profile.roles.verified && <span className="chip">Verified</span>}
            {profile.roles.moderator_of.map((g) => (
              <span key={g} className="chip">
                Mod · {g}
              </span>
            ))}
            {friends && <span className="chip">Friends</span>}
            {!profile.is_self && profile.follows_you && !profile.is_following && <span className="chip">Follows you</span>}
            {!profile.is_self && <ReportButton targetType="user" username={profile.username} label="Report player" />}
          </div>
          {profile.bio && <p style={{ margin: 0, maxWidth: 640 }}>{profile.bio}</p>}
          {profile.linked.length > 0 && (
            <div className="row small" style={{ gap: 6 }}>
              <span className="muted">Linked</span>
              {profile.linked.map((l) => (
                <span key={l.platform} className="chip">
                  {platformName(l.platform)}
                  {l.gamertag ? ` · ${l.gamertag}` : ""}
                </span>
              ))}
            </div>
          )}
          <div className="row" style={{ gap: 24 }}>
            <span>
              <strong>{profile.followers_count}</strong> <span className="muted">followers</span>
            </span>
            <span>
              <strong>{profile.following_count}</strong> <span className="muted">following</span>
            </span>
          </div>
        </div>
      </section>

      <Badges badges={profile.badges} />

      <section className="stack">
        <div className="row" style={{ justifyContent: "space-between" }}>
          <h2>Mains</h2>
          {profile.is_self && (
            <div className="row" style={{ gap: 8 }}>
              {me?.is_premium && profile.top4.length > 0 && (
                <button className={editPosters ? "btn btn-primary" : "btn"} onClick={() => setEditPosters(!editPosters)}>
                  {editPosters ? "Done" : "Posters"}
                </button>
              )}
              <Link className="btn" href="/onboarding?from=profile">
                Edit Top 4
              </Link>
            </div>
          )}
        </div>
        {profile.top4.length === 0 ? (
          <p className="muted">
            No Top 4 yet.{" "}
            {profile.is_self && <Link href="/onboarding?from=profile">Pick your mains</Link>}
          </p>
        ) : (
          <div className="grid4">
            {profile.top4.map((g) => (
              <div key={g.slug} className="stack" style={{ gap: 6 }}>
                <GameTile
                  title={g.title}
                  slug={g.slug}
                  label={`#${g.position}`}
                  coverUrl={g.poster_url ?? g.cover_url}
                  poster={!!g.poster_url}
                  href={editPosters ? undefined : `/g/${g.slug}`}
                />
                {editPosters && <PosterControls position={g.position} hasPoster={!!g.poster_url} onDone={reload} />}
              </div>
            ))}
          </div>
        )}
      </section>

      <CompetitiveCards username={profile.username} />

      <DiarySection username={profile.username} />

      <section className="stack">
        <h2>Posts</h2>
        {posts?.length === 0 && <p className="muted">No posts yet.</p>}
        {posts?.map((p) => (
          <PostCard key={p.id} post={p} onDeleted={(id) => setPosts(posts.filter((x) => x.id !== id))} />
        ))}
      </section>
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
      <label className="btn" style={{ minHeight: 34, fontSize: 13, cursor: "pointer" }}>
        {busy ? "Saving…" : hasPoster ? "Change poster" : "Upload poster"}
        <input type="file" accept="image/jpeg,image/png,image/webp" hidden disabled={busy} onChange={(e) => e.target.files?.[0] && set(e.target.files[0])} />
      </label>
      {hasPoster && (
        <button className="link-btn" disabled={busy} onClick={() => set(null)}>
          Use the game cover
        </button>
      )}
      {error && <span className="error small">{error}</span>}
    </div>
  );
}
