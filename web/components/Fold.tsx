// A settings row that opens in place.

export default function Fold({ title, open, id, children }: { title: string; open?: boolean; id?: string; children: React.ReactNode }) {
  return (
    <details className="fold" open={open} id={id}>
      <summary>{title}</summary>
      <div className="inside stack">{children}</div>
    </details>
  );
}
