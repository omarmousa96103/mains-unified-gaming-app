"use client";

// The signed-in layout: side menu on the left, page on the right.
// Sends visitors who aren't signed in to /login.

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect } from "react";
import { useAuth } from "@/lib/auth";
import { useTheme } from "@/lib/theme";
import { UnreadProvider, useUnread } from "@/lib/unread";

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

  const links: { href: string; label: string; count?: number }[] = [
    { href: "/home", label: "Home" },
    { href: "/games", label: "Games" },
    { href: "/messages", label: "Messages", count: unread.messages },
    { href: "/notifications", label: "Notifications", count: unread.notifications },
    { href: `/u/${me.username}`, label: "Profile" },
    { href: "/onboarding", label: "Edit Top 4" },
    { href: "/settings", label: "Settings" },
    ...(me.moderates || me.is_admin ? [{ href: "/moderation", label: "Moderation" }] : []),
  ];
  const nextTheme = theme === "light" ? "dark" : "light";

  return (
    <div className="shell">
      <nav className="nav" aria-label="Main">
        <Link href="/home" className="brand">
          mains<span>.</span>
        </Link>
        {links.map((l) => (
          <Link key={l.href} href={l.href} className={pathname === l.href ? "active" : undefined}>
            {l.label}
            {l.count ? (
              <span className="badge" aria-label={`${l.count} unread`}>
                {l.count > 99 ? "99+" : l.count}
              </span>
            ) : null}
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
      <main className="main">{children}</main>
    </div>
  );
}
