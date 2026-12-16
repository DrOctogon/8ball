import { useState } from "react";
import { api, errorText, type Model } from "../api";
import { currencyOf, displayName, fmt, formatterFor, statFormat } from "../format";
import { Banner } from "./ui";

type Props = { text: string; path: string | null; model: Model | null; errors: number };

/** `decision_table` result (crates/eightball-opt/src/tools.rs `DecisionTable`). */
type DecisionTable = {
  output: string; stat: { stat: string; p?: number; threshold?: number }; variables: string[];
  values: number[][]; cells: (number | null)[][]; best: Record<string, number>; best_value: number; trials: number;
};
type Band = { p05: number; p50: number; p95: number };
/** `two_dimensional_simulation` result (`TwoD`, without samples). */
type TwoD = { uncertain: string[]; outer: number; inner: number; outputs: { output: string; mean: Band; inner_p05: Band; inner_p95: Band }[]; notes: string[] };

const STATS = ["mean", "median", "std", "variance", "min", "max", "percentile", "prob_above", "prob_below", "cpk", "z_total", "defects_ppm", "cvar"];

const baseDir = (path: string | null) => (path ? path.replace(/[\\/][^\\/]*$/, "") : undefined);
const num = (s: string) => (s.trim() === "" ? undefined : Number(s));

/** A decision's range as written in the model. */
function rangeText(d: { type: string; [k: string]: unknown }): string {
  if (d.type === "categorical" || d.type === "discrete") return (d.values as unknown[]).join(", ");
  return `${d.min} … ${d.max}${d.step != null ? ` step ${d.step}` : ""}`;
}

/// What-if analyses shared with the CLI/MCP: a decision table over one or two decisions, and a
/// two-dimensional (uncertainty vs variability) simulation.
export function WhatIfView({ text, path, model, errors }: Props) {
  return (
    <div className="output-view whatif" data-testid="whatif-view">
      <DecisionTablePanel text={text} path={path} model={model} errors={errors} />
      <TwoDPanel text={text} path={path} model={model} errors={errors} />
    </div>
  );
}

