"use client";

// Admin only: everyone who moderates a community, and players banned from all of Mains.

import Link from "next/link";
import { useEffect, useState } from "react";
import { api, ApiError, type Author } from "@/lib/api";

type Mod = { user: Author; game_slug: string; game_title: string; actions: number };
type SiteBan = { user: Author; reason: string | null; banned_at: string };

export function Moderators() {
  const [mods, setMods] = useState<Mod[] | null>(null);
  const load = () => api<Mod[]>("/admin/moderators").then(setMods);
  useEffect(() => {
    load();
  }, []);
  async function remove(m: Mod) {
    if (!confirm(`Remove ${m.user.display_name} as a moderator of ${m.game_title}? They'll be told, and lose the free Premium.`)) return;
    await api(`/admin/communities/${m.game_slug}/moderators/${m.user.username}`, { method: "DELETE" });
    load();
  }
  if (!mods) return <p className="muted">Loading…</p>;
  if (mods.length === 0) return <p className="muted">No moderators yet. Approve someone under Applications.</p>;
  return (
    <div>
      {mods.map((m) => (
        <div key={`${m.game_slug}/${m.user.username}`} className="row between nowrap mod-item">
          <span>
            <Link href={`/u/${m.user.username}`}>
              <strong>{m.user.display_name}</strong>
            </Link>{" "}
            <span className="muted">
              in {m.game_title}, {m.actions} {m.actions === 1 ? "action" : "actions"} this month
            </span>
          </span>
          <button className="btn" onClick={() => remove(m)}>
            Remove
          </button>
        </div>
      ))}
    </div>
  );
}

export function SiteBans() {
  const [bans, setBans] = useState<SiteBan[] | null>(null);
  const [form, setForm] = useState({ username: "", reason: "" });
  const [error, setError] = useState<string | null>(null);
  const load = () => api<SiteBan[]>("/admin/bans").then(setBans);
  useEffect(() => {
    load();
  }, []);

  async function ban(e: React.FormEvent) {
    e.preventDefault();
    const name = form.username.trim().replace(/^@/, "");
    if (!confirm(`Ban @${name} from all of Mains? They're signed out everywhere and can't log in.`)) return;
    setError(null);
    try {
      await api(`/admin/users/${encodeURIComponent(name)}/ban`, { method: "POST", body: { reason: form.reason || undefined } });
      setForm({ username: "", reason: "" });
      load();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't ban them");
    }
  }

  return (
    <div className="stack">
      <form className="row" style={{ alignItems: "flex-end" }} onSubmit={ban}>
        <label className="field" style={{ flex: "1 1 150px" }}>
          Username
          <input className="input" value={form.username} onChange={(e) => setForm({ ...form, username: e.target.value })} />
        </label>
        <label className="field" style={{ flex: "2 1 200px" }}>
          Reason (only you see it)
          <input className="input" maxLength={500} value={form.reason} onChange={(e) => setForm({ ...form, reason: e.target.value })} />
        </label>
        <button className="btn btn-danger" style={{ minHeight: 42 }} disabled={!form.username.trim()}>
          Ban from Mains
        </button>
      </form>
      {error && <p className="error" role="alert">{error}</p>}
      {bans?.length === 0 && <p className="muted">Nobody is banned from Mains.</p>}
      <div>
        {bans?.map((b) => (
          <div key={b.user.username} className="row between nowrap mod-item">
            <span>
              <strong>{b.user.display_name}</strong> <span className="muted">@{b.user.username}</span>
              <br />
              <span className="muted small">
                {new Date(b.banned_at).toLocaleDateString()}
                {b.reason && `, ${b.reason}`}
              </span>
            </span>
            <button
              className="btn"
              onClick={async () => {
                if (!confirm(`Let @${b.user.username} back in?`)) return;
                await api(`/admin/users/${b.user.username}/ban`, { method: "DELETE" });
                load();
              }}
            >
              Lift ban
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
