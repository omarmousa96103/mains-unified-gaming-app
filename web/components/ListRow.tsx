"use client";

// One list in a row of lists: its first posters fanned out, name, who made it.

import Link from "next/link";
import { Poster } from "@/components/GameTile";
import { HeartIcon } from "@/components/Icons";
import type { GameList } from "@/lib/api";

export default function ListRow({ list, showAuthor = true }: { list: GameList; showAuthor?: boolean }) {
  const count = `${list.game_count} ${list.game_count === 1 ? "game" : "games"}`;
  return (
    <Link href={`/list/${list.id}`} className="list-row">
      <span className="fan" aria-hidden="true">
        {[0, 1, 2, 3, 4].map((i) => {
          const g = list.preview[i];
          return g ? <Poster key={i} title={g.title} slug={g.slug} url={g.cover_url} bare /> : <span key={i} className="poster empty" />;
        })}
      </span>
      <span className="txt">
        <strong>{list.title}</strong>
        <span className="muted small row nowrap" style={{ gap: 10 }}>
          <span>
            {showAuthor && `${list.author.display_name}, `}
            {count}
            {list.private && ", private"}
          </span>
          {list.like_count > 0 && (
            <span className="row nowrap" style={{ gap: 4 }}>
              <HeartIcon /> {list.like_count}
            </span>
          )}
        </span>
      </span>
    </Link>
  );
}
