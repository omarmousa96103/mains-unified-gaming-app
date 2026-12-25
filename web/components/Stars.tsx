"use client";

// Star ratings in half stars. Stored as 1–10 (7 = 3½ stars).

export function Stars({ rating, size = 16 }: { rating: number | null; size?: number }) {
  if (!rating) return null;
  const full = Math.floor(rating / 2);
  const half = rating % 2 === 1;
  return (
    <span className="stars" style={{ fontSize: size }} aria-label={`${rating / 2} out of 5 stars`} role="img">
      {"★".repeat(full)}
      {half && "½"}
    </span>
  );
}

/** Pick a rating. Each star has a left half (½) and right half (whole). Click the same value again to clear. */
export function StarInput({ value, onChange }: { value: number | null; onChange: (v: number | null) => void }) {
  return (
    <div className="star-input" role="radiogroup" aria-label="Rating">
      {[1, 2, 3, 4, 5].map((star) => (
        <span key={star} className="star-slot">
          {[star * 2 - 1, star * 2].map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={value === v}
              aria-label={`${v / 2} stars`}
              className={v % 2 ? "half left" : "half right"}
              onClick={() => onChange(value === v ? null : v)}
            />
          ))}
          <span
            className="star-glyph"
            aria-hidden="true"
            style={{
              // backgroundImage (not the background shorthand) so background-clip: text keeps working
              backgroundImage: `linear-gradient(90deg, var(--gold) ${value && value >= star * 2 ? 100 : value === star * 2 - 1 ? 50 : 0}%, var(--border-strong) 0)`,
            }}
          >
            ★
          </span>
        </span>
      ))}
      <span className="small muted" style={{ marginLeft: 8, minWidth: 64 }}>
        {value ? `${value / 2} / 5` : "No rating"}
      </span>
    </div>
  );
}
