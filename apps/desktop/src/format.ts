// Number formatting and display names for tables and charts (e47s03).
// Pure functions with no imports, so `node --experimental-strip-types --test` can check them.

/** U+2212: the minus every number prints with, so signs line up and never read as hyphens. */
export const MINUS = "\u2212";

export type FormatOpts = { format?: string; digits?: number; currency?: string };

const symbols = new Map<string, string>();
/** "USD" → "$", "EUR" → "€"; no currency given means "$" (the engine's historical default); unknown codes print as the code. */
export function currencySymbol(code?: string): string {
  // `units.currency` is free text ("USD millions", "Mio EUR", "€"): a leading symbol wins, else the first
  // ISO 4217-looking token (uppercase, or a lowercase leading one) picks the symbol. Anything else keeps "$".
  const sym = code?.match(/^\p{Sc}+/u)?.[0];
  if (sym) return sym;
  code = (code?.match(/\b[A-Z]{3}\b/) ?? code?.match(/^[a-z]{3}\b/i))?.[0].toUpperCase();
  if (!code) return "$";
  let s = symbols.get(code);
  if (s === undefined) {
    try {
      s = new Intl.NumberFormat("en-US", { style: "currency", currency: code, currencyDisplay: "narrowSymbol" }).formatToParts(0).find((p) => p.type === "currency")?.value ?? code;
    } catch {
      s = code; // not an ISO 4217 code
    }
    if (/[A-Za-z.]$/.test(s)) s += "\u00a0"; // "CHF 12", not "CHF12"
    symbols.set(code, s);
  }
  return s;
}

/** The model's declared currency (`units.currency`); `Model` indexes unknown sections, so read it defensively. */
export function currencyOf(model: { [section: string]: unknown } | null | undefined): string | undefined {
  const c = (model?.units as { currency?: unknown } | undefined)?.currency;
  return typeof c === "string" && c ? c : undefined;
}

const sign = (negative: boolean) => (negative ? MINUS : "");
let locale: string | undefined; // undefined = the user's locale
/** Pin the number locale (tests; or a future in-app setting). */
export const setLocale = (l: string | undefined) => {
  locale = l;
};
const group = (a: number, min: number, max: number) => a.toLocaleString(locale, { minimumFractionDigits: min, maximumFractionDigits: max });

/** Decimals for a column or series, set once from its values (format and spread), not value by value. */
export function digitsFor(values: readonly (number | null | undefined)[], format?: string): number {
  if (format === "integer") return 0;
  const v = values.filter((x): x is number => typeof x === "number" && Number.isFinite(x));
  if (!v.length) return format === "percent" ? 1 : 0;
  const maxAbs = Math.max(...v.map(Math.abs));
  const spread = Math.max(...v) - Math.min(...v);
  // Resolution needed to tell the values apart: one digit finer than the spread.
  const fine = spread > 0 ? Math.min(6, Math.max(0, Math.ceil(-Math.log10(spread)) + 1)) : 0;
  if (format === "percent") return Math.max(1, Math.min(4, fine - 2));
  if (v.every(Number.isInteger)) return 0; // integer-aware: counts and discrete assumptions never grow ".00"
  if (format === "currency") return fine ? Math.max(2, fine) : maxAbs >= 100 ? 0 : 2; // whole units, or at least cents
  const base = maxAbs >= 1000 ? 0 : maxAbs >= 100 ? 1 : maxAbs >= 1 ? 2 : 4;
  return Math.max(base, fine);
}

