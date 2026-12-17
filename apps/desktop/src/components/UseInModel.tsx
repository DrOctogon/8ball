import { useEffect, useState } from "react";
import type { Model } from "../api";
import type { UseChoice } from "../modelUse";

export { forecastChoices, ident, relativeTo, unique, useForecast } from "../modelUse";
export type { UseChoice } from "../modelUse";

/// The one "Use in model" action of the forecast, fit, estimate and regression results: pick what
/// to take (total, average, each period, one period, a coefficient…) and add it to the model.
/// `apply` edits a copy of the model and returns the sentence to show. `resetKey` clears the
/// sentence when the result it was about is replaced.
export function UseInModel({ model, onChange, choices, apply, label = "Use in model", resetKey }: {
  model: Model | null;
  onChange: (m: Model) => void;
  choices: UseChoice[];
  apply: (m: Model, key: string) => string;
  label?: string;
  resetKey?: string;
}) {
  const [key, setKey] = useState("");
  const [note, setNote] = useState<string | null>(null);
  useEffect(() => setNote(null), [resetKey]);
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
        const said = apply(m, cur);
        onChange(m);
        setNote(said);
      }}>{label}</button>
      {/* The live region exists before its text changes, so screen readers announce the sentence. */}
      <span role="status" className="muted">{note}</span>
    </div>
  );
}
