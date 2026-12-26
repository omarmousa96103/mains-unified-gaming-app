"use client";

// Game posters. Real cover art when we have it; otherwise a simple poster drawn from the
// game's name: flat shapes picked by its slug, with the title set large.

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { growPoster, rememberGame } from "@/lib/motion";

// [background, shape, second shape, title]
const INKS: [string, string, string, string][] = [
  ["#C8452F", "#F2B33D", "#7E2418", "#FFF6E5"],
  ["#1F5C63", "#EFC35A", "#123A40", "#FFF6E5"],
  ["#E3A72F", "#B23A26", "#F6D27A", "#2A1A0C"],
  ["#2E4A7D", "#F08A4B", "#1B2E52", "#FFF6E5"],
  ["#D9CDB4", "#2F6B5B", "#C2502F", "#22201C"],
  ["#3F6B3A", "#E8D27A", "#274724", "#FFF6E5"],
  ["#2B2A2D", "#D8412F", "#4A484D", "#FFF6E5"],
  ["#B9D3D0", "#D3563A", "#4C7F86", "#1C2A2C"],
];

function hash(s: string) {
  let h = 2166136261;
  for (const ch of s) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0;
  return h;
}

function Art({ slug }: { slug: string }) {
  const h = hash(slug);
  const [bg, a, b] = INKS[h % INKS.length];
  const kind = (h >>> 5) % 6;
  const n = (h >>> 9) % 5;
  return (
    <svg viewBox="0 0 100 140" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <rect width="100" height="140" fill={bg} />
      {kind === 0 && (<><circle cx={35 + n * 8} cy="48" r="30" fill={a} /><path d="M0 78 L30 60 L58 80 L82 64 L100 76 V140 H0Z" fill={b} /></>)}
      {kind === 1 && [0, 1, 2, 3, 4].map((i) => <rect key={i} x={-30 + i * 34} y="-30" width="15" height="150" fill={i % 2 ? a : b} transform="rotate(28 50 70)" />)}
      {kind === 1 && <rect y="84" width="100" height="56" fill={bg} />}
      {kind === 2 && (<><circle cx="50" cy="42" r="34" fill={b} /><circle cx="50" cy="42" r="23" fill={bg} /><circle cx="50" cy="42" r="13" fill={a} /></>)}
      {kind === 3 && (<><path d="M50 8 L92 80 H8Z" fill={b} /><path d="M50 32 L78 80 H22Z" fill={a} /></>)}
      {kind === 4 && [0, 1, 2].flatMap((y) => [0, 1, 2, 3].map((x) => ((h >>> (y * 4 + x)) & 1 ? <rect key={`${x}${y}`} x={x * 25} y={y * 22} width="25" height="22" fill={(x + y) % 2 ? a : b} /> : null)))}
      {kind === 5 && (<><path d="M0 0 H100 L0 100Z" fill={b} /><circle cx={64 - n * 3} cy="42" r="21" fill={a} /></>)}
    </svg>
  );
}

// RAWG has wide screenshots, not box art: they're cropped to a poster and the title goes on top.
const isScreenshot = (url: string) => url.startsWith("https://media.rawg.io/");
// Their full pictures are huge, so ask for a small copy first.
const small = (url: string) => url.replace(/\/media\/(games|screenshots)\//, "/media/crop/600/400/$1/");

function Screenshot({ url, alt }: { url: string; alt: string }) {
  const [full, setFull] = useState(false);
  // eslint-disable-next-line @next/next/no-img-element
  return <img src={full ? url : small(url)} alt={alt} loading="lazy" onError={() => setFull(true)} />;
}

/** Sizes a title so its longest word always fits the poster. */
function titleSize(title: string) {
  const longest = Math.max(...title.split(/[\s-]+/).map((w) => w.length), 4);
  return `${Math.min(title.length > 28 ? 17 : 23, 84 / (longest * 0.47))}cqw`;
}

export function Poster({ title, slug, url, bare }: { title: string; slug: string; url?: string | null; bare?: boolean }) {
  if (url && isScreenshot(url)) {
    return (
      <span className="poster">
        {/* The key starts over with the small copy when the game changes. */}
        <Screenshot key={url} url={url} alt={bare ? "" : title} />
        {!bare && (
          <span className="t shot" aria-hidden="true" style={{ fontSize: titleSize(title) }}>
            {title}
          </span>
        )}
      </span>
    );
  }
  if (url) {
    return (
      <span className="poster">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={url} alt={bare ? "" : title} loading="lazy" />
      </span>
    );
  }
  return (
    <span className="poster">
      <Art slug={slug} />
      {!bare && (
        <span className="t" style={{ color: INKS[hash(slug) % INKS.length][3], fontSize: titleSize(title) }}>
          {title}
        </span>
      )}
    </span>
  );
}

/** Small poster for lists (the title is written next to it, so it isn't repeated on the art). */
export function Cover({ title, slug, url, size = 40 }: { title: string; slug: string; url?: string | null; size?: number }) {
  return (
    <span style={{ display: "block", width: size, flex: "none" }}>
      <Poster title={title} slug={slug} url={url} bare={size < 90} />
    </span>
  );
}

export default function GameTile({ title, slug, coverUrl, href }: { title: string; slug: string; coverUrl?: string | null; href?: string }) {
  const router = useRouter();
  const poster = <Poster title={title} slug={slug} url={coverUrl} />;
  return href ? (
    <Link
      href={href}
      aria-label={title}
      className="tile"
      onClick={(e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return; // opening in a new tab
        e.preventDefault();
        rememberGame(slug, { title, cover_url: coverUrl });
        growPoster(e.currentTarget.querySelector<HTMLElement>(".poster"), () => router.push(href));
      }}
    >
      {poster}
    </Link>
  ) : (
    poster
  );
}
