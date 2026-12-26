"use client";

// Shown instead of a conversation when the other player's settings don't let you write to them.
// Keep the wording general: it must never hint that you were blocked or that someone is under 18.

import Link from "next/link";
import { useEffect, useState } from "react";
import { Avatar } from "@/components/PostCard";
import { api } from "@/lib/api";

type Who = { display_name: string; avatar_url: string | null; is_following: boolean; follows_you: boolean };

export default function CantMessage({ username, onRetry }: { username: string; onRetry: () => void }) {
  // undefined = still loading, null = this profile can't be opened
  const [who, setWho] = useState<Who | null | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    setWho(undefined);
    api<Who>(`/users/${username}`)
      .then((p) => alive && setWho(p))
      .catch(() => alive && setWho(null));
    return () => {
      alive = false;
    };
  }, [username]);

  if (who === undefined) return <p className="muted">Loading…</p>;

  async function follow() {
    if (!who) return;
    setBusy(true);
    setFailed(false);
    try {
      await api(`/users/${username}/follow`, { method: "POST" });
      setWho({ ...who, is_following: true });
      // They already follow you, so now you're friends: try to open the conversation again.
      if (who.follows_you) onRetry();
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  const name = who?.display_name ?? `@${username}`;
  const followBack = !!who && who.follows_you && !who.is_following;
  const waiting = !!who && !who.follows_you;

  return (
    <div className="cant-message">
      {who && <Avatar name={who.display_name} url={who.avatar_url} size={64} />}
      <h2>You can&apos;t message {name} yet</h2>
      <p className="muted">
        {followBack
          ? `${name} only gets messages from friends. Follow back to start chatting.`
          : waiting
            ? `You can only message people who follow you. If ${name} follows you, you can chat here.`
            : "This player isn't getting messages from you right now."}
      </p>
      {failed && (
        <p className="error" role="alert">
          Couldn&apos;t follow. Try again.
        </p>
      )}
      <div className="row" style={{ justifyContent: "center" }}>
        {who && !who.is_following && (
          <button className="btn btn-primary" onClick={follow} disabled={busy}>
            {followBack ? "Follow back" : `Follow ${name}`}
          </button>
        )}
        {who && (
          <Link className="btn" href={`/u/${username}`}>
            See profile
          </Link>
        )}
      </div>
      <Link href="/messages" className="inline-link small">
        Back to messages
      </Link>
    </div>
  );
}
