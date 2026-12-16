import { useState } from "react";
import { api, errorText, type Model } from "../api";
import { currencyOf, displayName, fmt, formatterFor, pct } from "../format";
import { Help } from "./Help";
import { Banner } from "./ui";

type Props = { text: string; path: string | null; model: Model | null; errors: number; seed?: number };

/** MCP `value_of_information` (crates/eightball-opt/src/voi.rs `VoiResult`). */
type VoiResult = {
  output: string; maximize: boolean; trials: number; best: number; evpi: number; warnings: string[];
  alternatives: { decisions: Record<string, number>; expected: number }[];
  evppi: { assumption: string; value: number; share_of_evpi: number }[];
};

/// Decisions → Value of information: EVPI and per-assumption EVPPI over the model's decision
/// alternatives, through the same engine as `8ball voi` (MCP `value_of_information`).
export function VoiView({ text, path, model, errors, seed }: Props) {
  const outputs = Object.keys(model?.outputs ?? {});
  const [output, setOutput] = useState("");
  const out = outputs.includes(output) ? output : outputs[0] ?? "";
  const [minimize, setMinimize] = useState(false);
  const [levels, setLevels] = useState("5");
  const [trials, setTrials] = useState("10000");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<VoiResult | null>(null);

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    try {
      setRes(await api.engineCall<VoiResult>("value_of_information", {
        model: text, base_dir: path ? path.replace(/[\\/][^\\/]*$/, "") : undefined, output: out, minimize,
        levels: Number(levels) || 5, trials: Number(trials) || 10000, ...(seed !== undefined ? { seed } : {}),
      }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  if (errors > 0) return <div className="empty warn">Fix the errors listed under the sheet to compute the value of information.</div>;
  if (!Object.keys(model?.decisions ?? {}).length) {
    return (
      <div className="empty" data-testid="voi-view">
        <p>Value of information compares the model's decision alternatives, and this model has no decisions.</p>
        <p className="muted">Add a decision (for example an order quantity) in the YAML tab, or open a template with decisions such as Seasonal inventory order.</p>
      </div>
    );
  }
  if (!out) return <div className="empty">Add an output to the model to compute the value of information.</div>;
  const format = model?.outputs?.[out]?.format;
  const currency = currencyOf(model);
  const fv = formatterFor(res ? [res.evpi, ...res.evppi.map((e) => e.value)] : [], { format, currency }).value; // EVPI and EVPPI share a scale
  const fe = formatterFor(res?.alternatives.map((a) => a.expected) ?? [], { format, currency }).value;
  const f = fv;
  const nameOf = (id: string) => displayName(model, id).primary;

  return (
    <div className="output-view" data-testid="voi-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Output</span>
          <select value={out} onChange={(e) => setOutput(e.target.value)} aria-label="Output to decide on">
            {outputs.map((o) => <option key={o} value={o}>{nameOf(o)}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Goal</span>
          <select value={minimize ? "min" : "max"} onChange={(e) => setMinimize(e.target.value === "min")} aria-label="Goal for the output's mean">
            <option value="max">Maximize the mean</option>
            <option value="min">Minimize the mean</option>
          </select>
        </label>
        <label className="field inline compact"><span>Levels</span><input value={levels} onChange={(e) => setLevels(e.target.value.replace(/[^\d]/g, ""))} inputMode="numeric" aria-label="Grid levels per continuous decision" style={{ width: 50 }} /></label>
        <label className="field inline compact"><span>Trials</span><input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} inputMode="numeric" aria-label="Value of information trials" style={{ width: 80 }} /></label>
        <button className="primary" onClick={run} disabled={busy}>{busy ? "Computing…" : "Compute value of information"}</button>
        <Help term="voi" label="value of information" guide="decide.md#value-of-information" />
      </div>
      {error && <Banner tone="bad"><pre>{error}</pre></Banner>}
      {!res && !error && (
        <div className="chart-empty small">
          What would it be worth to know the uncertain quantities before deciding? Press Compute value of information to see the most you should pay for perfect information, and which assumption to research first.
        </div>
      )}
      {res && (
        <section className="panel">
          <h3>
            Expected value of perfect information: <span data-testid="voi-evpi">{f(res.evpi)}</span>
            <span className="muted"> {res.trials} trials · {res.alternatives.length} alternatives</span>
          </h3>
          <p>Knowing every assumption before deciding would improve the expected {nameOf(res.output)} by {f(res.evpi)}: never pay more than that for research.</p>
          <table className="sobol" aria-label="Value of information per assumption">
            <thead>
              <tr>
                <th scope="col">Assumption learned first</th>
                <th scope="col" className="num">EVPPI</th>
                <th scope="col" className="num">Share of EVPI</th>
              </tr>
            </thead>
            <tbody>
              {res.evppi.map((e) => (
                <tr key={e.assumption}>
                  <td>{nameOf(e.assumption)}</td>
                  <td className="num">{f(e.value)}</td>
                  <td className="num">{pct(e.share_of_evpi)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <table className="sobol" aria-label="Decision alternatives">
            <thead>
              <tr>
                <th scope="col">Alternative</th>
                <th scope="col" className="num">Expected {nameOf(res.output)}</th>
              </tr>
            </thead>
            <tbody>
              {res.alternatives.map((a, i) => (
                <tr key={i} className={i === res.best ? "best" : ""}>
                  <td>{Object.entries(a.decisions).map(([k, v]) => `${nameOf(k)} = ${fmt(v)}`).join(", ")}{i === res.best && <b> (best without more information)</b>}</td>
                  <td className="num">{fe(a.expected)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {res.warnings.map((w) => <p key={w} className="warn">{w}</p>)}
        </section>
      )}
    </div>
  );
}
