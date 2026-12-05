// Number formatting for tables and charts.
export function fmt(v: number | null | undefined, opts: { format?: string; digits?: number } = {}): string {
  if (v == null || Number.isNaN(v)) return "—";
  if (!Number.isFinite(v)) return v > 0 ? "∞" : "−∞";
  if (opts.format === "percent") return `${(v * 100).toFixed(opts.digits ?? 1)}%`;
  if (v === 0) return opts.format === "currency" ? "$0" : "0";
  const a = Math.abs(v);
  if (a !== 0 && (a >= 1e9 || a < 1e-3)) return v.toExponential(3);
  const digits = opts.digits ?? (a >= 1000 ? 0 : a >= 100 ? 1 : a >= 1 ? 2 : 4);
  const s = v.toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  return opts.format === "currency" ? (v < 0 ? `−$${s.slice(1)}` : `$${s}`) : s.replace("-", "−");
}

export const pct = (v: number | null | undefined, digits = 1) => fmt(v, { format: "percent", digits });

/** A p-value as the engine's readings print it. */
export const pValue = (p: number) => (p < 1e-4 ? p.toExponential(2) : p.toFixed(4));
