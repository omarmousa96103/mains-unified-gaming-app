"use client";

// "Who are your mains?" Pick up to 4 games. Saving joins their communities.

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Poster } from "@/components/GameTile";
import { api, ApiError, type Game, type TopGame } from "@/lib/api";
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
    <div className="narrow stack">
      <div>
        <h1>Who are your mains?</h1>
        <p className="muted">Pick up to four. They go on your profile and you join their communities.</p>
      </div>

      <div className="posters">
        {[0, 1, 2, 3].map((i) => {
          const g = picked[i];
          return g ? (
            <button key={g.id} className="pick" onClick={() => toggle(g)} aria-label={`Remove ${g.title}`}>
              <span className="n">✕</span>
              <Poster title={g.title} slug={g.slug} url={g.cover_url} />
            </button>
          ) : (
            <div key={i} className="slot">
              {i + 1}
            </div>
          );
        })}
      </div>

      <div className="row between nowrap">
        <button className="link-btn" onClick={skip}>
          Skip for now
        </button>
        <span className="row">
          {error && (
            <span className="error" role="alert">
              {error}
            </span>
          )}
          <button className="btn btn-primary" onClick={save} disabled={busy}>
            {busy ? "Saving…" : "Save"}
          </button>
        </span>
      </div>

      <input className="input" type="search" placeholder={full ? "Remove one to swap it" : "Search games"} aria-label="Search games" value={query} onChange={(e) => setQuery(e.target.value)} />
      <div className="posters">
        {results.map((g) => {
          const pos = picked.findIndex((p) => p.id === g.id);
          return (
            <button
              key={g.id}
              className="pick"
              onClick={() => toggle({ id: g.id, title: g.title, slug: g.slug, cover_url: g.cover_url })}
              aria-pressed={pos >= 0}
              aria-label={g.title}
              disabled={pos < 0 && full}
            >
              {pos >= 0 && <span className="n">{pos + 1}</span>}
              <Poster title={g.title} slug={g.slug} url={g.cover_url} />
            </button>
          );
        })}
      </div>
      {results.length === 0 && <p className="muted">No games match that search.</p>}
    </div>
  );
}
