"use client";

import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import ListForm from "@/components/ListForm";
import { api, type GamePage } from "@/lib/api";

export default function NewListPage() {
  return (
    <AppShell>
      <NewList />
    </AppShell>
  );
}

// Opened from a game: that game is already in the list.
function NewList() {
  const [start, setStart] = useState<GamePage | null | undefined>(undefined);
  useEffect(() => {
    const slug = new URLSearchParams(window.location.search).get("game");
    if (!slug) return setStart(null);
    api<GamePage>(`/games/${encodeURIComponent(slug)}`).then(setStart).catch(() => setStart(null));
  }, []);
  if (start === undefined) return <p className="muted">Loading…</p>;
  return <ListForm startWith={start ?? undefined} />;
}
