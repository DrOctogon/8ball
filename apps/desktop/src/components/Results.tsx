import { useEffect, useMemo, useState } from "react";
import { api, errorText, type ForecastSummary, type Histogram, type Model, type OutputResult, type SimResult, type SobolResult } from "../api";
import { fmt, pct } from "../format";
import { Chart, themeColors } from "./Chart";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

type Props = {
  model: Model | null;
  result: SimResult | null;
  histograms: Record<string, Histogram>;
  running: boolean;
  selected: string | null;
  onSelect: (name: string) => void;
  text: string;
  path: string | null;
  onRun: () => void;
  /** Why the model cannot run (errors), or null. */
  runBlocked: string | null;
};

const num = (s: string): number | null => (s.trim() === "" || Number.isNaN(Number(s)) ? null : Number(s));

export function Results({ model, result, histograms, running, selected, onSelect, text, path, onRun, runBlocked }: Props) {
  const outputs = Object.keys(model?.outputs ?? {});
  const name = selected && outputs.includes(selected) ? selected : outputs[0] ?? null;
  const out = result?.outputs.find((o) => o.name === name) ?? null;
  const hist = name ? histograms[name] : undefined;

  if (!model || outputs.length === 0) {
    return (
      <div className="empty">
        <p>No forecasts yet.</p>
        <p className="muted">Mark a formula with ◆ in the sheet (or add it under <code>outputs:</code>) to track it.</p>
      </div>
    );
  }
  return (
    <div className="results">
      <nav className="tabs" role="tablist">
        {outputs.map((o) => (
          <button key={o} role="tab" aria-selected={o === name} className={o === name ? "active" : ""} onClick={() => onSelect(o)}>
            {model.outputs?.[o]?.label ?? o}
          </button>
        ))}
      </nav>
      {name && out?.text && !running && <TextOutputView out={out} />}
      {name && !(out?.text && !running) && (
        <OutputView
          key={name}
          name={name}
          format={model.outputs?.[name]?.format}
          defaultRange={model.outputs?.[name]?.certainty}
          out={out}
          hist={hist}
          running={running}
          onRun={onRun}
          runBlocked={runBlocked}
        />
      )}
      {result && !running && !!result.forecasts?.length && <ForecastsPanel forecasts={result.forecasts} />}
      {result && !running && <SobolPanel text={text} path={path} />}
      {result && (
        <footer className="receipt" title={`run ${result.receipt.run_id} · model ${result.receipt.model_sha256.slice(0, 12)}`}>
          {result.receipt.trials_run.toLocaleString()} trials · {result.receipt.sampling.replace("_", " ")} · seed {result.receipt.seed} ·{" "}
          {result.receipt.duration_ms} ms · {result.receipt.stop_reason === "cancelled" ? "stopped early (partial)" : result.receipt.stop_reason.replace("_", " ")}
          {result.notes?.map((n) => (
            <div key={n}>ℹ {n}</div>
          ))}
          {result.warnings.map((w) => (
            <div key={w} className="warn">⚠ {w}</div>
          ))}
        </footer>
      )}
    </div>
  );
}

