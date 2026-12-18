import { useEffect, useMemo, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type DataSourceRow, type FetchPreview, type FcMethod, type FcMethodResult, type ChronosModel, type EventSpec, type FcRequestValidation, type FcValidation, type Model, type RegSelection, type SeriesAnalysis, type SeriesRequest } from "../api";
import { Chart, themeColors } from "./Chart";
import { fmt, pct, pValue } from "../format";
import { UseInModel } from "./UseInModel";
import { forecastChoices, ident, relativeTo, toModelValidation, unique, useForecast } from "../modelUse";
import { StatTestPanel } from "./StatTestPanel";
import { Banner, ChartFrame } from "./ui";
import { ErrorBanner } from "./ErrorBanner";

type Props = { model: Model | null; path: string | null; onChange: (m: Model) => void; onShowDataSources: () => void; onBrowseTemplates: () => void };

type DataSource = { source: string; table?: string | null; time?: string | null; value?: string | null; fetch?: { source: string; [k: string]: unknown }; prepare?: unknown[] };
type ForecastSpec = {
  series: string; horizon: number; methods?: "auto" | FcMethod[]; validation?: FcValidation | null; metric?: string;
  regressors?: { series: string; lag?: number }[];
  regression?: { selection?: RegSelection; constant?: boolean };
  events?: EventSpec[];
  events_from?: string | string[];
  chronos_model?: ChronosModel;
  arima?: { order?: number[]; seasonal?: number[]; constant?: boolean; search?: string };
};
type Reg = { column: string; lag: number };
type Measure = "rmse" | "mad" | "mape" | "mase" | "crps" | "wape" | "smape";
// Model method names differ from the engine's for regression.
const toModelMethod = (m: FcMethod) => (m === "regression" ? "multiple_linear_regression" : m);
const fromModelMethod = (m: string) => (m === "multiple_linear_regression" ? "regression" : m) as FcMethod;
const CLASSIC_METHODS: FcMethod[] = [
  "single_moving_average", "double_moving_average", "single_exponential_smoothing",
  "double_exponential_smoothing", "damped_trend", "seasonal_additive", "seasonal_multiplicative",
  "holt_winters_additive", "holt_winters_multiplicative", "damped_trend_additive",
  "damped_trend_multiplicative", "arima",
];

