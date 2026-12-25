"use client";

// One log / review: stars, first time or replay, platform, date, verified hours, the review
// (hidden behind a button when it has spoilers), likes, report, edit and delete.

import Link from "next/link";
import { useState } from "react";
import { Cover } from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import ReportButton from "@/components/ReportButton";
import { Stars } from "@/components/Stars";
import { api, duration, LOG_PLATFORMS, type GameLog } from "@/lib/api";
import { useAuth } from "@/lib/auth";

const platformLabel = (p: string | null) => LOG_PLATFORMS.find(([id]) => id === p)?.[1] ?? null;

export function formatDay(d: string) {
  const [y, m, day] = d.split("-").map(Number);
  return new Date(Date.UTC(y, m - 1, day)).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
}

export default function LogCard({
  log,
  showGame = false,
  onEdit,
  onDeleted,
}: {
  log: GameLog;
  /** On profiles: show which game. On game pages: show who wrote it. */
  showGame?: boolean;
  onEdit?: (log: GameLog) => void;
  onDeleted?: (id: string) => void;
}) {
  const { me } = useAuth();
  const [l, setL] = useState(log);
  const [revealed, setRevealed] = useState(false);

  async function toggleLike() {
    if (!me) return;
    const liked = !l.liked_by_me;
    setL({ ...l, liked_by_me: liked, like_count: l.like_count + (liked ? 1 : -1) });
    try {
      await api(`/logs/${l.id}/like`, { method: liked ? "POST" : "DELETE" });
    } catch {
      setL(l);
    }
  }

  async function remove() {
    if (!confirm("Delete this log?")) return;
    await api(`/logs/${l.id}`, { method: "DELETE" });
    onDeleted?.(l.id);
  }

  const bits = [
    l.playthrough === "replay" ? "Replay" : "First time",
    l.status === "dropped" ? "Dropped" : null,
    platformLabel(l.platform),
    `${l.status === "dropped" ? "Stopped" : "Finished"} ${formatDay(l.finished_on)}`,
  ].filter(Boolean);

  return (
    <article className="card" style={{ display: "flex", gap: 14 }}>
      {showGame ? (
        <Link href={`/g/${l.game.slug}`} aria-label={l.game.title}>
          <Cover title={l.game.title} slug={l.game.slug} url={l.game.cover_url} size={56} />
        </Link>
      ) : (
        <Link href={`/u/${l.author.username}`} aria-label={l.author.display_name}>
          <Avatar name={l.author.display_name} url={l.author.avatar_url} />
        </Link>
      )}
      <div className="stack" style={{ gap: 6, flex: 1, minWidth: 0 }}>
        <div className="row" style={{ gap: 8 }}>
          {showGame ? (
            <Link href={`/g/${l.game.slug}`} style={{ color: "var(--text)", fontWeight: 700 }}>
              {l.game.title}
            </Link>
          ) : (
            <Link href={`/u/${l.author.username}`} style={{ color: "var(--text)", fontWeight: 700 }}>
              {l.author.display_name}
            </Link>
          )}
          <Stars rating={l.rating} />
        </div>
        <span className="muted small">
          {bits.join(" · ")}
          {l.verified_minutes ? (
            <span className="chip" style={{ marginLeft: 6 }} title="Playtime from a linked account">
              ✓ {duration(l.verified_minutes)} verified
            </span>
          ) : null}
        </span>
        {l.review &&
          (l.spoilers && !revealed && !l.mine ? (
            <div className="spoiler-cover">
              <span className="small">This review has spoilers.</span>
              <button type="button" className="btn" style={{ minHeight: 34 }} onClick={() => setRevealed(true)}>
                Show review
              </button>
            </div>
          ) : (
            <p style={{ margin: 0, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
              {l.spoilers && <span className="chip" style={{ marginRight: 6 }}>Spoilers</span>}
              {l.review}
            </p>
          ))}
        <div className="row" style={{ gap: 12 }}>
          {l.review && (
            <button
              className="link-btn"
              style={{ color: l.liked_by_me ? "var(--bad)" : undefined, fontSize: 13 }}
              aria-pressed={l.liked_by_me}
              onClick={toggleLike}
              disabled={!me || l.mine}
            >
              {l.liked_by_me ? "♥" : "♡"} {l.like_count}
            </button>
          )}
          {l.mine && onEdit && (
            <button className="link-btn" onClick={() => onEdit(l)}>
              Edit
            </button>
          )}
          {(l.mine || me?.is_admin) && (
            <button className="link-btn danger" onClick={remove}>
              Delete
            </button>
          )}
          {me && !l.mine && l.review && <ReportButton targetType="review" targetId={l.id} />}
        </div>
      </div>
    </article>
  );
}
