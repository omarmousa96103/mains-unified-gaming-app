"use client";

// Pick your roles. Every tap saves right away. The list comes from the API, so it lives in one place.

import { useEffect, useState } from "react";
import { api, ApiError, type MyRoles } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function RolePicker({ onSaved }: { onSaved?: () => void }) {
  const { me } = useAuth();
  const [data, setData] = useState<MyRoles | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api<MyRoles>("/me/roles")
      .then((d) => {
        setData(d);
        setPicked(d.picked.map((r) => r.id));
      })
      .catch(() => setError("Couldn't load the roles"));
  }, []);

  async function toggle(id: string, group: MyRoles["groups"][number]) {
    const ids = group.options.map((o) => o.id);
    let next = picked.filter((x) => x !== id);
    if (next.length === picked.length) {
      // In a pick-one group, a new choice replaces the old one.
      if (group.max === 1) next = next.filter((x) => !ids.includes(x));
      next = [...next, id];
    }
    const before = picked;
    setPicked(next);
    setError(null);
    try {
      await api("/me/roles", { method: "PUT", body: { roles: next } });
      onSaved?.();
    } catch (e) {
      setPicked(before);
      setError(e instanceof ApiError ? e.message : "Couldn't save");
    }
  }

  if (!data) return <p className="muted small">{error ?? "Loading…"}</p>;
  return (
    <div className="stack">
      <p className="muted small">Everyone who opens your profile sees these.</p>
      {data.groups.map((g) => {
        const count = g.options.filter((o) => picked.includes(o.id)).length;
        return (
          <fieldset key={g.id} className="role-group">
            <legend>
              {g.title} {g.max > 1 && g.max < g.options.length && <span className="muted">(up to {g.max})</span>}
            </legend>
            <div className="row" style={{ gap: 7 }}>
              {g.options.map((o) => {
                const on = picked.includes(o.id);
                return (
                  <button key={o.id} type="button" className="role pickable" aria-pressed={on} disabled={!on && g.max > 1 && count >= g.max} onClick={() => toggle(o.id, g)}>
                    {o.label}
                  </button>
                );
              })}
            </div>
          </fieldset>
        );
      })}
      {me?.is_minor && <p className="muted small">Other players are never told that you&apos;re under 18.</p>}
      {error && <p className="error" role="alert">{error}</p>}
    </div>
  );
}
