// Typed wrappers over the Tauri commands in src-tauri/src/lib.rs.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export const isTauri = "__TAURI_INTERNALS__" in window;
/** Dev only: run the UI in a browser against the HTTP bridge (src-tauri/src/bin/dev_bridge.rs). */
export const isBridge = !isTauri && import.meta.env.VITE_BRIDGE === "1";
export const hasEngine = isTauri || isBridge;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) return tauriInvoke<T>(cmd, args);
  const res = await fetch(`/invoke/${cmd}`, { method: "POST", body: JSON.stringify(args ?? {}) });
  const body = await res.json();
  if (!res.ok) throw body;
  return body as T;
}

export type Severity = "error" | "warning" | "info";
export type Diagnostic = { severity: Severity; code: string; path: string; message: string };
export type ParseError = { message: string; line: number | null; column: number | null };

export type Param = number | string;
export type Dist = { type: string; [param: string]: unknown };
export type Bounds = { min?: number | null; max?: number | null };
export type Process = { type: "gbm" | "mean_reverting" | "jump_diffusion"; [param: string]: number | string };
export type Assumption = { label?: string; dist?: Dist; truncate?: Bounds; per_period?: boolean; from_forecast?: { forecast: string; aggregate?: string; period?: number }; from_estimate?: { estimate: string; parameter: string; dist?: string }; process?: Process };
export type Output = { label?: string; format?: string; certainty?: Bounds; spec?: { lsl?: number; usl?: number; target?: number }; risk?: { confidence?: number; tail?: Tail } };
export type Tail = "lower" | "upper";
export type Risk = { confidence: number; tail: Tail; var: number; cvar: number; max_drawdown?: { mean: number; p50: number; p95: number; p99: number } };
export type Sampling = "monte_carlo" | "latin_hypercube" | "sobol";

export type Model = {
  schema: string;
  name: string;
  description?: string;
  settings?: { trials?: number; sampling?: Sampling; seed?: number };
  timeline?: { periods: number; start?: number; step?: number; labels?: string[] };
  inputs?: Record<string, number | boolean | number[] | number[][] | string>;
  assumptions?: Record<string, Assumption>;
  formulas?: Record<string, string>;
  outputs?: Record<string, Output>;
  decisions?: Record<string, { type: string; [k: string]: unknown }>;
  scenarios?: Record<string, Scenario>;
  [section: string]: unknown;
};
/** A named scenario (crates/eightball-model/src/types.rs `Scenario`). */
export type Scenario = {
  description?: string;
  inputs?: Record<string, number | boolean | number[] | number[][] | string>;
  assumptions?: Record<string, { dist?: Dist; params?: Record<string, Param> }>;
};

export type Validation = {
  ok: boolean;
  content_hash: string | null;
  parse_error: ParseError | null;
  diagnostics: Diagnostic[];
  model: Model | null;
};

