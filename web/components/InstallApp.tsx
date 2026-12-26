"use client";

// Settings > Install Mains: puts the site on the home screen, where it opens full screen like an app.
// Chrome and Edge can do it from a button (they hand us an event, caught early in app/layout.tsx).
// Safari can't, so there we explain the two taps.

import { useEffect, useState } from "react";
import Fold from "@/components/Fold";

type InstallEvent = Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: "accepted" | "dismissed" }> };
declare global {
  interface Window {
    mainsInstall?: InstallEvent;
  }
}

export default function InstallApp() {
  const [state, setState] = useState<"unknown" | "installed" | "button" | "iphone" | "menu">("unknown");

  useEffect(() => {
    const look = () => {
      const nav = navigator as Navigator & { standalone?: boolean };
      const apple = /iPhone|iPad/.test(nav.userAgent) || (nav.userAgent.includes("Macintosh") && nav.maxTouchPoints > 1);
      if (window.matchMedia("(display-mode: standalone)").matches || nav.standalone) setState("installed");
      else if (window.mainsInstall) setState("button");
      else setState(apple ? "iphone" : "menu");
    };
    const installed = () => setState("installed");
    look();
    window.addEventListener("mains-install", look);
    window.addEventListener("appinstalled", installed);
    return () => {
      window.removeEventListener("mains-install", look);
      window.removeEventListener("appinstalled", installed);
    };
  }, []);

  async function install() {
    const e = window.mainsInstall;
    if (!e) return;
    await e.prompt();
    const { outcome } = await e.userChoice;
    window.mainsInstall = undefined; // a browser only lets us ask once per event
    setState(outcome === "accepted" ? "installed" : "menu");
  }

  if (state === "unknown" || state === "installed") return null;
  return (
    <Fold title="Install Mains">
      <p className="muted" style={{ margin: 0 }}>
        Puts Mains on your home screen. It opens full screen, like an app, and needs no store.
      </p>
      {state === "button" && (
        <button type="button" className="btn btn-primary" style={{ alignSelf: "flex-start" }} onClick={install}>
          Install
        </button>
      )}
      {state === "iphone" && (
        <p style={{ margin: 0 }}>
          In Safari, tap <strong>Share</strong>, then <strong>Add to Home Screen</strong>.
        </p>
      )}
      {state === "menu" && (
        <p style={{ margin: 0 }}>
          Open your browser&apos;s menu and choose <strong>Install</strong> or <strong>Add to Home screen</strong>. If it isn&apos;t there, open Mains in Chrome or Edge.
        </p>
      )}
    </Fold>
  );
}
