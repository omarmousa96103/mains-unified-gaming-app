"use client";

// Linking PlayStation and Xbox.
// PlayStation: "Sign in with PlayStation" (paste the sign-in code from Sony's page; used once,
// never stored) or, without signing in, a code in your About Me.
// Xbox: a code in your Xbox bio.

import { useState } from "react";
import Dialog from "@/components/Dialog";
import { api, ApiError, type LinkOptions } from "@/lib/api";

const row = {
  justifyContent: "space-between",
  borderTop: "1px solid var(--border)",
  paddingTop: 12,
} as const;

function CodeSteps({
  platform,
  where,
  onLinked,
  onClose,
}: {
  platform: "psn" | "xbox";
  where: string;
  onLinked: () => void;
  onClose: () => void;
}) {
  const [handle, setHandle] = useState("");
  const [code, setCode] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const label = platform === "psn" ? "PlayStation online ID" : "Gamertag";

  async function start(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const r = await api<{ code: string }>(`/links/${platform}/code`, {
        method: "POST",
        body: { handle },
      });
      setCode(r.code);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't start");
    } finally {
      setBusy(false);
    }
  }
  async function verify() {
    setBusy(true);
    setError(null);
    try {
      await api(`/links/${platform}/verify`, { method: "POST" });
      onLinked();
      onClose();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't verify");
    } finally {
      setBusy(false);
    }
  }

  return code ? (
    <div className="stack" style={{ gap: 12 }}>
      <ol
        className="small"
        style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}
      >
        <li>Open your {where} (on your console, phone app or the website).</li>
        <li>
          Add this code anywhere in it:{" "}
          <strong style={{ fontSize: 16, letterSpacing: 1 }}>{code}</strong>
        </li>
        <li>
          Save, wait a minute, then press Verify. You can remove the code
          afterwards.
        </li>
      </ol>
      {error && (
        <p className="error" style={{ margin: 0 }}>
          {error}
        </p>
      )}
      <button className="btn btn-primary" onClick={verify} disabled={busy}>
        {busy ? "Checking…" : "Verify"}
      </button>
      <span className="muted small">
        The code works for 1 hour. Your {where} must be visible to everyone
        while we check.
      </span>
    </div>
  ) : (
    <form className="stack" onSubmit={start} style={{ gap: 12 }}>
      <label className="field">
        {label}
        <input
          className="input"
          value={handle}
          onChange={(e) => setHandle(e.target.value)}
          maxLength={32}
          required
        />
      </label>
      {error && (
        <p className="error" style={{ margin: 0 }}>
          {error}
        </p>
      )}
      <button className="btn btn-primary" disabled={busy || !handle.trim()}>
        Get my code
      </button>
    </form>
  );
}

