import { useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri } from "../api";
import { fmt, pct } from "../format";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

type Coverage = { level: number; model: number | null; model_n: number; conformal: number | null; conformal_n: number };
type Issue = { code: string; severity: "warning" | "error"; message: string };
type PanelSeries = {
  id: string;
  error?: string;
  quality?: Issue[];
  best?: { method: string; validation: { wape: number; smape: number; mase: number } };
  ranking?: { method: string; score: number }[];
  forecast?: { period: string; forecast: number; lower: number; upper: number }[];
  calibration?: { interval_method: string; min_windows: number; coverage: Coverage[]; note?: string } | null;
  learned_ensemble?: { kept: boolean; reason: string } | null;
  demand?: { class: string; adi: number; cv2: number } | null;
};
type PanelResult = {
  summary: { series: number; failed: number; flagged: number; wins: [string, number][]; wape: number; smape: number; coverage?: Coverage[] };
  series: PanelSeries[];
};
type Reconciled = {
  method: string; labels: string[]; interval?: number | null; notes: string[];
  series: { id: string; children: string[]; forecast: number[]; base?: number[]; lower?: number[]; upper?: number[] }[];
};
type HierarchyResult = { reconciliation: Reconciled; notes: string[]; nodes: { id: string; method: string }[] };

const MEASURES = ["mase", "wape", "smape", "rmse", "mad", "mape", "crps"] as const;
const RECONCILE = [
  ["mint_shrink", "MinT (shrinkage)"],
  ["wls_var", "WLS variance"],
  ["wls_struct", "WLS structural"],
  ["ols", "OLS projection"],
  ["bottom_up", "Bottom-up"],
  ["top_down", "Top-down (forecast proportions)"],
  ["middle_out", "Middle-out"],
] as const;
// Reconciling existing forecasts has no residuals, so variance-based weights need "from data".
const NEEDS_RESIDUALS = new Set(["mint_shrink", "wls_var"]);

/** "parent,child" lines → edges. */
function parseEdges(text: string): { parent: string; child: string }[] {
  return text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith("#"))
    .map((l) => {
      const [parent, child] = l.split(/\s*[,>]\s*/);
      if (!parent || !child) throw new Error(`hierarchy line "${l}" needs "parent,child"`);
      return { parent, child };
    });
}

