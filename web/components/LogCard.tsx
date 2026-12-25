"use client";

// One log / review: stars, first time or replay, platform, date, verified hours, the review
// (hidden behind a button when it has spoilers), likes, report, edit and delete.

import Link from "next/link";
import { useState } from "react";
import { Cover } from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import { HeartIcon, ReplayIcon } from "@/components/Icons";
import MoreMenu from "@/components/MoreMenu";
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

  const where = platformLabel(l.platform);
  const when = `${l.status === "dropped" ? "Dropped" : "Finished"} ${formatDay(l.finished_on)}${where ? ` on ${where}` : ""}`;

  return (
    <article className="item">
      {showGame ? (
        <Link href={`/g/${l.game.slug}`} aria-label={l.game.title}>
          <Cover title={l.game.title} slug={l.game.slug} url={l.game.cover_url} size={46} />
        </Link>
      ) : (
        <Link href={`/u/${l.author.username}`} aria-label={l.author.display_name}>
          <Avatar name={l.author.display_name} url={l.author.avatar_url} size={34} />
        </Link>
      )}
      <div className="body">
        <div className="row nowrap" style={{ gap: 8 }}>
          <Link href={showGame ? `/g/${l.game.slug}` : `/u/${l.author.username}`}>
            <strong>{showGame ? l.game.title : l.author.display_name}</strong>
          </Link>
          <Stars rating={l.rating} size={14} />
          {l.playthrough === "replay" && (
            <span className="muted" title="Replay">
              <ReplayIcon />
            </span>
          )}
          {me && (l.mine || me.is_admin || l.review) && (
            <MoreMenu>
              {l.mine && onEdit && (
                <button className="link-btn" onClick={() => onEdit(l)}>
                  Edit
                </button>
              )}
              {(l.mine || me.is_admin) && (
                <button className="link-btn" onClick={remove}>
                  Delete
                </button>
              )}
              {!l.mine && l.review && <ReportButton targetType="review" targetId={l.id} />}
            </MoreMenu>
          )}
        </div>
        <span className="muted small">
          {when}
          {l.verified_minutes ? `, ${duration(l.verified_minutes)} verified` : ""}
        </span>
        {l.review &&
          (l.spoilers && !revealed && !l.mine ? (
            <span className="small">
              This review has spoilers.{" "}
              <button type="button" className="link-btn inline-link" onClick={() => setRevealed(true)}>
                Show review
              </button>
            </span>
          ) : (
            <p className="text">
              {l.review}
              {l.spoilers && <span className="chip" style={{ marginLeft: 6 }}>Spoilers</span>}
            </p>
          ))}
        {l.review && (
          <div className="actions">
            <button className={l.liked_by_me ? "act on" : "act"} aria-pressed={l.liked_by_me} aria-label={`Like, ${l.like_count}`} onClick={toggleLike} disabled={!me || l.mine}>
              <HeartIcon /> {l.like_count || ""}
            </button>
          </div>
        )}
      </div>
    </article>
  );
}
