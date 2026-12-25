// Ranked players. The top three carry their medal colour.

import Link from "next/link";
import { Avatar } from "@/components/PostCard";
import type { LadderEntry } from "@/lib/api";

const MEDALS = ["var(--gold)", "var(--silver)", "var(--bronze)"];

export default function LadderList({ entries, me, format }: { entries: LadderEntry[]; me?: string; format: (e: LadderEntry) => string }) {
  return (
    <ol className="ladder">
      {entries.map((e) => (
        <li key={e.username} className={e.username === me ? "me" : undefined}>
          {e.rank <= 3 ? (
            <span className="medal" style={{ background: MEDALS[e.rank - 1] }}>{e.rank}</span>
          ) : (
            <span className="rank num">{e.rank}</span>
          )}
          <Link href={`/u/${e.username}`} className="row nowrap" style={{ minWidth: 0 }}>
            <Avatar name={e.display_name} url={e.avatar_url} size={32} />
            <span className="preview">{e.display_name}</span>
          </Link>
          <span className="val num">{format(e)}</span>
        </li>
      ))}
    </ol>
  );
}
