"use client";

// What Premium gives you. Nothing is on sale during the beta, and the page says so.

import Link from "next/link";
import AppShell from "@/components/AppShell";
import { Poster } from "@/components/GameTile";
import { useAuth } from "@/lib/auth";

export default function PremiumPage() {
  return (
    <AppShell>
      <Premium />
    </AppShell>
  );
}

function Look({ skin, name, line }: { skin: string; name: string; line: string }) {
  return (
    <div data-skin={skin} style={{ background: "var(--bg)", border: "1px solid var(--border)", borderRadius: 6, padding: 12, flex: "1 1 150px" }}>
      <div className="row nowrap" style={{ gap: 8 }}>
        <span className="chip chip-accent">Premium</span>
        <strong>{name}</strong>
      </div>
      <p className="muted small" style={{ marginTop: 6 }}>{line}</p>
    </div>
  );
}

function Premium() {
  const { me } = useAuth();
  if (!me) return null;
  return (
    <div className="narrow">
      <h1>Premium</h1>
      <p className="muted" style={{ marginTop: 4 }}>
        It changes how your profile looks. It never affects ladders, chat or who sees you.
      </p>
      <p className="note" style={{ margin: "14px 0" }}>
        {me.is_premium
          ? me.moderates || me.is_admin
            ? "You have Premium because you help run Mains."
            : "You have Premium. Thanks for testing."
          : "Mains is in beta, so nothing is on sale yet. We give Premium to testers, and community moderators always get it free."}
      </p>

      <section className="section">
        <div className="head">
          <h2>Your own posters</h2>
          {me.is_premium && <Link href={`/u/${me.username}`}>Change yours</Link>}
        </div>
        <div className="row nowrap" style={{ gap: 14, alignItems: "center" }}>
          <span style={{ width: 84, flex: "none" }}>
            <Poster title="Your art here" slug="your-art-9" />
          </span>
          <p>Swap the cover of any game in your Top 4 for a picture you like.</p>
        </div>
      </section>
      <section className="section">
        <div className="head">
          <h2>Two more skins</h2>
          {me.is_premium && <Link href="/settings">Pick one</Link>}
        </div>
        <div className="row" style={{ alignItems: "stretch" }}>
          <Look skin="cobalt" name="Cobalt" line="PlayStation blue, dark or light" />
          <Look skin="jade" name="Jade" line="Xbox green, dark or light" />
        </div>
        <p className="muted small" style={{ marginTop: 8 }}>Everyone who opens your profile sees it in your skin.</p>
      </section>
      <section className="section">
        <h2>A moving banner</h2>
        <p style={{ marginTop: 6 }}>Use an animated GIF at the top of your profile. Still pictures are free for everyone.</p>
      </section>
      <section className="section">
        <h2>Price</h2>
        <p style={{ marginTop: 6 }}>
          Planned at <strong>$3 a month</strong> or <strong>$30 a year</strong> once the beta is over.
        </p>
      </section>
    </div>
  );
}