export type Summary = {
  count: number; mean: number; median: number; std: number; variance: number; skewness: number;
  kurtosis: number; coeff_of_variation: number; min: number; max: number; range: number; mean_std_error: number;
};
export type Sensitivity = { assumption: string; rank_correlation: number; contribution_to_variance: number };
export type Capability = {
  lsl: number | null; usl: number | null; target: number | null; cp: number | null; cpk: number | null;
  cpk_lower: number | null; cpk_upper: number | null; cpm: number | null; z_lsl: number | null; z_usl: number | null;
  p_below: number | null; p_above: number | null; p_total: number; ppm_total: number;
};
export type PeriodStats = { label: string; mean: number; std: number; p5: number; p50: number; p95: number };
export type OutputResult = {
  name: string;
  label: string | null;
  summary: Summary | null;
  percentiles: [number, number][];
  certainty: { min: number | null; max: number | null; certainty: number } | null;
  capability: Capability | null;
  risk?: Risk;
  sensitivity: Sensitivity[];
  invalid_trials: number;
  periods?: PeriodStats[];
  /** A text output's category frequencies (most frequent first); its summary is null. */
  text?: { categories: { value: string; count: number; share: number }[] };
};
export type Receipt = {
  run_id: string; model_sha256: string; engine_version: string; platform: string; seed: number;
  sampling: Sampling; trials_requested: number; trials_run: number; stop_reason: string; duration_ms: number;
};
export type ForecastCoverage = { level: number; model: number | null; model_n: number; conformal: number | null; conformal_n: number };
export type ForecastSummary = {
  name: string; method: string; observations?: number; interval: number;
  calibration?: { interval_method: "model" | "conformal"; min_windows: number; coverage: ForecastCoverage[]; note?: string };
  /** With validation: backtest fitted on as-published vintages (true) or today's revised values (false). */
  backtest_vintages?: boolean;
  /** With holdout or rolling_windows validation: coverage of the forecast's interval for the sum and mean over each backtest window. */
  aggregate_coverage?: { level: number; interval_method: "model" | "conformal"; sum: number | null; mean: number | null; windows: number };
};
export type SimResult = { receipt: Receipt; outputs: OutputResult[]; warnings: string[]; notes?: string[]; forecasts?: ForecastSummary[] };
export type Histogram = { edges: number[]; counts: number[]; below: number; above: number; total: number };
export type OutputHistogram = { output: string; histogram: Histogram };
export type RunResponse = { result: SimResult; histograms: OutputHistogram[] };
export type Progress = { trials_done: number; trials_total: number; histograms: OutputHistogram[] };
export type DistPreview = { discrete: boolean; points: [number, number][]; mean: number; sd: number; p5: number; p50: number; p95: number };
export type SobolResult = {
  samples: number; evaluations: number; seed: number; warnings: string[];
  outputs: { output: string; variance: number; indices: { assumption: string; first_order: number; total: number }[] }[];
};
export type SweepPoint = { percentile: number; input: number; output: number };
export type TornadoResult = {
  percentiles: number[];
  warnings: string[];
  outputs: { output: string; base: number; bars: { assumption: string; swing: number; points: SweepPoint[] }[] }[];
};
export type OutputSummary = { mean: number; std: number; p5: number; p50: number; p95: number; certainty?: number };
export type HistoryEntry = {
  id: string; parent?: string; branch: string; time_ms: number; message: string; text_sha256: string;
  run?: { run_id: string; seed: number; trials: number; sampling: string; outputs: Record<string, OutputSummary> };
};
export type HistoryView = { current: string; branches: Record<string, string>; entries: HistoryEntry[] };
export type ReportKind = "html" | "pdf" | "xlsx" | "scenarios-pdf" | "scenarios-xlsx";
export type Change = { path: string; kind: "added" | "removed" | "changed"; section: string; name: string | null; summary: string; detail: string };
/** MCP `diff_models` (`8ball diff --json`). */
export type ModelDiff = { counts: { added: number; removed: number; changed: number }; changes: Change[] };
/** `eightball_store::Comparison`: per output and statistic, one entry per run (first = baseline). */
export type Comparison = {
  runs: { label: string; run_id: string; trials: number; seed: number; sampling: string }[];
  outputs: {
    output: string;
    stats: { stat: string; values: (number | null)[]; deltas: (number | null)[]; delta_std_errors: (number | null)[]; beyond_error: (boolean | null)[] }[];
  }[];
  z: number;
};
/** MCP `run_scenarios` (`eightball_store::ScenarioComparison`): the base first. */
export type ScenarioComparison = {
  seed: number; trials: number; sampling: Sampling;
  scenarios: { name: string; description?: string; overrides: string[] }[];
  comparison: Comparison;
};
export type Contribution = { change: string; detail: string; delta_mean: number | null; delta_p5: number | null; delta_p95: number | null; note?: string };
export type Explanation = {
  trials: number; seed: number; changes: Change[];
  outputs: { output: string; total: { delta_mean: number | null; delta_p5: number | null; delta_p95: number | null }; contributions: Contribution[]; interaction_mean: number | null }[];
};
export type Overlay = { edges: number[]; series: [string, number[]][] };
export type Scatter = { points: [number, number][]; pearson: number; spearman: number; n: number };
export type Template = { id: string; name: string; text: string };
export type FcMethod =
  | "single_moving_average" | "double_moving_average" | "single_exponential_smoothing" | "double_exponential_smoothing"
  | "damped_trend" | "seasonal_additive" | "seasonal_multiplicative" | "holt_winters_additive"
  | "holt_winters_multiplicative" | "damped_trend_additive" | "damped_trend_multiplicative" | "arima" | "regression" | "regression_arima"
  | "chronos_bolt" | "ensemble" | "garch";
