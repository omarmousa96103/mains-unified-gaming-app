"use client";

// Settings section: link Steam, PlayStation and Xbox; show or hide the gamertag; sync now; disconnect.

import { useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";
import Fold from "@/components/Fold";
import { api, API_URL, ApiError, platformName, timeAgo, type Link as LinkT, type LinkOptions } from "@/lib/api";
import { PsnLink, XboxLink } from "@/components/ConsoleLink";

const RESULT_TEXT: Record<string, { ok: boolean; text: string }> = {
  linked: { ok: true, text: "Steam linked. Your playtime will appear after the first sync." },
  cancelled: { ok: false, text: "Steam sign-in was cancelled." },
  failed: { ok: false, text: "Steam couldn't confirm the sign-in. Try again." },
  taken: { ok: false, text: "That Steam account is already linked to another Mains player." },
};

export default function LinkedAccounts() {
  const result = useSearchParams().get("steam");
  const [links, setLinks] = useState<LinkT[] | null>(null);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(result ? RESULT_TEXT[result] ?? null : null);

  const [options, setOptions] = useState<LinkOptions | null>(null);
  const load = () => api<{ links: LinkT[] }>("/me/links").then((r) => setLinks(r.links));
  useEffect(() => {
    load();
    api<LinkOptions>("/links/available").then(setOptions).catch(() => {});
  }, []);

  const steam = links?.find((l) => l.platform === "steam");

  async function toggleShow(l: LinkT) {
    await api(`/me/links/${l.id}`, { method: "PATCH", body: { show_publicly: !l.show_publicly } });
    load();
  }
  async function sync(l: LinkT) {
    setMessage(null);
    try {
      await api(`/me/links/${l.id}/sync`, { method: "POST" });
      setMessage({ ok: true, text: "Synced." });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof ApiError ? e.message : "Sync failed" });
    }
    load();
  }
  async function unlink(l: LinkT) {
    if (!confirm(`Disconnect ${platformName(l.platform)}? Its verified stats will be removed from your profile and the ladders.`)) return;
    await api(`/me/links/${l.id}`, { method: "DELETE" });
    load();
  }

  return (
    <Fold title="Linked accounts" open={!!result}>
      <p className="muted small" style={{ margin: 0 }}>
        Link your platforms to import playtime and trophies. Only linked stats count on the ladders.
      </p>
      {message && (
        <p className={message.ok ? "small" : "error"} role="status" style={{ margin: 0 }}>
          {message.text}
        </p>
      )}

      {links?.map((l) => (
        <div key={l.id} className="stack" style={{ gap: 8, borderTop: "1px solid var(--border)", paddingTop: 12 }}>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>
              <strong>{platformName(l.platform)}</strong>
              {l.gamertag && <span className="muted"> {l.gamertag}</span>}
            </span>
            <span className="muted small">{l.last_synced_at ? `Synced ${timeAgo(l.last_synced_at)}` : "Not synced yet"}</span>
          </div>
          {l.last_sync_error && <span className="error small">{l.last_sync_error}</span>}
          {l.relink_soon && (
            <span className="small" style={{ color: "var(--bad)" }}>
              Your PlayStation link expires soon (Sony limits it to about 2 months). Disconnect and sign in again to keep syncing.
            </span>
          )}
          <label className="row small" style={{ gap: 8, fontWeight: 400, cursor: "pointer" }}>
            <input type="checkbox" checked={l.show_publicly} onChange={() => toggleShow(l)} />
            Show my {platformName(l.platform)} name on my profile
          </label>
          <div className="row" style={{ gap: 8 }}>
            <button type="button" className="btn" style={{ minHeight: 36, fontSize: 13 }} onClick={() => sync(l)}>
              Sync now
            </button>
            <button type="button" className="btn" style={{ minHeight: 36, fontSize: 13 }} onClick={() => unlink(l)}>
              Disconnect
            </button>
          </div>
        </div>
      ))}

      {links && !steam && (
        <div className="row" style={{ justifyContent: "space-between", borderTop: "1px solid var(--border)", paddingTop: 12 }}>
          <span>
            <strong>PC (Steam)</strong>
            <span className="muted small"> set your Steam profile and Game details to Public</span>
          </span>
          {/* A full-page visit, so Steam's own sign-in page opens. Mains never sees your Steam password. */}
          <a className="btn btn-primary" href={`${API_URL}/links/steam/start`}>
            Sign in through Steam
          </a>
        </div>
      )}
      {links && options && !links.some((l) => l.platform === "psn") && <PsnLink options={options} onLinked={load} />}
      {links && options && !links.some((l) => l.platform === "xbox") && <XboxLink options={options} onLinked={load} />}
    </Fold>
  );
}
