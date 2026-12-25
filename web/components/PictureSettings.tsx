"use client";

// Profile picture and banner. Pictures are resized by the server (512×512 avatar, 1500×500 banner).
// Premium players can use an animated GIF banner.

import { useState } from "react";
import { api, ApiError, uploadPicture, type Profile } from "@/lib/api";
import { useAuth } from "@/lib/auth";
import { useEffect } from "react";
import { Avatar } from "@/components/PostCard";

export default function PictureSettings() {
  const { me, refresh } = useAuth();
  const [profile, setProfile] = useState<Profile | null>(null);
  const [busy, setBusy] = useState<"avatar" | "banner" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (me) api<Profile>(`/users/${me.username}`).then(setProfile);
  }, [me]);
  if (!me) return null;

  async function change(which: "avatar" | "banner", file: File | null) {
    setBusy(which);
    setError(null);
    try {
      const upload_id = file ? (await uploadPicture(file, which)).id : null;
      await api(`/me/${which}`, { method: "PUT", body: { upload_id } });
      await refresh();
      setProfile(await api<Profile>(`/users/${me!.username}`));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "Couldn't save the picture");
    } finally {
      setBusy(null);
    }
  }

  const banner = profile?.banner_url;
  return (
    <div className="stack" style={{ gap: 10 }}>
      <div
        style={{
          height: 110,
          borderRadius: 12,
          background: banner ? `url(${banner}) center / cover` : "var(--accent)",
          opacity: banner ? 1 : 0.85,
        }}
        aria-hidden="true"
      />
      <div className="row" style={{ gap: 14, alignItems: "center" }}>
        <Avatar name={me.display_name} url={me.avatar_url} size={64} />
        <div className="row" style={{ gap: 8 }}>
          <label className="btn" style={{ cursor: "pointer" }}>
            {busy === "avatar" ? "Uploading…" : "Change picture"}
            <input type="file" accept="image/jpeg,image/png,image/webp" hidden disabled={!!busy} onChange={(e) => e.target.files?.[0] && change("avatar", e.target.files[0])} />
          </label>
          <label className="btn" style={{ cursor: "pointer" }}>
            {busy === "banner" ? "Uploading…" : "Change banner"}
            <input
              type="file"
              accept={me.is_premium ? "image/jpeg,image/png,image/webp,image/gif" : "image/jpeg,image/png,image/webp"}
              hidden
              disabled={!!busy}
              onChange={(e) => e.target.files?.[0] && change("banner", e.target.files[0])}
            />
          </label>
          {me.avatar_url && (
            <button type="button" className="link-btn" onClick={() => change("avatar", null)}>
              Remove picture
            </button>
          )}
          {banner && (
            <button type="button" className="link-btn" onClick={() => change("banner", null)}>
              Remove banner
            </button>
          )}
        </div>
      </div>
      <span className="muted small">
        {me.is_premium ? "Premium: animated GIF banners work too (up to 6 MB)." : "Animated GIF banners come with Premium."}
      </span>
      {error && <span className="error">{error}</span>}
    </div>
  );
}
