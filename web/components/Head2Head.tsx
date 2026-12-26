"use client";

// Head 2 Head: you against another player, overall or on one game you both played.

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import AppShell from "@/components/AppShell";
import { Cover } from "@/components/GameTile";
import { Avatar } from "@/components/PostCard";
import { api, ApiError, type Head2Head, type Head2HeadRound } from "@/lib/api";

const LABELS: Record<Head2HeadRound["key"], string> = {
  hours: "Hours played",
  month_hours: "Hours this month",
  trophies: "Trophies",
  progress: "Trophy progress",
  games: "Games played",
  finished: "Games finished",
  reviews: "Reviews written",
  times_finished: "Times finished",
};

const hours = (min: number) => (min > 0 && min < 60 ? "<1 h" : `${Math.floor(min / 60).toLocaleString()} h`);

function show(key: Head2HeadRound["key"], v: number | null) {
  if (v === null) return "–";
  if (key === "hours" || key === "month_hours") return hours(v);
  return key === "progress" ? `${v}%` : v.toLocaleString();
}

export default function Head2HeadPage() {
  return (
    <AppShell>
      <Inside />
    </AppShell>
  );
}

function Inside() {
  const { username, slug } = useParams<{ username: string; slug?: string }>();
  const [data, setData] = useState<Head2Head | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    setData(null);
    setError(null);
    api<Head2Head>(`/users/${username}/head-2-head${slug ? `/${slug}` : ""}`)
      .then((d) => alive && setData(d))
      .catch((e) => alive && setError(e instanceof ApiError ? e.code : "FAILED"));
    return () => {
      alive = false;
    };
  }, [username, slug]);

  if (error) return <Refused code={error} username={username} />;
  if (!data) return <p className="muted">Loading…</p>;

  const { me, them, game, score } = data;
  const rounds = data.rounds.filter((r) => r.mine !== null || r.theirs !== null);
  const unknown = data.rounds.some((r) => r.key === "hours" && r.winner === null);
  const result =
    score.me === score.them ? "It's a draw. For now." : score.me > score.them ? "You're winning. For now." : `${them.display_name} is winning. For now.`;

  return (
    <div className="narrow h2h">
      <h1 className="h2h-title">Head 2 Head</h1>
      {game && (
        <Link href={`/g/${game.slug}`} className="row nowrap h2h-game">
          <Cover title={game.title} slug={game.slug} url={game.cover_url} size={34} />
          <strong>{game.title}</strong>
        </Link>
      )}

      <div className="h2h-top">
        <div>
          <Avatar name={me.display_name} url={me.avatar_url} size={64} />
          <strong>You</strong>
        </div>
        <p className="num h2h-score" aria-label={`You ${score.me}, ${them.display_name} ${score.them}`}>
          <span>{score.me}</span>
          <span>{score.them}</span>
        </p>
        <Link href={`/u/${them.username}`}>
          <Avatar name={them.display_name} url={them.avatar_url} size={64} />
          <strong>{them.display_name}</strong>
        </Link>
      </div>
      <p className="h2h-result">{result}</p>

      <table className="h2h-rounds">
        <caption className="sr-only">Round by round</caption>
        <thead className="sr-only">
          <tr>
            <th>You</th>
            <th>Round</th>
            <th>{them.display_name}</th>
          </tr>
        </thead>
        <tbody>
          {rounds.map((r) => (
            <tr key={r.key}>
              <td className={r.winner === "me" ? "num won" : "num"}>{show(r.key, r.mine)}</td>
              <th scope="row">{LABELS[r.key]}</th>
              <td className={r.winner === "them" ? "num won" : "num"}>{show(r.key, r.theirs)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {unknown && (
        <p className="muted small h2h-note">
          Hours and trophies only count from linked accounts, so those rounds aren&apos;t scored yet.
          {data.rounds.some((r) => r.key === "hours" && r.mine === null) && (
            <>
              {" "}
              <Link href="/settings" className="inline-link">
                Link yours
              </Link>
            </>
          )}
        </p>
      )}

      {game ? (
        <Link href={`/u/${them.username}/head-2-head`} className="nav-row h2h-all">
          Compare everything
        </Link>
      ) : (
        <section className="section h2h-games">
          <div className="head">
            <h2>Games you both played</h2>
          </div>
          {data.shared.length === 0 && <p className="muted">None yet. Log a game {them.display_name} has played to compare it.</p>}
          {data.shared.map((g) => (
            <Link key={g.slug} href={`/u/${them.username}/head-2-head/${g.slug}`} className="dm-item">
              <Cover title={g.title} slug={g.slug} url={g.cover_url} size={36} />
              <span className="txt">
                <strong>{g.title}</strong>
                <span className="muted small">
                  {g.my_minutes === null && g.their_minutes === null ? "Compare" : `You ${show("hours", g.my_minutes)}, ${them.display_name} ${show("hours", g.their_minutes)}`}
                </span>
              </span>
            </Link>
          ))}
        </section>
      )}
    </div>
  );
}

// Never say why someone can't be compared: it could give away that they're under 18.
function Refused({ code, username }: { code: string; username: string }) {
  const [title, text, href, label] =
    code === "HEAD2HEAD_NOT_SHARED"
      ? ["You haven't both played this", "Head 2 Head on a game opens once you've both logged it or have hours in it.", `/u/${username}/head-2-head`, "Compare everything"]
      : code === "HEAD2HEAD_PRIVATE"
        ? ["You can't go head 2 head yet", "You can only compare with players who share their activity with you. It often opens up once you follow each other.", `/u/${username}`, "See profile"]
        : code === "HEAD2HEAD_SELF"
          ? ["That's you", "Open another player's profile to go head 2 head.", "/search", "Find players"]
          : code === "NOT_FOUND"
            ? ["We couldn't find that", "The player or the game doesn't exist.", "/home", "Go home"]
            : ["That didn't load", "Check your connection and try again.", `/u/${username}`, "See profile"];
  return (
    <div className="cant-message">
      <h2>{title}</h2>
      <p className="muted">{text}</p>
      <Link className="btn" href={href}>
        {label}
      </Link>
    </div>
  );
}
