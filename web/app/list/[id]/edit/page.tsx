"use client";

import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import ListForm from "@/components/ListForm";
import { api, type GameListPage } from "@/lib/api";

export default function EditListPage() {
  return (
    <AppShell>
      <EditList />
    </AppShell>
  );
}

function EditList() {
  const { id } = useParams<{ id: string }>();
  const [list, setList] = useState<GameListPage | null | "gone">(null);
  useEffect(() => {
    api<GameListPage>(`/lists/${id}`).then((l) => setList(l.mine ? l : "gone")).catch(() => setList("gone"));
  }, [id]);
  if (list === "gone") return <p className="muted">You can only edit your own lists.</p>;
  if (!list) return <p className="muted">Loading…</p>;
  return <ListForm existing={list} />;
}
