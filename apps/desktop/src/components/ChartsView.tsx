import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Model, type Overlay, type Scatter, type SimResult } from "../api";
import { fmt, pct } from "../format";
import { Chart, themeColors } from "./Chart";
import { ErrorBanner } from "./ErrorBanner";

const PALETTE = ["--forecast", "--assumption", "--decision", "--bad", "--muted"];

/// Overlay (compare forecast distributions) and scatter (trial-by-trial relationships).
export function ChartsView({ model, result }: { model: Model | null; result: SimResult | null }) {
  const outputs = Object.keys(model?.outputs ?? {});
  const assumptions = Object.keys(model?.assumptions ?? {});
  const [picked, setPicked] = useState<string[]>([]);
  const [x, setX] = useState<string>("");
  const [y, setY] = useState<string>("");
  const [overlay, setOverlay] = useState<Overlay | null>(null);
  const [scatter, setScatter] = useState<Scatter | null>(null);
  const [error, setError] = useState<string | null>(null);
  const c = themeColors();
  const css = getComputedStyle(document.documentElement);

  // Sensible defaults once results exist.
  useEffect(() => {
    if (!result) return;
    const outs = result.outputs.map((o) => o.name);
    setPicked((p) => (p.length ? p.filter((n) => outs.includes(n)) : outs.slice(0, 3)));
    setY((v) => (outs.includes(v) ? v : outs[0] ?? ""));
    const top = result.outputs[0]?.sensitivity[0]?.assumption;
    setX((v) => v || top || assumptions[0] || "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [result]);

  useEffect(() => {
    if (!result || picked.length === 0) return setOverlay(null);
    api.overlay(picked).then(setOverlay, (e) => setError(errorText(e)));
  }, [result, picked]);

  useEffect(() => {
    if (!result || !x || !y) return setScatter(null);
    api.scatter(x, y).then(setScatter, (e) => setError(errorText(e)));
  }, [result, x, y]);

  const overlayOption = useMemo(() => {
    if (!overlay || overlay.edges.length < 2) return null;
    const mids = overlay.edges.slice(0, -1).map((e, i) => (e + overlay.edges[i + 1]) / 2);
    return {
      animation: false,
      grid: { left: 8, right: 16, top: 32, bottom: 24, containLabel: true },
      legend: { top: 0, textStyle: { color: c.muted } },
      tooltip: { trigger: "axis", valueFormatter: (v: number) => pct(v, 2) },
      xAxis: { type: "value", min: overlay.edges[0], max: overlay.edges[overlay.edges.length - 1], axisLabel: { color: c.muted, formatter: (v: number) => fmt(v), hideOverlap: true }, splitLine: { show: false } },
      yAxis: { type: "value", axisLabel: { color: c.muted, formatter: (v: number) => pct(v, 0) }, splitLine: { lineStyle: { color: c.line, opacity: 0.5 } } },
      series: overlay.series.map(([name, freq], i) => {
        const color = css.getPropertyValue(PALETTE[i % PALETTE.length]).trim();
        return {
          name: model?.outputs?.[name]?.label ?? name,
          type: "line",
          step: "middle",
          showSymbol: false,
          data: mids.map((m, k) => [m, freq[k]]),
          lineStyle: { color, width: 1.5 },
          itemStyle: { color },
          areaStyle: { color, opacity: 0.12 },
        };
      }),
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [overlay]);

  const scatterOption = useMemo(() => {
    if (!scatter) return null;
    return {
      animation: false,
      grid: { left: 8, right: 16, top: 16, bottom: 32, containLabel: true },
      tooltip: { formatter: (p: { value: [number, number] }) => `${x}: ${fmt(p.value[0])}<br/>${y}: ${fmt(p.value[1])}` },
      xAxis: { type: "value", scale: true, name: x, nameLocation: "middle", nameGap: 24, nameTextStyle: { color: c.muted }, axisLabel: { color: c.muted, formatter: (v: number) => fmt(v), hideOverlap: true }, splitLine: { lineStyle: { color: c.line, opacity: 0.4 } } },
      yAxis: { type: "value", scale: true, axisLabel: { color: c.muted, formatter: (v: number) => fmt(v) }, splitLine: { lineStyle: { color: c.line, opacity: 0.4 } } },
      series: [{ type: "scatter", data: scatter.points, symbolSize: 3, itemStyle: { color: c.forecast, opacity: 0.45 } }],
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scatter]);

  if (!result) return <div className="empty muted">Run the simulation to compare forecasts and explore relationships.</div>;

  return (
    <div className="output-view">
      {error && <ErrorBanner error={error} />}
      <section className="panel">
        <h3>Overlay <span className="muted">compare forecast distributions</span></h3>
        <div className="checks">
          {outputs.map((o) => (
            <label key={o} className="check">
              <input
                type="checkbox"
                checked={picked.includes(o)}
                onChange={(e) => setPicked((p) => (e.target.checked ? [...p, o] : p.filter((n) => n !== o)))}
              />
              {model?.outputs?.[o]?.label ?? o}
            </label>
          ))}
        </div>
        {overlayOption ? <Chart option={overlayOption} height={240} /> : <div className="chart-empty small">Pick at least one forecast.</div>}
      </section>
      <section className="panel">
        <h3>
          Scatter <span className="muted">trial by trial</span>
          {scatter && (
            <span className="muted right-push">
              rank correlation {fmt(scatter.spearman, { digits: 3 })} · linear {fmt(scatter.pearson, { digits: 3 })} · {scatter.points.length.toLocaleString()} of {scatter.n.toLocaleString()} trials shown
            </span>
          )}
        </h3>
        <div className="certainty-bar">
          <label className="field inline">
            <span>X</span>
            <select value={x} onChange={(e) => setX(e.target.value)}>
              <optgroup label="Assumptions">{assumptions.map((a) => <option key={a}>{a}</option>)}</optgroup>
              <optgroup label="Forecasts">{outputs.map((o) => <option key={o}>{o}</option>)}</optgroup>
            </select>
          </label>
          <label className="field inline">
            <span>Y</span>
            <select value={y} onChange={(e) => setY(e.target.value)}>{outputs.map((o) => <option key={o}>{o}</option>)}</select>
          </label>
        </div>
        {scatterOption && <Chart option={scatterOption} height={280} />}
      </section>
    </div>
  );
}
