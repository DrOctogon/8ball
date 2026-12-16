import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Model, type TornadoResult } from "../api";
import { currencyOf, displayName, formatterFor } from "../format";
import { Chart, themeColors } from "./Chart";
import { Help } from "./Help";
import { ChartFrame } from "./ui";
import { ErrorBanner } from "./ErrorBanner";

const PRESETS = {
  tornado: [0.1, 0.9],
  spider: [0.1, 0.3, 0.5, 0.7, 0.9],
} as const;

type RenderApi = {
  value: (i: number) => number;
  coord: (v: [number, number]) => [number, number];
  size: (v: [number, number]) => [number, number];
  visual: (key: string) => string;
};

/// Floating horizontal bar from `from` to `to` on category row `row` (works for negative values).
const floatingBar = (_: unknown, a: RenderApi) => {
  const row = a.value(0);
  const [x0, y] = a.coord([a.value(1), row]);
  const [x1] = a.coord([a.value(2), row]);
  const h = a.size([0, 1])[1] * 0.55;
  return { type: "rect", shape: { x: Math.min(x0, x1), y: y - h / 2, width: Math.max(Math.abs(x1 - x0), 1), height: h }, style: { fill: a.visual("color") } };
};

/// One-at-a-time sensitivity: each assumption swept alone while the others sit at their median.
export function TornadoView({ text, path, model, selected, onSelect }: { text: string; path: string | null; model: Model | null; selected: string | null; onSelect: (o: string) => void }) {
  const [mode, setMode] = useState<keyof typeof PRESETS>("tornado");
  const [res, setRes] = useState<TornadoResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    setBusy(true);
    const t = setTimeout(() => {
      api.tornado(text, [...PRESETS[mode]], path).then(
        (r) => {
          if (!live) return;
          setRes(r);
          setError(null);
          setBusy(false);
        },
        (e) => {
          if (!live) return;
          setError(errorText(e));
          setBusy(false);
        },
      );
    }, 250);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [text, mode, path]);

  const outputs = Object.keys(model?.outputs ?? {});
  const name = selected && outputs.includes(selected) ? selected : outputs[0];
  const out = res?.outputs.find((o) => o.output === name);
  const format = name ? model?.outputs?.[name]?.format : undefined;
  const currency = currencyOf(model);
  const ends = out?.bars.flatMap((b) => b.points.map((p) => p.output)).concat(out.base, ...out.bars.map((b) => b.swing)) ?? [];
  const fo = formatterFor(ends, { format, currency });
  const f = fo.value;
  // Inputs have their own units, so each row gets its own decimals (0.44 → 0.56 beside 250 → 450).
  const fi = (b: { points: { input: number }[] }) => formatterFor(b.points.map((p) => p.input));
  const c = themeColors();
  // Chart names: the label, falling back to the id where two labels collide (ECharts merges equal names).
  const labels = out?.bars.map((b) => displayName(model, b.assumption).primary) ?? [];
  const nameOf = (id: string) => {
    const l = displayName(model, id).primary;
    return labels.filter((x) => x === l).length > 1 ? id : l;
  };

  const option = useMemo(() => {
    if (!out || !res) return null;
    if (mode === "spider") {
      return {
        animation: false,
        grid: { left: 8, right: 24, top: 32, bottom: 24, containLabel: true },
        legend: { type: "scroll", top: 0, textStyle: { color: c.muted } },
        xAxis: { type: "category", data: res.percentiles.map((p) => `P${Math.round(p * 100)}`), axisLabel: { color: c.muted } },
        yAxis: { type: "value", scale: true, axisLabel: { color: c.muted, formatter: fo.axis }, splitLine: { lineStyle: { color: c.line, opacity: 0.5 } } },
        tooltip: { trigger: "axis", valueFormatter: (v: number) => f(v) },
        series: out.bars.slice(0, 8).map((b) => ({ name: nameOf(b.assumption), type: "line", data: b.points.map((p) => p.output), symbolSize: 6 })),
      };
    }
    const bars = [...out.bars].reverse();
    const ends = bars.flatMap((b) => b.points.map((p) => p.output)).concat(out.base);
    const pad = (Math.max(...ends) - Math.min(...ends)) * 0.05 || 1;
    const side = (pick: (n: number) => number, color: string, label: string) => ({
      name: label,
      type: "custom",
      renderItem: floatingBar,
      itemStyle: { color },
      encode: { x: [1, 2], y: 0 },
      data: bars.map((b, i) => [i, out.base, b.points[pick(b.points.length)].output]),
    });
    return {
      animation: false,
      grid: { left: 8, right: 24, top: 28, bottom: 36, containLabel: true },
      legend: { top: 0, right: 0, textStyle: { color: c.muted } },
      xAxis: {
        type: "value",
        min: Math.min(...ends) - pad,
        max: Math.max(...ends) + pad,
        axisLabel: { color: c.muted, formatter: fo.axis, hideOverlap: true },
        splitLine: { lineStyle: { color: c.line, opacity: 0.5 } },
      },
      yAxis: { type: "category", data: bars.map((b) => nameOf(b.assumption)), axisLabel: { color: c.text }, axisTick: { show: false } },
      tooltip: {
        formatter: (p: { dataIndex: number }) => {
          const b = bars[p.dataIndex];
          const lines = b.points.map((q) => `P${Math.round(q.percentile * 100)}: input ${fi(b).value(q.input)} → ${f(q.output)}`);
          return `<b>${nameOf(b.assumption)}</b><br/>${lines.join("<br/>")}<br/>swing ${f(b.swing)}`;
        },
      },
      series: [
        side(() => 0, c.low, `At P${Math.round(res.percentiles[0] * 100)}`),
        {
          ...side((n) => n - 1, c.high, `At P${Math.round(res.percentiles[res.percentiles.length - 1] * 100)}`),
          markLine: {
            symbol: "none",
            silent: true,
            lineStyle: { color: c.text, type: "dashed" },
            label: { formatter: `base ${f(out.base)}`, color: c.muted, position: "end" },
            data: [{ xAxis: out.base }],
          },
        },
      ],
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [out, mode, res]);

  return (
    <div className="output-view">
      <div className="certainty-bar">
        <div className="segmented" role="radiogroup" aria-label="Chart type">
          {(["tornado", "spider"] as const).map((m) => (
            <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? "active" : ""} onClick={() => setMode(m)}>
              {m === "tornado" ? "Tornado" : "Spider"}
            </button>
          ))}
        </div>
        <Help term="tornado" label="a tornado chart" />
        {outputs.length > 0 && (
          <label className="field inline">
            <span>Output</span>
            <select value={name} onChange={(e) => onSelect(e.target.value)}>
              {outputs.map((o) => <option key={o} value={o}>{model?.outputs?.[o]?.label ?? o}</option>)}
            </select>
          </label>
        )}
        <span className="muted right-push">Each assumption moves alone; the others stay at their median.</span>
      </div>
      {error && <ErrorBanner error={error} />}
      <ChartFrame>
        {option ? (
          <Chart option={option} height={mode === "tornado" ? Math.max(200, (out?.bars.length ?? 0) * 38 + 60) : 300} />
        ) : (
          <div className="chart-empty">{busy ? "Computing…" : "No assumptions to sweep."}</div>
        )}
      </ChartFrame>
      {out && mode === "tornado" && (
        <table className="sobol">
          <thead>
            <tr>
              <th>Assumption</th>
              <th className="num">Input range</th>
              <th className="num">Output at low</th>
              <th className="num">Output at high</th>
              <th className="num">Swing</th>
            </tr>
          </thead>
          <tbody>
            {out.bars.map((b) => (
              <tr key={b.assumption}>
                <td>{displayName(model, b.assumption).primary}{displayName(model, b.assumption).secondary && <> <code className="muted">{b.assumption}</code></>}</td>
                <td className="num">{fi(b).value(b.points[0].input)} → {fi(b).value(b.points[b.points.length - 1].input)}</td>
                <td className="num">{f(b.points[0].output)}</td>
                <td className="num">{f(b.points[b.points.length - 1].output)}</td>
                <td className="num">{f(b.swing)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {res?.warnings.map((w) => <p key={w} className="warn">⚠ {w}</p>)}
    </div>
  );
}
