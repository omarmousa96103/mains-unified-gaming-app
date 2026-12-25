"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { useAuth } from "@/lib/auth";

// Landing page for visitors; signed-in players go straight to their home feed.
export default function Landing() {
  const { me, loading } = useAuth();
  const router = useRouter();

  useEffect(() => {
    if (!loading && me) router.replace(me.onboarding_completed ? "/home" : "/onboarding");
  }, [loading, me, router]);

  return (
    <div className="center-page">
      <div className="stack" style={{ maxWidth: 560, textAlign: "center", alignItems: "center" }}>
        <div className="brand" style={{ fontSize: 44, padding: 0 }}>
          mains<span>.</span>
        </div>
        <h1 style={{ fontSize: 40 }}>Who are your mains?</h1>
        <p className="muted" style={{ fontSize: 17, margin: 0 }}>
          Pick your Top 4 games, join their communities, link PlayStation, Xbox and Steam, and climb the monthly
          ladders.
        </p>
        <div className="row" style={{ justifyContent: "center" }}>
          <Link className="btn btn-primary" href="/signup">
            Create account
          </Link>
          <Link className="btn" href="/login">
            Log in
          </Link>
        </div>
        <p className="muted small">
          <Link href="/privacy">Privacy</Link> · <Link href="/terms">Terms</Link>
        </p>
      </div>
    </div>
  );
}
