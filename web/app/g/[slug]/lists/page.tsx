"use client";

// Lists that include this game.

import { useCallback, useEffect, useState } from "react";
import AddToList from "@/components/AddToList";
import GameSubpage from "@/components/GameSubpage";
import ListRow from "@/components/ListRow";
import { api, type GameList } from "@/lib/api";

export default function GameListsPage() {
  return <GameSubpage title="Lists">{(game) => <Lists slug={game.slug} />}</GameSubpage>;
}

function Lists({ slug }: { slug: string }) {
  const [lists, setLists] = useState<GameList[] | null>(null);
  const [adding, setAdding] = useState(false);
  const load = useCallback(() => {
    api<GameList[]>(`/games/${slug}/lists`).then(setLists).catch(() => setLists([]));
  }, [slug]);
  useEffect(load, [load]);
  return (
    <>
      <div className="card row between nowrap">
        <span className="muted">{lists?.length === 0 ? "Not in any list yet." : "Lists with this game"}</span>
        <button className="btn btn-primary" onClick={() => setAdding(true)}>Add to a list</button>
      </div>
      {lists?.map((l) => <ListRow key={l.id} list={l} />)}
      <AddToList slug={slug} open={adding} onClose={() => setAdding(false)} onChange={load} />
    </>
  );
}