export type RegSelection = "standard" | "forward" | "iterative";
export type RegressionFit = {
  coefficients: { term: string; value: number; std_error: number; t: number; p: number; vif?: number }[];
  r2: number; adj_r2: number; sigma: number; f: number; f_p: number; durbin_watson: number; n: number; excluded: string[];
};
export type ArimaFit = {
  order: { p: number; d: number; q: number; sp: number; sd: number; sq: number; m: number; constant: boolean };
  ar: number[]; ma: number[]; sar: number[]; sma: number[]; mean: number; sigma2: number; loglik: number; aicc: number;
};
/** Validation as written in a model file (`rolling_windows`: size = backtest length). */
export type FcValidation =
  | { kind: "in_sample" }
  | { kind: "holdout" | "simple_lead" | "weighted_lead" | "rolling_origin"; size: number }
  | { kind: "rolling_windows"; size: number; stride?: number };
/** Validation as the engine's analysis request takes it (rolling windows carry both settings in `size`). */
export type FcRequestValidation =
  | Exclude<FcValidation, { kind: "rolling_windows" }>
  | { kind: "rolling_windows"; size: { backtest_length: number; stride: number } };
export type SeriesRequest = {
  file: string; model_path?: string; sheet?: string; time?: string; value?: string; horizon?: number;
  methods?: FcMethod[]; measure?: "rmse" | "mad" | "mape" | "mase" | "crps" | "wape" | "smape"; validation?: FcRequestValidation; period?: number;
  /** Hold back the last quarter (at most 12 periods) when the series has 24+ observations; the result says what was used. */
  auto_validation?: boolean;
  /** A model forecast's fixed ARIMA order (`arima:`). */
  arima?: { p: number; d: number; q: number; sp?: number; sd?: number; sq?: number; constant?: boolean };
  screen?: number; interval?: number;
  regressors?: { column: string; lag: number }[];
  regression?: { selection: RegSelection; constant: boolean };
  events?: EventSpec[];
  /** Model data entries whose dated rows are event occurrences (one event per entry). */
  events_from?: { name: string; file: string; sheet?: string; time?: string; value?: string; prepare?: unknown[] }[];
  chronos_model?: ChronosModel;
  /** The data entry's `prepare:` steps. */
  prepare?: unknown[];
};
export type ChronosModel = "chronos-bolt-tiny" | "chronos-bolt-small" | "chronos-2-small";
export type EventSpec = { name: string; start: string | number; duration?: number; every?: number; dates?: (string | number)[] };
export type FcMetrics = { rmse: number; mad: number; mape: number; theils_u: number; durbin_watson: number; mase: number; crps: number; wape: number; smape: number; n: number };
export type FcMethodResult = {
  method: FcMethod; label: string; fit: FcMetrics; validation: FcMetrics; score: number;
  spec: { method: FcMethod; params: { alpha?: number; beta?: number; gamma?: number; phi?: number; window?: number; arima?: ArimaFit }; period: number | null };
};
export type SeriesAnalysis = {
  file: string;
  rows: number;
  preview: string[][];
  columns: {
    name: string; numeric: boolean; dates: boolean; missing: number; distinct: number;
    stats?: [number, number, number, number]; range?: [string, string];
  }[];
  value: string; time: string | null; frequency: string; labels: string[]; raw: (number | null)[]; future: string[];
  forecast: {
    seasonality: { period: number | null; strength: number; top_lags: [number, number][] };
    period: number | null; filled: number[]; adjusted: number[]; history: number[];
    ranking: FcMethodResult[]; best: FcMethodResult; fitted: number[];
    forecast: number[]; lower: number[]; upper: number[]; interval: number;
    /** GARCH forecasts: conditional standard deviation per period. */
    volatility?: number[];
    regression?: { fit: RegressionFit; inputs: { name: string; lag: number; method: string; forecast: number[] }[] };
    /** Regression with ARIMA errors: z (as t) and normal p per term, the error model, how each driver was forecast. */
    regression_arima?: { arima: ArimaFit; coefficients: RegressionFit["coefficients"]; inputs: { name: string; lag: number; method: string; forecast: number[] }[] };
    /** Rolling windows only: backtest coverage of the interval per level. */
    calibration?: { interval_method: "model" | "conformal"; min_windows: number; coverage: ForecastCoverage[]; note?: string };
    /** Holdout and rolling windows: coverage of the sum and mean over each backtest window. */
    aggregate_coverage?: { level: number; interval_method: "model" | "conformal"; sum: number | null; mean: number | null; windows: number };
    events?: { name: string; effect: number[]; relative: number[]; historical_occurrences: number; future_periods: number[] }[];
    notes?: string[];
  };
  event_marks: [number, number, string][];
  /** The validation the methods were ranked with (what `auto_validation` chose). */
  validation: FcRequestValidation;
  validation_note?: string;
};
export type StatTestKind =
  | "t" | "paired_t" | "one_sample_t" | "mann_whitney" | "wilcoxon" | "anova" | "kruskal" | "tukey" | "dunn"
  | "chi_square" | "pearson" | "spearman" | "kendall";
