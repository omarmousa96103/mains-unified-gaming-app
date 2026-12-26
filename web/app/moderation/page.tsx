"use client";

// Moderation: reports (moderators see their communities, the admin sees everything),
// moderator applications (admin only) and community bans.

import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { Suspense, useCallback, useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Moderators, SiteBans } from "@/components/AdminLists";
import { Avatar } from "@/components/PostCard";
import {
  api,
  ApiError,
  timeAgo,
  type ApplicationReview,
  type BanView,
  type ModeratedCommunity,
  type ReportView,
} from "@/lib/api";
import { useAuth } from "@/lib/auth";

type Tab = "reports" | "applications" | "bans" | "moderators" | "site";

const REASON: Record<string, string> = {
  spam: "Spam or scams",
  harassment: "Harassment",
  hate: "Hate speech",
  sexual: "Sexual content",
  violence: "Violence or threats",
  cheating: "Cheating",
  impersonation: "Impersonation",
  underage: "Under 13",
  other: "Other",
};
const WHAT: Record<string, string> = { post: "Post", comment: "Comment", chat_message: "Chat message", user: "Player", review: "Review", list: "List" };

function Moderation() {
  const { me } = useAuth();
  const params = useSearchParams();
  const [tab, setTab] = useState<Tab>(params.get("c") ? "bans" : "reports");
  if (!me) return null;
  if (!me.moderates && !me.is_admin) {
    return <p className="muted">This page is for community moderators.</p>;
  }
  const tabs: [Tab, string][] = [["reports", "Reports"], ...(me.is_admin ? ([["applications", "Applications"], ["moderators", "Moderators"]] as [Tab, string][]) : []), ["bans", "Community bans"], ...(me.is_admin ? ([["site", "Site bans"]] as [Tab, string][]) : [])];
  return (
    <div className="stack" style={{ gap: 20, maxWidth: 900 }}>
      <div className="stack" style={{ gap: 4 }}>
        <h1>Moderation</h1>
        <span className="muted small">
          {me.is_admin ? "You're the admin: you see reports from every community." : "Reports and bans for the communities you moderate."}
        </span>
      </div>
      <div className="tabs" role="tablist">
        {tabs.map(([id, label]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>
      {tab === "reports" && <Reports admin={me.is_admin} />}
      {tab === "applications" && me.is_admin && <Applications />}
      {tab === "moderators" && me.is_admin && <Moderators />}
      {tab === "site" && me.is_admin && <SiteBans />}
      {tab === "bans" && <Bans initial={params.get("c")} />}
    </div>
  );
}

function Reports({ admin }: { admin: boolean }) {
  const [status, setStatus] = useState<"open" | "resolved" | "dismissed">("open");
  const [items, setItems] = useState<ReportView[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setItems(null);
    api<ReportView[]>(`/moderation/reports?status=${status}`).then(setItems);
  }, [status]);
  useEffect(() => {
    load();
  }, [load]);

  async function act(r: ReportView, action: string, days?: number) {
    const who = r.reported?.display_name ?? "this player";
    const confirmText: Record<string, string> = {
      ban_community: `Ban ${who} from ${r.game_title} ${days ? `for ${days} days` : "permanently"}? Their reported content is removed too.`,
      ban_site: `Ban ${who} from all of Mains? They're signed out everywhere and can't log in.`,
    };
    if (confirmText[action] && !confirm(confirmText[action])) return;
    setError(null);
    try {
      await api(`/moderation/reports/${r.id}/resolve`, { method: "POST", body: { action, days } });
      load();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't do that");
    }
  }

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="row" style={{ gap: 6 }}>
        {(["open", "resolved", "dismissed"] as const).map((s) => (
          <button key={s} className={status === s ? "chip chip-accent" : "chip"} style={{ cursor: "pointer" }} onClick={() => setStatus(s)}>
            {s === "open" ? "Open" : s === "resolved" ? "Acted on" : "Dismissed"}
          </button>
        ))}
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {items === null ? (
        <p className="muted">Loading…</p>
      ) : items.length === 0 ? (
        <div className="card muted">{status === "open" ? "No open reports. All quiet." : "Nothing here."}</div>
      ) : (
        <div className="card stack" style={{ gap: 14 }}>
          {items.map((r) => (
            <div key={r.id} className="stack mod-item" style={{ gap: 8 }}>
              <div className="row small" style={{ gap: 8 }}>
                <span className="chip">{REASON[r.reason] ?? r.reason}</span>
                <span className="muted">
                  {WHAT[r.target_type]}
                  {r.game_title && (
                    <>
                      {" in "}
                      <Link href={`/g/${r.game_slug}`}>{r.game_title}</Link>
                    </>
                  )}{" "}
                  · {timeAgo(r.created_at)}
                </span>
                {r.same_target_reports > 0 && <span className="chip">+{r.same_target_reports} more reports</span>}
              </div>
              {r.reported && (
                <span className="small">
                  By{" "}
                  <Link href={`/u/${r.reported.username}`}>
                    <strong>{r.reported.display_name}</strong>
                  </Link>{" "}
                  <span className="muted">@{r.reported.username}</span>
                </span>
              )}
              {r.content && <p className={r.content_removed ? "quote removed" : "quote"}>{r.content}</p>}
              {r.details && <span className="small">Reporter says: “{r.details}”</span>}
              <span className="small muted">Reported by @{r.reporter.username}</span>
              {r.status === "open" ? (
                <div className="row" style={{ gap: 8 }}>
                  <button className="btn" onClick={() => act(r, "dismiss")}>Dismiss</button>
                  {r.target_type !== "user" && (
                    <button className="btn" onClick={() => act(r, "remove")}>Remove it</button>
                  )}
                  {r.game_slug && (
                    <>
                      <button className="btn" onClick={() => act(r, "ban_community", 7)}>Ban 7 days</button>
                      <button className="btn" onClick={() => act(r, "ban_community")}>Ban from community</button>
                    </>
                  )}
                  {admin && (
                    <button className="btn btn-danger" onClick={() => act(r, "ban_site")}>Ban from Mains</button>
                  )}
                </div>
              ) : (
                <span className="small muted">Action: {r.action}</span>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function Applications() {
  const [items, setItems] = useState<ApplicationReview[] | null>(null);
  const [notes, setNotes] = useState<Record<string, string>>({});
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    api<ApplicationReview[]>("/admin/mod-applications?status=pending").then(setItems);
  }, []);
  useEffect(() => {
    load();
  }, [load]);

  async function decide(a: ApplicationReview, approve: boolean) {
    if (!confirm(`${approve ? "Make" : "Don't make"} ${a.applicant.display_name} a moderator of ${a.game_title}?`)) return;
    setError(null);
    try {
      await api(`/admin/mod-applications/${a.id}/decide`, { method: "POST", body: { approve, note: notes[a.id] } });
      load();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't save the decision");
    }
  }

  if (items === null) return <p className="muted">Loading…</p>;
  return (
    <div className="stack" style={{ gap: 14 }}>
      {error && <p className="error" role="alert">{error}</p>}
      {items.length === 0 && <div className="card muted">No applications waiting.</div>}
      {items.map((a) => (
        <section key={a.id} className="card stack" style={{ gap: 12 }}>
          <div className="row" style={{ gap: 12, flexWrap: "nowrap" }}>
            <Avatar name={a.applicant.display_name} url={a.applicant.avatar_url} size={44} />
            <div className="stack" style={{ gap: 0 }}>
              <span>
                <Link href={`/u/${a.applicant.username}`}>
                  <strong>{a.applicant.display_name}</strong>
                </Link>{" "}
                wants to moderate <Link href={`/g/${a.game_slug}`}>{a.game_title}</Link>
              </span>
              <span className="small muted">
                Member since {new Date(a.member_since).toLocaleDateString(undefined, { month: "long", year: "numeric" })} · applied{" "}
                {timeAgo(a.created_at)}
              </span>
            </div>
          </div>
          <p className="quote">{a.cover_letter}</p>
          <div className="stat-row">
            <span><strong>{a.posts_in_community}</strong> <span className="muted">posts here</span></span>
            <span><strong>{a.chat_messages_in_community}</strong> <span className="muted">chat messages here</span></span>
            <span><strong>{a.reports_against}</strong> <span className="muted">times reported</span></span>
            <span><strong>{a.upheld_reports_against}</strong> <span className="muted">reports acted on</span></span>
            <span><strong>{a.past_community_bans}</strong> <span className="muted">past bans</span></span>
          </div>
          <details>
            <summary className="small" style={{ cursor: "pointer" }}>
              Their recent posts and chat in this community ({a.recent.length})
            </summary>
            <div className="stack" style={{ gap: 8, marginTop: 10 }}>
              {a.recent.length === 0 && <span className="muted small">Nothing yet.</span>}
              {a.recent.map((h, i) => (
                <div key={i} className="small">
                  <span className="muted">
                    {h.kind === "post" ? "Post" : "Chat"} · {timeAgo(h.created_at)}
                    {h.removed && " · removed"}
                  </span>
                  <p className={h.removed ? "quote removed" : "quote"}>{h.body}</p>
                </div>
              ))}
            </div>
          </details>
          <p className="small muted" style={{ margin: 0 }}>Only public activity is shown here. Direct messages are private and never part of the review.</p>
          <label className="field">
            Note to the applicant (optional)
            <input
              className="input"
              maxLength={1000}
              value={notes[a.id] ?? ""}
              onChange={(e) => setNotes({ ...notes, [a.id]: e.target.value })}
            />
          </label>
          <div className="row">
            <button className="btn btn-primary" onClick={() => decide(a, true)}>Approve</button>
            <button className="btn" onClick={() => decide(a, false)}>Reject</button>
          </div>
        </section>
      ))}
    </div>
  );
}

function Bans({ initial }: { initial: string | null }) {
  const [communities, setCommunities] = useState<ModeratedCommunity[] | null>(null);
  const [slug, setSlug] = useState<string | null>(initial);
  const [bans, setBans] = useState<BanView[] | null>(null);
  const [form, setForm] = useState({ username: "", days: "7", reason: "" });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api<ModeratedCommunity[]>("/me/moderating").then((list) => {
      setCommunities(list);
      setSlug((s) => s ?? list[0]?.game_slug ?? null);
    });
  }, []);
  const load = useCallback(() => {
    if (!slug) return;
    setBans(null);
    api<BanView[]>(`/communities/${slug}/bans`).then(setBans).catch((e) => setError(e instanceof ApiError ? e.message : "Couldn't load bans"));
  }, [slug]);
  useEffect(() => {
    load();
  }, [load]);

  async function ban(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      await api(`/communities/${slug}/bans`, {
        method: "POST",
        body: { username: form.username, days: form.days === "0" ? undefined : Number(form.days), reason: form.reason || undefined },
      });
      setForm({ username: "", days: "7", reason: "" });
      load();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't ban");
    }
  }

  async function unban(username: string) {
    await api(`/communities/${slug}/bans/${username}`, { method: "DELETE" });
    load();
  }

  if (communities === null) return <p className="muted">Loading…</p>;
  if (!slug) return <div className="card muted">You don&apos;t moderate any community yet.</div>;
  return (
    <div className="stack" style={{ gap: 14 }}>
      {communities.length > 1 && (
        <label className="field" style={{ maxWidth: 320 }}>
          Community
          <select className="input" value={slug} onChange={(e) => setSlug(e.target.value)}>
            {communities.map((c) => (
              <option key={c.game_slug} value={c.game_slug}>
                {c.game_title}
              </option>
            ))}
          </select>
        </label>
      )}
      <form className="card stack" onSubmit={ban} style={{ gap: 12 }}>
        <h2>Ban a player from {communities.find((c) => c.game_slug === slug)?.game_title ?? slug}</h2>
        <div className="row" style={{ gap: 10, alignItems: "flex-end" }}>
          <label className="field" style={{ flex: "1 1 180px" }}>
            Username
            <input className="input" value={form.username} onChange={(e) => setForm({ ...form, username: e.target.value })} placeholder="@username" />
          </label>
          <label className="field" style={{ flex: "0 1 160px" }}>
            How long
            <select className="input" value={form.days} onChange={(e) => setForm({ ...form, days: e.target.value })}>
              <option value="1">1 day</option>
              <option value="7">7 days</option>
              <option value="30">30 days</option>
              <option value="0">Permanently</option>
            </select>
          </label>
        </div>
        <label className="field">
          Reason (the player sees that they were banned, not this note)
          <input className="input" maxLength={500} value={form.reason} onChange={(e) => setForm({ ...form, reason: e.target.value })} />
        </label>
        {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
        <button className="btn btn-danger" style={{ alignSelf: "flex-start" }} disabled={!form.username.trim()}>
          Ban player
        </button>
      </form>
      <div className="card stack" style={{ gap: 12 }}>
        <h2>Banned now</h2>
        {bans === null ? (
          <span className="muted">Loading…</span>
        ) : bans.length === 0 ? (
          <span className="muted">Nobody is banned.</span>
        ) : (
          bans.map((b) => (
            <div key={b.user.username} className="row mod-item" style={{ justifyContent: "space-between" }}>
              <span>
                <Link href={`/u/${b.user.username}`}>
                  <strong>{b.user.display_name}</strong>
                </Link>{" "}
                <span className="muted small">
                  {b.until ? `until ${new Date(b.until).toLocaleDateString()}` : "permanently"}
                  {b.reason && ` · ${b.reason}`}
                </span>
              </span>
              <button className="btn" onClick={() => unban(b.user.username)}>Unban</button>
            </div>
          ))
        )}
      </div>
    </div>
  );
}

export default function ModerationPage() {
  return (
    <AppShell>
      <Suspense>
        <Moderation />
      </Suspense>
    </AppShell>
  );
}
