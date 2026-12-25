"use client";

// The "…" menu: keeps rarely used actions (Delete, Report, Edit) out of the way.

import { useEffect, useRef } from "react";
import { DotsIcon } from "@/components/Icons";

export default function MoreMenu({ children }: { children: React.ReactNode }) {
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    const close = (e: Event) => {
      if (ref.current && !ref.current.contains(e.target as Node)) ref.current.open = false;
    };
    document.addEventListener("click", close);
    return () => document.removeEventListener("click", close);
  }, []);
  return (
    <details className="more" ref={ref}>
      <summary aria-label="More">
        <DotsIcon />
      </summary>
      <div
        className="menu"
        onClick={() => {
          if (ref.current) ref.current.open = false;
        }}
      >
        {children}
      </div>
    </details>
  );
}