export function PsnLink({
  options,
  onLinked,
}: {
  options: LinkOptions;
  onLinked: () => void;
}) {
  const [open, setOpen] = useState<null | "signin" | "code">(null);
  const [consent, setConsent] = useState(false);
  const [npsso, setNpsso] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  if (!options.psn_signin && !options.psn_code) {
    return (
      <div className="row muted small" style={row}>
        <span>PlayStation</span>
        <span>Coming soon</span>
      </div>
    );
  }

  async function signin(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api("/links/psn/signin", { method: "POST", body: { npsso } });
      setNpsso("");
      onLinked();
      setOpen(null);
    } catch (err) {
      setError(
        err instanceof ApiError ? err.message : "Couldn't link PlayStation",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <div className="row" style={row}>
        <span>
          <strong>PlayStation</strong>
          <span className="muted small"> · playtime and trophies</span>
        </span>
        <span className="row" style={{ gap: 8 }}>
          {options.psn_signin && (
            <button
              className="btn btn-primary"
              onClick={() => setOpen("signin")}
            >
              Sign in with PlayStation
            </button>
          )}
          {options.psn_code && (
            <button className="btn" onClick={() => setOpen("code")}>
              {options.psn_signin ? "Use a code instead" : "Link PlayStation"}
            </button>
          )}
        </span>
      </div>

      <Dialog
        open={open === "signin"}
        onClose={() => setOpen(null)}
        title="Sign in with PlayStation"
      >
        {!consent ? (
          <div className="stack" style={{ gap: 12 }}>
            <p className="small" style={{ margin: 0 }}>
              Before you continue, here&apos;s exactly what happens:
            </p>
            <ul
              className="small"
              style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}
            >
              <li>
                You sign in on <strong>Sony&apos;s own website</strong>. Mains
                never sees your password.
              </li>
              <li>
                Mains can only <strong>read</strong> your profile, game playtime
                and trophies. It can&apos;t post, message or buy anything.
              </li>
              <li>
                Your access is stored <strong>encrypted</strong> and deleted the
                moment you disconnect.
              </li>
              <li>
                Sony limits the link to about <strong>2 months</strong>;
                we&apos;ll remind you to sign in again.
              </li>
              <li>
                To cut access completely at any time, sign out of all devices in
                your PlayStation account settings.
              </li>
              <li>
                This uses the same unofficial method as other PlayStation stats
                apps; Sony could change it.
              </li>
            </ul>
            <button
              className="btn btn-primary"
              onClick={() => setConsent(true)}
            >
              I understand, continue
            </button>
          </div>
        ) : (
          <form className="stack" onSubmit={signin} style={{ gap: 12 }}>
            <ol
              className="small"
              style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}
            >
              <li>
                Sign in at{" "}
                <a
                  href="https://www.playstation.com/"
                  target="_blank"
                  rel="noreferrer"
                >
                  playstation.com
                </a>{" "}
                (in this browser).
              </li>
              <li>
                Then open{" "}
                <a
                  href="https://ca.account.sony.com/api/v1/ssocookie"
                  target="_blank"
                  rel="noreferrer"
                >
                  this Sony page
                </a>
                . It shows a line like <code>{`{"npsso":"…"}`}</code>.
              </li>
              <li>
                Copy that whole line and paste it here. It&apos;s used once to
                connect and never saved.
              </li>
            </ol>
            <label className="field">
              Sign-in code from Sony
              <input
                className="input"
                value={npsso}
                onChange={(e) => setNpsso(e.target.value)}
                autoComplete="off"
                spellCheck={false}
                required
              />
            </label>
            {error && (
              <p className="error" style={{ margin: 0 }}>
                {error}
              </p>
            )}
            <button
              className="btn btn-primary"
              disabled={busy || !npsso.trim()}
            >
              {busy ? "Connecting…" : "Connect PlayStation"}
            </button>
            <span className="muted small">
              Treat this code like a password: never share it with anyone else.
            </span>
          </form>
        )}
      </Dialog>

      {options.psn_code && (
        <Dialog
          open={open === "code"}
          onClose={() => setOpen(null)}
          title="Link PlayStation with a code"
        >
          <p className="small muted" style={{ margin: 0 }}>
            No sign-in needed. We read your public profile, trophies and (if
            your privacy settings allow) playtime.
          </p>
          <CodeSteps
            platform="psn"
            where="PlayStation About Me"
            onLinked={onLinked}
            onClose={() => setOpen(null)}
          />
        </Dialog>
      )}
    </>
  );
}

export function XboxLink({
  options,
  onLinked,
}: {
  options: LinkOptions;
  onLinked: () => void;
}) {
  const [open, setOpen] = useState(false);
  if (!options.xbox) {
    return (
      <div className="row muted small" style={row}>
        <span>Xbox</span>
        <span>Coming soon</span>
      </div>
    );
  }
  return (
    <>
      <div className="row" style={row}>
        <span>
          <strong>Xbox</strong>
          <span className="muted small"> · achievements and playtime</span>
        </span>
        <button className="btn btn-primary" onClick={() => setOpen(true)}>
          Link Xbox
        </button>
      </div>
      <Dialog open={open} onClose={() => setOpen(false)} title="Link Xbox">
        <p className="small muted" style={{ margin: 0 }}>
          No password needed: prove the gamertag is yours by putting a short
          code in your Xbox bio.
        </p>
        <CodeSteps
          platform="xbox"
          where="Xbox bio"
          onLinked={onLinked}
          onClose={() => setOpen(false)}
        />
      </Dialog>
    </>
  );
}
