import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type Model, type RegressionReport } from "../api";
import { fmt, pValue } from "../format";

import { ErrorBanner } from "./ErrorBanner";
import { UseInModel, ident, unique } from "./UseInModel";

const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);

/// Linear or logistic regression on columns of a data file (the engine's `regression`), with
/// the coefficient table, fit statistics, residual checks and a plain-language reading.
export function RegressionView({ model = null, onChange = () => {} }: { model?: Model | null; onChange?: (m: Model) => void }) {
  const [file, setFile] = useState("");
  const [sheet, setSheet] = useState("");
  const [y, setY] = useState("");
  const [x, setX] = useState("");
  const [reference, setReference] = useState("");
  const [logistic, setLogistic] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<RegressionReport | null>(null);

  const choose = async () => {
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"] }] });
    if (typeof p === "string") setFile(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    try {
      const refs = Object.fromEntries(list(reference).map((r) => r.split("=").map((s) => s.trim())));
      setRes(await api.engineCall<RegressionReport>("regression", {
        file, y: y.trim(), x: list(x), logistic, reference: refs, ...(sheet ? { sheet } : {}),
      }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="output-view regression-view" data-testid="regression-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="data file" aria-label="Regression data file" />
        </label>
        {isTauri && <button onClick={choose}>Browse…</button>}
        <label className="field inline compact"><span>Sheet</span><input value={sheet} onChange={(e) => setSheet(e.target.value)} placeholder="first" aria-label="Regression sheet or table" style={{ width: 80 }} /></label>
      </div>
      <div className="certainty-bar">
        <label className="field inline compact"><span>Outcome</span><input value={y} onChange={(e) => setY(e.target.value)} aria-label="Outcome column" style={{ width: 110 }} /></label>
        <label className="field inline compact"><span>Predictors</span><input value={x} onChange={(e) => setX(e.target.value)} placeholder="col, col" aria-label="Predictor columns" style={{ width: 180 }} /></label>
        <label className="field inline compact"><span>Reference levels</span><input value={reference} onChange={(e) => setReference(e.target.value)} placeholder="col=level" aria-label="Reference levels" style={{ width: 120 }} /></label>
        <label className="field inline compact"><input type="checkbox" checked={logistic} onChange={(e) => setLogistic(e.target.checked)} /> <span>Logistic (binary outcome)</span></label>
        <button className="primary" onClick={run} disabled={busy || !file || !y.trim() || !list(x).length}>{busy ? "Fitting…" : "Fit"}</button>
      </div>
      <p className="hint">
        Least squares, or logistic regression for a yes/no outcome. Text columns are categories, each level compared with a reference level (the first in sorted order unless set). Same as <code>8ball regress</code>.
      </p>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          See how an outcome depends on other columns: enter a file, the outcome column and one or more predictor columns, then press Fit.
        </div>
      )}
      {res && (
        <section className="panel regression-result">
          <h3>
            {res.model === "logistic" ? `Logistic regression: P(${res.outcome} = ${res.event})` : `Linear regression of ${res.outcome}`}
            <span className="muted"> n = {res.n}{res.missing > 0 && ` · ${res.missing} row(s) with missing values dropped`}</span>
          </h3>
          <table className="sobol" aria-label="Regression coefficients">
            <thead>
              <tr>
                <th scope="col">Term</th>
                <th scope="col" className="num">Estimate</th>
                <th scope="col" className="num">Std. error</th>
                <th scope="col" className="num">{res.model === "logistic" ? "z" : "t"}</th>
                <th scope="col" className="num">p</th>
                <th scope="col" className="num">95% CI</th>
                {res.model === "logistic" && <th scope="col" className="num">Odds ratio</th>}
              </tr>
            </thead>
            <tbody>
              {res.coefficients.map((c) => (
                <tr key={c.term}>
                  <td>{c.term}</td>
                  <td className="num">{fmt(c.estimate)}</td>
                  <td className="num">{fmt(c.std_error)}</td>
                  <td className="num">{fmt(c.statistic)}</td>
                  <td className="num">{pValue(c.p_value)}</td>
                  <td className="num">{fmt(c.ci_low)} to {fmt(c.ci_high)}</td>
                  {res.model === "logistic" && <td className="num">{fmt(c.odds_ratio)}</td>}
                </tr>
              ))}
            </tbody>
          </table>
          {res.references.length > 0 && (
            <div className="muted">Reference levels: {res.references.map((r) => `${r.predictor} = ${r.level}`).join(" · ")}</div>
          )}
          <div className="fit-stats">
            {res.model === "logistic"
              ? <>McFadden pseudo-R² = {fmt(res.pseudo_r2)} · log-likelihood = {fmt(res.log_likelihood)} · LR test p = {pValue(res.lr_p_value!)} · {res.iterations} iterations</>
              : <>R² = {fmt(res.r2)} · adjusted R² = {fmt(res.adj_r2)} · F = {fmt(res.f)} on ({res.df_model}, {res.df_resid}) df, p = {pValue(res.f_p_value!)} · residual SE = {fmt(res.sigma)}</>}
          </div>
          {res.checks && res.checks.length > 0 && (
            <ul className="checks">
              {res.checks.map((c, i) => <li key={i} className={c.passed ? "" : "warn"}>{c.message}</li>)}
            </ul>
          )}
          <p className="interpretation">{res.interpretation}</p>
          {res.model === "linear" && (
            <UseInModel
              model={model}
              onChange={onChange}
              choices={res.coefficients.filter((c) => Number.isFinite(c.std_error) && c.std_error > 0).map((c) => ({ key: c.term, label: `${c.term} (${fmt(c.estimate)} ± ${fmt(c.std_error)})` }))}
              apply={(m, term) => {
                const c = res.coefficients.find((x) => x.term === term)!;
                m.assumptions ??= {};
                const a = unique(ident(`${res.outcome}_${term}`), m.assumptions);
                m.assumptions[a] = { label: `${term} effect on ${res.outcome}`, dist: { type: "normal", mean: c.estimate, sd: c.std_error } };
                return `Added ${a}: normal with the estimate as its mean and its standard error as spread.`;
              }}
            />
          )}
        </section>
      )}
    </div>
  );
}
