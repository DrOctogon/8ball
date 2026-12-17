import { useState } from "react";
import type { Model } from "../api";

/** `name` → unused key in `taken`. */
export function unique(base: string, taken: Record<string, unknown> | undefined): string {
  if (!taken?.[base]) return base;
  for (let i = 2; ; i++) if (!taken[`${base}_${i}`]) return `${base}_${i}`;
}

/** Path of `file` relative to the model's folder, so the model still opens when the folder moves. */
export function relativeTo(file: string, modelPath: string | null | undefined): string {
  if (!modelPath) return file;
  const dir = modelPath.replace(/[/\\][^/\\]*$/, "");
  return file.startsWith(dir + "/") ? file.slice(dir.length + 1) : file;
}

export type UseChoice = { key: string; label: string };

/** `ident("Unit price")` → `unit_price`: a valid, non-cell-reference model identifier. */
export function ident(s: string): string {
  let n = s.toLowerCase().replace(/[^a-z0-9_]+/g, "_").replace(/^_+|_+$/g, "") || "x";
  if (/^[0-9]/.test(n)) n = `s_${n}`;
  if (/^[a-z]{1,3}[0-9]+$/.test(n)) n = n.replace(/([0-9]+)$/, "_$1");
  return n;
}

/// The one "Use in model" action of the forecast, fit, estimate and regression results: pick what
/// to take (total, average, each period, one period, a coefficient…) and add it to the model.
/// `apply` edits a copy of the model and returns the sentence to show.
export function UseInModel({ model, onChange, choices, apply, label = "Use in model" }: {
  model: Model | null;
  onChange: (m: Model) => void;
  choices: UseChoice[];
  apply: (m: Model, key: string) => string;
  label?: string;
}) {
  const [key, setKey] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const cur = choices.some((c) => c.key === key) ? key : choices[0]?.key ?? "";
  if (!model) return <p className="muted">Fix the YAML to use this in the model.</p>;
  return (
    <div className="certainty-bar use-in-model">
      <label className="field inline compact">
        <span>Use</span>
        <select value={cur} onChange={(e) => setKey(e.target.value)} aria-label="What to use in the model">
          {choices.map((c) => <option key={c.key} value={c.key}>{c.label}</option>)}
        </select>
      </label>
      <button className="primary small" disabled={!cur} onClick={() => {
        const m: Model = JSON.parse(JSON.stringify(model));
        setNote(apply(m, cur));
        onChange(m);
      }}>{label}</button>
      {note && <span role="status" className="muted">{note}</span>}
    </div>
  );
}

/** Forecast choices: total, average, last period, each period, or one period (`period:K`). */
export function forecastChoices(horizon: number): UseChoice[] {
  return [
    { key: "sum", label: "Total of the forecast" },
    { key: "mean", label: "Average per period" },
    { key: "each", label: "Each period (one assumption per period)" },
    ...Array.from({ length: horizon }, (_, i) => ({ key: `period:${i + 1}`, label: `Period ${i + 1} only` })),
  ];
}

/** Assumptions backed by forecast `fc` for the chosen choice. */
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
  const word = key === "sum" ? "total" : "average";
  return `Added ${add(`${prefix}_${key === "sum" ? "total" : "average"}`, `${series}, next ${horizon} periods (${key})`, { aggregate: key })} (${word} of ${fc}).`;
}
