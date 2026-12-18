import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type ElasticityReport, type LiftReport, type Model, type RegressionReport } from "../api";
import { fmt, pct, pValue } from "../format";

import { ErrorBanner } from "./ErrorBanner";
import { UseInModel, ident, relativeTo, unique } from "./UseInModel";

type Kind = "elasticity" | "lift";
const DATA = ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"];

function Coefficients({ fit, label }: { fit: RegressionReport; label: string }) {
  return (
    <>
      <table className="sobol" aria-label={label}>
        <thead>
          <tr>
            <th scope="col">Term</th>
            <th scope="col" className="num">Estimate</th>
            <th scope="col" className="num">Std. error</th>
            <th scope="col" className="num">p</th>
            <th scope="col" className="num">95% CI</th>
          </tr>
        </thead>
        <tbody>
          {fit.coefficients.map((c) => (
            <tr key={c.term}>
              <td>{c.term}</td>
              <td className="num">{fmt(c.estimate)}</td>
              <td className="num">{fmt(c.std_error)}</td>
              <td className="num">{pValue(c.p_value)}</td>
              <td className="num">{fmt(c.ci_low)} to {fmt(c.ci_high)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="fit-stats">R² = {fmt(fit.r2)} · adjusted R² = {fmt(fit.adj_r2)} · residual SE = {fmt(fit.sigma)} · {fit.df_resid} residual df</div>
    </>
  );
}

/// Price elasticity or promotion lift from a sales history (the engine's `estimate_elasticity`
/// and `estimate_lift`), as `8ball estimate` prints it.
export function EstimateView({ model = null, path = null, onChange = () => {} }: { model?: Model | null; path?: string | null; onChange?: (m: Model) => void }) {
  const [kind, setKind] = useState<Kind>("elasticity");
  const [file, setFile] = useState("");
  const [sheet, setSheet] = useState("");
  const [units, setUnits] = useState("units");
  const [price, setPrice] = useState("price");
  const [promotion, setPromotion] = useState("");
  const [depth, setDepth] = useState("");
  const [time, setTime] = useState("");
  const [seasonality, setSeasonality] = useState("none");
  const [holidays, setHolidays] = useState("");
  const [dipPeriods, setDipPeriods] = useState(0);
  const [trend, setTrend] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<{ kind: Kind; r: ElasticityReport | LiftReport } | null>(null);
  // The settings the shown result was computed with.
  const [ran, setRan] = useState<{ kind: Kind; file: string; sheet: string; time: string; units: string; price: string; promotion: string; depth: string; seasonality: string; holidays: string; trend: boolean; dipPeriods: number } | null>(null);

  const browse = async (set: (p: string) => void) => {
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: DATA }] });
    if (typeof p === "string") set(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    const opt = (k: string, v: string) => (v.trim() ? { [k]: v.trim() } : {});
    const common = { file, units: units.trim(), seasonality, ...opt("time", time), ...opt("holidays", holidays), ...opt("sheet", sheet) };
    try {
      const r = kind === "elasticity"
        ? await api.engineCall<ElasticityReport>("estimate_elasticity", { ...common, price: price.trim(), ...opt("promotion", promotion), ...opt("depth", depth) })
        : await api.engineCall<LiftReport>("estimate_lift", { ...common, promotion: promotion.trim(), trend, dip_periods: dipPeriods });
      setRes({ kind, r });
      setRan({ kind, file, sheet: sheet.trim(), time: time.trim(), units: units.trim(), price: price.trim(), promotion: promotion.trim(), depth: depth.trim(), seasonality, holidays: holidays.trim(), trend, dipPeriods });
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const ready = file && units.trim() && (kind === "elasticity" ? price.trim() : promotion.trim());
  // Add the data, an `estimates:` entry and an assumption drawing `parameter` from the estimate: all from
  // the settings the shown result was computed with, reusing entries the model already has.
  const useParameter = (m: Model, parameter: string) => {
    if (!ran) return "";
    const dataSec = (m.data ??= {}) as Record<string, Record<string, unknown>>;
    const estSec = ((m as Record<string, unknown>).estimates ??= {}) as Record<string, unknown>;
    const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
    const dataEntry = (f: string, name: string, extra: Record<string, unknown>) => {
      const entry = { source: relativeTo(f, path), ...extra };
      const found = Object.keys(dataSec).find((k) => same(dataSec[k], entry));
      if (found) return found;
      const k = unique(name, dataSec);
      dataSec[k] = entry;
      return k;
    };
    const d = dataEntry(ran.file, ident(ran.file.split(/[/\\]/).pop()!.replace(/\.[^.]*$/, "")), { ...(ran.time ? { time: ran.time } : {}), ...(ran.sheet ? { table: ran.sheet } : {}) });
    // The holidays file's date column is found by the engine, as the command line does.
    const h = ran.holidays ? dataEntry(ran.holidays, "holidays", {}) : undefined;
    const opt = (k: string, v: string) => (v ? { [k]: v } : {});
    const spec = ran.kind === "elasticity"
      ? { kind: ran.kind, data: d, units: ran.units, price: ran.price, ...opt("promotion", ran.promotion), ...opt("depth", ran.depth), seasonality: ran.seasonality, ...(h ? { holidays: h } : {}) }
      : { kind: ran.kind, data: d, units: ran.units, promotion: ran.promotion, seasonality: ran.seasonality, trend: ran.trend, dip_periods: ran.dipPeriods, ...(h ? { holidays: h } : {}) };
    let est = Object.keys(estSec).find((k) => same(estSec[k], spec));
    if (!est) {
      est = unique(`${ran.kind}_estimate`, estSec);
      estSec[est] = spec;
    }
    m.assumptions ??= {};
    const a = unique(ident(parameter), m.assumptions);
    m.assumptions[a] = { label: parameter, from_estimate: { estimate: est, parameter } };
    return `Added ${a}, drawn from the ${parameter} estimate.`;
  };
  const e = res?.kind === "elasticity" ? (res.r as ElasticityReport) : null;
  const l = res?.kind === "lift" ? (res.r as LiftReport) : null;
  return (
    <div className="output-view estimate-view" data-testid="estimate-view">
      <div className="certainty-bar">
        <select aria-label="Estimate kind" value={kind} onChange={(ev) => { setKind(ev.target.value as Kind); setRes(null); }}>
          <option value="elasticity">Price elasticity</option>
          <option value="lift">Promotion lift</option>
        </select>
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(ev) => setFile(ev.target.value)} placeholder="sales history" aria-label="Sales data file" />
        </label>
        {isTauri && <button onClick={() => browse(setFile)}>Browse…</button>}
        <label className="field inline compact"><span>Sheet</span><input value={sheet} onChange={(ev) => setSheet(ev.target.value)} placeholder="first" aria-label="Estimate sheet or table" style={{ width: 80 }} /></label>
      </div>
      <div className="certainty-bar">
        <label className="field inline compact"><span>Units</span><input value={units} onChange={(ev) => setUnits(ev.target.value)} aria-label="Units column" style={{ width: 90 }} /></label>
        {kind === "elasticity" && <label className="field inline compact"><span>Price</span><input value={price} onChange={(ev) => setPrice(ev.target.value)} aria-label="Price column" style={{ width: 90 }} /></label>}
        <label className="field inline compact"><span>Promotion</span><input value={promotion} onChange={(ev) => setPromotion(ev.target.value)} placeholder={kind === "lift" ? "flag column" : "optional"} aria-label="Promotion column" style={{ width: 100 }} /></label>
        {kind === "elasticity" && <label className="field inline compact"><span>Depth</span><input value={depth} onChange={(ev) => setDepth(ev.target.value)} placeholder="optional" aria-label="Promotion depth column" style={{ width: 90 }} /></label>}
        <label className="field inline compact"><span>Date</span><input value={time} onChange={(ev) => setTime(ev.target.value)} placeholder="auto" aria-label="Date column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Seasonality</span>
          <select aria-label="Seasonality" value={seasonality} onChange={(ev) => setSeasonality(ev.target.value)}>
            <option value="none">None</option>
            <option value="month">Month</option>
            <option value="week">Week of year</option>
          </select>
        </label>
      </div>
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Holidays</span>
          <input className="path-input" value={holidays} onChange={(ev) => setHolidays(ev.target.value)} placeholder="optional file of dates" aria-label="Holidays file" />
        </label>
        {isTauri && <button onClick={() => browse(setHolidays)}>Browse…</button>}
        {kind === "lift" && (
          <>
            <label className="field inline compact"><span>Dip periods</span><input type="number" min={0} value={dipPeriods} onChange={(ev) => setDipPeriods(Math.max(0, Number(ev.target.value) || 0))} aria-label="Dip periods" style={{ width: 60 }} /></label>
            <label className="field inline compact"><input type="checkbox" checked={trend} onChange={(ev) => setTrend(ev.target.checked)} /> <span>Trend in the baseline</span></label>
          </>
        )}
        <button className="primary" onClick={run} disabled={busy || !ready}>{busy ? "Estimating…" : "Estimate"}</button>
      </div>
      <p className="hint">
        {kind === "elasticity"
          ? "Log-log regression of units on price, with optional promotion, seasonality and holiday terms. Units and prices must be positive."
          : "A baseline (trend, seasonality, holidays) fitted to unpromoted periods; each run of promoted periods is one promotion, measured against it, and the periods after it show the pantry-loading dip."}{" "}
        Rows are periods in time order. Same as <code>8ball estimate</code>. <b>Use in model</b> under the result adds it as an assumption.
      </p>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          Estimate how demand responds to price, or how much promotions lift sales, from a sales history: enter a file and its columns, then press Estimate.
        </div>
      )}
      {e && (
        <section className="panel estimate-result">
          <h3>
            Price elasticity {fmt(e.elasticity.estimate)} <span className="muted">95% CI {fmt(e.elasticity.ci_low)} to {fmt(e.elasticity.ci_high)} · SE {fmt(e.elasticity.std_error)} · n = {e.n}{e.missing > 0 && ` · ${e.missing} row(s) with missing values dropped`}</span>
          </h3>
          <Coefficients fit={e.regression} label="Elasticity regression" />
          <p className="interpretation">{e.interpretation}</p>
          <UseInModel model={model} onChange={onChange} choices={[{ key: "elasticity", label: "Price elasticity" }, ...e.regression.coefficients.filter((c) => c.term !== "log_price" && c.term !== "const" && c.term !== "intercept").map((c) => ({ key: c.term, label: c.term }))]} apply={useParameter} />
        </section>
      )}
      {l && (
        <section className="panel estimate-result">
          <h3>
            Average lift {pct(l.average_lift.estimate)} <span className="muted">95% CI {pct(l.average_lift.ci_low)} to {pct(l.average_lift.ci_high)} · {l.average_lift.n} promotions{l.average_dip && ` · dip ${pct(l.average_dip.estimate)} (${pct(l.average_dip.ci_low)} to ${pct(l.average_dip.ci_high)})`}</span>
          </h3>
          <table className="sobol" aria-label="Promotions">
            <thead>
              <tr>
                <th scope="col">Start</th>
                <th scope="col">End</th>
                <th scope="col" className="num">Units</th>
                <th scope="col" className="num">Baseline</th>
                <th scope="col" className="num">Lift</th>
                <th scope="col" className="num">Dip after</th>
              </tr>
            </thead>
            <tbody>
              {l.promotions.map((p) => (
                <tr key={p.start}>
                  <td>{p.start}</td>
                  <td>{p.end}</td>
                  <td className="num">{fmt(p.units)}</td>
                  <td className="num">{fmt(p.baseline)}</td>
                  <td className="num">{pct(p.lift)}</td>
                  <td className="num">{p.dip == null ? "—" : pct(p.dip)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <h4>Baseline <span className="muted">fitted to {l.baseline_periods} unpromoted periods</span></h4>
          <Coefficients fit={l.baseline} label="Baseline regression" />
          <p className="interpretation">{l.interpretation}</p>
          <UseInModel model={model} onChange={onChange} choices={[{ key: "average_lift", label: "Average lift" }, ...(l.average_dip ? [{ key: "average_dip", label: "Average dip after" }] : [])]} apply={useParameter} />
        </section>
      )}
    </div>
  );
}
