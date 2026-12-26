"use client";

// Make or edit a list: name, description, games in order.

import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { Cover } from "@/components/GameTile";
import { api, ApiError, type Game, type GameList, type GameListPage } from "@/lib/api";

type Picked = Pick<Game, "id" | "title" | "slug" | "cover_url">;

export default function ListForm({ existing, startWith }: { existing?: GameListPage; startWith?: Picked }) {
  const router = useRouter();
  const [title, setTitle] = useState(existing?.title ?? "");
  const [description, setDescription] = useState(existing?.description ?? "");
  const [ranked, setRanked] = useState(existing?.ranked ?? false);
  const [isPrivate, setPrivate] = useState(existing?.private ?? false);
  const [games, setGames] = useState<Picked[]>(existing?.games ?? (startWith ? [startWith] : []));
  const [q, setQ] = useState("");
  const [results, setResults] = useState<Game[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!q.trim()) return setResults([]);
    const t = setTimeout(() => {
      api<Game[]>(`/games/search?q=${encodeURIComponent(q)}&limit=6`).then(setResults).catch(() => setResults([]));
    }, 200);
    return () => clearTimeout(t);
  }, [q]);

  function move(i: number, by: number) {
    const next = [...games];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    setGames(next);
  }

  async function save(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const body = { title, description, ranked, private: isPrivate, game_ids: games.map((g) => g.id) };
      const saved = await api<GameList>(existing ? `/lists/${existing.id}` : "/lists", { method: existing ? "PUT" : "POST", body });
      router.replace(`/list/${saved.id}`);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't save the list");
      setBusy(false);
    }
  }

  const found = results.filter((r) => !games.some((g) => g.id === r.id));
  return (
    <form className="narrow stack" onSubmit={save}>
      <h1>{existing ? "Edit list" : "New list"}</h1>
      <label className="field">
        Name
        <input className="input" maxLength={100} placeholder="Games that made me throw the controller" value={title} onChange={(e) => setTitle(e.target.value)} />
      </label>
      <label className="field">
        Description (optional)
        <textarea className="input" maxLength={1000} value={description} onChange={(e) => setDescription(e.target.value)} />
      </label>
      <label className="row nowrap">
        <input type="checkbox" checked={ranked} onChange={(e) => setRanked(e.target.checked)} />
        Number the games (1 is the best)
      </label>
      <label className="row nowrap">
        <input type="checkbox" checked={isPrivate} onChange={(e) => setPrivate(e.target.checked)} />
        Private, only I can see it
      </label>
      <div>
        <label className="field">
          Add games
          <input
            className="input"
            type="search"
            placeholder="Search games"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            // Enter picks the first result; it must not save the half-finished list.
            onKeyDown={(e) => {
              if (e.key !== "Enter") return;
              e.preventDefault();
              if (found[0]) {
                setGames([...games, found[0]]);
                setQ("");
              }
            }}
          />
        </label>
        {found.map((g) => (
          <button
            key={g.id}
            type="button"
            className="dm-item"
            onClick={() => {
              setGames([...games, g]);
              setQ("");
            }}
          >
            <Cover title={g.title} slug={g.slug} url={g.cover_url} size={30} />
            <span className="txt">{g.title}</span>
            <span className="muted small">{g.release_year}</span>
          </button>
        ))}
      </div>
      <div>
        {games.map((g, i) => (
          <div key={g.id} className="row nowrap mod-item" style={{ padding: "8px 0" }}>
            {ranked && <span className="num" style={{ width: 22, fontSize: 20 }}>{i + 1}</span>}
            <Cover title={g.title} slug={g.slug} url={g.cover_url} size={34} />
            <span style={{ flex: 1, minWidth: 0 }}>{g.title}</span>
            <button type="button" className="icon-btn" aria-label={`Move ${g.title} up`} disabled={i === 0} onClick={() => move(i, -1)}>↑</button>
            <button type="button" className="icon-btn" aria-label={`Move ${g.title} down`} disabled={i === games.length - 1} onClick={() => move(i, 1)}>↓</button>
            <button type="button" className="icon-btn" aria-label={`Remove ${g.title}`} onClick={() => setGames(games.filter((x) => x.id !== g.id))}>✕</button>
          </div>
        ))}
        {games.length === 0 && <p className="muted small">No games yet.</p>}
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      <button className="btn btn-primary" disabled={busy || !title.trim()}>
        {busy ? "Saving…" : "Save list"}
      </button>
    </form>
  );
}
