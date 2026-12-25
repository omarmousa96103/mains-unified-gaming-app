"use client";

import { useEffect, useState } from "react";
import { Avatar } from "@/components/PostCard";
import { api, type Author } from "@/lib/api";

export default function BlockedPlayers() {
  const [list, setList] = useState<Author[]>([]);
  useEffect(() => {
    api<Author[]>("/me/blocks").then(setList).catch(() => {});
  }, []);
  return (
    <div className="stack" style={{ gap: 4 }}>
      <span className="field">Blocked players</span>
      {list.length === 0 && <span className="muted small">Nobody. You can block someone from the menu on their profile.</span>}
      {list.map((p) => (
        <div key={p.username} className="row between nowrap" style={{ padding: "4px 0" }}>
          <span className="row nowrap">
            <Avatar name={p.display_name} url={p.avatar_url} size={28} /> {p.display_name}
          </span>
          <button
            type="button"
            className="btn"
            onClick={async () => {
              await api(`/users/${p.username}/block`, { method: "DELETE" });
              setList(list.filter((x) => x.username !== p.username));
            }}
          >
            Unblock
          </button>
        </div>
      ))}
    </div>
  );
}
