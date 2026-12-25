"use client";

// Choose a new password from the emailed link (/reset?token=...). Signs out every device.

import Link from "next/link";
import { Mark } from "@/components/Icons";
import { useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { api, ApiError } from "@/lib/api";

function Reset() {
  const token = useSearchParams().get("token") ?? "";
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [done, setDone] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (password !== again) return setError("The two passwords don't match");
    setBusy(true);
    setError(null);
    try {
      await api("/auth/reset-password", { method: "POST", body: { token, password } });
      setDone(true);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't reset the password");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="center-page">
      <form className="card stack auth-card" onSubmit={submit}>
        <div className="brand">
          <Mark />
          mains
        </div>
        <h1 style={{ fontSize: 24 }}>Choose a new password</h1>
        {done ? (
          <>
            <p style={{ margin: 0 }}>Done! For safety we signed you out on every device. Log in with your new password.</p>
            <Link className="btn btn-primary" href="/login">Log in</Link>
          </>
        ) : !token ? (
          <p className="error" style={{ margin: 0 }}>This link is incomplete. Open the link from the email again, or <Link href="/forgot">ask for a new one</Link>.</p>
        ) : (
          <>
            <label className="field">
              New password (at least 8 characters)
              <input className="input" type="password" autoComplete="new-password" minLength={8} required value={password} onChange={(e) => setPassword(e.target.value)} />
            </label>
            <label className="field">
              Type it again
              <input className="input" type="password" autoComplete="new-password" minLength={8} required value={again} onChange={(e) => setAgain(e.target.value)} />
            </label>
            {error && <p className="error" role="alert" style={{ margin: 0 }}>{error}</p>}
            <button className="btn btn-primary" disabled={busy}>Save new password</button>
          </>
        )}
      </form>
    </div>
  );
}

export default function ResetPage() {
  return (
    <Suspense>
      <Reset />
    </Suspense>
  );
}
