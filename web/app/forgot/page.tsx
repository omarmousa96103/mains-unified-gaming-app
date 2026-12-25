"use client";

// "Forgot your password?": sends a reset link. Always shows the same message, so nobody can use
// this page to check whether an email has an account.

import Link from "next/link";
import { Mark } from "@/components/Icons";
import { useState } from "react";
import { api } from "@/lib/api";

export default function Forgot() {
  const [email, setEmail] = useState("");
  const [sent, setSent] = useState(false);
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    await api("/auth/forgot-password", { method: "POST", body: { email } }).catch(() => {});
    setSent(true);
    setBusy(false);
  }

  return (
    <div className="center-page">
      <form className="card stack auth-card" onSubmit={submit}>
        <div className="brand">
          <Mark />
          mains
        </div>
        <h1 style={{ fontSize: 24 }}>Reset your password</h1>
        {sent ? (
          <p style={{ margin: 0 }}>
            If <strong>{email}</strong> has a Mains account, we&apos;ve emailed a link to choose a new password. It works for 1
            hour. Check your spam folder too.
          </p>
        ) : (
          <>
            <p className="muted small" style={{ margin: 0 }}>Enter your account&apos;s email and we&apos;ll send you a reset link.</p>
            <label className="field">
              Email
              <input className="input" type="email" autoComplete="email" required value={email} onChange={(e) => setEmail(e.target.value)} />
            </label>
            <button className="btn btn-primary" disabled={busy}>Send reset link</button>
          </>
        )}
        <p className="muted small" style={{ margin: 0 }}>
          <Link href="/login">Back to log in</Link>
        </p>
      </form>
    </div>
  );
}
