// Layout for the privacy policy and terms (readable width, works without signing in).

import Link from "next/link";

export default function LegalPage({ title, updated, children }: { title: string; updated: string; children: React.ReactNode }) {
  return (
    <div style={{ maxWidth: 760, margin: "0 auto", padding: "28px 20px 64px" }}>
      <Link href="/" className="brand" style={{ padding: 0, display: "inline-block", marginBottom: 18 }}>
        mains<span>.</span>
      </Link>
      <div className="card small" role="note" style={{ borderColor: "var(--bad)", marginBottom: 20 }}>
        <strong>Draft.</strong> This text hasn&apos;t been reviewed by a lawyer yet. Parts in [brackets] still need to be filled in.
      </div>
      <h1>{title}</h1>
      <p className="muted small">Last updated: {updated}</p>
      <div className="legal">{children}</div>
      <p className="small muted" style={{ marginTop: 32 }}>
        <Link href="/privacy">Privacy policy</Link> · <Link href="/terms">Terms of service</Link>
      </p>
    </div>
  );
}
