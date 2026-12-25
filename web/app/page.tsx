"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { Poster } from "@/components/GameTile";
import { Mark } from "@/components/Icons";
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
      <div className="landing">
        <div className="brand">
          <Mark />
          mains
        </div>
        <div className="posters">
          {[
            ["Elden Ring", "elden-ring"],
            ["Red Dead Redemption 2", "red-dead-redemption-2"],
            ["Fortnite", "fortnite"],
            ["Grand Theft Auto VI", "grand-theft-auto-vi"],
          ].map(([title, slug]) => (
            <Poster key={slug} title={title} slug={slug} />
          ))}
        </div>
        <h1>Four games say a lot about you.</h1>
        <p className="muted">
          Pick your mains, log what you finish, and see who has really put in the hours. PlayStation, Xbox and PC.
        </p>
        <div className="row">
          <Link className="btn btn-primary" href="/signup">
            Create account
          </Link>
          <Link className="btn" href="/login">
            Log in
          </Link>
        </div>
        <p className="muted small">
          <Link href="/privacy">Privacy</Link> and <Link href="/terms">terms</Link>
        </p>
      </div>
    </div>
  );
}
