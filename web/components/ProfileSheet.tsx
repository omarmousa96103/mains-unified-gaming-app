"use client";

// The profile that slides up when you press someone in live chat, so you don't leave the chat.

import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import Badges from "@/components/Badges";
import CompetitiveCards from "@/components/CompetitiveCards";
import GameTile, { Cover } from "@/components/GameTile";
import { MessagesIcon } from "@/components/Icons";
import LogCard from "@/components/LogCard";
import MoreMenu from "@/components/MoreMenu";
import { Avatar } from "@/components/PostCard";
import ReportButton from "@/components/ReportButton";
import RolePicker from "@/components/RolePicker";
import { api, onlineOn, platformName, playedFor, type Diary, type Profile } from "@/lib/api";
import { useAuth } from "@/lib/auth";

type Tab = "Main" | "Top 4" | "Activity";
const MEDAL = ["", "var(--gold)", "var(--silver)", "var(--bronze)"];
const day = (iso: string) => new Date(iso).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });

export default function ProfileSheet({
  username,
  community,
  onClose,
  onBlocked,
}: {
  username: string | null;
  /** The community you're chatting in: shows when they joined it. */
  community: string;
  onClose: () => void;
  onBlocked: (username: string) => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (username && !d.open) d.showModal();
    if (!username && d.open) d.close();
  }, [username, mounted]);
  if (!mounted) return null;
  return createPortal(
    <dialog ref={ref} className="dialog sheet" aria-label="Profile" onClose={(e) => e.target === ref.current && onClose()} onClick={(e) => e.target === ref.current && onClose()}>
      {username && <Sheet key={username} username={username} community={community} onClose={onClose} onBlocked={onBlocked} />}
    </dialog>,
    document.body,
  );
}