/// Many-series forecasting from a long-format file: rolling backtests with per-series method
/// choice, interval coverage, data-quality findings, and hierarchy reconciliation.
export function PanelView() {
  const [file, setFile] = useState("");
  const [id, setId] = useState("id");
  const [value, setValue] = useState("");
  const [time, setTime] = useState("");
  const [horizon, setHorizon] = useState(6);
  const [backtest, setBacktest] = useState(12);
  const [stride, setStride] = useState(1);
  const [measure, setMeasure] = useState<(typeof MEASURES)[number]>("mase");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<PanelResult | null>(null);
  const [edges, setEdges] = useState("");
  const [method, setMethod] = useState<(typeof RECONCILE)[number][0]>("mint_shrink");
  const [fromData, setFromData] = useState(true);
  const [recNotes, setRecNotes] = useState<string[]>([]);
  const [level, setLevel] = useState(1);
  const [rec, setRec] = useState<Reconciled | null>(null);

  const choose = async () => {
    if (!isTauri) return;
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "ods", "json", "parquet", "sqlite", "db"] }] });
    if (typeof p === "string") setFile(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setRec(null);
    try {
      const r = await api.engineCall<PanelResult>("forecast_data", {
        file, id, horizon, measure,
        ...(value ? { value } : {}),
        ...(time ? { time } : {}),
        ...(backtest > 0 ? { backtest_length: backtest, stride } : {}),
      });
      setRes(r);
    } catch (e) {
      setRes(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const reconcile = async () => {
    if (!res) return;
    setError(null);
    try {
      const hierarchy = parseEdges(edges);
      if (fromData) {
        const h = await api.engineCall<HierarchyResult>("forecast_hierarchy", {
          file, id, hierarchy, horizon, measure, method, paths: 1000,
          ...(value ? { value } : {}),
          ...(time ? { time } : {}),
          ...(backtest > 0 ? { backtest_length: backtest, stride } : {}),
          ...(method === "middle_out" ? { level } : {}),
        });
        setRec(h.reconciliation);
        setRecNotes([...h.notes, ...h.reconciliation.notes]);
        return;
      }
      if (NEEDS_RESIDUALS.has(method)) throw new Error("MinT and WLS variance need residuals: tick “Forecast every level from the data”.");
      const nodes = new Set(hierarchy.flatMap((e) => [e.parent, e.child]));
      const parents = new Set(hierarchy.map((e) => e.parent));
      const needed = method === "bottom_up" ? [...nodes].filter((n) => !parents.has(n)) : [...nodes];
      const series = needed.map((n) => {
        const s = res.series.find((x) => x.id === n);
        if (!s?.forecast) throw new Error(`no forecast for '${n}'${s?.error ? `: ${s.error}` : ""}`);
        return { id: n, labels: s.forecast.map((f) => f.period), forecast: s.forecast.map((f) => f.forecast) };
      });
      const r = await api.engineCall<Reconciled>("reconcile_forecasts", { hierarchy, series, method, ...(method === "middle_out" ? { level } : {}) });
      setRec(r);
      setRecNotes(r.notes);
    } catch (e) {
      setRec(null);
      setError(e instanceof Error ? e.message : errorText(e));
    }
  };

  const shown = useMemo(() => rec?.labels.slice(0, 4) ?? [], [rec]);

  return (
    <div className="output-view" data-testid="panel-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="long-format data file" aria-label="Panel data file" />
        </label>
        {isTauri && <button onClick={choose}>Browse…</button>}
        <label className="field inline compact"><span>ID column</span><input value={id} onChange={(e) => setId(e.target.value)} aria-label="ID column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Value</span><input value={value} onChange={(e) => setValue(e.target.value)} placeholder="auto" aria-label="Value column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Time</span><input value={time} onChange={(e) => setTime(e.target.value)} placeholder="auto" aria-label="Time column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Horizon</span><input type="number" min={1} value={horizon} onChange={(e) => setHorizon(Math.max(1, Number(e.target.value) || 1))} aria-label="Horizon" style={{ width: 56 }} /></label>
        <label className="field inline compact"><span>Backtest</span><input type="number" min={0} value={backtest} onChange={(e) => setBacktest(Math.max(0, Number(e.target.value) || 0))} aria-label="Backtest length" style={{ width: 56 }} /></label>
        <label className="field inline compact"><span>Stride</span><input type="number" min={1} value={stride} onChange={(e) => setStride(Math.max(1, Number(e.target.value) || 1))} aria-label="Stride" style={{ width: 48 }} /></label>
        <label className="field inline compact">
          <span>Rank by</span>
          <select value={measure} onChange={(e) => setMeasure(e.target.value as typeof measure)} aria-label="Panel error measure">
            {MEASURES.map((m) => <option key={m} value={m}>{m === "smape" ? "sMAPE" : m.toUpperCase()}</option>)}
          </select>
        </label>
        <button className="primary" onClick={run} disabled={busy || !file || !id} data-testid="panel-run">{busy ? "Forecasting…" : "Forecast panel"}</button>
      </div>
      <p className="hint">
        Backtest 0 ranks on in-sample errors. With a backtest, each series is refit at every origin; intervals become split-conformal once every lead has 10+ errors. <Help term="conformal" label="a conformal interval" />
      </p>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          Forecast many series at once (stores, products, regions). Enter a long-format file with one row per series and date, name its ID column, then press Forecast panel.
        </div>
      )}
      {res && (
        <>
          <section className="panel" data-testid="panel-summary">
            <h3>Summary</h3>
            <dl className="stats-grid">
              <div className="stat"><dt>Series</dt><dd>{res.summary.series}</dd></div>
              <div className="stat"><dt>Failed</dt><dd>{res.summary.failed}</dd></div>
              <div className="stat"><dt>Data findings</dt><dd>{res.summary.flagged}</dd></div>
              <div className="stat"><dt>Pooled WAPE</dt><dd>{fmt(res.summary.wape, { digits: 2 })}%</dd></div>
              <div className="stat"><dt>Pooled sMAPE</dt><dd>{fmt(res.summary.smape, { digits: 2 })}%</dd></div>
            </dl>
            <p className="muted">Wins: {res.summary.wins.map(([m, n]) => `${m} ${n}`).join(" · ")}</p>
            {res.summary.coverage && res.summary.coverage.length > 0 && (
              <table className="sobol" data-testid="panel-coverage">
                <thead><tr><th>Interval</th><th>Model coverage</th><th>Conformal coverage</th></tr></thead>
                <tbody>
                  {res.summary.coverage.map((c) => (
                    <tr key={c.level}><td>{pct(c.level, 0)}</td><td>{c.model == null ? "—" : `${pct(c.model)} (n ${c.model_n})`}</td><td>{c.conformal == null ? "—" : `${pct(c.conformal)} (n ${c.conformal_n})`}</td></tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>
          <section className="panel">
            <h3>Series</h3>
            <table className="sobol" data-testid="panel-series">
              <thead><tr><th>ID</th><th>Best method</th><th>Score</th><th>Interval</th><th>Demand</th><th>Data</th><th>Next</th></tr></thead>
              <tbody>
                {res.series.map((s) => (
                  <tr key={s.id}>
                    <td>{s.id}</td>
                    {s.error ? (
                      <td colSpan={6} className="warn">{s.error}</td>
                    ) : (
                      <>
                        <td title={s.learned_ensemble ? `Learned ensemble: ${s.learned_ensemble.reason}` : undefined}>{s.best?.method}</td>
                        <td>{fmt(s.ranking?.[0]?.score)}</td>
                        <td title={s.calibration?.note}>{s.calibration?.interval_method ?? "model"}</td>
                        <td>{s.demand ? `${s.demand.class}` : ""}</td>
                        <td title={s.quality?.map((q) => q.message).join("\n")}>{s.quality?.length ? `${s.quality.length} finding(s)` : ""}</td>
                        <td>{s.forecast?.[0] ? `${fmt(s.forecast[0].forecast)} [${fmt(s.forecast[0].lower)}, ${fmt(s.forecast[0].upper)}]` : ""}</td>
                      </>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
          <section className="panel">
            <h3>Reconcile a hierarchy</h3>
            <label className="field">
              <span>Edges, one "parent,child" per line</span>
              <textarea value={edges} onChange={(e) => setEdges(e.target.value)} rows={4} aria-label="Hierarchy edges" placeholder={"total,north\ntotal,south\nnorth,shop_a"} />
            </label>
            <div className="certainty-bar">
              <select value={method} onChange={(e) => setMethod(e.target.value as typeof method)} aria-label="Reconciliation method">
                {RECONCILE.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
              </select>
              {method === "middle_out" && (
                <label className="field inline compact"><span>Level</span><input type="number" min={0} value={level} onChange={(e) => setLevel(Math.max(0, Number(e.target.value) || 0))} aria-label="Middle-out level" style={{ width: 48 }} /></label>
              )}
              <label className="check" style={{ margin: 0 }}>
                <input type="checkbox" checked={fromData} onChange={(e) => setFromData(e.target.checked)} /> Forecast every level from the data
              </label>
              <button onClick={reconcile} disabled={!edges.trim()} data-testid="panel-reconcile">Reconcile</button>
            </div>
            <p className="hint">
              {fromData
                ? "Parents are forecast from the summed leaf histories; joint paths resample residuals at the same dates for every node, so intervals stay coherent."
                : "Reconciles the point forecasts above (no intervals). MinT and WLS variance need “from the data”."}
            </p>
            {rec && (
              <table className="sobol" data-testid="panel-reconciled">
                <thead><tr><th>Node</th>{shown.map((l) => <th key={l}>{l}</th>)}{rec.interval ? <th>{pct(rec.interval, 0)} interval ({shown[0]})</th> : null}</tr></thead>
                <tbody>
                  {rec.series.map((s) => (
                    <tr key={s.id}>
                      <td>{s.children.length ? <b>{s.id}</b> : s.id}</td>
                      {shown.map((l, k) => (
                        <td key={l} title={s.base ? `base ${fmt(s.base[k])}` : undefined}>{fmt(s.forecast[k])}{s.base && Math.abs(s.base[k] - s.forecast[k]) > 1e-9 ? <span className="muted"> ({s.forecast[k] > s.base[k] ? "+" : "−"}{fmt(Math.abs(s.forecast[k] - s.base[k]))})</span> : null}</td>
                      ))}
                      {rec.interval && s.lower && s.upper ? <td>[{fmt(s.lower[0])}, {fmt(s.upper[0])}]</td> : null}
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            {rec && recNotes.map((n) => <p key={n} className="hint">{n}</p>)}
          </section>
        </>
      )}
    </div>
  );
}
