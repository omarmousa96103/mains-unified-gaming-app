// A game cover tile. Uses the real cover art from the catalog when we have it,
// otherwise a steady colour picked from the game's slug.

import Link from "next/link";

const COLORS = ["#5A4A1E", "#7A1E1E", "#2A3E8A", "#8A2A6E", "#8A2A35", "#1E5A6E", "#1E6E3E", "#4A2A6E", "#3E4A5A", "#3E6E2A"];

export function gameColor(slug: string) {
  let h = 0;
  for (const ch of slug) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return COLORS[h % COLORS.length];
}

export function shortTitle(title: string) {
  const words = title.replace(/[^A-Za-z0-9 ]/g, "").split(/\s+/).filter(Boolean);
  if (words.length === 1) return words[0].slice(0, 3).toUpperCase();
  return words.map((w) => (/^\d+$/.test(w) ? w : w[0])).join("").slice(0, 4).toUpperCase();
}

/** Small square-ish cover used in lists. */
export function Cover({ title, slug, url, size = 48 }: { title: string; slug: string; url?: string | null; size?: number }) {
  const style = { width: size, height: Math.round(size * 1.33), borderRadius: 8, flex: "none" as const };
  if (url) {
    // eslint-disable-next-line @next/next/no-img-element
    return <img src={url} alt="" style={{ ...style, objectFit: "cover", background: "var(--surface-2)" }} />;
  }
  return (
    <span
      aria-hidden="true"
      style={{
        ...style, background: gameColor(slug), color: "#fff", display: "flex", alignItems: "center",
        justifyContent: "center", fontFamily: "Space Grotesk", fontWeight: 700, fontSize: Math.max(11, size / 3.7),
      }}
    >
      {shortTitle(title)}
    </span>
  );
}

export default function GameTile({
  title, slug, label, coverUrl, href, poster,
}: { title: string; slug: string; label?: string; coverUrl?: string | null; href?: string; poster?: boolean }) {
  // A Premium custom poster is the player's own artwork: show it without the title overlay.
  if (poster && coverUrl) {
    const img = (
      // eslint-disable-next-line @next/next/no-img-element
      <img className="tile" src={coverUrl} alt={`${title} (custom poster)`} style={{ objectFit: "cover", padding: 0, width: "100%" }} />
    );
    return href ? <Link href={href} aria-label={title}>{img}</Link> : img;
  }
  const tile = (
    <div
      className="tile"
      style={{
        background: coverUrl ? `linear-gradient(transparent 45%, rgba(0,0,0,.75)), url(${coverUrl}) center / cover` : gameColor(slug),
      }}
    >
      <span style={{ fontSize: 13 }}>{label}</span>
      <span style={{ fontSize: "clamp(14px, 1.6vw, 20px)", lineHeight: 1.15, overflowWrap: "anywhere", hyphens: "auto" }}>{title}</span>
    </div>
  );
  return href ? (
    <Link href={href} style={{ textDecoration: "none" }} aria-label={title}>
      {tile}
    </Link>
  ) : (
    tile
  );
}