/** One value. Pass `digits` (from `digitsFor`) to keep a whole column at the same decimals. */
export function fmt(v: number | null | undefined, opts: FormatOpts = {}): string {
  if (v == null || Number.isNaN(v)) return "—";
  if (!Number.isFinite(v)) return v > 0 ? "∞" : `${MINUS}∞`;
  const { format } = opts;
  const prefix = format === "currency" ? currencySymbol(opts.currency) : "";
  const a = Math.abs(v);
  if (format === "percent") {
    const d = opts.digits ?? 1;
    const r = Number((a * 100).toFixed(d)); // a value that rounds to 0 prints without a sign
    return `${sign(v < 0 && r !== 0)}${r.toFixed(d)}%`; // ungrouped, as before
  }
  if (v === 0) {
    const z = opts.digits ?? 0;
    return `${prefix}${group(0, z, z)}`;
  }
  // Without column digits, tiny values keep the exponent form (a p-value of 2e-5 must not read 0.0000).
  if (a >= 1e15 || (opts.digits == null && a < 1e-3)) return `${sign(v < 0)}${a.toExponential(3).replace("-", MINUS)}`;
  const d = opts.digits ?? (a >= 1000 ? 0 : a >= 100 ? 1 : a >= 1 ? 2 : 4) // per-value fallback; columns should pass digits from digitsFor;
  const r = Number(a.toFixed(d));
  return `${sign(v < 0 && r !== 0)}${prefix}${group(r, d, d)}`;
}

export const pct = (v: number | null | undefined, digits = 1, opts: Omit<FormatOpts, "format" | "digits"> = {}) => fmt(v, { ...opts, format: "percent", digits });

/** Decimals needed to print `x` exactly, ignoring float noise (7.000000000000001 → 0), at most 6. */
const tickDigits = (x: number) => {
  const s = Number(x.toPrecision(10)).toFixed(6).replace(/0+$/, "");
  return s.endsWith(".") ? 0 : s.length - s.indexOf(".") - 1;
};

const compactNf = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });

export type Formatter = {
  digits: number;
  /** For table cells and tooltips: fixed decimals, full digits. */
  value: (v: number | null | undefined) => string;
  /** For chart axes: compact ("$1.3M"), no trailing zeros. */
  axis: (v: number) => string;
};

/**
 * The one formatter for an output (or a column): decimals from `values`, currency from the model.
 * `values` are the numbers that will be shown together, e.g. a table column or a chart's data.
 */
export function formatterFor(values: readonly (number | null | undefined)[], opts: { format?: string; currency?: string } = {}): Formatter {
  const digits = digitsFor(values, opts.format);
  const o = { ...opts, digits };
  return {
    digits,
    value: (v) => fmt(v, o),
    axis: (v) => {
      // Decimals come from the tick itself, so 0, 0.2, 0.4 never collapse to 0, 0, 0 and 0.025 stays 0.025.
      if (opts.format === "percent") return fmt(v, { ...opts, digits: tickDigits(v * 100) });
      const a = Math.abs(v);
      if (a < 1000) return fmt(v, { ...opts, digits: tickDigits(v) });
      const prefix = opts.format === "currency" ? currencySymbol(opts.currency) : "";
      return `${sign(v < 0)}${prefix}${compactNf.format(a)}`;
    },
  };
}

/** A p-value as the engine's readings print it. */
export const pValue = (p: number | null | undefined) => (p == null || Number.isNaN(p) ? "—" : p < 1e-4 ? p.toExponential(2).replace("-", MINUS) : p.toFixed(4));

type Named = { [section: string]: unknown } | null | undefined;
const SECTIONS = ["outputs", "assumptions", "formulas", "inputs", "decisions"] as const;

/** The label the model gives `id` (outputs, assumptions, ...), if any. */
export function labelOf(model: Named, id: string): string | undefined {
  for (const s of SECTIONS) {
    const l = ((model?.[s] as Record<string, { label?: unknown } | unknown> | undefined)?.[id] as { label?: unknown } | undefined)?.label;
    if (typeof l === "string" && l.trim()) return l;
  }
  return undefined;
}

/** Display name: label first, id second. `primary` is the text to show; `secondary` is the id to show beside it, when it differs. */
export function displayName(model: Named, id: string): { primary: string; secondary?: string } {
  const label = labelOf(model, id);
  return label && label !== id ? { primary: label, secondary: id } : { primary: id };
}

/** The format a decision-table statistic prints in: probabilities as percent, unitless and count statistics plain, the rest in the output's own format. */
export function statFormat(stat: string, outputFormat?: string): string | undefined {
  if (stat.startsWith("prob_")) return "percent";
  if (["cpk", "z_total", "defects_ppm", "variance"].includes(stat)) return undefined;
  return outputFormat;
}
