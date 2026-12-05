// Distribution gallery catalog (mirrors eightball-model's Distribution enum).
import type { Dist } from "./api";

export type ParamSpec = { key: string; label: string; default: number; integer?: boolean };
export type DistSpec = {
  type: string; label: string; group: "Basic" | "Continuous" | "Discrete" | "Data & mixtures"; params: ParamSpec[]; blurb: string;
  /** Starting definition for types without numeric parameters (kernel density, mixture). */
  initial?: Dist;
};

const p = (key: string, label: string, def: number, integer = false): ParamSpec => ({ key, label, default: def, integer });

export const DISTS: DistSpec[] = [
  { type: "normal", label: "Normal", group: "Basic", params: [p("mean", "Mean", 100), p("sd", "Std. dev.", 10)], blurb: "Symmetric bell curve around a mean." },
  { type: "triangular", label: "Triangular", group: "Basic", params: [p("min", "Minimum", 0), p("mode", "Likeliest", 5), p("max", "Maximum", 10)], blurb: "Minimum, most likely and maximum estimates." },
  { type: "uniform", label: "Uniform", group: "Basic", params: [p("min", "Minimum", 0), p("max", "Maximum", 1)], blurb: "Every value between min and max equally likely." },
  { type: "lognormal", label: "Lognormal", group: "Basic", params: [p("mean", "Mean", 10), p("sd", "Std. dev.", 3)], blurb: "Positive, right-skewed (prices, sizes)." },
  { type: "beta_pert", label: "BetaPERT", group: "Basic", params: [p("min", "Minimum", 0), p("mode", "Likeliest", 5), p("max", "Maximum", 10)], blurb: "Smoother three-point estimate than triangular." },
  { type: "yes_no", label: "Yes-No", group: "Basic", params: [p("p", "Probability of yes", 0.5)], blurb: "1 with probability p, else 0." },
  { type: "beta", label: "Beta", group: "Continuous", params: [p("alpha", "Alpha", 2), p("beta", "Beta", 5), p("min", "Minimum", 0), p("max", "Maximum", 1)], blurb: "Flexible shape on a bounded range." },
  { type: "gamma", label: "Gamma", group: "Continuous", params: [p("shape", "Shape", 2), p("scale", "Scale", 1), p("location", "Location", 0)], blurb: "Positive, skewed waiting times and sizes." },
  { type: "weibull", label: "Weibull", group: "Continuous", params: [p("shape", "Shape", 1.5), p("scale", "Scale", 10), p("location", "Location", 0)], blurb: "Lifetimes and failure times." },
  { type: "exponential", label: "Exponential", group: "Continuous", params: [p("rate", "Rate", 1)], blurb: "Time between independent events." },
  { type: "logistic", label: "Logistic", group: "Continuous", params: [p("mean", "Mean", 0), p("scale", "Scale", 1)], blurb: "Like normal with heavier tails." },
  { type: "student_t", label: "Student's t", group: "Continuous", params: [p("midpoint", "Midpoint", 0), p("scale", "Scale", 1), p("dof", "Degrees of freedom", 5)], blurb: "Heavy-tailed symmetric." },
  { type: "pareto", label: "Pareto", group: "Continuous", params: [p("location", "Location", 1), p("shape", "Shape", 3)], blurb: "Power-law tails (incomes, losses)." },
  { type: "max_extreme", label: "Maximum extreme", group: "Continuous", params: [p("mode", "Likeliest", 0), p("scale", "Scale", 1)], blurb: "Largest of many values (floods, peaks)." },
  { type: "min_extreme", label: "Minimum extreme", group: "Continuous", params: [p("mode", "Likeliest", 0), p("scale", "Scale", 1)], blurb: "Smallest of many values (strengths)." },
  { type: "johnson_su", label: "Johnson SU", group: "Continuous", params: [p("gamma", "Gamma (skew)", 0), p("delta", "Delta (tails)", 1.5), p("xi", "Xi (location)", 0), p("lambda", "Lambda (scale)", 1)], blurb: "Unbounded, with adjustable skew and tail weight; fits most smooth data." },
  {
    type: "kde", label: "Kernel density", group: "Data & mixtures", params: [], blurb: "Smooth curve through observed values: a data entry or a list of numbers.",
    initial: { type: "kde", values: [8.2, 9.1, 9.7, 10.4, 10.9, 11.6, 12.8, 14.5], bandwidth: "scott" },
  },
  {
    type: "mixture", label: "Mixture", group: "Data & mixtures", params: [], blurb: "Weighted blend of distributions, e.g. normal months plus occasional disruptions.",
    initial: { type: "mixture", components: [{ weight: 0.8, dist: { type: "normal", mean: 100, sd: 10 } }, { weight: 0.2, dist: { type: "normal", mean: 60, sd: 15 } }] },
  },
  { type: "binomial", label: "Binomial", group: "Discrete", params: [p("p", "Probability", 0.5), p("trials", "Trials", 10, true)], blurb: "Successes in a fixed number of trials." },
  { type: "poisson", label: "Poisson", group: "Discrete", params: [p("rate", "Rate", 3)], blurb: "Count of events in an interval." },
  { type: "geometric", label: "Geometric", group: "Discrete", params: [p("p", "Probability", 0.2)], blurb: "Trials until the first success." },
  { type: "negative_binomial", label: "Negative binomial", group: "Discrete", params: [p("p", "Probability", 0.4), p("successes", "Successes", 3, true)], blurb: "Trials until the r-th success." },
  { type: "hypergeometric", label: "Hypergeometric", group: "Discrete", params: [p("successes", "Successes in population", 15, true), p("draws", "Draws", 10, true), p("population", "Population", 50, true)], blurb: "Successes when sampling without replacement." },
  { type: "uniform_discrete", label: "Discrete uniform", group: "Discrete", params: [p("min", "Minimum", 1, true), p("max", "Maximum", 6, true)], blurb: "Every integer in range equally likely." },
];

