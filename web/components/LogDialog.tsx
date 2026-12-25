"use client";

// "Log it": record finishing (or dropping) a game, Letterboxd-style.

import { useEffect, useState } from "react";
import Dialog from "@/components/Dialog";
import { StarInput } from "@/components/Stars";
import { api, ApiError, LOG_PLATFORMS, type GameLog } from "@/lib/api";

function today() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export default function LogDialog({
  open,
  onClose,
  gameSlug,
  gameTitle,
  platforms,
  existing,
  isReplayLikely,
  onSaved,
}: {
  open: boolean;
  onClose: () => void;
  gameSlug: string;
  gameTitle: string;
  /** Platforms the game is on (psn/xbox/steam), shown first. */
  platforms: string[];
  existing?: GameLog | null;
  /** The player already logged this game, so "replay" is the likely choice. */
  isReplayLikely?: boolean;
  onSaved: (log: GameLog) => void;
}) {
  const [playthrough, setPlaythrough] = useState<"first" | "replay">("first");
  const [status, setStatus] = useState<"completed" | "dropped">("completed");
  const [platform, setPlatform] = useState<string>("");
  const [rating, setRating] = useState<number | null>(null);
  const [review, setReview] = useState("");
  const [spoilers, setSpoilers] = useState(false);
  const [date, setDate] = useState(today());
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (existing) {
      setPlaythrough(existing.playthrough);
      setStatus(existing.status);
      setPlatform(existing.platform ?? "");
      setRating(existing.rating);
      setReview(existing.review ?? "");
      setSpoilers(existing.spoilers);
      setDate(existing.finished_on);
    } else {
      setPlaythrough(isReplayLikely ? "replay" : "first");
      setStatus("completed");
      setPlatform(platforms.length === 1 ? platforms[0] : "");
      setRating(null);
      setReview("");
      setSpoilers(false);
      setDate(today());
    }
  }, [open, existing, isReplayLikely, platforms]);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    const body = { playthrough, status, platform: platform || null, rating, review: review || null, spoilers, finished_on: date };
    try {
      const log = existing
        ? await api<GameLog>(`/logs/${existing.id}`, { method: "PATCH", body })
        : await api<GameLog>(`/games/${gameSlug}/logs`, { method: "POST", body });
      onSaved(log);
      onClose();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't save");
    } finally {
      setBusy(false);
    }
  }

  const sortedPlatforms = [...LOG_PLATFORMS].sort((a, b) => Number(platforms.includes(b[0])) - Number(platforms.includes(a[0])));

  return (
    <Dialog open={open} onClose={onClose} title={existing ? `Edit your log of ${gameTitle}` : `Log ${gameTitle}`}>
      <form className="stack" onSubmit={save} style={{ gap: 14 }}>
        <div className="choice" role="radiogroup" aria-label="Playthrough">
          <button type="button" role="radio" aria-checked={playthrough === "first"} onClick={() => setPlaythrough("first")}>
            <strong>First time</strong>
            <br />
            <span className="muted small">My first playthrough</span>
          </button>
          <button type="button" role="radio" aria-checked={playthrough === "replay"} onClick={() => setPlaythrough("replay")}>
            <strong>Replay</strong>
            <br />
            <span className="muted small">I&apos;ve played it before</span>
          </button>
        </div>
        <div className="row" style={{ gap: 10 }}>
          <label className="field" style={{ flex: "1 1 140px" }}>
            Finished on
            <input className="input" type="date" value={date} max={today()} onChange={(e) => setDate(e.target.value)} required />
          </label>
          <label className="field" style={{ flex: "1 1 140px" }}>
            Played on
            <select className="input" value={platform} onChange={(e) => setPlatform(e.target.value)}>
              <option value="">Not saying</option>
              {sortedPlatforms.map(([id, name]) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        </div>
        <label className="row small" style={{ gap: 8, flexWrap: "nowrap" }}>
          <input type="checkbox" checked={status === "dropped"} onChange={(e) => setStatus(e.target.checked ? "dropped" : "completed")} />
          I didn&apos;t finish it (dropped)
        </label>
        <div className="stack" style={{ gap: 4 }}>
          <strong className="small">Rating</strong>
          <StarInput value={rating} onChange={setRating} />
        </div>
        <label className="field">
          Review (optional)
          <textarea
            className="input"
            maxLength={5000}
            style={{ minHeight: 120 }}
            placeholder="What did you think? Keep it spoiler-free, or tick the box below."
            value={review}
            onChange={(e) => setReview(e.target.value)}
          />
        </label>
        {review.trim() && (
          <label className="row small" style={{ gap: 8, flexWrap: "nowrap" }}>
            <input type="checkbox" checked={spoilers} onChange={(e) => setSpoilers(e.target.checked)} />
            My review has spoilers (it stays hidden until someone chooses to read it)
          </label>
        )}
        {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
        <button className="btn btn-primary" disabled={busy}>
          {existing ? "Save changes" : "Save log"}
        </button>
      </form>
    </Dialog>
  );
}
