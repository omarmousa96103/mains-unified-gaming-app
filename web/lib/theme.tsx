"use client";

// Look of the site, in two parts:
// - theme: dark / light / system  -> data-theme on <html>
// - skin:  default (Mains violet) / cobalt (PlayStation-style blue) / jade (Xbox-style green)
//          -> data-skin on <html>. The two non-default skins are Premium; each has dark and light.
// Both are saved in localStorage (so the page paints right away) and on the account (PATCH /me).

import { createContext, useCallback, useContext, useEffect, useState } from "react";

export type ThemeChoice = "system" | "dark" | "light";
export type Skin = "default" | "cobalt" | "jade";
const KEY = "mains-theme";
const SKIN_KEY = "mains-skin";

type Ctx = { theme: ThemeChoice; setTheme: (t: ThemeChoice) => void; skin: Skin; setSkin: (s: Skin) => void };
const ThemeContext = createContext<Ctx | null>(null);

function apply(theme: ThemeChoice) {
  const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}

function applySkin(skin: Skin) {
  document.documentElement.dataset.skin = skin;
}

function read<T extends string>(key: string, fallback: T): T {
  try {
    return (localStorage.getItem(key) as T) || fallback;
  } catch {
    return fallback;
  }
}

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [theme, setThemeState] = useState<ThemeChoice>("system");
  const [skin, setSkinState] = useState<Skin>("default");

  useEffect(() => {
    const saved = read<ThemeChoice>(KEY, "system");
    const savedSkin = read<Skin>(SKIN_KEY, "default");
    setThemeState(saved);
    setSkinState(savedSkin);
    apply(saved);
    applySkin(savedSkin);
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => apply(read<ThemeChoice>(KEY, "system"));
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const setTheme = useCallback((t: ThemeChoice) => {
    setThemeState(t);
    try {
      localStorage.setItem(KEY, t);
    } catch {}
    apply(t);
  }, []);

  const setSkin = useCallback((s: Skin) => {
    setSkinState(s);
    try {
      localStorage.setItem(SKIN_KEY, s);
    } catch {}
    applySkin(s);
  }, []);

  return <ThemeContext.Provider value={{ theme, setTheme, skin, setSkin }}>{children}</ThemeContext.Provider>;
}

export function useTheme() {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used inside <ThemeProvider>");
  return ctx;
}
