"use client";

// Public profile: name, bio, joined date, roles, Top 4, followers, follow button.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import ReportButton from "@/components/ReportButton";
import Badges from "@/components/Badges";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import PostCard from "@/components/PostCard";
import { api, ApiError, platformName, type Page, type Post, type Profile } from "@/lib/api";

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
        <div style={{ height: 140, background: "var(--accent)", opacity: 0.85 }} />
        <div className="stack" style={{ padding: "0 24px 24px", gap: 14 }}>
          <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-end", marginTop: -44, position: "relative" }}>
            <div
              className="avatar"
              style={{ width: 96, height: 96, fontSize: 38, border: "5px solid var(--surface)", fontFamily: "Space Grotesk" }}
              aria-hidden="true"
            >
              {profile.display_name[0]?.toUpperCase()}
            </div>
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
        <h2>Mains</h2>
        {profile.top4.length === 0 ? (
          <p className="muted">No Top 4 yet.</p>
        ) : (
          <div className="grid4">
            {profile.top4.map((g) => (
              <GameTile key={g.slug} title={g.title} slug={g.slug} label={`#${g.position}`} coverUrl={g.cover_url} href={`/g/${g.slug}`} />
            ))}
          </div>
        )}
      </section>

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
