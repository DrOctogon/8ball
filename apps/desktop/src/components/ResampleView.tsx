import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri } from "../api";
import { fmt } from "../format";
import { Chart, themeColors } from "./Chart";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

/** MCP `resample_data` (eightball_data::Series). */
type Series = { name: string; time: string | null; labels: string[]; values: (number | null)[]; frequency: string };
const TO = ["daily", "weekly", "monthly", "quarterly", "yearly"] as const;
const HOW = ["sum", "mean", "last", "first", "max", "min"] as const;
const DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;

/** The CSV `8ball data resample --out` writes: `<time>,<value>`, missing periods empty. */
const toCsv = (s: Series) => [`${s.time ?? "period"},${s.name}`, ...s.labels.map((l, i) => `${l},${s.values[i] ?? ""}`)].join("\n") + "\n";

/// Data → Resample: a dated series of a data file summed, averaged or picked per calendar period,
/// through the same engine as `8ball data resample` (MCP `resample_data`).
export function ResampleView() {
  const [file, setFile] = useState("");
  const [sheet, setSheet] = useState("");
  const [time, setTime] = useState("");
  const [value, setValue] = useState("");
  const [to, setTo] = useState<(typeof TO)[number]>("monthly");
  const [how, setHow] = useState<(typeof HOW)[number]>("sum");
  const [weekEnd, setWeekEnd] = useState<(typeof DAYS)[number]>("sun");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<Series | null>(null);
  const [saved, setSaved] = useState<string | null>(null);

  const choose = async () => {
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"] }] });
    if (typeof p === "string") setFile(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setRes(null);
    setSaved(null);
    try {
      const opt = (k: string, v: string) => (v.trim() ? { [k]: v.trim() } : {});
      setRes(await api.engineCall<Series>("resample_data", {
        file, to, how, ...(to === "weekly" ? { week_end: weekEnd } : {}), ...opt("sheet", sheet), ...opt("time", time), ...opt("value", value),
      }));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const exportCsv = async () => {
    if (!res) return;
    const p = await save({ defaultPath: `${res.name}-${to}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (!p) return;
    try {
      await api.writeText(p, toCsv(res));
      setSaved(`Saved ${p.split(/[\\/]/).pop()}.`);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const c = themeColors();
  const option = res && {
    animation: false,
    grid: { left: 8, right: 16, top: 16, bottom: 24, containLabel: true },
    xAxis: { type: "category", data: res.labels, axisLabel: { color: c.muted } },
    yAxis: { type: "value", scale: true, axisLabel: { color: c.muted, formatter: (v: number) => fmt(v) }, splitLine: { lineStyle: { color: c.line, opacity: 0.5 } } },
    tooltip: { trigger: "axis", valueFormatter: (v: number | null) => fmt(v) },
    series: [{ name: res.name, type: "line", data: res.values, connectNulls: false, symbolSize: 5, lineStyle: { color: c.forecast }, itemStyle: { color: c.forecast } }],
  };

  return (
    <div className="output-view" data-testid="resample-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="data file" aria-label="Data file to resample" />
        </label>
        {isTauri && <button onClick={choose}>Browse…</button>}
        <label className="field inline compact"><span>Sheet</span><input value={sheet} onChange={(e) => setSheet(e.target.value)} placeholder="first" aria-label="Resample sheet or table" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Date column</span><input value={time} onChange={(e) => setTime(e.target.value)} placeholder="first dates" aria-label="Date column" style={{ width: 100 }} /></label>
        <label className="field inline compact"><span>Value column</span><input value={value} onChange={(e) => setValue(e.target.value)} placeholder="first numeric" aria-label="Value column" style={{ width: 100 }} /></label>
      </div>
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Periods</span>
          <select value={to} onChange={(e) => setTo(e.target.value as (typeof TO)[number])} aria-label="Resample to">
            {TO.map((t) => <option key={t} value={t}>{t}</option>)}
          </select>
        </label>
        <label className="field inline compact">
          <span>Combine by</span>
          <select value={how} onChange={(e) => setHow(e.target.value as (typeof HOW)[number])} aria-label="Combine values by">
            {HOW.map((h) => <option key={h} value={h}>{h}</option>)}
          </select>
        </label>
        {to === "weekly" && (
          <label className="field inline compact">
            <span>Week ends on</span>
            <select value={weekEnd} onChange={(e) => setWeekEnd(e.target.value as (typeof DAYS)[number])} aria-label="Last day of the week">
              {DAYS.map((d) => <option key={d} value={d}>{d}</option>)}
            </select>
          </label>
        )}
        <button className="primary" onClick={run} disabled={busy || !file.trim()}>{busy ? "Resampling…" : "Resample"}</button>
        {res && <button onClick={exportCsv} disabled={!isTauri} title={isTauri ? "Save the resampled series as CSV" : "Saving needs the desktop app"}>Export CSV…</button>}
        <Help term="resample" label="resampling" guide="data.md#resample-a-dated-series" />
      </div>
      <p className="hint">Weeks are labelled by their last day; months, quarters and years by their first day. Same as <code>8ball data resample</code>; a model's data entry does it with <code>resample:</code>.</p>
      {error && <ErrorBanner error={error} />}
      {saved && <p role="status">{saved}</p>}
      {!res && !error && (
        <div className="chart-empty small">
          Daily sales but a monthly plan? Enter a data file with a date column, choose the periods and how to combine values, then press Resample.
        </div>
      )}
      {res && option && (
        <section className="panel">
          <h3>{res.name} by {to.replace(/ly$/, "").replace(/dai$/, "day")} <span className="muted">{res.labels.length} periods · {how}</span></h3>
          <Chart option={option} height={220} />
          <table className="sobol" aria-label="Resampled series">
            <thead>
              <tr>
                <th scope="col">{res.time ?? "Period"}</th>
                <th scope="col" className="num">{res.name}</th>
              </tr>
            </thead>
            <tbody>
              {res.labels.map((l, i) => (
                <tr key={l}>
                  <td>{l}</td>
                  <td className="num">{res.values[i] == null ? <span className="muted">missing</span> : fmt(res.values[i])}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}
