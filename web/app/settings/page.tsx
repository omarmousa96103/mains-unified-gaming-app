"use client";

// Edit profile, privacy and theme. Saves with PATCH /me.

import { Suspense, useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import LinkedAccounts from "@/components/LinkedAccounts";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import { useTheme, type ThemeChoice } from "@/lib/theme";

export default function SettingsPage() {
  return (
    <AppShell>
      <Settings />
    </AppShell>
  );
}

function Settings() {
  const { me, refresh } = useAuth();
  const { theme, setTheme } = useTheme();
  const [form, setForm] = useState({
    display_name: "",
    bio: "",
    pronouns: "",
    dm_privacy: "people_i_follow",
    activity_visibility: "followers",
  });
  const [status, setStatus] = useState<{ ok: boolean; text: string } | null>(null);

  useEffect(() => {
    if (me)
      setForm({
        display_name: me.display_name,
        bio: me.bio,
        pronouns: me.pronouns ?? "",
        dm_privacy: me.dm_privacy,
        activity_visibility: me.activity_visibility,
      });
  }, [me]);

  if (!me) return null;
  const set = (k: keyof typeof form) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) =>
    setForm({ ...form, [k]: e.target.value });

  async function save(e: React.FormEvent) {
    e.preventDefault();
    setStatus(null);
    try {
      await api("/me", { method: "PATCH", body: { ...form, theme } });
      await refresh();
      setStatus({ ok: true, text: "Saved" });
    } catch (err) {
      setStatus({ ok: false, text: err instanceof ApiError ? err.message : "Couldn't save" });
    }
  }

  return (
    <form className="stack" style={{ maxWidth: 560, gap: 20 }} onSubmit={save}>
      <h1>Settings</h1>

      <div className="card stack">
        <h2>Profile</h2>
        <label className="field">
          Display name
          <input className="input" required maxLength={40} value={form.display_name} onChange={set("display_name")} />
        </label>
        <label className="field">
          Bio
          <textarea className="input" maxLength={300} value={form.bio} onChange={set("bio")} />
          <span className="muted small" style={{ fontWeight: 400 }}>
            {form.bio.length}/300
          </span>
        </label>
        <label className="field">
          Pronouns (optional)
          <input className="input" maxLength={30} placeholder="e.g. he/him" value={form.pronouns} onChange={set("pronouns")} />
        </label>
      </div>

      <Suspense>
        <LinkedAccounts />
      </Suspense>

      <div className="card stack">
        <h2>Privacy</h2>
        {me.is_minor && (
          <p className="muted small" style={{ margin: 0 }}>
            Because you&apos;re under 18, only friends (people you both follow) can message you or see your activity.
          </p>
        )}
        <label className="field">
          Who can message you
          <select className="input" value={form.dm_privacy} onChange={set("dm_privacy")} disabled={me.is_minor}>
            <option value="everyone">Everyone</option>
            <option value="people_i_follow">People I follow</option>
            <option value="friends">Friends only (we follow each other)</option>
          </select>
        </label>
        <label className="field">
          Who can see your gaming activity
          <select className="input" value={form.activity_visibility} onChange={set("activity_visibility")}>
            {!me.is_minor && <option value="everyone">Everyone</option>}
            {!me.is_minor && <option value="followers">Followers</option>}
            <option value="friends">Friends only</option>
            <option value="nobody">Nobody</option>
          </select>
        </label>
      </div>

      <div className="card stack">
        <h2>Theme</h2>
        <div className="row" role="radiogroup" aria-label="Theme">
          {(["system", "dark", "light"] as ThemeChoice[]).map((t) => (
            <button
              key={t}
              type="button"
              role="radio"
              aria-checked={theme === t}
              className={theme === t ? "btn btn-primary" : "btn"}
              onClick={() => setTheme(t)}
            >
              {t === "system" ? "System" : t === "dark" ? "Dark" : "Light"}
            </button>
          ))}
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          Custom themes come with Premium.
        </p>
      </div>

      <div className="row">
        <button className="btn btn-primary">Save changes</button>
        {status && (
          <span className={status.ok ? "muted" : "error"} role="status">
            {status.text}
          </span>
        )}
      </div>
    </form>
  );
}
