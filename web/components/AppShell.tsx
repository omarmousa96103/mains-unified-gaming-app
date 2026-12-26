"use client";

// The signed-in layout: one top bar, plus a bottom bar with the five main places on phones.
// Sends visitors who aren't signed in to /login.

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useLayoutEffect, useState } from "react";
import { pageArrived } from "@/lib/motion";
import { useAuth } from "@/lib/auth";
import { useTheme } from "@/lib/theme";
import { UnreadProvider, useUnread } from "@/lib/unread";
import { Avatar } from "@/components/PostCard";
import ConfirmEmailBanner from "@/components/ConfirmEmailBanner";
import { BellIcon, CommunitiesIcon, GearIcon, HomeIcon, Mark, MessagesIcon, SearchIcon } from "@/components/Icons";

export default function AppShell({ children }: { children: React.ReactNode }) {
  const { me, loading } = useAuth();
  const router = useRouter();

  useEffect(() => {
    if (!loading && !me) router.replace("/login");
  }, [loading, me, router]);

  if (loading || !me) {
    return (
      <div className="center-page muted" aria-live="polite">
        Loading…
      </div>
    );
  }

  return (
    <UnreadProvider>
      <Shell>{children}</Shell>
    </UnreadProvider>
  );
}

const SHOWS_GAMES = ["/home", "/search", "/games", "/communities", "/g/", "/ladders/", "/u/", "/list/", "/onboarding"];

function Shell({ children }: { children: React.ReactNode }) {
  const { me } = useAuth();
  const { setSkin } = useTheme();
  const { unread } = useUnread();
  // The account decides the skin (so it follows you between devices, and resets if Premium ends).
  useEffect(() => {
    if (me) setSkin(me.skin);
  }, [me, setSkin]);
  const pathname = usePathname();
  useLayoutEffect(pageArrived, [pathname]);
  // Pages fade in, except when a poster is already growing into this one. Decided once, on arrival.
  const [fades] = useState(() => !document.documentElement.classList.contains("morphing"));
  if (!me) return null;

  // The same five places on every screen size: top bar on computers, bottom bar on phones.
  const tabs = [
    { href: "/home", label: "Home", icon: <HomeIcon /> },
    { href: "/search", label: "Search", icon: <SearchIcon />, also: ["/games"] },
    { href: "/communities", label: "Communities", icon: <CommunitiesIcon />, also: ["/g/", "/ladders/"] },
    { href: "/messages", label: "Messages", icon: <MessagesIcon />, count: unread.messages },
    { href: `/u/${me.username}`, label: "Profile", icon: <Avatar name={me.display_name} url={me.avatar_url} size={26} /> },
  ];
  const isActive = (t: { href: string; also?: string[] }) => pathname === t.href || (t.also ?? []).some((p) => pathname.startsWith(p));
  const n = (count: number) => (count > 9 ? "9+" : count);

  return (
    <>
      <header className="topbar">
        <div className="in">
          <Link href="/home" className="brand">
            <Mark />
            mains
          </Link>
          <nav className="links" aria-label="Main">
            {tabs.map((t) => (
              <Link key={t.href} href={t.href} className={isActive(t) ? "active" : undefined} aria-current={isActive(t) ? "page" : undefined}>
                {t.label}
                {t.count ? <span className="count">{n(t.count)}</span> : null}
              </Link>
            ))}
          </nav>
          <div className="row nowrap" style={{ gap: 0 }}>
            <Link href="/notifications" className="icon-btn" aria-label={`Notifications${unread.notifications ? `, ${unread.notifications} unread` : ""}`}>
              <BellIcon />
              {unread.notifications ? <span className="dot-badge">{n(unread.notifications)}</span> : null}
            </Link>
            <Link href="/settings" className="icon-btn" aria-label="Settings">
              <GearIcon />
            </Link>
          </div>
        </div>
      </header>

      <main className={fades ? "main fades" : "main"}>
        <ConfirmEmailBanner />
        {children}
        {/* RAWG's terms: a link on every page that shows their game info or pictures. */}
        {SHOWS_GAMES.some((p) => pathname.startsWith(p)) && (
          <p className="credit">
            Game info and pictures from{" "}
            <a href="https://rawg.io" target="_blank" rel="noreferrer">
              RAWG
            </a>
          </p>
        )}
      </main>

      <nav className="tabbar" aria-label="Main">
        {tabs.map((t) => (
          <Link key={t.href} href={t.href} className={isActive(t) ? "active" : undefined} aria-label={t.label} aria-current={isActive(t) ? "page" : undefined}>
            {t.icon}
            {t.count ? <span className="dot-badge">{n(t.count)}</span> : null}
          </Link>
        ))}
      </nav>
    </>
  );
}
