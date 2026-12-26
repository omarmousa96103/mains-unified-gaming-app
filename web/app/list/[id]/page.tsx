"use client";

// One list: who made it, what it's about, and its games.

import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import GameTile from "@/components/GameTile";
import { HeartIcon } from "@/components/Icons";
import MoreMenu from "@/components/MoreMenu";
import { Avatar } from "@/components/PostCard";
import ReportButton from "@/components/ReportButton";
import { api, type GameListPage } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function ListPage() {
  return (
    <AppShell>
      <OneList />
    </AppShell>
  );
}

function OneList() {
  const { id } = useParams<{ id: string }>();
  const router = useRouter();
  const { me } = useAuth();
  const [list, setList] = useState<GameListPage | null | "gone">(null);
  useEffect(() => {
    api<GameListPage>(`/lists/${id}`).then(setList).catch(() => setList("gone"));
  }, [id]);
  if (list === "gone") return <p className="muted">This list was deleted, or it&apos;s private.</p>;
  if (!list) return <p className="muted">Loading…</p>;

  async function toggleLike() {
    if (!list || list === "gone") return;
    const liked = !list.liked_by_me;
    setList({ ...list, liked_by_me: liked, like_count: list.like_count + (liked ? 1 : -1) });
    try {
      await api(`/lists/${id}/like`, { method: liked ? "POST" : "DELETE" });
    } catch {
      setList(list);
    }
  }
  async function remove() {
    if (!confirm("Delete this list?")) return;
    await api(`/lists/${id}`, { method: "DELETE" });
    router.push(`/u/${me?.username}`);
  }

  return (
    <div className="narrow stack">
      <div className="stack" style={{ gap: 8 }}>
        <div className="row nowrap">
          <Link href={`/u/${list.author.username}`} className="row nowrap" style={{ gap: 8 }}>
            <Avatar name={list.author.display_name} url={list.author.avatar_url} size={26} />
            <strong>{list.author.display_name}</strong>
          </Link>
          {list.private && <span className="chip">Private</span>}
          <MoreMenu>
            {list.mine && <Link className="link-btn" href={`/list/${id}/edit`}>Edit</Link>}
            {(list.mine || me?.is_admin) && <button className="link-btn" onClick={remove}>Delete</button>}
            {!list.mine && <ReportButton targetType="list" targetId={list.id} />}
          </MoreMenu>
        </div>
        <h1>{list.title}</h1>
        {list.description && <p className="text" style={{ color: "var(--text-2)" }}>{list.description}</p>}
        <div className="actions">
          <button className={list.liked_by_me ? "act on" : "act"} aria-pressed={list.liked_by_me} aria-label={`Like, ${list.like_count}`} disabled={list.mine} onClick={toggleLike}>
            <HeartIcon /> {list.like_count || ""}
          </button>
          <span className="muted small">{list.game_count} {list.game_count === 1 ? "game" : "games"}</span>
        </div>
      </div>
      {list.games.length === 0 && <p className="muted">No games in it yet.{list.mine && <> <Link href={`/list/${id}/edit`}>Add some</Link></>}</p>}
      <div className="posters">
        {list.games.map((g, i) => (
          <figure key={g.id}>
            <GameTile title={g.title} slug={g.slug} coverUrl={g.cover_url} href={`/g/${g.slug}`} />
            {list.ranked && <figcaption className="num rank">{i + 1}</figcaption>}
          </figure>
        ))}
      </div>
    </div>
  );
}
