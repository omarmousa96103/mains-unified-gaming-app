"use client";

// Gentle reminder until the email is confirmed (needed to reset a forgotten password).

import { useState } from "react";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";

export default function ConfirmEmailBanner() {
  const { me } = useAuth();
  const [hidden, setHidden] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  if (!me || me.email_verified || hidden) return null;
  return (
    <div className="card row small" role="status" style={{ justifyContent: "space-between", borderColor: "var(--accent)", padding: "10px 14px", marginBottom: 16 }}>
      <span>
        Confirm your email (<strong>{me.email}</strong>) so you can recover your account. {note && <span className="muted">{note}</span>}
      </span>
      <span className="row" style={{ gap: 10 }}>
        <button
          className="link-btn"
          style={{ fontSize: 13 }}
          onClick={async () => {
            try {
              await api("/auth/resend-verification", { method: "POST" });
              setNote("Sent! Check your inbox.");
            } catch (e) {
              setNote(e instanceof ApiError ? e.message : "Couldn't send it");
            }
          }}
        >
          Send the link again
        </button>
        <button className="link-btn" style={{ fontSize: 13 }} onClick={() => setHidden(true)} aria-label="Hide for now">
          Later
        </button>
      </span>
    </div>
  );
}
