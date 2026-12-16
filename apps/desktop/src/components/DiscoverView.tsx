import { useState } from "react";
import { api, errorText, type Model } from "../api";
import { fmt, pct } from "../format";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

type Props = { text: string; path: string | null; model: Model | null; errors: number; seed?: number };

/** MCP `scenario_discovery` (crates/eightball-sim/src/prim.rs `PrimResult`). */
type Limit = { assumption: string; min: number | null; max: number | null };
type PrimBox = { coverage: number; density: number; support: number; limits: Limit[] };
type PrimResult = { output: string; condition: string; trials: number; base_rate: number; trajectory: PrimBox[]; suggested: number | null };

const limitText = (l: Limit) =>
  l.min != null && l.max != null ? `${l.assumption} between ${fmt(l.min)} and ${fmt(l.max)}` : l.min != null ? `${l.assumption} above ${fmt(l.min)}` : `${l.assumption} below ${fmt(l.max)}`;

/// Decisions → Scenario discovery: the ranges of assumptions where an outcome of interest
/// concentrates (PRIM), through the same engine as `8ball discover` (MCP `scenario_discovery`).
export function DiscoverView({ text, path, model, errors, seed }: Props) {
  const outputs = Object.keys(model?.outputs ?? {});
  const [output, setOutput] = useState("");
  const out = outputs.includes(output) ? output : outputs[0] ?? "";
  const [side, setSide] = useState<"below" | "above">("below");
  const [threshold, setThreshold] = useState("0");
  const [coverage, setCoverage] = useState("50");
  const [trials, setTrials] = useState("10000");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<PrimResult | null>(null);

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    try {
      setRes(await api.engineCall<PrimResult>("scenario_discovery", {
        model: text, base_dir: path ? path.replace(/[\\/][^\\/]*$/, "") : undefined, output: out, [side]: Number(threshold),
        min_coverage: (Number(coverage) || 50) / 100, trials: Number(trials) || 10000, ...(seed !== undefined ? { seed } : {}),
      }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  if (errors > 0) return <div className="empty warn">Fix the errors listed under the sheet to discover scenarios.</div>;
  if (!out) return <div className="empty">Add an output to the model to find where its outcomes of interest happen.</div>;
  const best = res && res.suggested != null ? res.trajectory[res.suggested] : null;

  return (
    <div className="output-view" data-testid="discover-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Outcome</span>
          <select value={out} onChange={(e) => setOutput(e.target.value)} aria-label="Output of interest">
            {outputs.map((o) => <option key={o} value={o}>{o}</option>)}
          </select>
        </label>
        <select value={side} onChange={(e) => setSide(e.target.value as "below" | "above")} aria-label="Interesting when the output is">
          <option value="below">below</option>
          <option value="above">above</option>
        </select>
        <input value={threshold} onChange={(e) => setThreshold(e.target.value)} inputMode="decimal" aria-label="Threshold" style={{ width: 90 }} />
        <label className="field inline compact"><span>Min. coverage %</span><input value={coverage} onChange={(e) => setCoverage(e.target.value.replace(/[^\d.]/g, ""))} inputMode="decimal" aria-label="Minimum coverage (%)" style={{ width: 60 }} /></label>
        <label className="field inline compact"><span>Trials</span><input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} inputMode="numeric" aria-label="Discovery trials" style={{ width: 80 }} /></label>
        <button className="primary" onClick={run} disabled={busy || threshold.trim() === "" || !Number.isFinite(Number(threshold))}>{busy ? "Searching…" : "Find scenarios"}</button>
        <Help term="discover" label="scenario discovery" guide="decide.md#scenario-discovery" />
      </div>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          When does {out} end up {side} the threshold? Set the threshold and press Find scenarios to see which ranges of the assumptions lead there.
        </div>
      )}
      {res && (
        <section className="panel">
          <h3>When {res.condition} <span className="muted">{pct(res.base_rate)} of {res.trials} trials overall</span></h3>
          {best ? (
            <p data-testid="discover-suggested">
              {best.limits.length ? best.limits.map(limitText).join(" and ") : "No restriction"}: {pct(best.density)} of these trials have {res.condition} (density), and they hold {pct(best.coverage)} of all such trials (coverage).
            </p>
          ) : (
            <p className="muted">No box reaches the minimum coverage with at most 3 assumptions restricted; lower the minimum coverage.</p>
          )}
          <table className="sobol" aria-label="Scenario discovery trajectory">
            <thead>
              <tr>
                <th scope="col">Ranges</th>
                <th scope="col" className="num">Coverage</th>
                <th scope="col" className="num">Density</th>
                <th scope="col" className="num">Share of trials</th>
              </tr>
            </thead>
            <tbody>
              {res.trajectory.map((b, i) => (
                <tr key={i} className={i === res.suggested ? "best" : ""}>
                  <td>{b.limits.length ? b.limits.map(limitText).join("; ") : "All trials"}{i === res.suggested && <b> (suggested)</b>}</td>
                  <td className="num">{pct(b.coverage)}</td>
                  <td className="num">{pct(b.density)}</td>
                  <td className="num">{pct(b.support)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}