function Sheet({ username, community, onClose, onBlocked }: { username: string; community: string; onClose: () => void; onBlocked: (u: string) => void }) {
  const { me } = useAuth();
  const [p, setP] = useState<Profile | null>(null);
  const [failed, setFailed] = useState(false);
  const [diary, setDiary] = useState<Diary | null>(null);
  const [tab, setTab] = useState<Tab>("Main");
  const [editing, setEditing] = useState(false);
  const [showMutual, setShowMutual] = useState(false);
  const [busy, setBusy] = useState(false);
  const load = () => api<Profile>(`/users/${username}?community=${encodeURIComponent(community)}`).then(setP);

  useEffect(() => {
    load().catch(() => setFailed(true));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [username, community]);
  useEffect(() => {
    if (tab === "Activity" && !diary) api<Diary>(`/users/${username}/logs`).then(setDiary).catch(() => {});
  }, [tab, diary, username]);

  if (!p)
    return (
      <div className="sheet-body" style={{ paddingTop: 18 }}>
        <div className="row between nowrap">
          <p className="muted">{failed ? "This profile isn't available." : "Loading…"}</p>
          <button className="btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    );

  async function toggleFollow() {
    if (!p) return;
    setBusy(true);
    try {
      await api(`/users/${p.username}/follow`, { method: p.is_following ? "DELETE" : "POST" });
      await load();
    } finally {
      setBusy(false);
    }
  }
  async function block() {
    if (!p || !confirm(`Block ${p.display_name}? You won't see each other's posts or be able to message. They aren't told.`)) return;
    await api(`/users/${p.username}/block`, { method: "POST" });
    onBlocked(p.username);
    onClose();
  }

  return (
    <div data-skin={p.skin} className="sheet-skin">
      <div className="sheet-banner" style={p.banner_url ? { backgroundImage: `url(${p.banner_url})` } : undefined}>
        <button className="sheet-x" onClick={onClose} aria-label="Close">
          ✕
        </button>
        {me && !p.is_self && (
          <MoreMenu>
            <button className="link-btn" onClick={block}>
              Block
            </button>
            <ReportButton targetType="user" username={p.username} label="Report player" />
          </MoreMenu>
        )}
      </div>
      <div className="sheet-body">
        <span className="sheet-face">
          <Avatar name={p.display_name} url={p.avatar_url} size={80} />
          {p.online && <i title="Online" />}
        </span>
        <h2 style={{ fontSize: 28 }}>{p.display_name}</h2>
        <span className="muted">
          @{p.username}
          {p.pronouns && `, ${p.pronouns}`}
        </span>

        {(p.badges.length > 0 || p.roles.admin || p.roles.premium || p.roles.moderator_of.length > 0) && (
          <div className="row" style={{ gap: 6, marginTop: 8 }}>
            {p.badges.length > 0 && (
              <button className="medals" onClick={() => setTab("Activity")} aria-label={`${p.badges.length} ladder ${p.badges.length === 1 ? "badge" : "badges"}`}>
                {p.badges.slice(0, 5).map((b) => (
                  <span key={`${b.game_slug}${b.platform}${b.season}`} className="medal" style={{ background: MEDAL[b.place] }}>
                    {b.place}
                  </span>
                ))}
                {p.badges.length > 5 && <span className="muted small">+{p.badges.length - 5}</span>}
              </button>
            )}
            {p.roles.admin && <span className="chip">Admin</span>}
            {p.roles.premium && <span className="chip chip-accent">Premium</span>}
            {p.roles.moderator_of.map((g) => (
              <span key={g} className="chip">
                {g} mod
              </span>
            ))}
          </div>
        )}

        {p.mutual.length > 0 && (
          <>
            <button className="mutual" aria-expanded={showMutual} onClick={() => setShowMutual(!showMutual)}>
              <span className="covers">
                {p.mutual.slice(0, 3).map((m) => (
                  <Cover key={m.slug} title={m.title} slug={m.slug} url={m.cover_url} size={22} />
                ))}
              </span>
              <span>
                {p.mutual.length} mutual {p.mutual.length === 1 ? "community" : "communities"}
              </span>
            </button>
            {showMutual && (
              <div className="list">
                {p.mutual.map((m) => (
                  <Link key={m.slug} href={`/g/${m.slug}`} className="dm-item" onClick={onClose}>
                    <Cover title={m.title} slug={m.slug} url={m.cover_url} size={28} />
                    <span className="txt">{m.title}</span>
                    {m.moderator && <span className="chip">Moderator</span>}
                  </Link>
                ))}
              </div>
            )}
          </>
        )}

        <div className="row nowrap" style={{ gap: 8, margin: "14px 0 6px" }}>
          {p.is_self ? (
            <>
              <button className="btn" style={{ flex: 1 }} onClick={() => (setTab("Main"), setEditing(!editing))}>
                {editing ? "Done" : "Edit roles"}
              </button>
              <Link className="btn" style={{ flex: 1 }} href="/settings">
                Edit profile
              </Link>
            </>
          ) : (
            me && (
              <>
                <button className={p.is_following ? "btn" : "btn btn-primary"} style={{ flex: 1 }} onClick={toggleFollow} disabled={busy} aria-pressed={p.is_following}>
                  {p.is_following ? (p.follows_you ? "Friends" : "Following") : p.follows_you ? "Follow back" : "Follow"}
                </button>
                <Link className="btn" href={`/messages?to=${p.username}`} aria-label="Message">
                  <MessagesIcon />
                </Link>
                <Link className="btn" href={`/u/${p.username}/head-2-head`}>
                  Head 2 Head
                </Link>
              </>
            )
          )}
        </div>

        <div className="tabs" role="tablist" aria-label="Profile sections">
          {(["Main", "Top 4", "Activity"] as Tab[]).map((t) => (
            <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>
              {t}
            </button>
          ))}
        </div>

        {tab === "Main" && (
          <div className="stack" style={{ paddingTop: 14, gap: 16 }}>
            {p.online && (
              <div className="playing">
                <span className="small">{p.online.game_name ? "Playing" : "Online"} on {onlineOn(p.online.platform)}</span>
                {p.online.game_name && (
                  <div className="row nowrap">
                    <Cover title={p.online.game_name} slug={p.online.slug ?? p.online.game_name} url={p.online.cover_url} size={42} />
                    <span style={{ lineHeight: 1.3 }}>
                      {p.online.slug ? (
                        <Link href={`/g/${p.online.slug}`} onClick={onClose}>
                          <strong>{p.online.game_name}</strong>
                        </Link>
                      ) : (
                        <strong>{p.online.game_name}</strong>
                      )}
                      {p.online.since && <span className="online small" style={{ display: "block" }}>for {playedFor(p.online.since)}</span>}
                    </span>
                  </div>
                )}
              </div>
            )}
            {p.bio && <p className="text">{p.bio}</p>}
            {editing ? (
              <RolePicker onSaved={load} />
            ) : (
              (p.picked_roles.length > 0 || p.under_18 || p.is_self) && (
                <div>
                  <h3>Roles</h3>
                  <Roles p={p} />
                  {p.is_self && p.picked_roles.length === 0 && <p className="muted small">None yet. Press Edit roles to pick some.</p>}
                </div>
              )
            )}
            <div>
              <h3>Member since</h3>
              <p>
                {day(p.member_since)} <span className="muted">on Mains</span>
              </p>
              {p.community && (
                <p>
                  {day(p.community.joined_at)} <span className="muted">in {p.community.title}</span>
                </p>
              )}
            </div>
            {p.linked.length > 0 && (
              <div>
                <h3>Verified on</h3>
                <p>{p.linked.map((l) => platformName(l.platform) + (l.gamertag ? ` (${l.gamertag})` : "")).join(", ")}</p>
              </div>
            )}
          </div>
        )}
        {tab === "Top 4" &&
          (p.top4.length === 0 ? (
            <p className="muted" style={{ paddingTop: 14 }}>No games picked yet.</p>
          ) : (
            <div className="posters" style={{ paddingTop: 14 }}>
              {p.top4.map((g) => (
                <GameTile key={g.slug} title={g.title} slug={g.slug} coverUrl={g.poster_url ?? g.cover_url} href={`/g/${g.slug}`} />
              ))}
            </div>
          ))}
        {tab === "Activity" && (
          <div className="sheet-activity">
            <Badges badges={p.badges} />
            <CompetitiveCards username={p.username} />
            {diary?.items.slice(0, 5).map((l) => <LogCard key={l.id} log={l} showGame onDeleted={() => setDiary(null)} />)}
            {diary?.items.length === 0 && p.badges.length === 0 && <p className="muted" style={{ paddingTop: 14 }}>Nothing here yet.</p>}
          </div>
        )}
        <Link className="nav-row" style={{ marginTop: 16 }} href={`/u/${p.username}`}>
          Full profile
        </Link>
      </div>
    </div>
  );
}

/** The roles someone picked. The under-18 mark is only ever sent to the player and the admin. */
export function Roles({ p, center }: { p: Profile; center?: boolean }) {
  if (p.picked_roles.length === 0 && !p.under_18) return null;
  return (
    <div className="row" style={{ gap: 7, marginTop: 6, justifyContent: center ? "center" : undefined }}>
      {p.picked_roles.map((r) => (
        <span key={r.id} className="role">
          {r.label}
        </span>
      ))}
      {p.under_18 && <span className="role private">Under 18, {p.is_self ? "only you see this" : "only the admin sees this"}</span>}
    </div>
  );
}