export const specFor = (type: string) => DISTS.find((d) => d.type === type);

export function defaultDist(type: string): Dist {
  const spec = specFor(type);
  if (spec?.initial) return structuredClone(spec.initial);
  const d: Dist = { type };
  spec?.params.forEach((ps) => (d[ps.key] = ps.default));
  return d;
}

/// Short human summary, e.g. "Normal(15000, 1000)".
const PROCESS_LABELS: Record<string, string> = { gbm: "GBM", mean_reverting: "Mean-reverting", jump_diffusion: "Jump-diffusion" };

/// e.g. "GBM process (start 100, drift 0.01, volatility 0.05)".
export function describeProcess(p: { type: string; [k: string]: unknown }): string {
  const args = Object.entries(p).filter(([k]) => k !== "type").map(([k, v]) => `${k.replace("_", " ")} ${v}`);
  return `${PROCESS_LABELS[p.type] ?? p.type} process (${args.join(", ")})`;
}

export function describeDist(d: Dist | undefined): string {
  if (!d) return "from forecast";
  const spec = specFor(d.type);
  if (d.type === "custom") {
    const n = Array.isArray(d.entries) ? d.entries.length : 0;
    return `Custom (${n} ${n === 1 ? "entry" : "entries"})`;
  }
  if (d.type === "metalog") return "Metalog (expert quantiles)";
  if (d.type === "kde") return typeof d.data === "string" ? `Kernel density (data ${d.data})` : `Kernel density (${Array.isArray(d.values) ? d.values.length : 0} values)`;
  if (d.type === "mixture") {
    const n = Array.isArray(d.components) ? d.components.length : 0;
    return `Mixture (${n} ${n === 1 ? "component" : "components"})`;
  }
  if (!spec) return d.type;
  const args = spec.params.map((ps) => String(d[ps.key] ?? "?"));
  return `${spec.label}(${args.join(", ")})`;
}