function OutputView({
  name,
  format,
  defaultRange,
  out,
  hist,
  running,
  onRun,
  runBlocked,
}: {
  name: string;
  format?: string;
  defaultRange?: { min?: number | null; max?: number | null };
  out: OutputResult | null;
  hist?: Histogram;
  running: boolean;
  onRun: () => void;
  runBlocked: string | null;
}) {
  const [lo, setLo] = useState(defaultRange?.min?.toString() ?? "");
  const [hi, setHi] = useState(defaultRange?.max?.toString() ?? "");
  const [certainty, setCertainty] = useState<number | null>(null);
  const min = num(lo);
  const max = num(hi);
  const f = (v: number | null | undefined) => fmt(v, { format });

  useEffect(() => {
    if (!out || running) return;
    let live = true;
    api.certainty(name, min, max).then((c) => live && setCertainty(c), () => live && setCertainty(null));
    return () => {
      live = false;
    };
  }, [name, min, max, out, running]);

  const c = themeColors();
  const option = useMemo(() => {
    if (!hist || hist.counts.length === 0) return null;
    const total = hist.total || 1;
    const data = hist.counts.map((n, i) => {
      const mid = (hist.edges[i] + hist.edges[i + 1]) / 2;
      const inside = (min == null || mid >= min) && (max == null || mid <= max);
      return { value: [mid, n / total], itemStyle: { color: inside ? c.forecast : c.faint } };
    });
    const width = hist.edges[1] - hist.edges[0];
    const marks = [min, max].filter((v): v is number => v != null).map((v) => ({ xAxis: v }));
    return {
      animation: false,
      grid: { left: 8, right: 16, top: 16, bottom: 28, containLabel: true },
      xAxis: {
        type: "value",
        min: hist.edges[0],
        max: hist.edges[hist.edges.length - 1],
        axisLabel: { color: c.muted, formatter: (v: number) => f(v), showMinLabel: false, showMaxLabel: false, hideOverlap: true },
        splitLine: { show: false },
        axisLine: { lineStyle: { color: c.line } },
      },
      yAxis: {
        type: "value",
        axisLabel: { color: c.muted, formatter: (v: number) => pct(v, 0) },
        splitLine: { lineStyle: { color: c.line, opacity: 0.5 } },
      },
      tooltip: {
        trigger: "item",
        formatter: (p: { value: [number, number] }) =>
          `${f(p.value[0] - width / 2)} – ${f(p.value[0] + width / 2)}<br/>${pct(p.value[1], 2)} of trials`,
      },
      brush: { xAxisIndex: 0, brushType: "lineX", brushMode: "single", transformable: false, brushStyle: { color: "rgba(127,127,127,0.12)" } },
      toolbox: { show: false },
      series: [
        {
          type: "bar",
          data,
          barWidth: "96%",
          markLine: marks.length
            ? { symbol: "none", silent: true, label: { show: false }, lineStyle: { color: c.text, type: "dashed" }, data: marks }
            : undefined,
        },
      ],
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hist, min, max, c.forecast, c.faint]);

  const s = out?.summary;
  const pctl = (p: number) => out?.percentiles.find(([q]) => Math.abs(q - p) < 1e-9)?.[1];

  return (
    <div className="output-view">
      <div className="certainty-bar">
        <label className="field inline">
          <span>From</span>
          <input value={lo} onChange={(e) => setLo(e.target.value)} placeholder="−∞" inputMode="decimal" aria-label="Certainty range minimum" />
        </label>
        <label className="field inline">
          <span>to</span>
          <input value={hi} onChange={(e) => setHi(e.target.value)} placeholder="+∞" inputMode="decimal" aria-label="Certainty range maximum" />
        </label>
        {out?.periods && <span className="muted">final period · {out.periods[out.periods.length - 1]?.label}</span>}
        <div className="certainty" aria-live="polite">
          <span className="big">{!out && !running ? "—" : running || certainty == null ? "…" : pct(certainty, 2)}</span>
          <span className="muted">certainty</span>
          <Help term="certainty" label="certainty" />
        </div>
      </div>
      <div className="chart-box">
        {option ? (
          <Chart
            option={option}
            height={260}
            onBrush={(r) => {
              if (!r) return;
              setLo(String(Number(r[0].toPrecision(4))));
              setHi(String(Number(r[1].toPrecision(4))));
            }}
          />
        ) : (
          <div className="chart-empty">
            {running ? "Running…" : (
              <div>
                <p>Run the model to see the range of possible outcomes and the chance of landing in the range above.</p>
                {runBlocked ? <p className="warn">{runBlocked}</p> : <button className="primary" onClick={onRun}>Run simulation</button>}
              </div>
            )}
          </div>
        )}
        {hist && (hist.below > 0 || hist.above > 0) && (
          <div className="hint right">{(hist.below + hist.above).toLocaleString()} extreme trials not shown</div>
        )}
      </div>

      {s && (
        <dl className="stats-grid">
          <Stat k="Mean" v={f(s.mean)} />
          <Stat k="Median" v={f(s.median)} />
          <Stat k="Std. dev." v={f(s.std)} />
          <Stat k="P5" v={f(pctl(0.05))} />
          <Stat k="P95" v={f(pctl(0.95))} />
          <Stat k="Min" v={f(s.min)} />
          <Stat k="Max" v={f(s.max)} />
          <Stat k="Skewness" v={fmt(s.skewness, { digits: 3 })} />
          <Stat k="Mean std. error" v={f(s.mean_std_error)} />
        </dl>
      )}
      {out?.capability && <CapabilityView c={out.capability} />}
      {out?.risk && <RiskView r={out.risk} f={f} />}
      {out?.periods && <FanChart periods={out.periods} format={format} />}
      {out && out.sensitivity.length > 0 && <SensitivityChart out={out} />}
      {out && out.invalid_trials > 0 && <p className="warn">{out.invalid_trials} trials produced no number (e.g. division by zero) and are excluded.</p>}
    </div>
  );
}

const Stat = ({ k, v }: { k: string; v: string }) => (
  <div className="stat">
    <dt>{k}</dt>
    <dd>{v}</dd>
  </div>
);

function TextOutputView({ out }: { out: OutputResult }) {
  const categories = out.text?.categories ?? [];
  return (
    <div className="output-view">
      <section className="panel text-frequencies">
        <h3>Categories</h3>
        <p className="hint">Share of trials per value of this text output, most frequent first.</p>
        <table className="sobol" aria-label="Text output frequencies">
          <thead>
            <tr>
              <th scope="col">Value</th>
              <th scope="col" className="num">Trials</th>
              <th scope="col" className="num">Share</th>
            </tr>
          </thead>
          <tbody>
            {categories.map((c) => (
              <tr key={c.value}>
                <td>{c.value === "" ? <span className="muted">(empty text)</span> : c.value}</td>
                <td className="num">{c.count.toLocaleString()}</td>
                <td className="num">{pct(c.share, 2)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      {out.invalid_trials > 0 && <p className="warn">{out.invalid_trials} trials produced an error (e.g. MID before the first character) and are excluded.</p>}
    </div>
  );
}

function RiskView({ r, f }: { r: NonNullable<OutputResult["risk"]>; f: (v: number) => string }) {
  const c = Number((r.confidence * 100).toFixed(2));
  const rest = Number((100 - c).toFixed(2));
  return (
    <section className="panel">
      <h3>Tail risk</h3>
      <dl className="stats-grid">
        <Stat k={`VaR ${c}%`} v={f(r.var)} />
        <Stat k={`CVaR ${c}%`} v={f(r.cvar)} />
        {r.max_drawdown && (
          <>
            <Stat k="Max drawdown (mean)" v={f(r.max_drawdown.mean)} />
            <Stat k="Max drawdown P50" v={f(r.max_drawdown.p50)} />
            <Stat k="Max drawdown P95" v={f(r.max_drawdown.p95)} />
            <Stat k="Max drawdown P99" v={f(r.max_drawdown.p99)} />
          </>
        )}
      </dl>
      <p className="hint">
        In {c}% of cases the value is {r.tail === "upper" ? "at most" : "at least"} the VaR. CVaR is the average of the worst {rest}% of cases.
        {r.max_drawdown && " Max drawdown is the largest fall from a peak to a later period within one trial."}
      </p>
    </section>
  );
}

function CapabilityView({ c }: { c: NonNullable<OutputResult["capability"]> }) {
  const d = (v: number | null) => (v == null ? "—" : fmt(v, { digits: 3 }));
  return (
    <section className="panel">
      <h3>Process capability</h3>
      <dl className="stats-grid">
        <Stat k="Cp" v={d(c.cp)} />
        <Stat k="Cpk" v={d(c.cpk)} />
        <Stat k="Cpm" v={d(c.cpm)} />
        <Stat k="Z-LSL" v={d(c.z_lsl)} />
        <Stat k="Z-USL" v={d(c.z_usl)} />
        <Stat k="PPM out of spec" v={fmt(c.ppm_total, { digits: 0 })} />
      </dl>
    </section>
  );
}

function SensitivityChart({ out }: { out: OutputResult }) {
  const c = themeColors();
  const rows = out.sensitivity.slice(0, 10).reverse();
  const option = {
    animation: false,
    grid: { left: 8, right: 48, top: 4, bottom: 4, containLabel: true },
    xAxis: { type: "value", min: -1, max: 1, show: false },
    yAxis: { type: "category", data: rows.map((r) => r.assumption), axisLabel: { color: c.text }, axisLine: { show: false }, axisTick: { show: false } },
    tooltip: {
      formatter: (p: { dataIndex: number }) => {
        const r = rows[p.dataIndex];
        return `${r.assumption}<br/>contribution ${pct(r.contribution_to_variance)}<br/>rank correlation ${fmt(r.rank_correlation, { digits: 3 })}`;
      },
    },
    series: [
      {
        type: "bar",
        data: rows.map((r) => ({ value: r.contribution_to_variance, itemStyle: { color: r.contribution_to_variance >= 0 ? c.assumption : c.bad } })),
        label: { show: true, position: "right", color: c.muted, formatter: (p: { value: number }) => pct(p.value) },
        barMaxWidth: 16,
      },
    ],
  };
  return (
    <section className="panel">
      <h3>Sensitivity <span className="muted">contribution to variance</span></h3>
      <Chart option={option} height={Math.max(80, rows.length * 26 + 16)} />
    </section>
  );
}

function FanChart({ periods, format }: { periods: NonNullable<OutputResult["periods"]>; format?: string }) {
  const c = themeColors();
  const labels = periods.map((p) => p.label);
  const option = {
    animation: false,
    grid: { left: 8, right: 16, top: 16, bottom: 24, containLabel: true },
    xAxis: { type: "category", data: labels, boundaryGap: false, axisLabel: { color: c.muted } },
    yAxis: { type: "value", scale: true, axisLabel: { color: c.muted, formatter: (v: number) => fmt(v, { format }) }, splitLine: { lineStyle: { color: c.line, opacity: 0.5 } } },
    tooltip: { trigger: "axis", valueFormatter: (v: number) => fmt(v, { format }) },
    series: [
      { name: "P5", type: "line", data: periods.map((p) => p.p5), stack: "band", lineStyle: { opacity: 0 }, showSymbol: false },
      { name: "P5–P95", type: "line", data: periods.map((p) => p.p95 - p.p5), stack: "band", lineStyle: { opacity: 0 }, areaStyle: { color: c.forecast, opacity: 0.2 }, showSymbol: false, tooltip: { show: false } },
      { name: "Mean", type: "line", data: periods.map((p) => p.mean), lineStyle: { color: c.forecast, width: 2 }, itemStyle: { color: c.forecast } },
    ],
  };
  return (
    <section className="panel">
      <h3>By period <span className="muted">mean and 5–95% band</span></h3>
      <Chart option={option} height={200} />
    </section>
  );
}

/** Mirrors the HTML report's Forecasts section (eightball-report `forecasts_section`). */
function ForecastsPanel({ forecasts }: { forecasts: ForecastSummary[] }) {
  const rows = forecasts.map((f) => {
    const c = f.calibration;
    // Hierarchy nodes: intervals come from reconciled joint paths, not a backtest.
    if (!c) return f.observations == null ? { f, source: "reconciled", c80: "—", c95: "—" } : { f, source: "model", c80: "not measured", c95: "not measured" };
    // The reported coverage is that of the interval actually used.
    const conformal = c.interval_method === "conformal";
    const at = (level: number) => {
      const v = c.coverage.find((x) => Math.abs(x.level - level) < 1e-9);
      return v ? pct(conformal ? v.conformal : v.model) : "—";
    };
    return { f, source: conformal ? "conformal" : "model", c80: at(0.8), c95: at(0.95) };
  });
  const notes = forecasts.filter((f) => f.calibration?.note);
  const unmeasured = forecasts.some((f) => !f.calibration && f.observations != null);
  const revised = forecasts.some((f) => f.backtest_vintages === false);
  return (
    <section className="panel">
      <h3>Forecasts <span className="muted">backtest interval coverage</span></h3>
      <table className="forecasts">
        <thead>
          <tr><th>Forecast</th><th>Method</th><th className="num">History</th><th>Interval</th><th className="num">80% coverage</th><th className="num">95% coverage</th><th className="num">Sum coverage</th><th className="num">Mean coverage</th><th>Backtest data</th></tr>
        </thead>
        <tbody>
          {rows.map(({ f, source, c80, c95 }) => (
            <tr key={f.name}>
              <td><code>{f.name}</code></td>
              <td>{f.method}</td>
              <td className="num">{f.observations ?? "—"}</td>
              <td>{(100 * f.interval).toFixed(0)}% {source}</td>
              <td className="num">{c80}</td>
              <td className="num">{c95}</td>
              <td className="num">{f.aggregate_coverage ? pct(f.aggregate_coverage.sum) : "—"}</td>
              <td className="num">{f.aggregate_coverage ? pct(f.aggregate_coverage.mean) : "—"}</td>
              <td>{f.backtest_vintages == null ? "—" : f.backtest_vintages ? "as published (vintages)" : "revised"}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {notes.map((f) => (
        <p key={f.name} className="hint"><code>{f.name}</code>: {f.calibration?.note}</p>
      ))}
      <p className="hint">
        Coverage is the share of backtest values, period by period, that fell inside the interval; a calibrated 80% interval covers about 80%. Sum and mean coverage check the forecast's interval for the total and the average over each backtest window (what <code>aggregate: sum</code> and <code>mean</code> assumptions sample); holdout validation measures only these.
        {unmeasured && <> To measure it, validate the forecast with <code>validation: {"{ kind: rolling_windows, size: N }"}</code>.</>}
        {revised && <> Backtests on <em>revised</em> data were fitted on today's values, which later revisions may have improved; for FRED series, <code>vintages: true</code> fits each window on the values published at the time.</>}
      </p>
    </section>
  );
}

function SobolPanel({ text, path }: { text: string; path: string | null }) {
  const [res, setRes] = useState<SobolResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = () => {
    setBusy(true);
    setError(null);
    api.sensitivity(text, 8192, path).then(
      (r) => {
        setRes(r);
        setBusy(false);
      },
      (e) => {
        setError(errorText(e));
        setBusy(false);
      },
    );
  };
  return (
    <section className="panel">
      <h3>
        Variance analysis <span className="muted">Sobol indices, including interactions</span>
        <Help term="sobol_indices" label="Sobol indices" />
        <button className="ghost small" onClick={run} disabled={busy}>{busy ? "Analysing…" : res ? "Re-run" : "Analyse"}</button>
      </h3>
      {error && <ErrorBanner error={error} />}
      {res?.outputs.map((o) => (
        <table key={o.output} className="sobol">
          <thead>
            <tr><th>{o.output}</th><th className="num">First order</th><th className="num">Total</th></tr>
          </thead>
          <tbody>
            {o.indices.map((i) => (
              <tr key={i.assumption}>
                <td>{i.assumption}</td>
                <td className="num">{pct(i.first_order)}</td>
                <td className="num"><Bar v={i.total} />{pct(i.total)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ))}
      {res && <p className="hint">{res.evaluations.toLocaleString()} model evaluations</p>}
    </section>
  );
}

const Bar = ({ v }: { v: number }) => <span className="meter" style={{ width: `${Math.max(0, Math.min(1, v)) * 60}px` }} />;
