import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type Dist, type Model } from "../api";
import { describeDist } from "../dists";
import { fmt } from "../format";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

/** MCP `fit_distribution` (crates/eightball-stats/src/fit.rs `FitResult`); `null` where a fit has no score. */
type Fit = { dist: Dist; params: number; aic: number | null; bic: number | null; ks: number; ks_p_value: number; anderson_darling: number; ranked: boolean };
type RankBy = "anderson_darling" | "kolmogorov_smirnov" | "aic" | "bic";

/// Results → Fit to data: rank distributions for a column of observed values (`8ball fit`,
/// MCP `fit_distribution`) and put the chosen one into an assumption.
export function FitView({ model, onChange }: { model: Model | null; onChange: (m: Model) => void }) {
  const [file, setFile] = useState("");
  const [column, setColumn] = useState("");
  const [rank, setRank] = useState<RankBy>("anderson_darling");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<{ n: number; fits: Fit[] } | null>(null);
  const assumptions = Object.keys(model?.assumptions ?? {});
  const [target, setTarget] = useState("");
  const into = assumptions.includes(target) ? target : assumptions[0] ?? "";
  const [used, setUsed] = useState<string | null>(null);

  const choose = async () => {
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"] }] });
    if (typeof p === "string") setFile(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    setUsed(null);
    try {
      setRes(await api.engineCall<{ n: number; fits: Fit[] }>("fit_distribution", { file, rank_by: rank, ...(column.trim() ? { column: column.trim() } : {}) }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const use = (f: Fit) => {
    if (!model || !into) return;
    const m: Model = JSON.parse(JSON.stringify(model));
    m.assumptions![into] = { ...m.assumptions![into], dist: f.dist };
    onChange(m);
    setUsed(`${into} now uses ${describeDist(f.dist)}.`);
  };

  return (
    <div className="output-view" data-testid="fit-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="data file" aria-label="Data file to fit" />
        </label>
        {isTauri && <button onClick={choose}>Browse…</button>}
        <label className="field inline compact"><span>Column</span><input value={column} onChange={(e) => setColumn(e.target.value)} placeholder="first numeric" aria-label="Column to fit" style={{ width: 120 }} /></label>
        <label className="field inline compact">
          <span>Rank by</span>
          <select value={rank} onChange={(e) => setRank(e.target.value as RankBy)} aria-label="Rank fits by">
            <option value="anderson_darling">Anderson–Darling</option>
            <option value="kolmogorov_smirnov">Kolmogorov–Smirnov</option>
            <option value="aic">AIC</option>
            <option value="bic">BIC</option>
          </select>
        </label>
        <button className="primary" onClick={run} disabled={busy || !file.trim()}>{busy ? "Fitting…" : "Fit distributions"}</button>
        <Help term="fit" label="distribution fitting" guide="build-a-model.md#fit-a-distribution-to-data" />
      </div>
      {error && <ErrorBanner error={error} />}
      {!res && !error && (
        <div className="chart-empty small">
          Have past data for an uncertain quantity? Enter the data file (and the column, if not the first numeric one), then press Fit distributions to see which distribution matches it best.
        </div>
      )}
      {res && (
        <section className="panel">
          <h3>Fits to {res.n} values <span className="muted">best first; lower scores fit better</span></h3>
          {assumptions.length > 0 && (
            <label className="field inline compact">
              <span>Use for assumption</span>
              <select value={into} onChange={(e) => setTarget(e.target.value)} aria-label="Assumption to replace">
                {assumptions.map((a) => <option key={a} value={a}>{a}</option>)}
              </select>
            </label>
          )}
          <table className="sobol" aria-label="Distribution fits">
            <thead>
              <tr>
                <th scope="col">Distribution</th>
                <th scope="col" className="num">Anderson–Darling</th>
                <th scope="col" className="num">KS</th>
                <th scope="col" className="num">KS p</th>
                <th scope="col" className="num">AIC</th>
                <th scope="col" className="num">BIC</th>
                <th scope="col"><span className="sr-only">Action</span></th>
              </tr>
            </thead>
            <tbody>
              {res.fits.map((f, i) => (
                <tr key={i}>
                  <td>{describeDist(f.dist)}{!f.ranked && <span className="muted"> · not ranked (built from the data)</span>}</td>
                  <td className="num">{fmt(f.anderson_darling)}</td>
                  <td className="num">{fmt(f.ks)}</td>
                  <td className="num">{fmt(f.ks_p_value)}</td>
                  <td className="num">{fmt(f.aic)}</td>
                  <td className="num">{fmt(f.bic)}</td>
                  <td>
                    {into && <button className="small" onClick={() => use(f)} aria-label={`Use ${describeDist(f.dist)} for ${into}`}>Use</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {used && <p role="status">{used}</p>}
          {assumptions.length === 0 && <p className="muted">Add an assumption to the model to use a fit for it.</p>}
        </section>
      )}
    </div>
  );
}
