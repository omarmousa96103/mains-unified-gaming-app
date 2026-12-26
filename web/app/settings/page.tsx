"use client";

// Edit profile, privacy and theme. Saves with PATCH /me.

import Link from "next/link";
import { Suspense, useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import LinkedAccounts from "@/components/LinkedAccounts";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import { useTheme, type FontSize, type ThemeChoice } from "@/lib/theme";
import PictureSettings from "@/components/PictureSettings";
import CompetitiveSettings from "@/components/CompetitiveSettings";
import BlockedPlayers from "@/components/BlockedPlayers";
import Fold from "@/components/Fold";
import InstallApp from "@/components/InstallApp";
import RolePicker from "@/components/RolePicker";
import SkinPicker from "@/components/SkinPicker";

export default function SettingsPage() {
  return (
    <AppShell>
      <Settings />
    </AppShell>
  );
}

function Settings() {
  const { me, refresh } = useAuth();
  const { theme, setTheme, fontSize, setFontSize } = useTheme();
  const [form, setForm] = useState({
    display_name: "",
    bio: "",
    pronouns: "",
    dm_privacy: "people_i_follow",
    activity_visibility: "followers",
  });
  const [status, setStatus] = useState<{ ok: boolean; text: string } | null>(
    null,
  );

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
  const set =
    (k: keyof typeof form) =>
    (
      e: React.ChangeEvent<
        HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement
      >,
    ) =>
      setForm({ ...form, [k]: e.target.value });

  async function save(e: React.FormEvent) {
    e.preventDefault();
    setStatus(null);
    try {
      await api("/me", { method: "PATCH", body: { ...form, theme } });
      await refresh();
      setStatus({ ok: true, text: "Saved" });
    } catch (err) {
      setStatus({
        ok: false,
        text: err instanceof ApiError ? err.message : "Couldn't save",
      });
    }
  }

  return (
    <div className="narrow">
      <h1 style={{ marginBottom: 4 }}>Settings</h1>

      <Fold title="Edit profile">
        <form className="stack" onSubmit={save}>
          <PictureSettings />
          <label className="field">
            Display name
            <input
              className="input"
              required
              maxLength={40}
              value={form.display_name}
              onChange={set("display_name")}
            />
          </label>
          <label className="field">
            Bio
            <textarea
              className="input"
              maxLength={300}
              value={form.bio}
              onChange={set("bio")}
            />
            <span className="muted small" style={{ fontWeight: 400 }}>
              {form.bio.length}/300
            </span>
          </label>
          <label className="field">
            Pronouns (optional)
            <input
              className="input"
              maxLength={30}
              placeholder="e.g. he/him"
              value={form.pronouns}
              onChange={set("pronouns")}
            />
          </label>
            <div className="row">
              <button className="btn btn-primary">Save</button>
              {status && (
                <span className={status.ok ? "muted" : "error"} role="status">
                  {status.text}
                </span>
              )}
            </div>
        </form>
      </Fold>

      <Fold title="Roles">
        <RolePicker />
      </Fold>

      <Fold title="Appearance" id="appearance">
        <div className="field">
          Theme
          <div className="seg" style={{ alignSelf: "flex-start" }} role="radiogroup" aria-label="Theme">
            {(["system", "dark", "light"] as ThemeChoice[]).map((t) => (
              <button key={t} type="button" role="radio" aria-checked={theme === t} onClick={() => setTheme(t)}>
                {t === "system" ? "Auto" : t === "dark" ? "Dark" : "Light"}
              </button>
            ))}
          </div>
        </div>
        <div className="field">
          Text size
          <div className="seg" style={{ alignSelf: "flex-start", alignItems: "center" }} role="radiogroup" aria-label="Text size">
            {(
              [
                ["small", "Small", 13],
                ["normal", "Normal", 15],
                ["large", "Large", 17],
                ["xlarge", "Extra large", 19],
              ] as [FontSize, string, number][]
            ).map(([f, label, px]) => (
              <button key={f} type="button" role="radio" aria-checked={fontSize === f} aria-label={label} style={{ fontSize: px }} onClick={() => setFontSize(f)}>
                Aa
              </button>
            ))}
          </div>
        </div>
        <SkinPicker />
      </Fold>

      <InstallApp />

      <Suspense>
        <LinkedAccounts />
      </Suspense>
      <CompetitiveSettings />

      <Fold title="Privacy">
        <BlockedPlayers />
        <form className="stack" onSubmit={save}>
          {me.is_minor && (
            <p className="muted small" style={{ margin: 0 }}>
              Because you&apos;re under 18, only friends (people you both
              follow) can message you or see your activity.
            </p>
          )}
          <label className="field">
            Who can message you
            <select
              className="input"
              value={form.dm_privacy}
              onChange={set("dm_privacy")}
              disabled={me.is_minor}
            >
              <option value="everyone">Everyone</option>
              <option value="people_i_follow">People I follow</option>
              <option value="friends">
                Friends only (we follow each other)
              </option>
            </select>
          </label>
          <label className="field">
            Who can see your gaming activity
            <select
              className="input"
              value={form.activity_visibility}
              onChange={set("activity_visibility")}
            >
              {!me.is_minor && <option value="everyone">Everyone</option>}
              {!me.is_minor && <option value="followers">Followers</option>}
              <option value="friends">Friends only</option>
              <option value="nobody">Nobody</option>
            </select>
          </label>
            <div className="row">
              <button className="btn btn-primary">Save</button>
              {status && (
                <span className={status.ok ? "muted" : "error"} role="status">
                  {status.text}
                </span>
              )}
            </div>
        </form>
      </Fold>

      <NotificationSettings />
      <Link className="nav-row" style={{ borderTop: 0, borderBottom: "1px solid var(--border)", fontSize: 17, fontWeight: 500 }} href="/premium">
        Premium
      </Link>
      <AccountLinks />
      <DeleteAccount />
      <p className="muted small" style={{ paddingTop: 16 }}>
        <Link href="/privacy">Privacy policy</Link> and <Link href="/terms">terms of service</Link>
      </p>
    </div>
  );
}

// Deleting asks for the password, signs out everywhere and hides the profile right away.
// Everything is erased after 30 days; logging back in before then cancels it.
function DeleteAccount() {
  const [open, setOpen] = useState(false);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function confirm() {
    setBusy(true);
    setError(null);
    try {
      await api("/me", { method: "DELETE", body: { password } });
      window.location.href = "/?deleted=1";
    } catch (e) {
      setError(
        e instanceof ApiError ? e.message : "Couldn't delete the account",
      );
      setBusy(false);
    }
  }

  return (
    <Fold title="Delete account">
      <p className="muted small" style={{ margin: 0 }}>
        Your profile disappears right away and everything is erased after 30
        days. Log back in before then to cancel.
      </p>
      {!open ? (
        <button
          type="button"
          className="btn"
          style={{ alignSelf: "flex-start" }}
          onClick={() => setOpen(true)}
        >
          Delete my account…
        </button>
      ) : (
        <div className="stack">
          <label className="field">
            Type your password to confirm
            <input
              className="input"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          <div className="row">
            <button
              type="button"
              className="btn btn-danger"
              disabled={!password || busy}
              onClick={confirm}
            >
              Delete my account
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setOpen(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}
    </Fold>
  );
}

// Saved right away, like the theme.
function NotificationSettings() {
  const { me, refresh } = useAuth();
  const [on, setOn] = useState({ notify_friend_online: me?.notify_friend_online ?? true, notify_daily_rank: me?.notify_daily_rank ?? true });
  async function change(key: keyof typeof on, value: boolean) {
    setOn({ ...on, [key]: value });
    try {
      await api("/me", { method: "PATCH", body: { [key]: value } });
      refresh();
    } catch {
      setOn(on);
    }
  }
  return (
    <Fold title="Notifications">
      <label className="row nowrap">
        <input type="checkbox" checked={on.notify_friend_online} onChange={(e) => change("notify_friend_online", e.target.checked)} />
        When a friend comes online
      </label>
      <label className="row nowrap">
        <input type="checkbox" checked={on.notify_daily_rank} onChange={(e) => change("notify_daily_rank", e.target.checked)} />
        Once a day, when my ladder rank moved
      </label>
    </Fold>
  );
}

// Moderation (for moderators) and log out.
function AccountLinks() {
  const { me, logout } = useAuth();
  const { setSkin } = useTheme();
  if (!me) return null;
  return (
    <>
      {(me.moderates || me.is_admin) && (
        <Link className="nav-row" style={{ borderTop: 0, borderBottom: "1px solid var(--border)", fontSize: 17, fontWeight: 500 }} href="/moderation">
          Moderation
        </Link>
      )}
      <button
        type="button"
        className="nav-row"
        style={{ borderTop: 0, borderBottom: "1px solid var(--border)", fontSize: 17, fontWeight: 500 }}
        onClick={async () => {
          await logout();
          setSkin("default");
          window.location.href = "/login";
        }}
      >
        Log out
      </button>
    </>
  );
}
