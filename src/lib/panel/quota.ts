// The quota's figures in words, one wording for the dock's strip and the Sessions tab.

export function pct(v: number): string {
  return `${v < 10 ? v.toFixed(1) : Math.round(v)}%`;
}

/** The quota's alarm, drawn as colour and an icon together. */
export function severity(v: number): "" | "warn" | "bad" {
  return v >= 90 ? "bad" : v >= 75 ? "warn" : "";
}

/** The time left until `resets_at` (seconds), or null when it is absent or past. */
export function untilReset(w: { resets_at: number | null }, now: number): string | null {
  if (w.resets_at === null) return null;
  const ms = w.resets_at * 1000 - now;
  if (ms <= 0) return null;
  // Rounded to the minute first: rounded last, 1 h 59.6 min read "1 h 60 min".
  const minutes = Math.round(ms / 60_000);
  const h = Math.floor(minutes / 60);
  if (h >= 24) return `${Math.floor(h / 24)} d ${h % 24} h`;
  return h > 0 ? `${h} h ${minutes % 60} min` : `${minutes} min`;
}
