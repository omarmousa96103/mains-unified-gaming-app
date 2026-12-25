"use client";

// The signed-in layout: side menu on the left, page on the right.
// Sends visitors who aren't signed in to /login.

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect } from "react";
import { useAuth } from "@/lib/auth";
import { useTheme } from "@/lib/theme";
import { UnreadProvider, useUnread } from "@/lib/unread";
import ConfirmEmailBanner from "@/components/ConfirmEmailBanner";
import { BellIcon, CommunitiesIcon, GearIcon, HomeIcon, MessagesIcon, ProfileIcon, SearchIcon } from "@/components/Icons";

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

function Shell({ children }: { children: React.ReactNode }) {
  const { me, logout } = useAuth();
  const { theme, setTheme, setSkin } = useTheme();
  const { unread } = useUnread();
  // The account decides the skin (so it follows you between devices, and resets if Premium ends).
  useEffect(() => {
    if (me) setSkin(me.skin);
  }, [me, setSkin]);
  const pathname = usePathname();
  const router = useRouter();
  if (!me) return null;

  const profileHref = `/u/${me.username}`;
  const links: { href: string; label: string; count?: number }[] = [
    { href: "/home", label: "Home" },
    { href: "/search", label: "Search" },
    { href: "/communities", label: "Communities" },
    { href: "/messages", label: "Messages", count: unread.messages },
    { href: "/notifications", label: "Notifications", count: unread.notifications },
    { href: profileHref, label: "Profile" },
    { href: "/settings", label: "Settings" },
    ...(me.moderates || me.is_admin ? [{ href: "/moderation", label: "Moderation" }] : []),
  ];
  // Phone: 5 tabs at the bottom.
  const tabs = [
    { href: "/home", label: "Home", icon: <HomeIcon /> },
    { href: "/search", label: "Search", icon: <SearchIcon />, also: ["/games"] },
    { href: "/communities", label: "Communities", icon: <CommunitiesIcon />, also: ["/g/", "/ladders/"] },
    { href: "/messages", label: "Messages", icon: <MessagesIcon />, count: unread.messages },
    { href: profileHref, label: "Profile", icon: <ProfileIcon /> },
  ];
  const isActive = (t: { href: string; also?: string[] }) =>
    pathname === t.href || (t.also ?? []).some((p) => pathname.startsWith(p));
  const nextTheme = theme === "light" ? "dark" : "light";
  const badge = (n?: number) =>
    n ? (
      <span className="badge" aria-label={`${n} unread`}>
        {n > 99 ? "99+" : n}
      </span>
    ) : null;

  return (
    <div className="shell">
      {/* Phone: slim top bar with notifications and settings */}
      <header className="topbar">
        <Link href="/home" className="brand">
          mains<span>.</span>
        </Link>
        <div className="row" style={{ gap: 4 }}>
          <Link href="/notifications" className="icon-btn" aria-label={`Notifications${unread.notifications ? `, ${unread.notifications} unread` : ""}`}>
            <BellIcon />
            {unread.notifications ? <span className="dot-badge">{unread.notifications > 9 ? "9+" : unread.notifications}</span> : null}
          </Link>
          <Link href="/settings" className="icon-btn" aria-label="Settings">
            <GearIcon />
          </Link>
        </div>
      </header>

      {/* Computer: side menu */}
      <nav className="nav" aria-label="Main">
        <Link href="/home" className="brand">
          mains<span>.</span>
        </Link>
        {links.map((l) => (
          <Link key={l.href} href={l.href} className={pathname === l.href ? "active" : undefined}>
            {l.label}
            {badge(l.count)}
          </Link>
        ))}
        <div className="nav-actions">
          <button className="btn" onClick={() => setTheme(nextTheme)}>
            {nextTheme === "light" ? "Light mode" : "Dark mode"}
          </button>
          <button
            className="btn"
            onClick={async () => {
              await logout();
              setSkin("default");
              router.replace("/login");
            }}
          >
            Log out
          </button>
        </div>
      </nav>

      <nav className="tabbar" aria-label="Main">
        {tabs.map((t) => (
          <Link key={t.href} href={t.href} className={isActive(t) ? "active" : undefined} aria-current={isActive(t) ? "page" : undefined}>
            <span className="tab-icon">
              {t.icon}
              {t.count ? <span className="dot-badge">{t.count > 9 ? "9+" : t.count}</span> : null}
            </span>
            <span className="tab-label">{t.label}</span>
          </Link>
        ))}
      </nav>
      <main className="main">
        <ConfirmEmailBanner />
        {children}
      </main>
    </div>
  );
}
