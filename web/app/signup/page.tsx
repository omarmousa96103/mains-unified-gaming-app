"use client";

import Link from "next/link";
import { Mark } from "@/components/Icons";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { api, ApiError, type Me } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function SignUp() {
  const router = useRouter();
  const { setMe } = useAuth();
  const [form, setForm] = useState({ email: "", password: "", username: "", birth_date: "" });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const set = (k: keyof typeof form) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setForm({ ...form, [k]: e.target.value });

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const me = await api<Me>("/auth/register", { method: "POST", body: form });
      setMe(me);
      router.replace("/onboarding");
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
        <h1 style={{ fontSize: 28 }}>Create your account</h1>
        <label className="field">
          Email
          <input className="input" type="email" autoComplete="email" required value={form.email} onChange={set("email")} />
        </label>
        <label className="field">
          Username
          <input
            className="input"
            autoComplete="username"
            required
            pattern="[a-zA-Z0-9_]{3,20}"
            title="3–20 letters, numbers or underscores"
            value={form.username}
            onChange={set("username")}
          />
        </label>
        <label className="field">
          Password
          <input
            className="input"
            type="password"
            autoComplete="new-password"
            required
            minLength={8}
            value={form.password}
            onChange={set("password")}
          />
        </label>
        <label className="field">
          Date of birth
          <input className="input" type="date" required value={form.birth_date} onChange={set("birth_date")} />
          <span className="muted small" style={{ fontWeight: 400 }}>
            Never shown on your profile. You must be 13 or older.
          </span>
        </label>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <button className="btn btn-primary" disabled={busy}>
          {busy ? "Creating…" : "Create account"}
        </button>
        <p className="muted small" style={{ margin: 0 }}>
          By creating an account you agree to the <Link href="/terms">terms</Link> and <Link href="/privacy">privacy policy</Link>.
        </p>
        <p className="muted small" style={{ margin: 0 }}>
          Already have an account? <Link href="/login">Log in</Link>
        </p>
      </form>
    </div>
  );
}
