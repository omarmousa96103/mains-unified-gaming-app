"use client";

// Notifications: follows, likes and comments. Opening the page marks them read.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Avatar } from "@/components/PostCard";
import { api, onlineOn, platformName, seasonName, timeAgo, type Notification } from "@/lib/api";
import { useUnread } from "@/lib/unread";

const PLACE_COLOR = ["", "var(--gold)", "var(--silver)", "var(--bronze)"];
const PLACE = ["", "gold", "silver", "bronze"];

// Notifications about yourself (no other player involved).
function selfText(n: Notification) {
  const d = n.data;
  if (n.kind === "badge_won") {
    return `You won ${PLACE[Number(d.place)]} on the ${d.game_title} ${platformName(String(d.platform))} ladder for ${seasonName(String(d.season).slice(0, 7))}!`;
  }
  if (n.kind === "daily_rank") {
    const diff = Number(d.before) - Number(d.now);
    const where = `${d.game_title} for ${platformName(String(d.platform))}`;
    return diff > 0
      ? `You moved up ${diff} ${diff === 1 ? "place" : "places"} on ${where}, now #${d.now}.`
      : `You dropped ${-diff} ${diff === -1 ? "place" : "places"} on ${where}, now #${d.now}.`;
  }
  return null;
}

const note = (n: Notification) => (n.data.note ? ` They wrote: “${n.data.note}”` : "");

function text(n: Notification) {
  switch (n.kind) {
    case "follow":
      return "followed you";
    case "post_like":
      return "liked your post";
    case "comment":
      return "commented on your post";
    case "friend_online":
      return `is ${n.data.game ? `playing ${n.data.game}` : "online"} on ${onlineOn(String(n.data.platform))}`;
    case "badge_won":
      return "You won a badge";
    case "daily_rank":
      return "Your ladder update";
    case "mod_approved":
      return `made you a moderator of ${n.data.game_title ?? "a community"}. Premium is free while you moderate.${note(n)}`;
    case "mod_rejected":
      return `didn't accept your application to moderate ${n.data.game_title ?? "a community"} this time.${note(n)}`;
    case "mod_removed":
      return `removed you as a moderator of ${n.data.game_title}.`;
    case "content_removed":
      return "Something you posted was removed for breaking the rules.";
    case "review_like":
      return `liked your review of ${n.data.game_title}`;
    case "list_like":
      return `liked your list ${n.data.title}`;
    case "community_ban":
      return "You were banned from a community for breaking the rules.";
    default:
      return "";
  }
}

function List() {
  const [items, setItems] = useState<Notification[] | null>(null);
  const { refresh } = useUnread();

  useEffect(() => {
    api<Notification[]>("/notifications").then((list) => {
      setItems(list);
      if (list.some((n) => !n.read)) api("/notifications/read", { method: "POST" }).then(refresh).catch(() => {});
    });
  }, [refresh]);

  return (
    <div className="narrow">
      <h1>Notifications</h1>
      {items === null ? (
        <p className="card muted">Loading…</p>
      ) : items.length === 0 ? (
        <p className="card muted">Nothing yet. Follows, likes, comments and ladder news show up here.</p>
      ) : (
        items.map((n) => {
          const self = selfText(n);
          return (
            <div key={n.id} className={n.read ? "item" : "item unread"} style={{ alignItems: "center" }}>
              {self ? (
                <span className="medal" style={{ width: 34, height: 34, background: n.kind === "badge_won" ? PLACE_COLOR[Number(n.data.place)] : "var(--surface-2)", color: n.kind === "badge_won" ? undefined : "var(--text)" }}>
                  {n.kind === "badge_won" ? n.data.place : Number(n.data.before) > Number(n.data.now) ? "↑" : "↓"}
                </span>
              ) : (
                <Avatar name={n.actor?.display_name ?? "M"} url={n.actor?.avatar_url} size={34} />
              )}
              <div className="body" style={{ lineHeight: 1.3, display: "block" }}>
                {self ? (
                  <Link href={`/ladders/${n.data.game_slug}?platform=${n.data.platform}`}>{self}</Link>
                ) : (
                  <>
                    {n.actor && (
                      <Link href={`/u/${n.actor.username}`}>
                        <strong>{n.actor.display_name}</strong>
                      </Link>
                    )}{" "}
                    {n.post_id || n.data.list_id ? <Link href={n.post_id ? `/p/${n.post_id}` : `/list/${n.data.list_id}`}>{text(n)}</Link> : text(n)}
                    {n.post_snippet && <span className="muted">: {n.post_snippet}</span>}
                  </>
                )}{" "}
                <span className="muted small">{timeAgo(n.created_at)}</span>
              </div>
            </div>
          );
        })
      )}
    </div>
  );
}

export default function NotificationsPage() {
  return (
    <AppShell>
      <List />
    </AppShell>
  );
}
