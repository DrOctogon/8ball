import type { Model } from "./api";

/** `name` → unused key in `taken`. */
export function unique(base: string, taken: Record<string, unknown> | undefined): string {
  if (!taken?.[base]) return base;
  for (let i = 2; ; i++) if (!taken[`${base}_${i}`]) return `${base}_${i}`;
}

/** `ident("Unit price")` → `unit_price`: a valid, non-cell-reference model identifier. */
export function ident(s: string, fallback = "series"): string {
  let n = s.toLowerCase().replace(/[^a-z0-9_]+/g, "_").replace(/^_+|_+$/g, "") || fallback;
  if (/^[0-9]/.test(n)) n = `s_${n}`;
  if (/^[a-z]{1,3}[0-9]+$/.test(n)) n = n.replace(/([0-9]+)$/, "_$1");
  return n;
}

const slashes = (p: string) => p.replace(/\\/g, "/");
export const isAbsolute = (p: string) => p.startsWith("/") || /^[A-Za-z]:[\\/]/.test(p);
const dirOf = (p: string) => slashes(p).replace(/\/[^/]*$/, "");

/** `file` as a path relative to the folder `dir` (both absolute), with `../` where it is outside. */
export function relativeFrom(dir: string, file: string): string {
  const d = slashes(dir).split("/").filter(Boolean);
  const f = slashes(file).split("/").filter(Boolean);
  if (/^[A-Za-z]:$/.test(d[0] ?? "") && d[0].toLowerCase() !== (f[0] ?? "").toLowerCase()) return file; // another drive
  let i = 0;
  while (i < d.length && i < f.length - 1 && d[i] === f[i]) i++;
  return [...d.slice(i).map(() => ".."), ...f.slice(i)].join("/");
}

/** Path of `file` relative to the model's folder, so the model still opens when the folder moves. Unsaved models keep it absolute until they are saved (see `relocateSources`). */
export function relativeTo(file: string, modelPath: string | null | undefined): string {
  if (!modelPath || !isAbsolute(file)) return file;
  return relativeFrom(dirOf(modelPath), file);
}

/// The model with each file data source rewritten relative to `to` (the path it is being saved to),
/// or null when nothing changes. Relative sources resolve against `from` (the old path); with no
/// `from` they are left alone.
export function relocateSources(model: Model, from: string | null, to: string): Model | null {
  const data = (model.data ?? {}) as Record<string, { source?: string; fetch?: unknown }>;
  let out: Model | null = null;
  for (const [name, d] of Object.entries(data)) {
    if (!d || typeof d.source !== "string" || d.fetch) continue;
    let abs = d.source;
    if (!isAbsolute(abs)) {
      if (!from) continue;
      abs = `${dirOf(from)}/${slashes(abs)}`;
    }
    const next = relativeFrom(dirOf(to), normalize(abs));
    if (next === d.source) continue;
    out ??= JSON.parse(JSON.stringify(model)) as Model;
    (out.data as Record<string, { source: string }>)[name].source = next;
  }
  return out;
}

/** Collapse `.` and `..` segments of an absolute path. */
function normalize(p: string): string {
  const out: string[] = [];
  for (const s of slashes(p).split("/")) {
    if (s === "..") out.pop();
    else if (s !== "." && s !== "") out.push(s);
  }
  return (slashes(p).startsWith("/") ? "/" : "") + out.join("/");
}

export type UseChoice = { key: string; label: string };

/** Forecast choices: total, average, last period, each period, or one period (`period:K`). */
export function forecastChoices(horizon: number): UseChoice[] {
  return [
    { key: "sum", label: "Total of the forecast" },
    { key: "mean", label: "Average per period" },
    { key: "last", label: "Last period" },
    { key: "each", label: "Each period (one assumption per period)" },
    ...Array.from({ length: horizon }, (_, i) => ({ key: `period:${i + 1}`, label: `Period ${i + 1} only` })),
  ];
}

/** Assumptions backed by forecast `fc` for the chosen choice; returns the sentence to show. */
export function useForecast(m: Model, fc: string, key: string, horizon: number, series: string, prefix = fc): string {
  m.assumptions ??= {};
  const add = (base: string, label: string, from: { aggregate: string; period?: number }) => {
    const n = unique(base, m.assumptions);
    m.assumptions![n] = { label, from_forecast: { forecast: fc, ...from } };
    return n;
  };
  if (key === "each") {
    for (let k = 1; k <= horizon; k++) add(`${prefix}_p${k}`, `${series}, period ${k}`, { aggregate: "period", period: k });
    return `Added ${horizon} assumptions, one per period, from ${fc}.`;
  }
  if (key.startsWith("period:")) {
    const k = Number(key.slice(7));
    return `Added ${add(`${prefix}_p${k}`, `${series}, period ${k}`, { aggregate: "period", period: k })} (period ${k} of ${fc}).`;
  }
  const word = { sum: "total", mean: "average", last: "last period" }[key] ?? key;
  const suffix = { sum: "total", mean: "average", last: "last" }[key] ?? key;
  return `Added ${add(`${prefix}_${suffix}`, `${series}, next ${horizon} periods (${key})`, { aggregate: key })} (${word} of ${fc}).`;
}

/** A validation as the analysis answers it (rolling windows nest `{backtest_length, stride}`) → the model's `validation:` value, or undefined for in-sample. */
export function toModelValidation(v: { kind: string; size?: number | { backtest_length: number; stride?: number } } | undefined): Record<string, unknown> | undefined {
  if (!v || v.kind === "in_sample") return undefined;
  if (typeof v.size === "object" && v.size) return { kind: v.kind, size: v.size.backtest_length, ...(v.size.stride && v.size.stride > 1 ? { stride: v.size.stride } : {}) };
  return { kind: v.kind, size: v.size };
}
