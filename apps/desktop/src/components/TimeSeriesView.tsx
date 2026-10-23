import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type FcMethod, type FcMethodResult, type FcValidation, type Model, type SeriesAnalysis, type SeriesRequest } from "../api";
import { Chart, themeColors } from "./Chart";
import { fmt } from "../format";

type Props = { model: Model | null; path: string | null; onChange: (m: Model) => void };

type DataSource = { source: string; table?: string | null; time?: string | null; value?: string | null };
type ForecastSpec = { series: string; horizon: number; methods?: "auto" | FcMethod[]; validation?: FcValidation | null; metric?: string };

type ValKind = FcValidation["kind"];
const VALIDATIONS: [ValKind, string][] = [
  ["in_sample", "In-sample"],
  ["holdout", "Holdout"],
  ["simple_lead", "Simple lead"],
  ["weighted_lead", "Weighted lead"],
  ["rolling_origin", "Rolling origin"],
];

/** `name` → valid model identifier (letters, digits, underscores; not a cell reference). */
function ident(s: string): string {
  let n = s.toLowerCase().replace(/[^a-z0-9_]+/g, "_").replace(/^_+|_+$/g, "") || "series";
  if (/^[0-9]/.test(n)) n = `s_${n}`;
  if (/^[a-z]{1,3}[0-9]+$/.test(n)) n = n.replace(/([0-9]+)$/, "_$1");
  return n;
}

function relativeTo(file: string, modelPath: string | null): string {
  if (!modelPath) return file;
  const dir = modelPath.replace(/[/\\][^/\\]*$/, "");
  return file.startsWith(dir + "/") ? file.slice(dir.length + 1) : file;
}

function unique(base: string, taken: Record<string, unknown> | undefined): string {
  if (!taken?.[base]) return base;
  for (let i = 2; ; i++) if (!taken[`${base}_${i}`]) return `${base}_${i}`;
}

