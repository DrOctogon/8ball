import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Frontier, type FrontierProgress, type Model, type OptCandidate, type OptimizeView as View } from "../api";
import { Chart, themeColors } from "./Chart";
import { Help } from "./Help";
import { fmt, formatterFor } from "../format";
import { Banner, ChartFrame, Stat } from "./ui";
import { ErrorBanner } from "./ErrorBanner";

type Props = { text: string; path: string | null; model: Model | null; errors: number; onApply: (text: string) => void; onChange: (m: Model) => void };

const METHOD: Record<View["result"]["method"], string> = {
  cma_es: "CMA-ES",
  nsga2: "NSGA-II",
  bayes: "Bayesian optimization",
  grid: "Every combination",
};

const EXAMPLE = `decisions:
  order_qty: { type: integer, min: 1000, max: 4000, step: 50 }
optimize:
  objectives:
    - maximize: { output: profit, stat: mean }
  requirements:
    - { output: profit, stat: prob_below, threshold: 0, op: le, value: 0.05 }`;

/// OptQuest-style optimization: run, watch progress, inspect the best solution or Pareto front,
/// and apply a solution to the model.
export function OptimizeView({ text, path, model, errors, onApply, onChange }: Props) {
  const [budget, setBudget] = useState("");
  const [trials, setTrials] = useState("");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<{ done: number; budget: number; best?: number } | null>(null);
  const [view, setView] = useState<View | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picked, setPicked] = useState<number | null>(null);
  const [frontier, setFrontier] = useState<Frontier | null>(null);
  const [sweeping, setSweeping] = useState(false);
  const [sweepProgress, setSweepProgress] = useState<FrontierProgress | null>(null);
  const opt = model?.optimize as { objectives?: unknown[]; islands?: number } | undefined;
  const modelIslands = opt?.islands ?? 1;
  const [islands, setIslands] = useState(String(modelIslands));
  useEffect(() => setIslands(String(modelIslands)), [modelIslands]);
  const islandsOk = /^\d+$/.test(islands) && Number(islands) >= 1;

  useEffect(() => {
    const un = api.onOptProgress((p) => setProgress((old) => ({ done: p.done, budget: p.budget, best: old?.best })));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const hasDecisions = Object.keys(model?.decisions ?? {}).length > 0;
  if (!opt || !hasDecisions) {
    return (
      <div className="output-view">
        <div className="empty muted">
          <p>This model has nothing to optimize yet. Add decision variables and an <code>optimize</code> section in the YAML, for example:</p>
          <pre className="example">{EXAMPLE}</pre>
          <p>Or open the <b>Seasonal inventory order</b> or <b>Loan process improvement</b> template.</p>
        </div>
      </div>
    );
  }

  // Islands live in the model (`optimize.islands`), so optimize and frontier runs both read them.
  const editIslands = (v: string) => {
    setIslands(v);
    if (!model || !/^\d+$/.test(v) || Number(v) < 1 || Number(v) === modelIslands) return;
    const m: Model = JSON.parse(JSON.stringify(model));
    const o = m.optimize as { islands?: number };
    if (Number(v) === 1) delete o.islands;
    else o.islands = Number(v);
    onChange(m);
  };

  const run = async () => {
    setRunning(true);
    setError(null);
    setProgress(null);
    setPicked(null);
    try {
      const v = await api.optimize(text, path, budget ? Number(budget) : undefined, trials ? Number(trials) : undefined);
      setView(v);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setRunning(false);
    }
  };

  // Epsilon-constraint sweep (max candidates apply per point); Cancel keeps the finished points.
  const sweep = async () => {
    setRunning(true);
    setSweeping(true);
    setError(null);
    setProgress(null);
    setSweepProgress(null);
    const unlisten = await api.onFrontierProgress(setSweepProgress);
    try {
      setFrontier(await api.frontier(text, path, 8, budget ? Number(budget) : undefined, trials ? Number(trials) : undefined));
    } catch (e) {
      setError(errorText(e));
    } finally {
      unlisten();
      setRunning(false);
      setSweeping(false);
    }
  };

  const r = view?.result;
  const multi = (view?.objectives.length ?? 0) > 1;
  const chosen: OptCandidate | null = r
    ? picked != null
      ? r.candidates[picked]
      : r.best != null
        ? r.candidates[r.best]
        : null
    : null;

  const decisionText = (name: string, v: number) => {
    const cats = view?.categories[name];
    return cats ? cats[Math.round(v) - 1] ?? String(v) : Number.isInteger(v) ? v.toLocaleString() : fmt(v);
  };

  const apply = async (c: OptCandidate) => {
    try {
      onApply(await api.applySolution(text, c.decisions));
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div className="output-view optimize">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Max candidates</span>
          <input value={budget} onChange={(e) => setBudget(e.target.value.replace(/[^\d]/g, ""))} placeholder="auto" style={{ width: 70 }} aria-label="Max candidates" />
        </label>
        <label className="field inline compact">
          <span>Trials each</span>
          <input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} placeholder="adaptive" style={{ width: 80 }} aria-label="Trials per candidate" />
        </label>
        <label className="field inline compact" title="Parallel CMA-ES populations with migration (optimize.islands); 1 = off. Other methods ignore it with a warning.">
          <span>Islands</span>
          <input type="number" min={1} step={1} value={islands} onChange={(e) => editIslands(e.target.value)} aria-invalid={!islandsOk} style={{ width: 56 }} aria-label="Islands" />
        </label>
        <Help term="islands" label="islands" />
        {running ? (
          <button className="danger" onClick={() => api.cancel()}>{sweeping ? "■ Cancel" : "■ Stop"}</button>
        ) : (
          <>
            <button className="primary" onClick={run} disabled={errors > 0 || !islandsOk}>▶ Optimize</button>
            <button onClick={sweep} disabled={errors > 0 || !islandsOk} title="Trade-off between two objectives, or the objective and the first requirement">Frontier</button>
          </>
        )}
        {running && !sweeping && <span className="muted">{progress ? `${progress.done} / ${progress.budget} candidates…` : "searching…"}</span>}
        {sweeping && (
          <span className="muted" role="status">
            {sweepProgress
              ? `Frontier point ${Math.min(sweepProgress.points_done + 1, sweepProgress.points_total)} of ${sweepProgress.points_total} · ${sweepProgress.candidates_done} / ${sweepProgress.candidates_budget} candidates…`
              : "Sweeping the frontier…"}
          </span>
        )}
      </div>
      {!islandsOk && <Banner tone="warn" role="alert">Islands must be a whole number of at least 1 (1 = off).</Banner>}
      {error && <ErrorBanner error={error} />}
      {!r && !frontier && !running && !error && <div className="chart-empty">Press Optimize to search the decision space.</div>}
      {frontier && <FrontierPanel frontier={frontier} />}

      {r && view && (
        <>
          <div className="lead-line">
            {METHOD[r.method]}
            <span className="muted" style={{ fontWeight: 400 }}>
              {" "}· {r.evaluations} candidates · {r.trials_per_candidate} trials each · seed {r.seed}
              {r.cancelled ? " · stopped early" : ""}
            </span>
          </div>
          {r.warnings.map((w) => (
            <Banner key={w} tone="warn">{w}</Banner>
          ))}

          {chosen && (
            <div className="panel solution">
              <div className="certainty-bar" style={{ marginBottom: 6 }}>
                <b>{picked != null && picked !== r.best ? `Solution #${chosen.id}` : multi ? "Selected solution" : "Best solution"}</b>
                {chosen.refined && <span className="muted">confirmed with {chosen.trials.toLocaleString()} trials</span>}
                {!chosen.feasible && <span className="warn">infeasible</span>}
                <div className="spacer" />
                <button className="primary small" onClick={() => apply(chosen)}>Apply to model</button>
              </div>
              <dl className="stats-grid">
                {Object.entries(chosen.decisions).map(([k, v]) => (
                  <Stat key={k} k={k} v={decisionText(k, v)} />
                ))}
                {view.objectives.map((o, i) => (
                  <Stat key={o} className="objective" k={o} v={fmt(chosen.objectives[i])} />
                ))}
                {view.requirements.map((q, i) => (
                  <Stat key={q} className={chosen.violations[chosen.violations.length - view.requirements.length + i] > 0 ? "bad" : undefined} k={q} v={fmt(chosen.requirements[i])} />
                ))}
              </dl>
            </div>
          )}

          <ChartFrame>
            <Chart option={chartOption(view, multi)} height={280} onPick={(i) => setPicked(i)} />
          </ChartFrame>
          <div className="hint">
            {multi
              ? "Each dot is a simulated plan; the highlighted ones form the Pareto front. Click a dot to inspect it."
              : "Best feasible objective found so far, and every candidate (grey = infeasible). Click a dot to inspect it."}
          </div>

          <SolutionTable view={view} decisionText={decisionText} onPick={setPicked} picked={picked} />
        </>
      )}
    </div>
  );
}

function FrontierPanel({ frontier }: { frontier: Frontier }) {
  const c = themeColors();
  const axis = { type: "value", scale: true, axisLabel: { color: c.muted }, splitLine: { lineStyle: { color: c.line } } };
  const data = frontier.points.map((p, i) => [p.objectives[1], p.objectives[0], i]);
  const [first, second] = frontier.objectives.map((o) => {
    const [dir, s] = Object.entries(o)[0];
    return `${dir === "maximize" ? "max" : "min"} ${s.stat}(${s.output})`;
  });
  const option = {
    animation: false,
    grid: { left: 64, right: 16, top: 24, bottom: 40 },
    tooltip: { trigger: "item" },
    textStyle: { color: c.muted },
    xAxis: { ...axis, name: second, nameLocation: "middle", nameGap: 26 },
    yAxis: { ...axis, name: first },
    series: [{ name: "Frontier", type: "line", symbolSize: 8, lineStyle: { color: c.forecast, width: 2 }, itemStyle: { color: c.forecast }, data }],
  };
  const f0 = formatterFor(frontier.points.map((p) => p.objectives[0]));
  const f1 = formatterFor(frontier.points.map((p) => p.objectives[1]));
  return (
    <div className="panel frontier">
      <b>{frontier.cancelled ? "Partial efficient frontier" : "Efficient frontier"} ({frontier.points.length} points)</b>
      <span className="muted"> · seed {frontier.seed} · dropped {frontier.infeasible} infeasible, {frontier.dominated} dominated</span>
      {frontier.cancelled && (
        <Banner tone="warn">Cancelled: showing only the points finished before Cancel. Run Frontier again for the full sweep.</Banner>
      )}
      <ChartFrame>
        <Chart option={option} height={260} />
      </ChartFrame>
      <table className="sobol">
        <thead>
          <tr><th className="num">{first}</th><th className="num">{second}</th><th>Decisions</th></tr>
        </thead>
        <tbody>
          {frontier.points.map((p, i) => (
            <tr key={i}>
              <td className="num">{f0.value(p.objectives[0])}</td>
              <td className="num">{f1.value(p.objectives[1])}</td>
              <td>{Object.entries(p.decisions).map(([k, v]) => `${k}=${fmt(v)}`).join(", ")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function SolutionTable({
  view,
  decisionText,
  onPick,
  picked,
}: {
  view: View;
  decisionText: (k: string, v: number) => string;
  onPick: (i: number) => void;
  picked: number | null;
}) {
  const r = view.result;
  const rows = useMemo(() => {
    const idx = r.pareto?.length ? [...r.pareto] : r.candidates.map((_, i) => i);
    const sign = (i: number) => (view.objectives[0].startsWith("max") ? -1 : 1) * r.candidates[i].objectives[0];
    idx.sort((a, b) => {
      const ca = r.candidates[a], cb = r.candidates[b];
      if (ca.feasible !== cb.feasible) return ca.feasible ? -1 : 1;
      if (ca.refined !== cb.refined) return ca.refined ? -1 : 1;
      return sign(a) - sign(b);
    });
    return idx.slice(0, 40);
  }, [r, view.objectives]);
  const names = Object.keys(r.candidates[0]?.decisions ?? {});
  // One scale per objective column over every candidate shown.
  const fobj = view.objectives.map((_, k) => formatterFor(rows.map((i) => r.candidates[i].objectives[k])));
  return (
    <div className="panel">
      <b>{r.pareto?.length ? `Pareto front (${r.pareto.length})` : "Top candidates"}</b>
      <table className="sobol solutions">
        <thead>
          <tr>
            <th>#</th>
            {names.map((n) => <th key={n}>{n}</th>)}
            {view.objectives.map((o) => <th key={o} className="num">{o}</th>)}
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((i) => {
            const c = r.candidates[i];
            return (
              <tr key={i} className={`${i === r.best ? "best" : ""} ${i === picked ? "picked" : ""}`} onClick={() => onPick(i)}>
                <td>{c.id}</td>
                {names.map((n) => <td key={n}>{decisionText(n, c.decisions[n])}</td>)}
                {c.objectives.map((v, k) => <td key={k} className="num">{fobj[k].value(v)}</td>)}
                <td className="muted">{c.feasible ? (c.refined ? `${c.trials} trials` : "") : "infeasible"}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function chartOption(view: View, multi: boolean) {
  const c = themeColors();
  const r = view.result;
  const base = {
    animation: false,
    grid: { left: 64, right: 16, top: 24, bottom: 40 },
    tooltip: { trigger: "item" },
    textStyle: { color: c.muted },
  };
  if (multi) {
    const pareto = new Set(r.pareto ?? []);
    const pt = (i: number) => ({ value: [r.candidates[i].objectives[0], r.candidates[i].objectives[1], i] });
    const all = r.candidates.map((_, i) => i).filter((i) => r.candidates[i].objectives.every(Number.isFinite));
    return {
      ...base,
      xAxis: { type: "value", name: view.objectives[0], nameLocation: "middle", nameGap: 26, scale: true, axisLabel: { color: c.muted }, splitLine: { lineStyle: { color: c.line } } },
      yAxis: { type: "value", name: view.objectives[1], scale: true, axisLabel: { color: c.muted }, splitLine: { lineStyle: { color: c.line } } },
      series: [
        { name: "Candidates", type: "scatter", symbolSize: 5, itemStyle: { color: c.faint }, data: all.filter((i) => !pareto.has(i)).map(pt) },
        { name: "Pareto front", type: "scatter", symbolSize: 9, itemStyle: { color: c.forecast }, data: [...pareto].map(pt) },
      ],
    };
  }
  const maximize = view.objectives[0].startsWith("max");
  let best = NaN;
  const trace: [number, number][] = [];
  for (const cand of r.candidates) {
    if (cand.refined) continue;
    const v = cand.objectives[0];
    if (cand.feasible && Number.isFinite(v) && (Number.isNaN(best) || (maximize ? v > best : v < best))) best = v;
    if (!Number.isNaN(best)) trace.push([cand.id, best]);
  }
  const pts = (feasible: boolean) =>
    r.candidates
      .map((cand, i) => ({ cand, i }))
      .filter(({ cand }) => !cand.refined && cand.feasible === feasible && Number.isFinite(cand.objectives[0]))
      .map(({ cand, i }) => ({ value: [cand.id, cand.objectives[0], i] }));
  return {
    ...base,
    xAxis: { type: "value", name: "candidate", nameLocation: "middle", nameGap: 26, axisLabel: { color: c.muted }, splitLine: { show: false } },
    yAxis: { type: "value", name: view.objectives[0], scale: true, axisLabel: { color: c.muted }, splitLine: { lineStyle: { color: c.line } } },
    series: [
      { name: "Infeasible", type: "scatter", symbolSize: 4, itemStyle: { color: c.faint }, data: pts(false) },
      { name: "Feasible", type: "scatter", symbolSize: 5, itemStyle: { color: c.assumption }, data: pts(true) },
      { name: "Best so far", type: "line", step: "end", symbol: "none", lineStyle: { color: c.forecast, width: 2 }, data: trace },
    ],
  };
}
