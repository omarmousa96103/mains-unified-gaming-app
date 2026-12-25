"use client";

// A small accessible pop-up built on the browser's <dialog> (focus is trapped, Esc closes it).

import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export default function Dialog({
  open,
  onClose,
  title,
  children,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  // Rendered at the end of <body>, so a dialog's form is never nested inside a page's form.
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open, mounted]);
  if (!mounted) return null;
  return createPortal(
    <dialog
      ref={ref}
      className="dialog"
      aria-label={title}
      // A dialog opened from inside this one closes on its own; that must not close this one too.
      onClose={(e) => {
        if (e.target === ref.current) onClose();
      }}
      onClick={(e) => {
        if (e.target === ref.current) onClose(); // click on the dimmed background
      }}
    >
      <div className="stack" style={{ gap: 14 }}>
        <div className="row" style={{ justifyContent: "space-between", flexWrap: "nowrap" }}>
          <h2>{title}</h2>
          <button className="btn" style={{ minHeight: 34, padding: "0 10px" }} onClick={onClose} aria-label="Close">
            ✕
          </button>
        </div>
        {children}
      </div>
    </dialog>,
    document.body,
  );
}
