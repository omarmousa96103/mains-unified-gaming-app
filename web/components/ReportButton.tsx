"use client";

// "Report" link that opens a short form. Reports go to the community's moderators (and the admin).

import { useState } from "react";
import Dialog from "@/components/Dialog";
import { api, ApiError } from "@/lib/api";
import { useAuth } from "@/lib/auth";

const REASONS: [string, string][] = [
  ["spam", "Spam or scams"],
  ["harassment", "Harassment or bullying"],
  ["hate", "Hate speech"],
  ["sexual", "Sexual content"],
  ["violence", "Violence or threats"],
  ["cheating", "Cheating or boosting"],
  ["impersonation", "Pretending to be someone else"],
  ["underage", "Under 13"],
  ["other", "Something else"],
];

export default function ReportButton({
  targetType,
  targetId,
  username,
  label = "Report",
  className = "link-btn",
}: {
  targetType: "post" | "comment" | "chat_message" | "user" | "review" | "list";
  targetId?: string;
  username?: string;
  label?: string;
  className?: string;
}) {
  const { me } = useAuth();
  const [open, setOpen] = useState(false);
  const [reason, setReason] = useState("");
  const [details, setDetails] = useState("");
  const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
  const [error, setError] = useState<string | null>(null);
  if (!me) return null;

  async function send(e: React.FormEvent) {
    e.preventDefault();
    if (!reason) return;
    setState("sending");
    setError(null);
    try {
      await api("/reports", {
        method: "POST",
        body: { target_type: targetType, target_id: targetId, username, reason, details: details || undefined },
      });
      setState("sent");
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "Couldn't send the report");
      setState("idle");
    }
  }

  const what = { post: "post", comment: "comment", chat_message: "message", user: "player", review: "review", list: "list" }[targetType];

  return (
    <>
      <button type="button" className={className} onClick={() => setOpen(true)}>
        {label}
      </button>
      <Dialog
        open={open}
        title={`Report this ${what}`}
        onClose={() => {
          setOpen(false);
          if (state === "sent") {
            setState("idle");
            setReason("");
            setDetails("");
          }
        }}
      >
        {state === "sent" ? (
          <p style={{ margin: 0 }}>Thanks. The moderators will take a look. The player won&apos;t know who reported them.</p>
        ) : (
          <form className="stack" onSubmit={send} style={{ gap: 12 }}>
            <fieldset className="stack" style={{ border: 0, padding: 0, margin: 0, gap: 6 }}>
              <legend className="small muted" style={{ marginBottom: 6 }}>
                What&apos;s wrong?
              </legend>
              {REASONS.map(([id, text]) => (
                <label key={id} className="row" style={{ gap: 8, flexWrap: "nowrap" }}>
                  <input type="radio" name="reason" value={id} checked={reason === id} onChange={() => setReason(id)} />
                  {text}
                </label>
              ))}
            </fieldset>
            <label className="field">
              More details (optional)
              <textarea className="input" maxLength={1000} value={details} onChange={(e) => setDetails(e.target.value)} />
            </label>
            {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
            <button className="btn btn-primary" disabled={!reason || state === "sending"}>
              Send report
            </button>
          </form>
        )}
      </Dialog>
    </>
  );
}
