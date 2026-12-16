import { useState } from "react";
import { api, errorText, type Model } from "../api";
import { fmt, pct } from "../format";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

type Props = { text: string; path: string | null; model: Model | null; errors: number; trials?: number; seed?: number };

/** MCP `bootstrap` (crates/eightball-sim/src/bootstrap.rs `BootstrapResult`). */
type BootstrapResult = {
  output: string; method: "resample" | "multi_sim"; samples: number; trials: number; confidence: number;
  stats: { stat: string; estimate: number; std_error: number; lower: number; upper: number }[];
};

const STAT_NAMES: Record<string, string> = { mean: "Mean", median: "Median", std: "Standard deviation", p5: "P5", p95: "P95", min: "Minimum", max: "Maximum" };

/// Results → Precision (bootstrap): standard errors and confidence intervals of an output's
/// statistics, through the same engine as `8ball bootstrap` (MCP `bootstrap`).
export function BootstrapView({ text, path, model, errors, trials, seed }: Props) {
  const outputs = Object.keys(model?.outputs ?? {});
  const [output, setOutput] = useState("");
  const out = outputs.includes(output) ? output : outputs[0] ?? "";
  const [method, setMethod] = useState<"resample" | "multi_sim">("resample");
  const [samples, setSamples] = useState("200");
  const [confidence, setConfidence] = useState("95");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<BootstrapResult | null>(null);

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    try {
      setRes(await api.engineCall<BootstrapResult>("bootstrap", {
        model: text, base_dir: path ? path.replace(/[\\/][^\\/]*$/, "") : undefined, output: out, method,
        samples: Number(samples) || 200, confidence: (Number(confidence) || 95) / 100,
        ...(trials ? { trials } : {}), ...(seed !== undefined ? { seed } : {}),
      }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  if (errors > 0) return <div className="empty warn">Fix the errors listed under the sheet to measure the precision of results.</div>;
  if (!out) return <div className="empty">Add an output to the model to measure how precise its statistics are.</div>;
  const format = model?.outputs?.[out]?.format;

  return (
    <div className="output-view" data-testid="bootstrap-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Output</span>
          <select value={out} onChange={(e) => setOutput(e.target.value)} aria-label="Output to measure">
            {outputs.map((o) => <option key={o} value={o}>{o}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Method</span>
          <select value={method} onChange={(e) => setMethod(e.target.value as "resample" | "multi_sim")} aria-label="Bootstrap method">
            <option value="resample">Resample one run's trials</option>
            <option value="multi_sim">Repeat the simulation with new seeds</option>
          </select>
        </label>
        <label className="field inline compact"><span>Samples</span><input value={samples} onChange={(e) => setSamples(e.target.value.replace(/[^\d]/g, ""))} inputMode="numeric" aria-label="Bootstrap samples" style={{ width: 70 }} /></label>
        <label className="field inline compact"><span>Confidence %</span><input value={confidence} onChange={(e) => setConfidence(e.target.value.replace(/[^\d.]/g, ""))} inputMode="decimal" aria-label="Confidence level (%)" style={{ width: 60 }} /></label>
        <button className="primary" onClick={run} disabled={busy}>{busy ? "Measuring…" : "Measure precision"}</button>
        <Help term="bootstrap" label="the bootstrap" guide="analyse.md#precision-of-results-bootstrap" />
      </div>
      <p className="hint">Trials and seed come from Run settings (the model's settings when empty).</p>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          How much would the mean, median or P95 of {out} move with a different set of trials? Press Measure precision to see each statistic with its standard error and confidence interval.
        </div>
      )}
      {res && (
        <section className="panel">
          <h3>
            Precision of {res.output}
            <span className="muted"> {res.samples} {res.method === "resample" ? "resamples of" : "simulations of"} {res.trials} trials · {pct(res.confidence, 0)} intervals</span>
          </h3>
          <table className="sobol" aria-label="Bootstrap precision">
            <thead>
              <tr>
                <th scope="col">Statistic</th>
                <th scope="col" className="num">Estimate</th>
                <th scope="col" className="num">Std. error</th>
                <th scope="col" className="num">{pct(res.confidence, 0)} interval</th>
              </tr>
            </thead>
            <tbody>
              {res.stats.map((s) => (
                <tr key={s.stat}>
                  <td>{STAT_NAMES[s.stat] ?? s.stat}</td>
                  <td className="num">{fmt(s.estimate, { format })}</td>
                  <td className="num">{fmt(s.std_error, { format })}</td>
                  <td className="num">{fmt(s.lower, { format })} to {fmt(s.upper, { format })}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">A wide interval means the statistic is not settled yet: run more trials.</p>
        </section>
      )}
    </div>
  );
}
