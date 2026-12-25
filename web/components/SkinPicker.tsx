"use client";

// Premium skins: the Mains look (free), PlayStation-style blue and Xbox-style green.
// Each skin follows the dark/light choice. Picking one applies it at once and saves it.

import { useState } from "react";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import { useTheme, type Skin } from "@/lib/theme";

// [dark background, dark accent, light background, light accent]
const SKINS: { id: Skin; name: string; hint: string; colors: [string, string, string, string] }[] = [
  { id: "default", name: "Mains", hint: "Yellow", colors: ["#1d1b19", "#ffc636", "#ffffff", "#ffc636"] },
  { id: "cobalt", name: "Cobalt", hint: "PlayStation blue", colors: ["#0b1428", "#4a94ff", "#ffffff", "#0062d1"] },
  { id: "jade", name: "Jade", hint: "Xbox green", colors: ["#121a13", "#5ecb52", "#ffffff", "#107c10"] },
];

export default function SkinPicker() {
  const { me, refresh } = useAuth();
  const { skin, setSkin } = useTheme();
  const [error, setError] = useState<string | null>(null);
  const premium = !!me?.is_premium;

  async function pick(next: Skin) {
    if (next === skin) return;
    const before = skin;
    setError(null);
    setSkin(next);
    try {
      await api("/me", { method: "PATCH", body: { skin: next } });
      refresh();
    } catch (e) {
      setSkin(before);
      setError(e instanceof ApiError ? e.message : "Couldn't change the skin");
    }
  }

  return (
    <div className="stack" style={{ gap: 10 }}>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <span className="field">Skin</span>
        {!premium && <span className="chip">Premium</span>}
      </div>
      <div className="skins" role="radiogroup" aria-label="Skin">
        {SKINS.map((s) => {
          const locked = !premium && s.id !== "default";
          return (
            <button
              key={s.id}
              type="button"
              role="radio"
              aria-checked={skin === s.id}
              className="skin-option"
              disabled={locked}
              onClick={() => pick(s.id)}
            >
              <span className="skin-preview" aria-hidden="true">
                <span style={{ background: s.colors[0] }}>
                  <i style={{ background: s.colors[1], width: "60%" }} />
                </span>
                <span style={{ background: s.colors[2], borderLeft: "1px solid var(--border)" }}>
                  <i style={{ background: s.colors[3], width: "60%" }} />
                </span>
              </span>
              <span className="stack" style={{ gap: 0 }}>
                <strong>{s.name}</strong>
                <span className="muted small">{s.hint}</span>
              </span>
            </button>
          );
        })}
      </div>
      <p className="muted small" style={{ margin: 0 }}>
        {premium
          ? "Your skin also shows on your profile, so visitors see it too."
          : "Premium unlocks the Cobalt and Jade skins, each in dark and light. Your skin also shows on your profile."}
      </p>
      {error && (
        <p className="error" role="alert" style={{ margin: 0 }}>
          {error}
        </p>
      )}
    </div>
  );
}