export type Alternative = "two_sided" | "less" | "greater";
/** `statistical_test` result (crates/eightball-stats/src/inference.rs `TestReport`). */
export type StatTestReport = {
  kind: StatTestKind; test: string; statistic_name: string; alternative: Alternative; statistic: number; df?: number; df2?: number;
  p_value: number; method?: "exact" | "permutation" | "asymptotic"; effect_size: number; effect_size_name: string;
  effect_magnitude: string; samples: { name: string; n: number; mean?: number; sd?: number; median?: number }[];
  missing: number; table?: { rows: string[]; columns: string[]; counts: number[][] };
  checks: StatCheck[];
  pairwise?: { a: string; b: string; difference: number; statistic: number; p_value: number; p_unadjusted?: number; ci_low?: number; ci_high?: number; significant: boolean }[];
  interpretation: string;
};
export type StatCheck = { check: string; method: string; sample?: string; statistic: number; p_value?: number; passed: boolean; message: string };
/** `regression` result (crates/eightball-stats/src/regress.rs `LinearFit` / `LogisticFit`). */
export type RegressionReport = {
  model: "linear" | "logistic"; outcome: string; n: number; missing: number;
  coefficients: { term: string; estimate: number; std_error: number; statistic: number; p_value: number; ci_low: number; ci_high: number; odds_ratio?: number; odds_ratio_low?: number; odds_ratio_high?: number }[];
  references: { predictor: string; level: string }[];
  r2?: number; adj_r2?: number; f?: number; f_p_value?: number; df_model?: number; df_resid?: number; sigma?: number; checks?: StatCheck[];
  event?: string; non_event?: string; log_likelihood?: number; ll_null?: number; pseudo_r2?: number; lr?: number; lr_df?: number; lr_p_value?: number; iterations?: number;
  interpretation: string;
};
type Average = { estimate: number; std_error: number; df: number; ci_low: number; ci_high: number; n: number };
/** `estimate_elasticity` / `estimate_lift` results (crates/eightball-stats/src/cpg.rs). */
export type ElasticityReport = {
  elasticity: RegressionReport["coefficients"][number]; n: number; missing: number;
  regression: RegressionReport; interpretation: string;
};
export type LiftReport = {
  n: number; missing: number; dip_periods: number; baseline_periods: number;
  promotions: { start: string; end: string; periods: number; units: number; baseline: number; lift: number; dip_periods: number; dip?: number }[];
  average_lift: Average; average_dip?: Average; baseline: RegressionReport; interpretation: string;
};
export type OptCandidate = {
  id: number; decisions: Record<string, number>; objectives: number[]; requirements: number[];
  violations: number[]; feasible: boolean; trials: number; refined?: boolean; error?: string;
};
export type OptimizeView = {
  result: {
    method: "cma_es" | "nsga2" | "bayes" | "grid"; seed: number; trials_per_candidate: number; evaluations: number;
    budget: number; candidates: OptCandidate[]; best?: number; pareto?: number[]; cancelled: boolean; warnings: string[];
  };
  objectives: string[];
  requirements: string[];
  categories: Record<string, string[]>;
};
export type FrontierPoint = { decisions: Record<string, number>; objectives: [number, number]; bound?: number | null; feasible: boolean };
export type Frontier = {
  seed: number; objectives: Record<"maximize" | "minimize", { output: string; stat: string }>[];
  points: FrontierPoint[]; infeasible: number; dominated: number;
  /** Stopped by Cancel: only the points finished before it. */
  cancelled?: boolean;
};
export type FrontierProgress = { points_done: number; points_total: number; candidates_done: number; candidates_budget: number };
export type OptProgress = { done: number; budget: number; candidate: OptCandidate };
export type AiStatus = { local: [string, string[]][]; provider: string | null; cloud: boolean; error: string | null };
export type AiBuilt = { yaml: string; ok: boolean; problems: string[]; attempts: number; transcript: { role: string; content: string }[] };
export type AiFinding = { severity: string; path: string; issue: string; suggestion: string };
export type ShareInfo = { path: string; url: string; code: string; locked: boolean };
export type SharedModel = { text: string; sha256: string; version: number };
/** A row of the admitted source catalog (MCP `list_data_sources`). */
export type DataSourceRow = {
  name: string; publisher: string; terms_url: string; key: "none" | "optional" | "required"; key_env: string | null;
  licence: string; attribution: string; cadence_days: number | null; example: { source: string; [k: string]: unknown };
};
/** First rows of a fetched request (nothing is written). `rows`: [series id (long results), date, value]. */
export type FetchPreview = {
  description: string; column: string; long: boolean; values: number; first: string | null; last: string | null;
  rows: [string | null, string, number | null][]; url: string; attribution: string | null; licence: string | null;
};
/** A workbook formula cell (`eightball_excel::FormulaCell`). */
export type ExcelCell = { cell: string; formula: string; default_output: boolean };
/** `eightball_excel::ImportReport`: every cell not converted exactly, and cell → node names. */
export type ImportReport = {
  workbook: string;
  summary: { formula_cells: number; converted: number; approximated: number; folded: number; presentation: number; refused: number; not_imported: number };
  cells: { cell: string; formula?: string; status: "approximated" | "folded" | "presentation" | "refused"; reason: string; node?: string; cycle?: string[] }[];
  names: Record<string, string>;
};
/** An imported input to turn into an assumption (`eightball_excel::Uncertain`). */
export type UncertainCell = { cell: string; name: string; dist: Dist; truncate?: Bounds };
export type UiError = { kind: "invalid"; diagnostics: Diagnostic[] } | { kind: "error"; message: string };

