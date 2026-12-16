import type { Comparison, Model } from "../api";
import { currencyOf, formatterFor } from "../format";
import { Modal } from "./Modal";

const STAT_LABELS: Record<string, string> = {
  mean: "Mean", median: "Median", std: "Std. deviation", p5: "P5", p95: "P95", certainty: "Certainty",
};

/// One table per output: each statistic in every run, the difference from the first run and
/// whether it is beyond Monte Carlo error. `headers` name the run columns (default "Run N").
export function CompareTables({ comparison: c, model, headers }: { comparison: Comparison; model: Model | null; headers?: string[] }) {
  return (
    <div className="compare-tables">
      {c.outputs.map((o) => {
        const format = model?.outputs?.[o.output]?.format;
        const currency = currencyOf(model);
        return (
          <table key={o.output} className="sobol compare-table">
            <caption>{model?.outputs?.[o.output]?.label ?? o.output}</caption>
            <thead>
              <tr>
                <th scope="col">Statistic</th>
                {c.runs.map((_, i) => <th key={i} scope="col" className="num">{headers?.[i] ?? `Run ${i + 1}`}</th>)}
              </tr>
            </thead>
            <tbody>
              {o.stats.filter((s) => s.values.some((v) => v != null)).map((s) => {
                const f = s.stat === "certainty" ? "percent" : format;
                // One decimal count per row, from the values and their differences together.
                const fr = formatterFor([...s.values, ...s.deltas], { format: f, currency });
                return (
                  <tr key={s.stat}>
                    <th scope="row">{STAT_LABELS[s.stat] ?? s.stat}</th>
                    {s.values.map((v, i) => {
                      const d = s.deltas[i];
                      const beyond = s.beyond_error[i];
                      return (
                        <td key={i} className="num">
                          {fr.value(v)}
                          {d != null && (
                            <span className={beyond ? "delta beyond" : "delta"}>
                              {" "}({d > 0 ? "+" : ""}{fr.value(d)})
                              {beyond && <span className="flag" title="Beyond Monte Carlo error"> ●<span className="sr-only"> beyond Monte Carlo error</span></span>}
                            </span>
                          )}
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          </table>
        );
      })}
    </div>
  );
}

/// Recorded runs side by side: each output's statistics, differences from the first run and
/// whether each difference is beyond Monte Carlo error.
export function CompareView({ comparison, model, onClose }: { comparison: Comparison; model: Model | null; onClose: () => void }) {
  const c = comparison;
  return (
    <Modal onClose={onClose}>
      <div className="palette compare" role="dialog" aria-modal="true" aria-labelledby="compare-title">
        <h3 id="compare-title">Compare runs</h3>
        <ol className="compare-runs">
          {c.runs.map((r, i) => (
            <li key={i}>
              <b>{r.label}</b> <span className="muted">{r.trials.toLocaleString()} trials · seed {r.seed}{i === 0 ? " · baseline" : ""}</span>
            </li>
          ))}
        </ol>
        <CompareTables comparison={c} model={model} />
        <p className="hint">
          ● difference from run 1 beyond Monte Carlo error: more than {c.z.toFixed(2)} standard errors of the difference, treating the runs as independent (conservative for runs sharing a seed or using Latin hypercube or Sobol sampling). Median, P5 and P95 are not tested.
        </p>
        <div className="actions">
          <button className="ghost" autoFocus onClick={onClose}>Close</button>
        </div>
      </div>
    </Modal>
  );
}