/// Predictor-style time-series view: pick a series, see the method ranking, the fitted values and
/// the forecast with its interval, and add the forecast to the model as an assumption.
export function TimeSeriesView({ model, path, onChange }: Props) {
  const data = (model?.data ?? {}) as Record<string, DataSource>;
  const forecasts = (model?.forecasts ?? {}) as Record<string, ForecastSpec>;
  const fcNames = Object.keys(forecasts);

  // Either a forecast defined in the model or an ad-hoc file.
  const [pick, setPick] = useState<string>(fcNames[0] ? `fc:${fcNames[0]}` : "");
  const [file, setFile] = useState("");
  const [time, setTime] = useState<string>("");
  const [value, setValue] = useState<string>("");
  const [horizon, setHorizon] = useState(12);
  const [valKind, setValKind] = useState<ValKind>("in_sample");
  const [valSize, setValSize] = useState(12);
  const [measure, setMeasure] = useState<"rmse" | "mad" | "mape">("rmse");
  const [screen, setScreen] = useState(false);
  const [only, setOnly] = useState<FcMethod | null>(null);
  const [res, setRes] = useState<SeriesAnalysis | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Load settings from a model forecast when one is picked.
  useEffect(() => {
    if (!pick.startsWith("fc:")) return;
    const spec = forecasts[pick.slice(3)];
    const src = spec && data[spec.series];
    if (!spec || !src) return;
    setFile(src.source);
    setTime(src.time ?? "");
    setValue(src.value ?? "");
    setHorizon(spec.horizon);
    setValKind(spec.validation?.kind ?? "in_sample");
    if (spec.validation && "size" in spec.validation) setValSize(spec.validation.size);
    if (spec.metric === "mad" || spec.metric === "mape" || spec.metric === "rmse") setMeasure(spec.metric);
    setOnly(Array.isArray(spec.methods) && spec.methods.length === 1 ? spec.methods[0] : null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pick, model]);

  const sheet = pick.startsWith("fc:") ? data[forecasts[pick.slice(3)]?.series]?.table ?? undefined : undefined;
  const req: SeriesRequest | null = file
    ? {
        file,
        model_path: path ?? undefined,
        sheet,
        time: time || undefined,
        value: value || undefined,
        horizon,
        measure,
        validation: valKind === "in_sample" ? { kind: "in_sample" } : { kind: valKind, size: valSize },
        methods: only ? [only] : undefined,
        screen: screen ? 3 : undefined,
      }
    : null;
  const key = JSON.stringify(req);

  useEffect(() => {
    if (!req) {
      setRes(null);
      return;
    }
    let live = true;
    setBusy(true);
    const t = setTimeout(() => {
      api.analyzeSeries(req).then(
        (r) => {
          if (!live) return;
          setRes(r);
          setError(null);
          setBusy(false);
        },
        (e) => {
          if (!live) return;
          setRes(null);
          setError(errorText(e));
          setBusy(false);
        },
      );
    }, 200);
    return () => {
      live = false;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  const chooseFile = async () => {
    if (!isTauri) return;
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json"] }] });
    if (typeof p === "string") {
      setPick("file");
      setFile(p);
      setTime("");
      setValue("");
      setOnly(null);
    }
  };

  const option = useMemo(() => (res ? chartOption(res) : null), [res]);

  const addToModel = () => {
    if (!model || !res) return;
    const m: Model = JSON.parse(JSON.stringify(model));
    const dataSec = (m.data ??= {}) as Record<string, DataSource>;
    const fcSec = (m.forecasts ??= {}) as Record<string, ForecastSpec>;
    const base = ident(res.value);
    const ds = unique(base, dataSec);
    dataSec[ds] = { source: relativeTo(res.file, path), ...(res.time ? { time: res.time } : {}), value: res.value, ...(sheet ? { table: sheet } : {}) };
    const fc = unique(`${base}_forecast`, fcSec);
    fcSec[fc] = {
      series: ds,
      horizon,
      ...(only ? { methods: [only] } : {}),
      ...(valKind === "in_sample" ? {} : { validation: { kind: valKind, size: valSize } as FcValidation }),
      ...(measure === "rmse" ? {} : { metric: measure }),
    };
    m.assumptions ??= {};
    const an = unique(`${base}_total`, m.assumptions);
    m.assumptions[an] = { label: `${res.value}, next ${horizon} periods (sum)`, from_forecast: { forecast: fc, aggregate: "sum" } };
    onChange(m);
    setPick(`fc:${fc}`);
  };

  const inModel = pick.startsWith("fc:");
  const f = res?.forecast;

  return (
    <div className="output-view timeseries">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Series</span>
          <select value={pick} onChange={(e) => setPick(e.target.value)} aria-label="Series">
            {fcNames.map((n) => (
              <option key={n} value={`fc:${n}`}>{n} (model forecast)</option>
            ))}
            {pick === "file" && <option value="file">{file.split(/[/\\]/).pop()}</option>}
            {!fcNames.length && pick !== "file" && <option value="">— choose a data file —</option>}
          </select>
        </label>
        {isTauri ? (
          <button className="ghost small" onClick={chooseFile}>Open data file…</button>
        ) : (
          <input
            className="path-input"
            placeholder="/path/to/data.csv"
            aria-label="Data file path"
            defaultValue=""
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                setPick("file");
                setFile((e.target as HTMLInputElement).value);
                setTime("");
                setValue("");
                setOnly(null);
              }
            }}
          />
        )}
        {busy && <span className="muted">fitting…</span>}
      </div>

      {res && (
        <div className="certainty-bar">
          <label className="field inline compact">
            <span>Value</span>
            <select value={value || res.value} onChange={(e) => setValue(e.target.value)} aria-label="Value column">
              {res.columns.filter((c) => c.numeric).map((c) => <option key={c.name}>{c.name}</option>)}
            </select>
          </label>
          <label className="field inline compact">
            <span>Time</span>
            <select value={time || res.time || ""} onChange={(e) => setTime(e.target.value)} aria-label="Time column">
              <option value="">row number</option>
              {res.columns.filter((c) => c.dates || !c.numeric).map((c) => <option key={c.name}>{c.name}</option>)}
            </select>
          </label>
          <label className="field inline compact">
            <span>Horizon</span>
            <input type="number" min={1} max={500} value={horizon} onChange={(e) => setHorizon(Math.max(1, Number(e.target.value) || 1))} style={{ width: 64 }} />
          </label>
          <label className="field inline compact">
            <span>Validation</span>
            <select value={valKind} onChange={(e) => setValKind(e.target.value as ValKind)} aria-label="Validation">
              {VALIDATIONS.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
            </select>
          </label>
          {valKind !== "in_sample" && (
            <input type="number" min={1} value={valSize} onChange={(e) => setValSize(Math.max(1, Number(e.target.value) || 1))} style={{ width: 56 }} aria-label="Validation size" />
          )}
          <label className="field inline compact">
            <span>Rank by</span>
            <select value={measure} onChange={(e) => setMeasure(e.target.value as typeof measure)} aria-label="Error measure">
              <option value="rmse">RMSE</option>
              <option value="mad">MAD</option>
              <option value="mape">MAPE</option>
            </select>
          </label>
          <label className="check" style={{ margin: 0 }}>
            <input type="checkbox" checked={screen} onChange={(e) => setScreen(e.target.checked)} /> Clip outliers
          </label>
        </div>
      )}

      {error && <div className="banner bad" role="alert"><pre>{error}</pre></div>}
      {!file && !error && (
        <div className="chart-empty">
          {isTauri ? "Open a CSV, Excel, ODS or JSON file with a time series, or add data and forecasts to the model." : "Enter the path of a CSV, Excel, ODS or JSON file and press Enter."}
        </div>
      )}

      {res && f && option && (
        <>
          <div className="lead-line">
            {f.best.label}
            <span className="muted" style={{ fontWeight: 400 }}>
              {" "}· {res.labels.length} observations · {res.frequency}
              {f.period ? ` · season ${f.period}` : " · no seasonality"}
              {f.filled.length ? ` · filled ${f.filled.length}` : ""}
              {f.adjusted.length ? ` · clipped ${f.adjusted.length} outlier(s)` : ""}
            </span>
          </div>
          <div className="chart-box">
            <Chart option={option} height={300} />
          </div>

          <div className="panel">
            <div className="certainty-bar" style={{ marginBottom: 6 }}>
              <b>Methods</b>
              <span className="muted">ranked by {measure.toUpperCase()} ({VALIDATIONS.find(([k]) => k === valKind)?.[1].toLowerCase()}{valKind !== "in_sample" ? `, ${valSize}` : ""})</span>
              <div className="spacer" />
              {only && <button className="ghost small" onClick={() => setOnly(null)}>Compare all methods</button>}
            </div>
            <table className="sobol methods">
              <thead>
                <tr>
                  <th>Method</th>
                  <th className="num">RMSE</th>
                  <th className="num">MAD</th>
                  <th className="num">MAPE</th>
                  <th className="num">Theil's U</th>
                  <th>Parameters</th>
                </tr>
              </thead>
              <tbody>
                {f.ranking.map((r, i) => (
                  <tr key={r.method} className={i === 0 ? "best" : ""} onClick={() => setOnly(r.method)} title="Use only this method">
                    <td>{i === 0 ? "★ " : ""}{r.label}</td>
                    <td className="num">{fmt(r.validation.rmse)}</td>
                    <td className="num">{fmt(r.validation.mad)}</td>
                    <td className="num">{fmt(r.validation.mape, { digits: 2 })}%</td>
                    <td className="num">{fmt(r.validation.theils_u, { digits: 3 })}</td>
                    <td className="muted params">{paramText(r.spec.params)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="panel">
            <div className="certainty-bar" style={{ marginBottom: 6 }}>
              <b>Forecast</b>
              <span className="muted">{Math.round(f.interval * 100)}% prediction interval</span>
              <div className="spacer" />
              {model && !inModel && <button className="primary small" onClick={addToModel}>Add to model as assumption</button>}
              {inModel && <span className="muted">Used by assumptions with <code>from_forecast: {pick.slice(3)}</code></span>}
            </div>
            <table className="sobol">
              <thead>
                <tr><th>Period</th><th className="num">Forecast</th><th className="num">Low</th><th className="num">High</th></tr>
              </thead>
              <tbody>
                {f.forecast.map((v, i) => (
                  <tr key={i}>
                    <td>{res.future[i]}</td>
                    <td className="num">{fmt(v)}</td>
                    <td className="num">{fmt(f.lower[i])}</td>
                    <td className="num">{fmt(f.upper[i])}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
}

function paramText(p: FcMethodResult["spec"]["params"]): string {
  const a = p.arima;
  if (a) {
    const terms: string[] = [];
    const add = (name: string, v: number[]) => v.forEach((x, i) => terms.push(`${name}${i + 1} ${x.toFixed(3)}`));
    add("ar", a.ar);
    add("ma", a.ma);
    add("sar", a.sar);
    add("sma", a.sma);
    if (a.order.constant) terms.push(`${a.order.d + a.order.sd ? "drift" : "mean"} ${fmt(a.mean)}`);
    terms.push(`AICc ${a.aicc.toFixed(1)}`);
    return terms.join(", ");
  }
  return Object.entries(p)
    .map(([k, v]) => `${k} ${k === "window" ? v : Number(v).toFixed(3)}`)
    .join(", ");
}

function chartOption(r: SeriesAnalysis) {
  const c = themeColors();
  const f = r.forecast;
  const n = r.labels.length;
  const h = f.forecast.length;
  const x = [...r.labels, ...r.future];
  const pad = (k: number) => Array<null>(k).fill(null);
  // Join the forecast to the last observation so the line is continuous.
  const last = f.history[n - 1];
  const fc = [...pad(n - 1), last, ...f.forecast];
  const lo = [...pad(n - 1), last, ...f.lower];
  const band = [...pad(n - 1), 0, ...f.upper.map((u, i) => u - f.lower[i])];
  return {
    animation: false,
    grid: { left: 56, right: 16, top: 28, bottom: 28 },
    legend: { top: 0, textStyle: { color: c.muted }, data: ["History", "Fitted", "Forecast"] },
    tooltip: { trigger: "axis", valueFormatter: (v: number | null) => (v == null ? "" : fmt(v)) },
    xAxis: { type: "category", data: x, axisLabel: { color: c.muted }, axisLine: { lineStyle: { color: c.line } } },
    yAxis: { type: "value", scale: true, axisLabel: { color: c.muted }, splitLine: { lineStyle: { color: c.line } } },
    series: [
      { name: "Low", type: "line", data: lo, stack: "band", symbol: "none", lineStyle: { opacity: 0 }, tooltip: { show: false } },
      { name: "Interval", type: "line", data: band, stack: "band", symbol: "none", lineStyle: { opacity: 0 }, areaStyle: { color: c.forecast, opacity: 0.18 }, tooltip: { show: false } },
      { name: "History", type: "line", data: [...f.history, ...pad(h)], symbol: "none", lineStyle: { color: c.text, width: 1.5 }, itemStyle: { color: c.text } },
      { name: "Fitted", type: "line", data: [...f.fitted.map((v) => (Number.isFinite(v) ? v : null)), ...pad(h)], symbol: "none", lineStyle: { color: c.assumption, width: 1, type: "dashed" }, itemStyle: { color: c.assumption } },
      { name: "Forecast", type: "line", data: fc, symbol: "none", lineStyle: { color: c.forecast, width: 2 }, itemStyle: { color: c.forecast } },
    ],
  };
}
