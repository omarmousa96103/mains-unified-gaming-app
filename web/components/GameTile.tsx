// A game "cover" tile. Until we pull real cover art from the game catalog,
// each game gets a steady colour picked from its slug.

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

export default function GameTile({ title, slug, label }: { title: string; slug: string; label?: string }) {
  return (
    <div className="tile" style={{ background: gameColor(slug) }}>
      <span style={{ fontSize: 13 }}>{label}</span>
      <span style={{ fontSize: 20, lineHeight: 1.15 }}>{title}</span>
    </div>
  );
}
