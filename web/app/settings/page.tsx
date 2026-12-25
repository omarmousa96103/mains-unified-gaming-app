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
    <>
      <form
        className="stack"
        style={{ maxWidth: 560, gap: 20 }}
        onSubmit={save}
      >
        <h1>Settings</h1>

        <div className="card stack">
          <h2>Profile</h2>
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
        </div>

        <Suspense>
          <LinkedAccounts />
        </Suspense>

        <div className="card stack">
          <h2>Privacy</h2>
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
        </div>

        <CompetitiveSettings />

        <DailyRankToggle />

        <div className="card stack" id="appearance">
          <h2>Appearance</h2>
          <strong className="small">Theme</strong>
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
          <SkinPicker />
          <strong className="small">Text size</strong>
          <div className="row" role="radiogroup" aria-label="Text size">
            {(
              [
                ["small", "Small", 13],
                ["normal", "Normal", 15],
                ["large", "Large", 17],
                ["xlarge", "Extra large", 19],
              ] as [FontSize, string, number][]
            ).map(([f, label, px]) => (
              <button
                key={f}
                type="button"
                role="radio"
                aria-checked={fontSize === f}
                className={fontSize === f ? "btn btn-primary" : "btn"}
                style={{ fontSize: px }}
                onClick={() => setFontSize(f)}
              >
                {label}
              </button>
            ))}
          </div>
          <span className="muted small">Theme and text size are saved on this device.</span>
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
      <AccountLinks />
      <DeleteAccount />
    </>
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
    <div className="card stack" style={{ marginTop: 24, maxWidth: 560 }}>
      <h2>Delete account</h2>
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
    </div>
  );
}

// Saved right away, like the theme.
function DailyRankToggle() {
  const { me, refresh } = useAuth();
  const [on, setOn] = useState(me?.notify_daily_rank ?? true);
  return (
    <div className="card stack">
      <h2>Notifications</h2>
      <label className="row" style={{ gap: 10, flexWrap: "nowrap" }}>
        <input
          type="checkbox"
          checked={on}
          onChange={async (e) => {
            const next = e.target.checked;
            setOn(next);
            try {
              await api("/me", { method: "PATCH", body: { notify_daily_rank: next } });
              refresh();
            } catch {
              setOn(!next);
            }
          }}
        />
        Daily ladder update (&quot;you moved up 3 places on Elden Ring&quot;) for your Top 4 games
      </label>
    </div>
  );
}

// On phones there's no side menu, so moderation and log out live here too.
function AccountLinks() {
  const { me, logout } = useAuth();
  const { setSkin } = useTheme();
  if (!me) return null;
  return (
    <div className="card stack" style={{ marginTop: 24, maxWidth: 560 }}>
      <h2>Account</h2>
      <div className="row">
        {(me.moderates || me.is_admin) && (
          <Link className="btn" href="/moderation">
            Moderation
          </Link>
        )}
        <button
          type="button"
          className="btn"
          onClick={async () => {
            await logout();
            setSkin("default");
            window.location.href = "/login";
          }}
        >
          Log out
        </button>
      </div>
      <span className="small muted">
        <Link href="/privacy">Privacy policy</Link> · <Link href="/terms">Terms of service</Link>
      </span>
    </div>
  );
}
