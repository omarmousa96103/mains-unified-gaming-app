"use client";

// Settings: add your Fortnite, Apex Legends or CS2 (FACEIT) name to show competitive stats.

import { useEffect, useState } from "react";
import Fold from "@/components/Fold";
import { api, ApiError, type Competitive, type LinkOptions } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export const GAMES: { id: "cs2" | "fortnite" | "apex"; name: string; hint: string }[] = [
  { id: "cs2", name: "CS2 (FACEIT)", hint: "Your FACEIT nickname. Verified through your linked Steam account." },
  { id: "fortnite", name: "Fortnite", hint: "In Fortnite, turn on Settings, Account and Privacy, Public Game Stats first." },
  { id: "apex", name: "Apex Legends", hint: "Your in-game name and platform. On Steam, use your EA name, not your Steam name. Switch isn't supported." },
];

export default function CompetitiveSettings() {
  const { me } = useAuth();
  const [mine, setMine] = useState<Competitive[]>([]);
  const [options, setOptions] = useState<LinkOptions | null>(null);
  const [form, setForm] = useState({ game: "cs2", handle: "", platform: "pc" });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () => me && api<Competitive[]>(`/users/${me.username}/competitive`).then(setMine);
  useEffect(() => {
    load();
    api<LinkOptions>("/links/available").then(setOptions).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [me]);
  if (!options) return null;
  const enabled = GAMES.filter((g) => options[g.id]);
  // Only some games may be switched on, so the first of those is the starting choice.
  const game = enabled.find((g) => g.id === form.game)?.id ?? enabled[0]?.id;

  async function add(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api("/me/competitive", { method: "POST", body: { ...form, game } });
      setForm({ ...form, handle: "" });
      load();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't add it");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Fold title="Competitive stats">
      <p className="muted small" style={{ margin: 0 }}>Show your rank and stats on your profile. Valorant comes after Riot approves Mains.</p>
      {mine.map((c) => (
        <div key={c.game} className="row" style={{ justifyContent: "space-between", borderTop: "1px solid var(--border)", paddingTop: 10 }}>
          <span>
            <strong>{GAMES.find((g) => g.id === c.game)?.name}</strong> <span className="muted">{c.handle}</span>{" "}
            {c.verified ? <span className="chip">Verified</span> : <span className="chip">Not verified</span>}
          </span>
          <button
            type="button"
            className="btn"
            style={{ minHeight: 34, fontSize: 13 }}
            onClick={async () => {
              await api(`/me/competitive/${c.game}`, { method: "DELETE" });
              load();
            }}
          >
            Remove
          </button>
        </div>
      ))}
      {enabled.length === 0 ? (
        <span className="muted small">Coming soon.</span>
      ) : (
        <form className="stack" onSubmit={add} style={{ gap: 10, borderTop: "1px solid var(--border)", paddingTop: 12 }}>
          <div className="row" style={{ gap: 10, alignItems: "flex-end" }}>
            <label className="field" style={{ flex: "1 1 150px" }}>
              Game
              <select className="input" value={game} onChange={(e) => setForm({ ...form, game: e.target.value })}>
                {enabled.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="field" style={{ flex: "2 1 180px" }}>
              Name
              <input className="input" value={form.handle} maxLength={40} onChange={(e) => setForm({ ...form, handle: e.target.value })} />
            </label>
            {game === "fortnite" && (
              <label className="field" style={{ flex: "1 1 120px" }}>
                Name from
                <select className="input" value={form.platform} onChange={(e) => setForm({ ...form, platform: e.target.value })}>
                  <option value="pc">Epic</option>
                  <option value="psn">PlayStation</option>
                  <option value="xbox">Xbox</option>
                </select>
              </label>
            )}
            {game === "apex" && (
              <label className="field" style={{ flex: "1 1 120px" }}>
                Platform
                <select className="input" value={form.platform} onChange={(e) => setForm({ ...form, platform: e.target.value })}>
                  <option value="pc">PC</option>
                  <option value="psn">PlayStation</option>
                  <option value="xbox">Xbox</option>
                </select>
              </label>
            )}
          </div>
          <span className="muted small">{GAMES.find((g) => g.id === game)?.hint}</span>
          {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
          <button className="btn btn-primary" style={{ alignSelf: "flex-start" }} disabled={busy || !form.handle.trim()}>
            {busy ? "Looking up…" : "Add"}
          </button>
        </form>
      )}
    </Fold>
  );
}
