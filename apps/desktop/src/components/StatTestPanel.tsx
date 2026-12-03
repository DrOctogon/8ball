import { useState } from "react";
import { api, errorText, type SeriesAnalysis, type StatTestKind, type StatTestReport } from "../api";
import { fmt } from "../format";

const KINDS: [StatTestKind, string][] = [
  ["t", "t-test (Welch)"],
  ["paired_t", "Paired t-test"],
  ["one_sample_t", "One-sample t-test"],
  ["mann_whitney", "Mann-Whitney U"],
  ["wilcoxon", "Wilcoxon signed-rank"],
  ["anova", "One-way ANOVA"],
  ["kruskal", "Kruskal-Wallis"],
  ["chi_square", "Chi-square independence"],
  ["pearson", "Pearson correlation"],
  ["spearman", "Spearman correlation"],
  ["kendall", "Kendall tau"],
];
const GROUPED: StatTestKind[] = ["t", "mann_whitney", "anova", "kruskal", "chi_square"];
const PAIRED: StatTestKind[] = ["paired_t", "wilcoxon", "pearson", "spearman", "kendall"];

/// Hypothesis test on columns of the loaded data file (the engine's `statistical_test`).
export function StatTestPanel({ file, columns }: { file: string; columns: SeriesAnalysis["columns"] }) {
  const numeric = columns.filter((c) => c.numeric).map((c) => c.name);
  const all = columns.map((c) => c.name);
  const [kind, setKind] = useState<StatTestKind>("t");
  const [value, setValue] = useState(numeric[0] ?? "");
  const [group, setGroup] = useState("");
  const [value2, setValue2] = useState("");
  const [mu, setMu] = useState(0);
  const [res, setRes] = useState<StatTestReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const grouped = GROUPED.includes(kind);
  const paired = PAIRED.includes(kind);
  const valueCols = kind === "chi_square" ? all : numeric;

  const run = async () => {
    setError(null);
    setRes(null);
    try {
      const args: Record<string, unknown> = { file, kind, value };
      if (grouped && group) args.group = group;
      if (paired && value2) args.value2 = value2;
      if (kind === "one_sample_t" || (kind === "wilcoxon" && !value2)) args.mu = mu;
      setRes(await api.engineCall<StatTestReport>("statistical_test", args));
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <details className="panel stat-test">
      <summary><b>Test</b> <span className="muted">hypothesis tests on these columns</span></summary>
      <div className="certainty-bar" style={{ flexWrap: "wrap", gap: 8, margin: "6px 0" }}>
        <select aria-label="Test kind" value={kind} onChange={(e) => { setKind(e.target.value as StatTestKind); setRes(null); }}>
          {KINDS.map(([k, label]) => <option key={k} value={k}>{label}</option>)}
        </select>
        <select aria-label="Test column" value={value} onChange={(e) => setValue(e.target.value)}>
          {valueCols.map((c) => <option key={c}>{c}</option>)}
        </select>
        {grouped && (
          <select aria-label="Test group column" value={group} onChange={(e) => setGroup(e.target.value)}>
            <option value="">by…</option>
            {all.filter((c) => c !== value).map((c) => <option key={c}>{c}</option>)}
          </select>
        )}
        {paired && (
          <select aria-label="Test second column" value={value2} onChange={(e) => setValue2(e.target.value)}>
            <option value="">{kind === "wilcoxon" ? "against μ" : "with…"}</option>
            {numeric.filter((c) => c !== value).map((c) => <option key={c}>{c}</option>)}
          </select>
        )}
        {(kind === "one_sample_t" || (kind === "wilcoxon" && !value2)) && (
          <label>μ <input aria-label="Test mu" type="number" value={mu} style={{ width: 80 }} onChange={(e) => setMu(Number(e.target.value))} /></label>
        )}
        <button onClick={run} disabled={!value}>Run test</button>
      </div>
      {error && <div className="banner warn">{error}</div>}
      {res && (
        <div className="stat-test-result">
          <div className="lead-line">{res.test}</div>
          <div>
            {res.statistic_name} = {fmt(res.statistic)}
            {res.df != null && <> · df = {fmt(res.df)}{res.df2 != null && `, ${fmt(res.df2)}`}</>}
            {" "}· p = {res.p_value < 1e-4 ? res.p_value.toExponential(2) : res.p_value.toFixed(4)}
            {res.method && <span className="muted"> ({res.method})</span>}
            {" "}· {res.effect_size_name} = {fmt(res.effect_size)} ({res.effect_magnitude})
          </div>
          <div className="muted">
            {res.samples.map((s) => `${s.name}: n = ${s.n}`).join(" · ")}
            {res.missing > 0 && ` · ${res.missing} row(s) with missing values dropped`}
          </div>
          {res.checks.length > 0 && (
            <ul className="checks">
              {res.checks.map((c, i) => <li key={i} className={c.passed ? "" : "warn"}>{c.message}</li>)}
            </ul>
          )}
          <p className="interpretation">{res.interpretation}</p>
        </div>
      )}
    </details>
  );
}
