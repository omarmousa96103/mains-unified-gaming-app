"use client";

// "Who are your mains?" Pick up to 4 games. Saving joins their communities.

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover, gameColor } from "@/components/GameTile";
import { api, ApiError, platformName, type Game, type TopGame } from "@/lib/api";
import { useAuth } from "@/lib/auth";

type Picked = { id: string; title: string; slug: string; cover_url: string | null };

export default function Onboarding() {
  return (
    <AppShell>
      <TopFourPicker />
    </AppShell>
  );
}

function TopFourPicker() {
  const router = useRouter();
  const { refresh } = useAuth();
  const [picked, setPicked] = useState<Picked[]>([]);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Game[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Load the current Top 4 so this page also works for editing.
  useEffect(() => {
    api<TopGame[]>("/me/top4").then((top) => setPicked(top.map((t) => ({ id: t.game_id, title: t.title, slug: t.slug, cover_url: t.cover_url }))));
  }, []);

  // Search as you type, with a short pause so we don't call the API on every key.
  useEffect(() => {
    const t = setTimeout(() => {
      api<Game[]>(`/games/search?q=${encodeURIComponent(query)}&limit=24`).then(setResults).catch(() => setResults([]));
    }, 200);
    return () => clearTimeout(t);
  }, [query]);

  const full = picked.length >= 4;

  function toggle(game: Picked) {
    setError(null);
    if (picked.some((p) => p.id === game.id)) setPicked(picked.filter((p) => p.id !== game.id));
    else if (!full) setPicked([...picked, game]);
  }

  async function save() {
    setBusy(true);
    setError(null);
    try {
      const res = await api<{ joined_communities: string[] }>("/me/top4", {
        method: "PUT",
        body: picked.map((p, i) => ({ position: i + 1, game_id: p.id })),
      });
      await api("/me/onboarding/complete", { method: "POST" });
      const me = await refresh();
      // Opened from the profile's "Edit Top 4": go back there.
      if (me && new URLSearchParams(window.location.search).get("from") === "profile") router.push(`/u/${me.username}`);
      else router.push(res.joined_communities.length ? `/home?joined=${res.joined_communities.length}` : "/home");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't save. Try again.");
    } finally {
      setBusy(false);
    }
  }

  async function skip() {
    await api("/me/onboarding/complete", { method: "POST" });
    await refresh();
    router.push("/home");
  }

  return (
    <div className="stack" style={{ gap: 28, maxWidth: 1080 }}>
      <div className="stack" style={{ gap: 8 }}>
        <h1 style={{ fontSize: 40 }}>Who are your mains?</h1>
        <p className="muted" style={{ margin: 0, fontSize: 17 }}>
          Pick up to 4 games. They go on your profile, and you join each game&apos;s community right away.
        </p>
      </div>

      <div className="grid4">
        {[0, 1, 2, 3].map((i) => {
          const g = picked[i];
          return g ? (
            <div
              key={g.id}
              className="tile"
              style={{
                background: g.cover_url
                  ? `linear-gradient(transparent 40%, rgba(0,0,0,.8)), url(${g.cover_url}) center / cover`
                  : gameColor(g.slug),
              }}
            >
              <span style={{ fontSize: 15 }}>#{i + 1}</span>
              <span className="stack" style={{ gap: 10 }}>
                <span style={{ fontSize: 20, lineHeight: 1.15 }}>{g.title}</span>
                <button
                  className="btn"
                  style={{ minHeight: 36, alignSelf: "flex-start", color: "#fff", borderColor: "rgba(255,255,255,.4)", fontSize: 13 }}
                  onClick={() => toggle(g)}
                  aria-label={`Remove ${g.title}`}
                >
                  Remove
                </button>
              </span>
            </div>
          ) : (
            <div key={i} className="tile tile-empty">
              <span>#{i + 1}</span>
              <span style={{ fontFamily: "Inter", fontWeight: 400, fontSize: 14 }}>Empty slot</span>
            </div>
          );
        })}
      </div>

      <div className="stack">
        <div className="row" style={{ justifyContent: "space-between" }}>
          <h2>Search games</h2>
          <span className="muted small">
            {picked.length} of 4 picked{full ? " · remove one to swap" : ""}
          </span>
        </div>
        <label className="field" style={{ fontWeight: 400 }}>
          <span style={{ position: "absolute", left: -9999 }}>Search games</span>
          <input
            className="input"
            type="search"
            placeholder="Try Elden Ring, Valorant, Minecraft…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(230px, 1fr))", gap: 12 }}>
          {results.map((g) => {
            const pos = picked.findIndex((p) => p.id === g.id);
            const on = pos >= 0;
            return (
              <button
                key={g.id}
                onClick={() => toggle({ id: g.id, title: g.title, slug: g.slug, cover_url: g.cover_url })}
                aria-pressed={on}
                disabled={!on && full}
                className="card row"
                style={{
                  padding: 12,
                  textAlign: "left",
                  cursor: "pointer",
                  flexWrap: "nowrap",
                  border: `2px solid ${on ? "var(--accent)" : "var(--border)"}`,
                  background: on ? "var(--selected)" : "var(--surface)",
                  opacity: !on && full ? 0.5 : 1,
                }}
              >
                <Cover title={g.title} slug={g.slug} url={g.cover_url} />
                <span className="stack" style={{ gap: 4, flex: 1, minWidth: 0 }}>
                  <span style={{ fontWeight: 600 }}>{g.title}</span>
                  <span className="muted small">
                    {[g.release_year, g.platforms.map(platformName).join(" · ")].filter(Boolean).join(" · ") || "—"}
                  </span>
                </span>
                <span
                  aria-hidden="true"
                  style={{
                    width: 28, height: 28, flex: "none", borderRadius: "50%", display: "flex", alignItems: "center",
                    justifyContent: "center", fontWeight: 700, fontSize: 13,
                    background: on ? "var(--accent)" : "transparent", color: on ? "var(--accent-ink)" : "var(--muted)",
                    border: on ? "none" : "1px solid var(--border-strong)",
                  }}
                >
                  {on ? pos + 1 : "+"}
                </span>
              </button>
            );
          })}
        </div>
        {results.length === 0 && <p className="muted">No games match that search.</p>}
      </div>

      <div className="row" style={{ justifyContent: "space-between", borderTop: "1px solid var(--border)", paddingTop: 16 }}>
        <span className="muted small">
          {picked.length === 0
            ? "Pick at least one game, or skip for now."
            : `You'll join ${picked.length} ${picked.length === 1 ? "community" : "communities"} you're not in yet.`}
        </span>
        <div className="row">
          {error && (
            <span className="error" role="alert">
              {error}
            </span>
          )}
          <button className="btn" onClick={skip}>
            Skip for now
          </button>
          <button className="btn btn-primary" onClick={save} disabled={busy}>
            {busy ? "Saving…" : "Continue"}
          </button>
        </div>
      </div>
    </div>
  );
}
