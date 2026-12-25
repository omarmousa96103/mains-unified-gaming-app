"use client";

// Messages at the top of Home: recent conversations in a row, unread ones first and ringed.

import Link from "next/link";
import { useEffect, useState } from "react";
import { Avatar } from "@/components/PostCard";
import { api, type Conversation } from "@/lib/api";

export default function DmStrip() {
  const [list, setList] = useState<Conversation[] | null>(null);
  useEffect(() => {
    api<Conversation[]>("/conversations").then(setList).catch(() => setList([]));
  }, []);
  if (list === null) return null;
  const sorted = [...list].sort((a, b) => Number(b.unread) - Number(a.unread));
  return (
    <section aria-label="Messages" style={{ paddingBottom: 14, borderBottom: "1px solid var(--border)" }}>
      <div className="row between" style={{ marginBottom: 6 }}>
        <h2>Messages</h2>
        <Link href="/messages" className="small muted">
          See all
        </Link>
      </div>
      {sorted.length === 0 ? (
        <span className="muted small">Open a friend&apos;s profile and press Message to start.</span>
      ) : (
        <div className="dm-strip">
          {sorted.slice(0, 15).map((c) => (
            <Link key={c.id} href={`/messages?c=${c.id}`} className={c.unread ? "dm-bubble unread" : "dm-bubble"}>
              <span className="ring">
                <Avatar name={c.with.display_name} url={c.with.avatar_url} size={50} />
              </span>
              <span className="name">{c.with.display_name.split(" ")[0]}</span>
            </Link>
          ))}
        </div>
      )}
    </section>
  );
}
