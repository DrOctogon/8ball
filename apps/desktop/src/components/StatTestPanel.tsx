import { useState } from "react";
import { api, errorText, type Alternative, type SeriesAnalysis, type StatTestKind, type StatTestReport } from "../api";
import { fmt, pValue } from "../format";
import { ErrorBanner } from "./ErrorBanner";

const KINDS: [StatTestKind, string][] = [
  ["t", "t-test (Welch)"],
  ["paired_t", "Paired t-test"],
  ["one_sample_t", "One-sample t-test"],
  ["mann_whitney", "Mann-Whitney U"],
  ["wilcoxon", "Wilcoxon signed-rank"],
  ["anova", "One-way ANOVA"],
  ["kruskal", "Kruskal-Wallis"],
  ["tukey", "ANOVA + Tukey HSD pairs"],
  ["dunn", "Kruskal-Wallis + Dunn pairs"],
  ["chi_square", "Chi-square independence"],
  ["pearson", "Pearson correlation"],
  ["spearman", "Spearman correlation"],
  ["kendall", "Kendall tau"],
];
const GROUPED: StatTestKind[] = ["t", "mann_whitney", "anova", "kruskal", "tukey", "dunn", "chi_square"];
const PAIRED: StatTestKind[] = ["paired_t", "wilcoxon", "pearson", "spearman", "kendall"];
const ONE_SIDED: StatTestKind[] = ["t", "paired_t", "one_sample_t", "mann_whitney", "wilcoxon", "pearson", "spearman", "kendall"];
/** The pairwise follow-up of a significant omnibus test. */
const POST_HOC: Partial<Record<StatTestKind, [StatTestKind, string]>> = { anova: ["tukey", "Tukey HSD"], kruskal: ["dunn", "Dunn's test"] };

/// Hypothesis test on columns of the loaded data file (the engine's `statistical_test`).
export function StatTestPanel({ file, columns }: { file: string; columns: SeriesAnalysis["columns"] }) {
  const numeric = columns.filter((c) => c.numeric).map((c) => c.name);
  const all = columns.map((c) => c.name);
  const [kind, setKind] = useState<StatTestKind>("t");
  const [value, setValue] = useState(numeric[0] ?? "");
  const [group, setGroup] = useState("");
  const [value2, setValue2] = useState("");
  const [mu, setMu] = useState(0);
  const [alternative, setAlternative] = useState<Alternative>("two_sided");
  const [res, setRes] = useState<StatTestReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const grouped = GROUPED.includes(kind);
  const paired = PAIRED.includes(kind);
  const valueCols = kind === "chi_square" ? all : numeric;

  const run = async (k: StatTestKind = kind) => {
    setError(null);
    setRes(null);
    if (k !== kind) setKind(k);
    try {
      const args: Record<string, unknown> = { file, kind: k, value };
      if (GROUPED.includes(k) && group) args.group = group;
      if (PAIRED.includes(k) && value2) args.value2 = value2;
      if (k === "one_sample_t" || (k === "wilcoxon" && !value2)) args.mu = mu;
      if (ONE_SIDED.includes(k)) args.alternative = alternative;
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
        {ONE_SIDED.includes(kind) && (
          <select aria-label="Alternative hypothesis" value={alternative} onChange={(e) => setAlternative(e.target.value as Alternative)}>
            <option value="two_sided">two-sided</option>
            <option value="less">one-sided: less</option>
            <option value="greater">one-sided: greater</option>
          </select>
        )}
        <button onClick={() => run()} disabled={!value}>Run test</button>
      </div>
      {error && <ErrorBanner error={error} />}
      {res && (
        <div className="stat-test-result">
          <div className="lead-line">{res.test}</div>
          <div>
            {res.statistic_name} = {fmt(res.statistic)}
            {res.df != null && <> · df = {fmt(res.df)}{res.df2 != null && `, ${fmt(res.df2)}`}</>}
            {" "}· p = {pValue(res.p_value)}{res.alternative !== "two_sided" && <span className="muted"> (one-sided, {res.alternative})</span>}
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
          {res.pairwise && (
            <table className="sobol pairwise" aria-label="Pairwise comparisons">
              <thead>
                <tr>
                  <th scope="col">Pair</th>
                  <th scope="col" className="num">{res.kind === "tukey" ? "Mean difference" : "Mean-rank difference"}</th>
                  {res.kind === "tukey" && <th scope="col" className="num">95% CI</th>}
                  <th scope="col" className="num">p (family-wise)</th>
                </tr>
              </thead>
              <tbody>
                {res.pairwise.map((c) => (
                  <tr key={`${c.a}|${c.b}`} className={c.significant ? "" : "muted"}>
                    <td>{c.a} vs {c.b}</td>
                    <td className="num">{fmt(c.difference)}</td>
                    {res.kind === "tukey" && <td className="num">{fmt(c.ci_low)} to {fmt(c.ci_high)}</td>}
                    <td className="num">{pValue(c.p_value)}{c.significant && " *"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="interpretation">{res.interpretation}</p>
          {POST_HOC[res.kind] && res.p_value < 0.05 && (
            <button onClick={() => run(POST_HOC[res.kind]![0])}>Which groups differ? ({POST_HOC[res.kind]![1]})</button>
          )}
        </div>
      )}
    </details>
  );
}