function DecisionTablePanel({ text, path, model, errors }: Props) {
  const decisions = model?.decisions ?? {};
  const names = Object.keys(decisions);
  const outputs = Object.keys(model?.outputs ?? {});
  const [first, setFirst] = useState("");
  const [second, setSecond] = useState("");
  const [output, setOutput] = useState("");
  const [stat, setStat] = useState("mean");
  const [p, setP] = useState("0.5");
  const [threshold, setThreshold] = useState("0");
  const [points, setPoints] = useState(5);
  const [minimize, setMinimize] = useState(false);
  const [trials, setTrials] = useState("");
  const [seed, setSeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [table, setTable] = useState<DecisionTable | null>(null);

  if (!names.length) {
    return (
      <section className="panel">
        <h3>Decision table</h3>
        <p className="muted">This model has no decision variables. Add a <code>decisions</code> section, or open the <b>Seasonal inventory order</b> template.</p>
      </section>
    );
  }
  const v1 = names.includes(first) ? first : names[0];
  const v2 = second !== v1 && names.includes(second) ? second : "";
  const out = outputs.includes(output) ? output : outputs[0] ?? "";

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      setTable(await api.engineCall<DecisionTable>("decision_table", {
        model: text, base_dir: baseDir(path), variables: v2 ? [v1, v2] : [v1], output: out, stat, points, minimize,
        ...(stat === "percentile" ? { p: num(p) } : {}),
        ...(stat.startsWith("prob_") ? { threshold: num(threshold) } : {}),
        ...(trials ? { trials: Number(trials) } : {}),
        ...(seed ? { seed: Number(seed) } : {}),
      }));
    } catch (e) {
      setTable(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  // Categorical decisions are swept as 1-based indices.
  const label = (name: string, v: number) => {
    const d = decisions[name];
    return d?.type === "categorical" ? String((d.values as string[])[Math.round(v) - 1] ?? v) : fmt(v);
  };

  return (
    <section className="panel">
      <h3>Decision table <span className="muted">every cell simulated with the same seed (common random numbers)</span></h3>
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Decision</span>
          <select value={v1} onChange={(e) => setFirst(e.target.value)} aria-label="First decision">
            {names.map((n) => <option key={n} value={n}>{displayName(model, n).primary}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Across</span>
          <select value={v2} onChange={(e) => setSecond(e.target.value)} aria-label="Second decision">
            <option value="">— none —</option>
            {names.filter((n) => n !== v1).map((n) => <option key={n} value={n}>{displayName(model, n).primary}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Values each</span>
          <input type="number" min={2} value={points} onChange={(e) => setPoints(Math.max(2, Number(e.target.value) || 2))} aria-label="Values per decision" style={{ width: 56 }} />
        </label>
      </div>
      <p className="hint">
        {[v1, v2].filter(Boolean).map((n) => <span key={n}><code>{n}</code>: {rangeText(decisions[n])}. </span>)}
        Evenly spaced values over each range (every allowed value when there are few); at most 400 cells.
      </p>
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Output</span>
          <select value={out} onChange={(e) => setOutput(e.target.value)} aria-label="Table output">
            {outputs.map((o) => <option key={o} value={o}>{displayName(model, o).primary}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Statistic</span>
          <select value={stat} onChange={(e) => setStat(e.target.value)} aria-label="Table statistic">
            {STATS.map((s) => <option key={s}>{s}</option>)}
          </select>
        </label>
        {stat === "percentile" && (
          <label className="field inline compact"><span>p</span><input value={p} onChange={(e) => setP(e.target.value)} aria-label="Percentile p (0–1)" style={{ width: 56 }} /></label>
        )}
        {stat.startsWith("prob_") && (
          <label className="field inline compact"><span>Threshold</span><input value={threshold} onChange={(e) => setThreshold(e.target.value)} aria-label="Threshold" style={{ width: 80 }} /></label>
        )}
        <label className="check" style={{ margin: 0 }}>
          <input type="checkbox" checked={minimize} onChange={(e) => setMinimize(e.target.checked)} /> Lower is better
        </label>
        <label className="field inline compact">
          <span>Trials</span>
          <input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} placeholder={String(model?.settings?.trials ?? 1000)} aria-label="Decision table trials" style={{ width: 70 }} />
        </label>
        <label className="field inline compact">
          <span>Seed</span>
          <input value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^\d]/g, ""))} placeholder={model?.settings?.seed?.toString() ?? "random"} aria-label="Decision table seed" style={{ width: 70 }} />
        </label>
        <button className="primary" onClick={run} disabled={busy || errors > 0 || !out}>{busy ? "Simulating…" : "Run table"}</button>
      </div>
      {error && <Banner tone="bad"><pre>{error}</pre></Banner>}
      {table && <TableResult table={table} minimize={minimize} label={label} format={statFormat(table.stat.stat, model?.outputs?.[table.output]?.format)} outputLabel={displayName(model, table.output).primary} currency={currencyOf(model)} />}
    </section>
  );
}

function TableResult({ table, minimize, label, format, currency, outputLabel }: { table: DecisionTable; minimize: boolean; label: (name: string, v: number) => string; format?: string; currency?: string; outputLabel: string }) {
  const [rowVar, colVar] = table.variables;
  const finite = table.cells.flat().filter((x): x is number => x != null && Number.isFinite(x));
  const lo = Math.min(...finite), hi = Math.max(...finite);
  const fo = formatterFor([...finite, table.best_value], { format, currency });
  // Greener is better; text keeps the theme colour, so contrast stays readable.
  const shade = (x: number | null) => {
    if (x == null || !Number.isFinite(x) || hi === lo) return undefined;
    const t = (x - lo) / (hi - lo);
    return `color-mix(in srgb, var(--ok) ${Math.round(5 + 30 * (minimize ? 1 - t : t))}%, transparent)`;
  };
  const isBest = (i: number, j: number) =>
    table.best[rowVar] === table.values[0][i] && (!colVar || table.best[colVar] === table.values[1][j]);
  const statText = `${table.stat.stat}${table.stat.p != null ? ` p=${table.stat.p}` : ""}${table.stat.threshold != null ? ` (${table.stat.threshold})` : ""}`;
  return (
    <>
      <div className="lead-line">
        Best: {Object.entries(table.best).map(([k, v]) => `${k} = ${label(k, v)}`).join(", ")} → <b data-testid="decision-best">{fo.value(table.best_value)}</b>
        <span className="muted" style={{ fontWeight: 400 }}> · {statText} of {outputLabel} · {table.trials.toLocaleString()} trials per cell</span>
      </div>
      <table className="sobol decision-table" aria-label="Decision table">
        <thead>
          <tr>
            <th scope="col">{colVar ? `${rowVar} ↓ · ${colVar} →` : rowVar}</th>
            {colVar ? table.values[1].map((v) => <th scope="col" key={v} className="num">{label(colVar, v)}</th>) : <th scope="col" className="num">{statText}</th>}
          </tr>
        </thead>
        <tbody>
          {table.values[0].map((v, i) => (
            <tr key={v}>
              <th scope="row">{label(rowVar, v)}</th>
              {table.cells[i].map((x, j) => (
                <td key={j} className={`num ${isBest(i, j) ? "best" : ""}`} style={{ background: shade(x) }} title={isBest(i, j) ? "best cell" : undefined}>
                  {isBest(i, j) && <span className="best-mark">★ <span className="sr-only">best </span></span>}
                  {fo.value(x)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

function TwoDPanel({ text, path, model, errors }: Props) {
  const assumptions = Object.keys(model?.assumptions ?? {});
  const [uncertain, setUncertain] = useState<string[]>([]);
  const [outer, setOuter] = useState(50);
  const [inner, setInner] = useState(1000);
  const [seed, setSeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<TwoD | null>(null);
  const chosen = uncertain.filter((a) => assumptions.includes(a));

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      setRes(await api.engineCall<TwoD>("two_dimensional_simulation", {
        model: text, base_dir: baseDir(path), uncertain: chosen, outer, inner, ...(seed ? { seed: Number(seed) } : {}),
      }));
    } catch (e) {
      setRes(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="panel">
      <h3>Two-dimensional simulation <span className="muted">uncertainty (what we do not know) vs variability (what varies trial to trial)</span></h3>
      {assumptions.length < 2 ? (
        <p className="muted">Needs at least two assumptions: one uncertain, the rest varying.</p>
      ) : (
        <>
          <fieldset className="uncertain-pick checks">
            <legend className="muted">Uncertainty assumptions (fixed within each inner simulation; the rest is variability)</legend>
            {assumptions.map((a) => (
              <label key={a} className="check">
                <input type="checkbox" checked={chosen.includes(a)} onChange={(e) => setUncertain(e.target.checked ? [...chosen, a] : chosen.filter((x) => x !== a))} /> {displayName(model, a).primary}{displayName(model, a).secondary && <> <code className="muted">{a}</code></>}
              </label>
            ))}
          </fieldset>
          <div className="certainty-bar">
            <label className="field inline compact"><span>Outer draws</span><input type="number" min={2} value={outer} onChange={(e) => setOuter(Math.max(2, Number(e.target.value) || 2))} aria-label="Outer draws" style={{ width: 64 }} /></label>
            <label className="field inline compact"><span>Inner trials</span><input type="number" min={2} value={inner} onChange={(e) => setInner(Math.max(2, Number(e.target.value) || 2))} aria-label="Inner trials" style={{ width: 72 }} /></label>
            <label className="field inline compact">
              <span>Seed</span>
              <input value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^\d]/g, ""))} placeholder={model?.settings?.seed?.toString() ?? "random"} aria-label="2D seed" style={{ width: 70 }} />
            </label>
            <button className="primary" onClick={run} disabled={busy || errors > 0 || !chosen.length || chosen.length === assumptions.length}>{busy ? "Simulating…" : "Run 2D"}</button>
          </div>
        </>
      )}
      {error && <Banner tone="bad"><pre>{error}</pre></Banner>}
      {res && (
        <>
          <div className="hint">{res.outer} outer draws of {res.uncertain.join(", ")} · {res.inner.toLocaleString()} inner trials each. Each row is an inner statistic; the columns are its P5 / P50 / P95 across the outer draws.</div>
          <table className="sobol" aria-label="2D simulation">
            <thead>
              <tr><th scope="col">Output</th><th scope="col">Inner statistic</th><th scope="col" className="num">P5</th><th scope="col" className="num">P50</th><th scope="col" className="num">P95</th></tr>
            </thead>
            <tbody>
              {res.outputs.flatMap((o) => {
                const fo = formatterFor((["mean", "inner_p05", "inner_p95"] as const).flatMap((k) => [o[k].p05, o[k].p50, o[k].p95]), { format: model?.outputs?.[o.output]?.format, currency: currencyOf(model) });
                return ([["mean", "mean"], ["inner_p05", "P5"], ["inner_p95", "P95"]] as const).map(([k, name], i) => (
                  <tr key={o.output + k} data-row={`${o.output}:${k}`}>
                    <td>{i === 0 ? displayName(model, o.output).primary : ""}</td>
                    <td>{name}</td>
                    <td className="num">{fo.value(o[k].p05)}</td>
                    <td className="num">{fo.value(o[k].p50)}</td>
                    <td className="num">{fo.value(o[k].p95)}</td>
                  </tr>
                ));
              })}
            </tbody>
          </table>
          {res.notes.map((n) => <p key={n} className="hint">{n}</p>)}
        </>
      )}
    </section>
  );
}
