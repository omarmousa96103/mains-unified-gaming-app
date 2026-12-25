"use client";

// Notifications: follows, likes and comments. Opening the page marks them read.

import Link from "next/link";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Avatar } from "@/components/PostCard";
import { api, timeAgo, type Notification } from "@/lib/api";
import { useUnread } from "@/lib/unread";

function text(n: Notification) {
  switch (n.kind) {
    case "follow":
      return "followed you";
    case "post_like":
      return "liked your post";
    case "comment":
      return "commented on your post";
    case "friend_online":
      return "is online";
    case "badge_won":
      return "You won a badge";
    case "daily_rank":
      return "Your ladder update";
    case "mod_approved":
      return "approved your moderator application. Welcome to the team! Premium is now free for you.";
    case "mod_rejected":
      return "reviewed your moderator application. It wasn't accepted this time.";
    case "content_removed":
      return "removed something you posted for breaking the rules.";
    case "community_ban":
      return "banned you from a community for breaking the rules.";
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
    <div className="stack" style={{ maxWidth: 680 }}>
      <h1>Notifications</h1>
      {items === null ? (
        <p className="muted">Loading…</p>
      ) : items.length === 0 ? (
        <div className="card muted">Nothing yet. When people follow you, like or comment on your posts, you&apos;ll see it here.</div>
      ) : (
        <div className="card" style={{ padding: 0, overflow: "hidden" }}>
          {items.map((n) => (
            <div key={n.id} className={n.read ? "notif" : "notif unread"}>
              <Avatar name={n.actor?.display_name ?? "M"} size={38} />
              <div className="stack" style={{ gap: 2, minWidth: 0 }}>
                <span>
                  {n.actor && (
                    <Link href={`/u/${n.actor.username}`}>
                      <strong>{n.actor.display_name}</strong>
                    </Link>
                  )}{" "}
                  {text(n)}
                  {n.post_snippet && <span className="muted">: “{n.post_snippet}”</span>}
                </span>
                <span className="muted small">{timeAgo(n.created_at)}</span>
              </div>
            </div>
          ))}
        </div>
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