export function errorText(e: unknown): string {
  const u = e as UiError;
  if (u && u.kind === "invalid") return u.diagnostics.map((d) => `${d.code} ${d.path}: ${d.message}`).join("\n");
  if (u && u.kind === "error") return u.message;
  return String(e);
}

export const api = {
  validate: (text: string) => invoke<Validation>("validate_model", { text, format: "yaml" }),
  toYaml: (model: Model) => invoke<string>("model_to_yaml", { model }),
  templates: () => invoke<Template[]>("templates"),
  readText: (path: string) => invoke<string>("read_text", { path }),
  writeText: (path: string, text: string) => invoke<void>("write_text", { path, text }),
  setPassphrase: (passphrase: string) => invoke<void>("set_passphrase", { passphrase }),
  /** LAN sharing (read-only, pairing code): serve the saved file at `path`. */
  shareStart: (path: string) => invoke<ShareInfo>("share_start", { path }),
  shareStatus: () => invoke<ShareInfo | null>("share_status"),
  shareStop: () => invoke<void>("share_stop"),
  shareFetch: (url: string, code: string) => invoke<SharedModel>("share_fetch", { url, code }),
  run: (text: string, trials?: number, seed?: number, sampling?: Sampling, path?: string | null) =>
    invoke<RunResponse>("run_simulation", { text, trials, seed, sampling, path: path ?? undefined }),
  overlay: (names: string[], bins = 50) => invoke<Overlay>("overlay", { names, bins }),
  scatter: (x: string, y: string, max = 2000) => invoke<Scatter>("scatter", { x, y, max }),
  tornado: (text: string, percentiles: number[], path?: string | null) =>
    invoke<TornadoResult>("tornado", { text, percentiles, path: path ?? undefined }),
  /** Simulate and write a report: `html` (default), `pdf` or `xlsx` (a results workbook). */
  exportReport: (text: string, path: string, trials?: number, seed?: number, modelPath?: string | null, kind: ReportKind = "html") =>
    invoke<void>("export_report", { text, path, trials, seed, modelPath: modelPath ?? undefined, kind }),
  historyLog: (path: string) => invoke<HistoryView>("history_log", { path }),
  historySnapshot: (path: string, text: string, message: string) => invoke<HistoryEntry>("history_snapshot", { path, text, message }),
  historyText: (path: string, id: string) => invoke<string>("history_text", { path, id }),
  historyBranch: (path: string, name: string) => invoke<void>("history_branch", { path, name }),
  historySwitch: (path: string, name: string) => invoke<string>("history_switch", { path, name }),
  historyDiff: (path: string, from: string, text: string) => invoke<Change[]>("history_diff", { path, from, text }),
  historyCompare: (path: string, ids: string[]) => invoke<Comparison>("history_compare", { path, ids }),
  historyExplain: (path: string, from: string, text: string, trials = 20000) =>
    invoke<Explanation>("history_explain", { path, from, text, trials }),
  cancel: () => invoke<void>("cancel_simulation"),
  certainty: (output: string, min: number | null, max: number | null) =>
    invoke<number>("certainty", { output, min, max }),
  preview: (dist: Dist, truncate?: Bounds) => invoke<DistPreview>("dist_preview", { dist, truncate }),
  sensitivity: (text: string, samples: number, path?: string | null) =>
    invoke<SobolResult>("sensitivity", { text, samples, path: path ?? undefined }),
  analyzeSeries: (req: SeriesRequest) => invoke<SeriesAnalysis>("analyze_series", { req }),
  /** Read-only analysis tools shared with the CLI/MCP/Python (allow-listed in the backend). */
  /** Fetch `fetch:`-backed data entries and rewrite their snapshots (network; writes files). */
  refreshData: (text: string, modelPath: string, names: string[]) =>
    invoke<{ refreshed: { name: string; values: number; meta: { attribution: string; fetched_at: string } }[] }>("refresh_data", { text, modelPath, names }),
  /** The admitted public data sources with key need, licence and an example request. */
  dataSources: () => invoke<{ sources: DataSourceRow[] }>("data_sources"),
  /** Fetch a request and return its first rows (network; writes nothing). */
  fetchPreview: (request: unknown) => invoke<FetchPreview>("fetch_preview", { request }),
  /** Fetch a request and write it as CSV to `output` (network; writes that file), as `8ball fetch --out`. */
  fetchSave: (request: unknown, output: string) =>
    invoke<{ written: string; values: number; series?: number }>("fetch_save", { request, output }),
  /** Every formula cell of a workbook, default outputs flagged. */
  excelCells: (path: string) => invoke<ExcelCell[]>("excel_cells", { path }),
  /** Import a workbook (writes nothing): the model's YAML and the conversion report. */
  importExcel: (path: string, outputs: string[], uncertain: UncertainCell[], iterate = false) =>
    invoke<{ model: string; report: ImportReport }>("import_excel", { path, outputs, uncertain, iterate }),
  engineCall: <T,>(tool: string, args: Record<string, unknown>) => invoke<T>("engine_call", { tool, args }),
  optimize: (text: string, path?: string | null, maxCandidates?: number, trials?: number) =>
    invoke<OptimizeView>("optimize", { text, path: path ?? undefined, maxCandidates, trials }),
  applySolution: (text: string, decisions: Record<string, number>) => invoke<string>("apply_solution", { text, decisions }),
  /** Efficient frontier with progress events and Cancel (`cancel`); a cancelled sweep returns its finished points. */
  frontier: (text: string, path: string | null, points: number, maxCandidates?: number, trials?: number) =>
    invoke<Frontier>("frontier", { text, path: path ?? undefined, points, maxCandidates, trials }),
  /** The bridge has no events: poll its latest sweep progress instead. */
  onFrontierProgress: (cb: (p: FrontierProgress) => void): Promise<UnlistenFn> => {
    if (isTauri) return listen<FrontierProgress>("frontier-progress", (e) => cb(e.payload));
    if (!isBridge) return Promise.resolve(() => {});
    const timer = setInterval(() => invoke<FrontierProgress | null>("frontier_progress").then((p) => p && cb(p)).catch(() => {}), 250);
    return Promise.resolve(() => clearInterval(timer));
  },
  onOptProgress: (cb: (p: OptProgress) => void): Promise<UnlistenFn> =>
    isTauri ? listen<OptProgress>("opt-progress", (e) => cb(e.payload)) : Promise.resolve(() => {}),
  aiStatus: (llm?: string) => invoke<AiStatus>("ai_status", { llm: llm || undefined }),
  aiBuild: (request: string, current?: string, llm?: string) =>
    invoke<AiBuilt>("ai_build", { request, current, llm: llm || undefined }),
  aiExplain: (text: string, path?: string | null, llm?: string) =>
    invoke<string>("ai_explain", { text, path: path ?? undefined, llm: llm || undefined }),
  aiReview: (text: string, llm?: string) => invoke<AiFinding[]>("ai_review", { text, llm: llm || undefined }),
  /** `8ball elicit`: low/likely/high (P10/P50/P90, no LLM) or a judgement in words (the LLM) to a metalog. */
  aiElicit: (e: { judgement?: string; low?: number; likely?: number; high?: number; min?: number; max?: number }, llm?: string) =>
    invoke<Dist>("ai_elicit", { ...e, llm: llm || undefined }),
  onProgress: (cb: (p: Progress) => void): Promise<UnlistenFn> =>
    isTauri ? listen<Progress>("sim-progress", (e) => cb(e.payload)) : Promise.resolve(() => {}),
};
