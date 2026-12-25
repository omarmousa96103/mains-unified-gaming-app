"use client";

// Confirms the email from the link in the welcome email (/verify?token=...).

import Link from "next/link";
import { Mark } from "@/components/Icons";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";

function Verify() {
  const token = useSearchParams().get("token") ?? "";
  const { me, refresh } = useAuth();
  const [state, setState] = useState<"working" | "done" | "failed">("working");
  const [message, setMessage] = useState("");
  const ran = useRef(false);

  useEffect(() => {
    if (ran.current) return; // links work once, so don't send it twice
    ran.current = true;
    api("/auth/verify-email", { method: "POST", body: { token } })
      .then(() => {
        setState("done");
        refresh();
      })
      .catch((e) => {
        setState("failed");
        setMessage(e instanceof ApiError ? e.message : "Something went wrong");
      });
  }, [token, refresh]);

  return (
    <div className="center-page">
      <div className="card stack auth-card">
        <div className="brand">
          <Mark />
          mains
        </div>
        {state === "working" && <p className="muted">Confirming your email…</p>}
        {state === "done" && (
          <>
            <h1 style={{ fontSize: 24 }}>Email confirmed</h1>
            <p style={{ margin: 0 }}>Thanks! You can now reset your password by email if you ever forget it.</p>
            <Link className="btn btn-primary" href={me ? "/home" : "/login"}>{me ? "Go to Mains" : "Log in"}</Link>
          </>
        )}
        {state === "failed" && (
          <>
            <h1 style={{ fontSize: 24 }}>That link didn&apos;t work</h1>
            <p className="error" style={{ margin: 0 }}>{message}</p>
            <Link className="btn" href={me ? "/settings" : "/login"}>{me ? "Send a new link from Settings" : "Log in"}</Link>
          </>
        )}
      </div>
    </div>
  );
}

export default function VerifyPage() {
  return (
    <Suspense>
      <Verify />
    </Suspense>
  );
}