type ValKind = FcValidation["kind"];
const validationLabel = (v: FcRequestValidation) => {
  const name = VALIDATIONS.find(([k]) => k === v.kind)?.[1].toLowerCase() ?? v.kind;
  if (v.kind === "in_sample") return name;
  const n = typeof v.size === "number" ? v.size : v.size.backtest_length;
  return `${name}, ${n}`;
};
/** Future driver values per period: each driver is forecast with its own best method (the engine takes no typed-in values yet). */
function DriverValues({ inputs, future }: { inputs: { name: string; lag: number; method: string; forecast: number[] }[]; future: string[] }) {
  if (!inputs.length) return null;
  return (
    <details>
      <summary>Driver values for the forecast periods</summary>
      <table className="sobol">
        <thead><tr><th>Driver</th><th>Forecast with</th>{future.map((p) => <th key={p} className="num">{p}</th>)}</tr></thead>
        <tbody>
          {inputs.map((i) => (
            <tr key={i.name}><td>{i.name}{i.lag ? ` (lag ${i.lag})` : ""}</td><td>{i.method}</td>{future.map((p, k) => <td key={p} className="num">{fmt(i.forecast[k])}</td>)}</tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}
/** One holdout window is "inside" or "outside"; more windows are a share. */
const coverageWord = (v: number | null, windows: number) => (v == null ? "not measured" : windows === 1 ? (v >= 0.5 ? "inside" : "outside") : `inside in ${pct(v)}`);
const VALIDATIONS: [ValKind, string][] = [
  ["in_sample", "In-sample"],
  ["holdout", "Holdout"],
  ["simple_lead", "Simple lead"],
  ["weighted_lead", "Weighted lead"],
  ["rolling_origin", "Rolling origin"],
  ["rolling_windows", "Rolling windows"],
];

/// Predictor-style time-series view: pick a series, see the method ranking, the fitted values and
/// the forecast with its interval, and add the forecast to the model as an assumption.
export function TimeSeriesView({ model, path, onChange, onShowDataSources, onBrowseTemplates }: Props) {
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
  // Automatic: hold back the last quarter (at most 12 periods) when the series has 24+ observations.
  const [valAuto, setValAuto] = useState(true);
  const [valSize, setValSize] = useState(12);
  const [valStride, setValStride] = useState(1);
  const [measure, setMeasure] = useState<Measure>("rmse");
  const [screen, setScreen] = useState(false);
  const [only, setOnly] = useState<FcMethod | null>(null);
  const [includeChronos, setIncludeChronos] = useState(false);
  const [chronosModel, setChronosModel] = useState<ChronosModel>("chronos-bolt-tiny");
  const [regs, setRegs] = useState<Reg[]>([]);
  const [selection, setSelection] = useState<RegSelection>("standard");
  const [constant, setConstant] = useState(true);
  // Opt-in: the engine never ranks regression with ARIMA errors unless asked.
  const [regArima, setRegArima] = useState(false);
  // The model forecast's fixed ARIMA order (`arima:`), kept so the numbers match the template.
  const [arimaFixed, setArimaFixed] = useState<ForecastSpec["arima"] | null>(null);
  // What the shown result was computed with, for the label that stays on screen after a failed refit.
  const [used, setUsed] = useState<{ measure: Measure; horizon: number; drivers: string[] } | null>(null);
  const [events, setEvents] = useState<EventSpec[]>([]);
  const [eventsFrom, setEventsFrom] = useState<string[]>([]);
  const [res, setRes] = useState<SeriesAnalysis | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [refreshTick, setRefreshTick] = useState(0);
  const [refreshNote, setRefreshNote] = useState<string | null>(null);

  // Follow the model: pick its first forecast when nothing (or a vanished forecast) is selected.
  const fcKey = fcNames.join("\u0000");
  useEffect(() => {
    if (pick === "file") return;
    if (!pick.startsWith("fc:") || !forecasts[pick.slice(3)]) setPick(fcNames[0] ? `fc:${fcNames[0]}` : "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fcKey]);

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
    setValAuto(false); // a saved forecast keeps the validation written in the model
    setValKind(spec.validation?.kind ?? "in_sample");
    if (spec.validation && "size" in spec.validation) setValSize(spec.validation.size);
    setValStride(spec.validation?.kind === "rolling_windows" ? spec.validation.stride ?? 1 : 1);
    if (spec.metric && ["rmse", "mad", "mape", "mase", "crps", "wape", "smape"].includes(spec.metric)) setMeasure(spec.metric as Measure);
    setOnly(Array.isArray(spec.methods) && spec.methods.length === 1 ? fromModelMethod(spec.methods[0]) : null);
    setIncludeChronos(Array.isArray(spec.methods) && spec.methods.length > 1 && spec.methods.includes("chronos_bolt" as FcMethod));
    setChronosModel(spec.chronos_model ?? "chronos-bolt-tiny");
    // Regressors map to columns when they come from the same file as the series.
    setRegs(
      (spec.regressors ?? []).flatMap((r) => {
        const d = data[r.series];
        return d && d.source === src.source && d.value ? [{ column: d.value, lag: r.lag ?? 0 }] : [];
      }),
    );
    setArimaFixed(spec.arima?.order ? spec.arima : null);
    setRegArima(Array.isArray(spec.methods) && spec.methods.length > 1 && spec.methods.includes("regression_arima" as FcMethod));
    setSelection(spec.regression?.selection ?? "standard");
    setConstant(spec.regression?.constant ?? true);
    setEvents(spec.events ?? []);
    setEventsFrom(spec.events_from ? [spec.events_from].flat() : []);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pick, model]);

  const usesChronos = only ? only === "chronos_bolt" : includeChronos;
  // Rolling windows refit every method on each window; the engine cannot do that for these.
  const hasRegArima = only ? only === "regression_arima" : regArima;
  const rollingBlock = regs.length && !hasRegArima
    ? "Rolling windows cannot refit plain regression: tick Regression with ARIMA errors to measure a forecast with drivers"
    : events.length || eventsFrom.length ? "Rolling windows do not take events"
    : usesChronos ? "Rolling windows do not take Chronos" : null;
  const rolling = (valAuto ? false : valKind === "rolling_windows");
  // The methods to rank. Under rolling windows with drivers, plain regression is left out (the engine rejects it there).
  const methodList = (regsOn: boolean, withRegression = !rolling): FcMethod[] | undefined =>
    only ? [only]
    : includeChronos || (regArima && regsOn) ? [...CLASSIC_METHODS, ...(regsOn && withRegression ? ["regression" as FcMethod] : []), ...(regArima && regsOn ? ["regression_arima" as FcMethod] : []), ...(includeChronos ? ["chronos_bolt" as FcMethod] : [])]
    : regsOn && rolling ? [...CLASSIC_METHODS]
    : undefined;
  const entry = pick.startsWith("fc:") ? data[forecasts[pick.slice(3)]?.series] : undefined;
  const sheet = entry?.table ?? undefined;
  const req: SeriesRequest | null = file
    ? {
        file,
        model_path: path ?? undefined,
        sheet,
        time: time || undefined,
        value: value || undefined,
        horizon,
        measure,
        auto_validation: valAuto || undefined,
        validation:
          valKind === "in_sample"
            ? { kind: "in_sample" }
            : valKind === "rolling_windows"
              ? { kind: "rolling_windows", size: { backtest_length: valSize, stride: valStride } }
              : { kind: valKind, size: valSize },
        methods: methodList(regs.length > 0),
        arima: arimaFixed?.order ? { p: arimaFixed.order[0], d: arimaFixed.order[1], q: arimaFixed.order[2], sp: arimaFixed.seasonal?.[0] ?? 0, sd: arimaFixed.seasonal?.[1] ?? 0, sq: arimaFixed.seasonal?.[2] ?? 0, constant: !!arimaFixed.constant } : undefined,
        screen: screen ? 3 : undefined,
        regressors: regs.length ? regs : undefined,
        regression: regs.length ? { selection, constant } : undefined,
        events: events.filter((e) => e.name && e.start !== "").length ? events.filter((e) => e.name && e.start !== "") : undefined,
        events_from: eventsFrom.length
          ? eventsFrom.flatMap((n) => {
              const d = data[n];
              return d ? [{ name: n, file: d.source, sheet: d.table ?? undefined, time: d.time ?? undefined, value: d.value ?? undefined, prepare: d.prepare }] : [];
            })
          : undefined,
        chronos_model: usesChronos && chronosModel !== "chronos-bolt-tiny" ? chronosModel : undefined,
        prepare: entry?.prepare?.length ? entry.prepare : undefined,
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
          setUsed({ measure, horizon, drivers: regs.map((x) => x.column) });
          setError(null);
          setBusy(false);
        },
        (e) => {
          if (!live) return;
          // Keep the last good result on screen (e.g. while an event date is half typed).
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
  }, [key, refreshTick]);

  // Data entries of the picked model forecast that are fetched (`fetch:`) rather than files.
  const pickedSpec = pick.startsWith("fc:") ? forecasts[pick.slice(3)] : undefined;
  const fetched = pickedSpec ? [pickedSpec.series, ...(pickedSpec.regressors ?? []).map((r) => r.series)].filter((n) => data[n]?.fetch) : [];
  const refresh = async () => {
    if (!model || !path) return;
    setRefreshing(true);
    setRefreshNote(null);
    try {
      const r = await api.refreshData(JSON.stringify(model), path, fetched);
      setRefreshNote(r.refreshed.map((e) => `${e.name}: ${e.values} values, fetched ${e.meta.fetched_at} — ${e.meta.attribution}`).join("\n"));
      setError(null);
      setRefreshTick((t) => t + 1);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setRefreshing(false);
    }
  };

  // A new data file starts from the defaults, not the previous forecast's settings.
  const newFile = (p: string) => {
    setPick("file");
    setFile(p);
    setTime("");
    setValue("");
    setOnly(null);
    setIncludeChronos(false);
    setChronosModel("chronos-bolt-tiny");
    setRegs([]);
    setRegArima(false);
    setArimaFixed(null);
    setValAuto(true);
  };

  const chooseFile = async () => {
    if (!isTauri) return;
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"] }] });
    if (typeof p === "string") {
      newFile(p);
    }
  };

  const option = useMemo(() => (res ? chartOption(res) : null), [res]);

  // Shared "Use in model": an existing model forecast is used as it is; a file forecast is added first.
  const addToModel = (m: Model, key: string): string => {
    if (!res) return "";
    if (pick.startsWith("fc:")) return useForecast(m, pick.slice(3), key, useHorizon, res.value);
    const dataSec = (m.data ??= {}) as Record<string, DataSource>;
    const fcSec = (m.forecasts ??= {}) as Record<string, ForecastSpec>;
    const base = ident(res.value);
    const ds = unique(base, dataSec);
    dataSec[ds] = { source: relativeTo(res.file, path), ...(res.time ? { time: res.time } : {}), value: res.value, ...(sheet ? { table: sheet } : {}) };
    const regEntries = regs.map((r) => {
      const name = unique(ident(r.column), dataSec);
      dataSec[name] = { source: relativeTo(res.file, path), ...(res.time ? { time: res.time } : {}), value: r.column, ...(sheet ? { table: sheet } : {}) };
      return { series: name, ...(r.lag ? { lag: r.lag } : {}) };
    });
    // Save what the results were ranked with, in the model's format, so the model reproduces them.
    const effVal = toModelValidation(valAuto && res.validation ? res.validation : valKind === "in_sample"
      ? { kind: "in_sample" }
      : valKind === "rolling_windows"
        ? { kind: valKind, size: { backtest_length: valSize, stride: valStride } }
        : { kind: valKind, size: valSize });
    const methods = methodList(regEntries.length > 0);
    const fc = unique(`${base}_forecast`, fcSec);
    fcSec[fc] = {
      series: ds,
      horizon,
      ...(methods ? { methods: methods.map(toModelMethod) as FcMethod[] } : {}),
      ...(arimaFixed?.order ? { arima: arimaFixed } : {}),
      ...(usesChronos && chronosModel !== "chronos-bolt-tiny" ? { chronos_model: chronosModel } : {}),
      ...(regEntries.length ? { regressors: regEntries } : {}),
      ...(regEntries.length && (selection !== "standard" || !constant) ? { regression: { selection, constant } } : {}),
      ...(events.length ? { events } : {}),
      ...(eventsFrom.length ? { events_from: eventsFrom.length === 1 ? eventsFrom[0] : eventsFrom } : {}),
      ...(effVal ? { validation: effVal as FcValidation } : {}),
      ...(measure === "rmse" ? {} : { metric: measure }),
    };
    const said = useForecast(m, fc, key, horizon, res.value, base);
    setPick(`fc:${fc}`);
    return said;
  };

  const inModel = pick.startsWith("fc:");
  // A forecast already in the model is used as saved: its horizon, not the box above.
  const useHorizon = inModel ? forecasts[pick.slice(3)]?.horizon ?? horizon : horizon;
  // Model data entries with dates that can supply event occurrences (e.g. fetched holidays).
  const eventCandidates = Object.keys(data).filter((n) => data[n].time && !eventsFrom.includes(n) && n !== pickedSpec?.series);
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
                newFile((e.target as HTMLInputElement).value);
              }
            }}
          />
        )}
        {fetched.length > 0 && path && (
          <button className="ghost small" onClick={refresh} disabled={refreshing} title="Download the data again and rewrite the snapshot files">{refreshing ? "Refreshing…" : "Refresh data"}</button>
        )}
        {model && (
          <button className="ghost small" onClick={onShowDataSources} title="Browse admitted public data sources and add one to the model (Data → Data sources)">Data sources…</button>
        )}
        {busy && <span className="muted">fitting…</span>}
      </div>
      {refreshNote && <Banner role="status"><pre>{refreshNote}</pre></Banner>}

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
            <select value={valAuto ? "auto" : valKind} onChange={(e) => { const v = e.target.value; setValAuto(v === "auto"); if (v !== "auto") setValKind(v as ValKind); }} aria-label="Validation">
              <option value="auto">Automatic (hold back the last quarter)</option>
              {VALIDATIONS.map(([k, l]) => {
                // Lead validations rank in-sample; only the held-back kinds need history to spare.
                const heldBack = k === "holdout" || k === "rolling_origin" || k === "rolling_windows";
                const need = 2 * valSize;
                const short = heldBack && !!res && res.labels.length < need;
                const why = short ? `needs at least ${need} observations (twice the validation size)` : k === "rolling_windows" ? rollingBlock : null;
                return <option key={k} value={k} disabled={!!why} title={why ?? undefined}>{l}{why ? ` (${why})` : ""}</option>;
              })}
            </select>
          </label>
          {!valAuto && valKind !== "in_sample" && (
            <input type="number" min={1} value={valSize} onChange={(e) => setValSize(Math.max(1, Number(e.target.value) || 1))} style={{ width: 56 }} aria-label="Validation size" />
          )}
          {!valAuto && valKind === "rolling_windows" && (
            <label className="field inline compact">
              <span>every</span>
              <input type="number" min={1} value={valStride} onChange={(e) => setValStride(Math.max(1, Number(e.target.value) || 1))} style={{ width: 44 }} aria-label="Validation stride" />
            </label>
          )}
          <label className="field inline compact">
            <span>Rank by</span>
            <select value={measure} onChange={(e) => setMeasure(e.target.value as typeof measure)} aria-label="Error measure">
              <option value="rmse">RMSE</option>
              <option value="mad">MAD</option>
              <option value="mape">MAPE</option>
              <option value="mase">MASE</option>
              <option value="crps">CRPS</option>
              <option value="wape">WAPE</option>
              <option value="smape">sMAPE</option>
            </select>
          </label>
          <label className="check" style={{ margin: 0 }}>
            <input type="checkbox" checked={screen} onChange={(e) => setScreen(e.target.checked)} /> Clip outliers
          </label>
        </div>
      )}

      {res && res.columns.filter((c) => c.numeric && c.name !== res.value).length > 0 && (
        <div className="certainty-bar regressors">
          <span className="muted">Regressors</span>
          {res.columns
            .filter((c) => c.numeric && c.name !== res.value)
            .map((c) => {
              const r = regs.find((x) => x.column === c.name);
              return (
                <span key={c.name} className="reg-chip">
                  <label className="check" style={{ margin: 0 }}>
                    <input
                      type="checkbox"
                      checked={!!r}
                      aria-label={`Regressor ${c.name}`}
                      onChange={(e) => setRegs(e.target.checked ? [...regs, { column: c.name, lag: 0 }] : regs.filter((x) => x.column !== c.name))}
                    />{" "}
                    {c.name}
                  </label>
                  {r && (
                    <input
                      type="number"
                      min={0}
                      max={24}
                      value={r.lag}
                      title="Lag (periods)"
                      aria-label={`Lag ${c.name}`}
                      style={{ width: 44 }}
                      onChange={(e) => setRegs(regs.map((x) => (x.column === c.name ? { ...x, lag: Math.max(0, Number(e.target.value) || 0) } : x)))}
                    />
                  )}
                  {r && error && error.includes(c.name) && <span className="warn hint driver-error">{error}</span>}
                </span>
              );
            })}
          {regs.length > 0 && (
            <>
              <select value={selection} onChange={(e) => setSelection(e.target.value as RegSelection)} aria-label="Regression method">
                <option value="standard">Standard</option>
                <option value="forward">Forward stepwise</option>
                <option value="iterative">Iterative stepwise</option>
              </select>
              <label className="check" style={{ margin: 0 }}>
                <input type="checkbox" checked={constant} onChange={(e) => setConstant(e.target.checked)} /> Constant
              </label>
              <label className="check" style={{ margin: 0 }} title="Fit the drivers with ARIMA errors, so autocorrelated residuals do not overstate significance">
                <input type="checkbox" checked={regArima} aria-label="Regression with ARIMA errors" onChange={(e) => setRegArima(e.target.checked)} /> Regression with ARIMA errors
              </label>
            </>
          )}
        </div>
      )}

      {res && (
        <div className="events-editor">
          {events.map((e, i) => {
            const eff = res.forecast.events?.find((x) => x.name === e.name);
            const set = (patch: Partial<EventSpec>) => setEvents(events.map((x, j) => (j === i ? { ...x, ...patch } : x)));
            return (
              <div key={i} className="certainty-bar event-row">
                <input value={e.name} onChange={(ev) => set({ name: ev.target.value })} aria-label={`Event ${i + 1} name`} placeholder="name" style={{ width: 110 }} />
                <input value={String(e.start)} onChange={(ev) => set({ start: ev.target.value })} aria-label={`Event ${i + 1} start`} placeholder={res.labels[0]} style={{ width: 100 }} />
                <label className="field inline compact">
                  <span>periods</span>
                  <input type="number" min={1} value={e.duration ?? 1} onChange={(ev) => set({ duration: Math.max(1, Number(ev.target.value) || 1) })} style={{ width: 48 }} />
                </label>
                <label className="field inline compact">
                  <span>every</span>
                  <input type="number" min={0} value={e.every ?? 0} title="Repeat every N periods (0 = once)" aria-label={`Event ${i + 1} repeat`}
                    onChange={(ev) => { const v = Number(ev.target.value) || 0; set({ every: v > 0 ? v : undefined }); }} style={{ width: 48 }} />
                </label>
                {eff && (
                  <span className="muted">
                    effect {eff.effect.map((v, k) => `${v >= 0 ? "+" : ""}${fmt(v)} (${pct(eff.relative[k])})`).join(", ")}
                    {eff.future_periods.length ? ` · in forecast ×${eff.future_periods.length}` : ""}
                  </span>
                )}
                <button className="ghost small" onClick={() => setEvents(events.filter((_, j) => j !== i))} aria-label={`Remove event ${i + 1}`}>✕</button>
              </div>
            );
          })}
          {eventsFrom.map((n) => {
            const eff = res.forecast.events?.find((x) => x.name === n);
            return (
              <div key={`from:${n}`} className="certainty-bar event-row">
                <span>dates from <code>{n}</code></span>
                {eff && (
                  <span className="muted">
                    effect {eff.effect.map((v, k) => `${v >= 0 ? "+" : ""}${fmt(v)} (${pct(eff.relative[k])})`).join(", ")} · {eff.historical_occurrences} past
                    {eff.future_periods.length ? ` · in forecast ×${eff.future_periods.length}` : ""}
                  </span>
                )}
                <button className="ghost small" onClick={() => setEventsFrom(eventsFrom.filter((x) => x !== n))} aria-label={`Remove events from ${n}`}>✕</button>
              </div>
            );
          })}
          <button className="ghost small" onClick={() => setEvents([...events, { name: `event_${events.length + 1}`, start: "", duration: 1 }])}>+ Event</button>
          {eventCandidates.length > 0 && (
            <select value="" onChange={(e) => e.target.value && setEventsFrom([...eventsFrom, e.target.value])} aria-label="Events from data" title="Each dated row of a model data entry (e.g. fetched holidays) becomes an event occurrence">
              <option value="">+ Events from data…</option>
              {eventCandidates.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
          )}
          {res.forecast.notes?.map((n) => <span key={n} className="warn hint"> {n}</span>)}
        </div>
      )}

      {error && <ErrorBanner error={error} onRetry={fetched.length && path ? refresh : undefined} />}
      {!file && !error && (
        <div className="chart-empty">
          <div>
            <p>Forecast a series from past data: monthly sales, demand, prices.</p>
            <p className="muted">
              {isTauri ? "Open a CSV, Excel, ODS, JSON, Parquet or SQLite file with a time series, or add data and forecasts to the model." : "Enter the path of a CSV, Excel, ODS, JSON, Parquet or SQLite file and press Enter."}
              {" "}8ball compares forecasting methods on held-back data and picks the best.
            </p>
            <button onClick={onBrowseTemplates}>Browse forecasting templates</button>
          </div>
        </div>
      )}

      {res && <DataProfile res={res} />}
      {res && <StatTestPanel key={res.file} file={res.file} columns={res.columns} />}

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
          <ChartFrame>
            <Chart option={option} height={300} />
          </ChartFrame>

          <div className="panel">
            <div className="certainty-bar" style={{ marginBottom: 6 }}>
              <b>Methods</b>
              <span className="muted">ranked by {(used?.measure ?? measure).toUpperCase()} ({validationLabel(res.validation)}){used?.drivers.length ? `, drivers: ${used.drivers.join(", ")}` : ""}</span>
              {res.validation_note && <span className="warn hint">{res.validation_note}</span>}
              {error && <span className="warn hint">The settings you changed did not run. This is the last result, computed with the settings named here.</span>}
              <div className="spacer" />
              {only && <button className="ghost small" onClick={() => setOnly(null)}>Compare all methods</button>}
              {!only && <button className="ghost small" onClick={() => setOnly("garch")} title="Constant mean with GARCH(1,1) volatility, for return series">Volatility (GARCH)</button>}
              {!only && <button className="ghost small" onClick={() => setIncludeChronos((v) => !v)}>
                {includeChronos ? "Exclude Chronos" : "Include local Chronos (~35 MB)"}
              </button>}
              {usesChronos && (
                <select value={chronosModel} onChange={(e) => setChronosModel(e.target.value as ChronosModel)} aria-label="Chronos model">
                  <option value="chronos-bolt-tiny">Chronos-Bolt Tiny (~35 MB)</option>
                  <option value="chronos-bolt-small">Chronos-Bolt Small (~191 MB)</option>
                  <option value="chronos-2-small">Chronos-2 Small, regressors as known-future covariates (~114 MB)</option>
                </select>
              )}
            </div>
            <table className="sobol methods" tabIndex={0} aria-label="Forecast methods">
              <thead>
                <tr>
                  <th>Method</th>
                  <th className="num">RMSE</th>
                  <th className="num">MAD</th>
                  <th className="num">MAPE</th>
                  <th className="num">MASE</th>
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
                    <td className="num">{fmt(r.validation.mase, { digits: 3 })}</td>
                    <td className="num">{fmt(r.validation.theils_u, { digits: 3 })}</td>
                    <td className="muted params">{paramText(r.spec.params)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {f.regression_arima && f.best.method === "regression_arima" && (
            <section className="panel regression" aria-label="Coefficients, regression with ARIMA errors">
              <div className="certainty-bar" style={{ marginBottom: 6 }}>
                <b>Regression with ARIMA errors</b>
                <span className="muted">error model: {f.best.label}; z and normal p per term</span>
              </div>
              <table className="sobol">
                <thead><tr><th>Term</th><th className="num">Coefficient</th><th className="num">Std error</th><th className="num">z</th><th className="num">p</th></tr></thead>
                <tbody>
                  {f.regression_arima.coefficients.map((c) => (
                    <tr key={c.term}>
                      <td>{c.term}</td>
                      <td className="num">{fmt(c.value)}</td>
                      <td className="num">{fmt(c.std_error)}</td>
                      <td className="num">{fmt(c.t, { digits: 2 })}</td>
                      <td className={`num ${c.p != null && c.p > 0.05 ? "warn" : ""}`}>{pValue(c.p)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <DriverValues inputs={f.regression_arima.inputs} future={res.future} />
            </section>
          )}
          {f.regression && f.best.method !== "regression_arima" && (
            <section className="panel regression" aria-label="Coefficients, standard regression">
              <div className="certainty-bar" style={{ marginBottom: 6 }}>
                <b>Regression</b>
                <span className="muted">
                  R² {fmt(f.regression.fit.r2, { digits: 4 })} · adjusted {fmt(f.regression.fit.adj_r2, { digits: 4 })} · F {fmt(f.regression.fit.f)} · DW{" "}
                  {f.regression.fit.durbin_watson.toFixed(2)} · n {f.regression.fit.n}
                </span>
              </div>
              <table className="sobol">
                <thead>
                  <tr><th>Term</th><th className="num">Coefficient</th><th className="num">Std error</th><th className="num">t</th><th className="num">p</th><th className="num">VIF</th></tr>
                </thead>
                <tbody>
                  {f.regression.fit.coefficients.map((c) => (
                    <tr key={c.term}>
                      <td>{c.term}</td>
                      <td className="num">{fmt(c.value)}</td>
                      <td className="num">{fmt(c.std_error)}</td>
                      <td className="num">{fmt(c.t, { digits: 2 })}</td>
                      <td className={`num ${c.p != null && c.p > 0.05 ? "warn" : ""}`}>{pValue(c.p)}</td>
                      <td className="num">{c.vif != null ? c.vif.toFixed(2) : ""}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="hint">
                {f.regression.fit.excluded.length ? `left out: ${f.regression.fit.excluded.join(", ")}` : ""}
              </div>
              <DriverValues inputs={f.regression.inputs} future={res.future} />
            </section>
          )}

          <section className="panel coverage" aria-label="Interval coverage">
            <div className="certainty-bar" style={{ marginBottom: 6 }}>
              <b>Interval coverage</b>
              <span className="muted">how often past actuals fell inside the interval</span>
            </div>
            {f.calibration ? (
              <>
                <table className="sobol">
                  <thead><tr><th>Interval</th><th className="num">Model</th><th className="num">Conformal</th><th className="num">Months checked</th></tr></thead>
                  <tbody>
                    {f.calibration.coverage.map((c) => (
                      <tr key={c.level}>
                        <td>{Math.round(c.level * 100)}%{Math.abs(c.level - f.interval) < 1e-9 ? ` (the interval shown, ${f.calibration!.interval_method})` : ""}</td>
                        <td className="num">{pct(c.model)}</td>
                        <td className="num">{pct(c.conformal)}</td>
                        <td className="num">{c.model_n === c.conformal_n ? c.model_n : `${c.model_n} / ${c.conformal_n}`}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {f.calibration.note && <div className="hint">{f.calibration.note}</div>}
              </>
            ) : (
              <div className="hint">
                Not measured. {rollingBlock ? `${rollingBlock}.` : valAuto || valKind === "in_sample" || valKind === "simple_lead" || valKind === "weighted_lead" ? "Choose Rolling windows under Validation to measure how often the interval holds the actual value." : valKind === "holdout" ? "A single holdout measures only the total and average over its window; choose Rolling windows for each period." : "Choose Rolling windows under Validation."}
              </div>
            )}
            {f.aggregate_coverage && (
              <div className="hint">
                Totals over {f.aggregate_coverage.windows === 1 ? "the one held-back window" : `each of ${f.aggregate_coverage.windows} held-back windows`}, against the {Math.round(f.aggregate_coverage.level * 100)}% interval: sum {coverageWord(f.aggregate_coverage.sum, f.aggregate_coverage.windows)}, average {coverageWord(f.aggregate_coverage.mean, f.aggregate_coverage.windows)}.
              </div>
            )}
          </section>

          <div className="panel">
            <div className="certainty-bar" style={{ marginBottom: 6 }}>
              <b>Forecast</b>
              <span className="muted">{Math.round(f.interval * 100)}% prediction interval</span>
              <div className="spacer" />
              {inModel && <span className="muted">Forecast <code>{pick.slice(3)}</code> is in the model.</span>}
            </div>
            {inModel && <p className="hint">Uses forecast <code>{pick.slice(3)}</code> as saved in the model ({useHorizon} periods); settings changed on screen are not written to it.</p>}
            <UseInModel model={model} onChange={onChange} choices={forecastChoices(useHorizon)} apply={addToModel} resetKey={`${res.file}|${res.value}`} />
            <table className="sobol">
              <thead>
                <tr><th>Period</th><th className="num">Forecast</th><th className="num">Low</th><th className="num">High</th>{f.volatility && <th className="num">Volatility</th>}</tr>
              </thead>
              <tbody>
                {f.forecast.map((v, i) => (
                  <tr key={i}>
                    <td>{res.future[i]}</td>
                    <td className="num">{fmt(v)}</td>
                    <td className="num">{fmt(f.lower[i])}</td>
                    <td className="num">{fmt(f.upper[i])}</td>
                    {f.volatility && <td className="num">{fmt(f.volatility[i])}</td>}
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

/** Form fields of a Prometheus-compatible metrics request (strings while typed). */
type PromForm = { endpoint: string; query: string; start: string; end: string; step: string; credential: string };

/** The `fetch:` request for a metrics form; the connector validates the rest as `8ball fetch prometheus` does. */
function promRequest(f: PromForm) {
  const [start, end, step] = [f.start, f.end, f.step].map((v) => (v.trim() === "" ? NaN : Number(v)));
  if (![start, end, step].every(Number.isFinite)) throw { kind: "error", message: "Start, end and step must be numbers (Unix seconds)." };
  return {
    source: "prometheus", endpoint: f.endpoint.trim(), query: f.query, start, end, step,
    ...(f.credential.trim() ? { bearer_token_env: f.credential.trim() } : {}),
  };
}

const unixDate = (v: string) => (v.trim() !== "" && Number.isFinite(Number(v)) ? new Date(Number(v) * 1000).toISOString().replace(".000Z", "Z") : "");

/// Source catalog: the admitted public sources with key need and licence. A chosen source's request
/// is edited as JSON (prefilled with the catalog's example), previewed (first rows, nothing written)
/// and added to the model as a fetch-backed data entry whose snapshot is then refreshed.
export function DataSourcesPanel({ model, path, onChange }: { model: Model; path: string | null; onChange: (m: Model) => void }) {
  const [sources, setSources] = useState<DataSourceRow[]>([]);
  const [chosen, setChosen] = useState<DataSourceRow | null>(null);
  const [request, setRequest] = useState("");
  const [prom, setProm] = useState<PromForm | null>(null);
  const [csvPath, setCsvPath] = useState("");
  const [preview, setPreview] = useState<FetchPreview | null>(null);
  const [name, setName] = useState("");
  const [snapshot, setSnapshot] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const data = (model.data ?? {}) as Record<string, DataSource>;

  useEffect(() => {
    api.dataSources().then((r) => setSources(r.sources), (e) => setError(errorText(e)));
  }, []);

  const choose = (s: DataSourceRow) => {
    const n = unique(ident(s.name), data);
    setChosen(s);
    setRequest(JSON.stringify(s.example, null, 2));
    const ex = s.example as Record<string, unknown>;
    setProm(s.name === "prometheus" ? { endpoint: String(ex.endpoint ?? ""), query: String(ex.query ?? ""), start: String(ex.start ?? ""), end: String(ex.end ?? ""), step: String(ex.step ?? ""), credential: "" } : null);
    setPreview(null);
    setNote(null);
    setError(null);
    setName(n);
    setSnapshot(`data/${n}.csv`);
  };

  const parsedRequest = (): unknown => {
    if (prom) return promRequest(prom);
    try {
      return JSON.parse(request);
    } catch (e) {
      throw { kind: "error", message: `The request is not valid JSON: ${(e as Error).message}` };
    }
  };

  // Retry on the error banner reruns the operation that failed (preview, refresh of the added entry, save).
  const [retry, setRetry] = useState<(() => void) | undefined>();
  const fail = (e: unknown, again: () => void) => {
    setError(errorText(e));
    setRetry(() => again);
  };

  const runPreview = async () => {
    setBusy(true);
    setError(null);
    setNote(null);
    try {
      setPreview(await api.fetchPreview(parsedRequest()));
    } catch (e) {
      setPreview(null);
      fail(e, runPreview);
    } finally {
      setBusy(false);
    }
  };

  const add = async () => {
    if (!path || !preview) return;
    const entry = ident(name);
    if (data[entry]) return setError(`The model already has a data entry '${entry}'.`);
    if (!snapshot.trim()) return setError("Give the snapshot file a path, e.g. data/series.csv.");
    let fetchReq: DataSource["fetch"];
    try {
      fetchReq = parsedRequest() as DataSource["fetch"];
    } catch (e) {
      return setError(errorText(e));
    }
    const m: Model = JSON.parse(JSON.stringify(model));
    const dataSec = (m.data ??= {}) as Record<string, DataSource>;
    // Refresh writes `date,<value>`, or `id,timestamp,value` for long (Prometheus) results.
    dataSec[entry] = { source: snapshot.trim(), time: preview.long ? "timestamp" : "date", value: preview.long ? "value" : entry, fetch: fetchReq };
    onChange(m);
    await refreshAdded(m, entry, path);
  };

  const refreshAdded = async (m: Model, entry: string, modelPath: string) => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.refreshData(JSON.stringify(m), modelPath, [entry]);
      setNote(r.refreshed.map((e) => `Added data entry ${e.name}: ${e.values} values → ${snapshot.trim()}, fetched ${e.meta.fetched_at} — ${e.meta.attribution}`).join("\n"));
    } catch (e) {
      fail(e, () => void refreshAdded(m, entry, modelPath));
    } finally {
      setBusy(false);
    }
  };

  const saveCsv = async () => {
    setError(null);
    setNote(null);
    try {
      const request = parsedRequest();
      const out = isTauri ? await save({ defaultPath: `${ident(name || "series")}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] }) : csvPath.trim();
      if (!out) return;
      setBusy(true);
      const r = await api.fetchSave(request, out);
      setNote(`Saved ${r.values} values${r.series ? ` (${r.series} series)` : ""} → ${r.written}`);
    } catch (e) {
      fail(e, saveCsv);
    } finally {
      setBusy(false);
    }
  };
  const promField = (k: keyof PromForm, label: string, width: number, placeholder = "", hint = "") => (
    <label className="field inline compact">
      <span>{label}</span>
      <input aria-label={label} value={prom?.[k] ?? ""} placeholder={placeholder} style={{ width }} spellCheck={false}
        onChange={(e) => { setProm({ ...prom!, [k]: e.target.value }); setPreview(null); }} />
      {hint && <span className="muted">{hint}</span>}
    </label>
  );

  return (
    <div className="panel data-sources">
      <h3>
        Data sources <span className="muted">admitted public sources; check each licence before use</span>
      </h3>
      <div className="source-list">
        <table className="sobol">
          <thead>
            <tr><th>Source</th><th>Publisher</th><th>Key</th><th>Licence</th><th></th></tr>
          </thead>
          <tbody>
            {sources.map((s) => (
              <tr key={s.name} className={chosen?.name === s.name ? "best" : ""}>
                <td><code>{s.name}</code></td>
                <td>{s.publisher}</td>
                <td>{s.key === "none" ? "none" : `${s.key} ${s.key_env}`}</td>
                <td className="muted">{s.licence}</td>
                <td><button className="ghost small" onClick={() => choose(s)} aria-label={`Use ${s.name}`}>Use</button></td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {chosen && (
        <div className="source-request">
          {prom ? (
            <div className="metrics-form" role="group" aria-label="Metrics query">
              <div className="certainty-bar">
                {promField("endpoint", "Endpoint", 240, "https://prometheus.example:9090")}
                {promField("query", "PromQL query", 280, "sum(rate(http_requests_total[5m]))")}
              </div>
              <div className="certainty-bar">
                {promField("start", "Start (Unix seconds)", 110, "", unixDate(prom.start))}
                {promField("end", "End (Unix seconds)", 110, "", unixDate(prom.end))}
                {promField("step", "Step (seconds)", 70)}
                {promField("credential", "Credential name", 150, "optional, e.g. PROM_TOKEN")}
              </div>
              <div className="hint">Credential name: an environment variable or OS keychain entry (e.g. <code>METRICS_TOKEN</code>) that holds the bearer token, never the token itself; the token is sent over HTTPS only (or to a loopback address).</div>
            </div>
          ) : (
            <label className="field">
              <span>Request for <code>{chosen.name}</code> (JSON, as in a data entry's <code>fetch:</code>)</span>
              <textarea aria-label="Request JSON" rows={6} spellCheck={false} value={request} onChange={(e) => { setRequest(e.target.value); setPreview(null); }} />
            </label>
          )}
          <div className="hint">{chosen.attribution} · <a href={chosen.terms_url} target="_blank" rel="noreferrer">terms</a></div>
          <div className="certainty-bar">
            <button className="ghost small" onClick={runPreview} disabled={busy}>{busy && !preview ? "Fetching…" : "Preview"}</button>
          </div>
        </div>
      )}
      {chosen && preview && (
        <div className="source-preview">
          <div className="hint">{preview.description} · {preview.values} values · {preview.first} … {preview.last}</div>
          <table className="sobol" aria-label="Preview rows">
            <thead><tr>{preview.long && <th>Series</th>}<th>Date</th><th className="num">{preview.column}</th></tr></thead>
            <tbody>
              {preview.rows.map(([id, d, v], i) => (
                <tr key={i}>{preview.long && <td>{id}</td>}<td>{d}</td><td className="num">{v == null ? "" : fmt(v)}</td></tr>
              ))}
            </tbody>
          </table>
          {preview.values > preview.rows.length && <div className="hint">first {preview.rows.length} of {preview.values} values</div>}
          <div className="certainty-bar">
            <label className="field inline compact"><span>Name</span><input aria-label="Data entry name" value={name} onChange={(e) => setName(e.target.value)} style={{ width: 140 }} /></label>
            <label className="field inline compact"><span>Snapshot</span><input aria-label="Snapshot path" value={snapshot} onChange={(e) => setSnapshot(e.target.value)} style={{ width: 200 }} /></label>
            <button className="primary small" onClick={add} disabled={busy || !path}>Add to model and refresh</button>
            {!path && <span className="muted">Save the model first: the snapshot is written next to it.</span>}
          </div>
          <div className="certainty-bar">
            {!isTauri && <input className="path-input" aria-label="CSV path" placeholder="/path/to/series.csv" value={csvPath} onChange={(e) => setCsvPath(e.target.value)} />}
            <button className="ghost small" onClick={saveCsv} disabled={busy || (!isTauri && !csvPath.trim())} title={preview.long ? "Long format: id,timestamp,value" : "date,value"}>Save CSV…</button>
            <span className="muted">or save the full series as a CSV file{preview.long ? " (long format: id, timestamp, value)" : ""}</span>
          </div>
        </div>
      )}
      {note && <Banner role="status"><pre>{note}</pre></Banner>}
      {error && <ErrorBanner error={error} onRetry={retry ?? runPreview} />}
    </div>
  );
}

/// Collapsible profile of the source table: column types, missing values, ranges and a preview.
function DataProfile({ res }: { res: SeriesAnalysis }) {
  const [openP, setOpenP] = useState(false);
  const kind = (c: SeriesAnalysis["columns"][number]) => (c.dates ? "date" : c.numeric ? "number" : "text");
  return (
    <details className="panel data-profile" open={openP} onToggle={(e) => setOpenP((e.target as HTMLDetailsElement).open)}>
      <summary>
        <b>Data</b> <span className="muted">{res.file.split(/[/\\]/).pop()} · {res.rows} rows · {res.columns.length} columns</span>
      </summary>
      <table className="sobol">
        <thead>
          <tr><th>Column</th><th>Type</th><th className="num">Missing</th><th className="num">Distinct</th><th className="num">Min</th><th className="num">Mean</th><th className="num">Max</th><th className="num">Std dev</th></tr>
        </thead>
        <tbody>
          {res.columns.map((c) => (
            <tr key={c.name} className={c.name === res.value ? "best" : ""}>
              <td>{c.name}{c.name === res.value ? " ★" : c.name === res.time ? " ⏱" : ""}</td>
              <td className="muted">{kind(c)}</td>
              <td className={`num ${c.missing ? "warn" : ""}`}>{c.missing}</td>
              <td className="num">{c.distinct}</td>
              {c.stats ? (
                c.stats.map((v, i) => <td key={i} className="num">{fmt(v)}</td>)
              ) : (
                <td colSpan={4} className="muted">{c.range ? `${c.range[0]} … ${c.range[1]}` : ""}</td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
      <div className="preview-table">
        <table className="sobol">
          <thead><tr>{res.columns.map((c) => <th key={c.name}>{c.name}</th>)}</tr></thead>
          <tbody>
            {res.preview.map((r, i) => (
              <tr key={i}>{r.map((v, j) => <td key={j} className={res.columns[j]?.numeric ? "num" : ""}>{v}</td>)}</tr>
            ))}
          </tbody>
        </table>
        {res.rows > res.preview.length && <div className="hint">first {res.preview.length} of {res.rows} rows</div>}
      </div>
    </details>
  );
}

function paramText(p: FcMethodResult["spec"]["params"]): string {
  const a = p.arima;
  if (a) {
    const terms: string[] = [];
    const add = (name: string, v: number[]) => v.forEach((x, i) => terms.push(`${name}${i + 1} ${fmt(x, { digits: 3 })}`));
    add("ar", a.ar);
    add("ma", a.ma);
    add("sar", a.sar);
    add("sma", a.sma);
    if (a.order.constant) terms.push(`${a.order.d + a.order.sd ? "drift" : "mean"} ${fmt(a.mean)}`);
    terms.push(`AICc ${fmt(a.aicc, { digits: 1 })}`);
    return terms.join(", ");
  }
  return Object.entries(p)
    .map(([k, v]) => `${k} ${k === "window" ? v : fmt(Number(v), { digits: 3 })}`)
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
      {
        name: "History", type: "line", data: [...f.history, ...pad(h)], symbol: "none", lineStyle: { color: c.text, width: 1.5 }, itemStyle: { color: c.text },
        markArea: {
          silent: true,
          itemStyle: { color: c.warn, opacity: 0.12 },
          label: { show: false },
          data: r.event_marks.map(([s, len, name]) => [{ xAxis: x[s], name }, { xAxis: x[Math.min(s + len, x.length - 1)] }]),
        },
      },
      { name: "Fitted", type: "line", data: [...f.fitted.map((v) => (Number.isFinite(v) ? v : null)), ...pad(h)], symbol: "none", lineStyle: { color: c.assumption, width: 1, type: "dashed" }, itemStyle: { color: c.assumption } },
      { name: "Forecast", type: "line", data: fc, symbol: "none", lineStyle: { color: c.forecast, width: 2 }, itemStyle: { color: c.forecast } },
    ],
  };
}
