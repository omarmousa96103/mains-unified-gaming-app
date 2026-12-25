"use client";

import Link from "next/link";
import { Mark } from "@/components/Icons";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { api, ApiError, type Me } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function LogIn() {
  const router = useRouter();
  const { setMe } = useAuth();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const me = await api<Me>("/auth/login", { method: "POST", body: { email, password } });
      setMe(me);
      router.replace(me.onboarding_completed ? "/home" : "/onboarding");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't reach Mains. Is the API running?");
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
        <h1 style={{ fontSize: 28 }}>Welcome back</h1>
        <label className="field">
          Email
          <input className="input" type="email" autoComplete="email" required value={email} onChange={(e) => setEmail(e.target.value)} />
        </label>
        <label className="field">
          Password
          <input
            className="input"
            type="password"
            autoComplete="current-password"
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <button className="btn btn-primary" disabled={busy}>
          {busy ? "Logging in…" : "Log in"}
        </button>
        <p className="muted small" style={{ margin: 0 }}>
          <Link href="/forgot">Forgot your password?</Link>
          <br />
          New to Mains? <Link href="/signup">Create an account</Link>
        </p>
      </form>
    </div>
  );
}
