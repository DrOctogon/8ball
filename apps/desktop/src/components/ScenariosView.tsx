import { useState } from "react";
import { api, errorText, isTauri, type Assumption, type Dist, type Model, type Param, type ReportKind, type Sampling, type Scenario, type ScenarioComparison } from "../api";
import { describeDist, describeProcess, specFor } from "../dists";
import { fmt } from "../format";
import { CompareTables } from "./CompareView";
import { DistEditor } from "./DistEditor";
import { CommitInput } from "./TreeView";
import { ErrorBanner } from "./ErrorBanner";

type Props = {
  text: string;
  path: string | null;
  model: Model | null;
  errors: number;
  /** Run settings shared with ▶ Run (blank = the model's). */
  trials?: number;
  seed?: number;
  sampling?: Sampling;
  onChange: (m: Model) => void;
  onExport: (kind: ReportKind) => void;
};

type Override = NonNullable<Scenario["assumptions"]>[string];

const baseDir = (path: string | null) => (path ? path.replace(/[\\/][^\\/]*$/, "") : undefined);
/** A number when the text is one, else an expression over model names. */
const param = (s: string): Param => (s.trim() !== "" && Number.isFinite(Number(s)) ? Number(s) : s.trim());
const text = (v: unknown) => (v == null ? "" : String(v));
/** Parameters a scenario can set by name: the distribution's (as the engine lists them), else the process's. */
function paramKeys(dist: Dist | undefined, a: Assumption): string[] {
  if (dist) return specFor(dist.type)?.params.map((p) => p.key) ?? [];
  if (a.process) return Object.keys(a.process).filter((k) => k !== "type");
  return [];
}
const describe = (a: Assumption) => (a.dist ? describeDist(a.dist) : a.process ? describeProcess(a.process) : a.from_forecast ? "forecast" : "estimate");

/// Decisions → Scenarios: named variants of the model (input and assumption overrides) and their
/// comparison with the base, run with common random numbers by the engine's `run_scenarios`.
export function ScenariosView({ text: modelText, path, model, errors, trials, seed, sampling, onChange, onExport }: Props) {
  const [selected, setSelected] = useState<string | null>(null);
  const [newName, setNewName] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [replacing, setReplacing] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<{ sc: ScenarioComparison; text: string } | null>(null);

  if (!model) return <div className="empty">Fix the YAML to edit scenarios.</div>;
  const scenarios = model.scenarios ?? {};
  const names = Object.keys(scenarios);
  const current = selected && selected in scenarios ? selected : names[0] ?? null;

  const save = (next: Record<string, Scenario>) => {
    const m: Model = structuredClone(model);
    if (Object.keys(next).length) m.scenarios = next;
    else delete m.scenarios;
    onChange(m);
  };
  /** Check a new or renamed scenario name; the engine reserves "base" for the base run. */
  const nameProblem = (n: string, except?: string) =>
    !n ? "Give the scenario a name." : n.toLowerCase() === "base" ? "“base” is the base model; choose another name." : n !== except && n in scenarios ? `There is already a scenario “${n}”.` : null;
  const add = () => {
    const n = newName.trim();
    const p = nameProblem(n);
    setProblem(p);
    if (p) return;
    save({ ...scenarios, [n]: {} });
    setSelected(n);
    setNewName("");
  };
  const rename = (from: string, to: string) => {
    const n = to.trim();
    const p = nameProblem(n, from);
    setProblem(p);
    if (p || n === from) return;
    save(Object.fromEntries(Object.entries(scenarios).map(([k, v]) => [k === from ? n : k, v])));
    setSelected(n);
  };
  const edit = (name: string, f: (s: Scenario) => void) => {
    const s: Scenario = structuredClone(scenarios[name]);
    f(s);
    if (s.inputs && !Object.keys(s.inputs).length) delete s.inputs;
    if (s.assumptions && !Object.keys(s.assumptions).length) delete s.assumptions;
    save({ ...scenarios, [name]: s });
  };
  const setOverride = (name: string, a: string, o: Override | null) =>
    edit(name, (s) => {
      s.assumptions ??= {};
      if (o && (o.dist || Object.keys(o.params ?? {}).length)) s.assumptions[a] = o;
      else delete s.assumptions[a];
    });

  const compare = async () => {
    setBusy(true);
    setError(null);
    try {
      const sc = await api.engineCall<ScenarioComparison>("run_scenarios", {
        model: modelText, base_dir: baseDir(path), ...(trials ? { trials } : {}), ...(seed != null ? { seed } : {}), ...(sampling ? { sampling } : {}),
      });
      setResult({ sc, text: modelText });
    } catch (e) {
      setResult(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const s = current ? scenarios[current] : null;
  const numericInputs = Object.entries(model.inputs ?? {}).filter(([, v]) => typeof v === "number") as [string, number][];

  return (
    <div className="output-view scenarios-view" data-testid="scenarios-view">
      <section className="panel">
        <h3>Scenarios</h3>
        <p className="muted">
          Named variants of this model: each changes some inputs or assumptions and keeps the rest. <b>Compare scenarios</b> runs the base and every scenario with the same random numbers, so differences come from the changes, not from sampling noise.
        </p>
        {names.length > 0 && (
          <div className="gallery-grid" role="group" aria-label="Scenarios">
            {names.map((n) => (
              <button key={n} className={`chip ${n === current ? "active" : ""}`} aria-pressed={n === current} onClick={() => setSelected(n)}>{n}</button>
            ))}
          </div>
        )}
        <div className="certainty-bar">
          <label className="field inline">
            <span>New scenario</span>
            <input value={newName} aria-label="New scenario name" placeholder="e.g. downturn" onChange={(e) => setNewName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && add()} />
          </label>
          <button className="small" onClick={add}>Add scenario</button>
        </div>
        {problem && <p className="warn" role="alert">{problem}</p>}
      </section>

      {current && s && (
        <section className="panel" aria-label={`Scenario ${current}`}>
          <h3>
            Scenario <code>{current}</code>
            <button className="ghost small" onClick={() => save(Object.fromEntries(Object.entries(scenarios).filter(([k]) => k !== current)))}>Delete scenario</button>
          </h3>
          <div className="certainty-bar">
            <label className="field inline">
              <span>Name</span>
              <CommitInput value={current} label="Scenario name" width={160} onCommit={(v) => rename(current, v)} />
            </label>
            <label className="field inline">
              <span>Description</span>
              <CommitInput
                value={s.description ?? ""}
                label="Scenario description"
                width={320}
                onCommit={(v) => edit(current, (x) => (v.trim() ? (x.description = v.trim()) : delete x.description))}
              />
            </label>
          </div>
          {numericInputs.length > 0 && (
            <table className="sobol scenario-inputs">
              <caption>Inputs (blank = base value)</caption>
              <thead>
                <tr><th scope="col">Input</th><th scope="col" className="num">Base</th><th scope="col">In {current}</th></tr>
              </thead>
              <tbody>
                {numericInputs.map(([k, v]) => (
                  <tr key={k}>
                    <th scope="row"><code>{k}</code></th>
                    <td className="num">{fmt(v)}</td>
                    <td>
                      <CommitInput
                        value={text(s.inputs?.[k])}
                        label={`${k} in ${current}`}
                        placeholder={String(v)}
                        onCommit={(raw) =>
                          edit(current, (x) => {
                            x.inputs ??= {};
                            if (raw.trim() === "" || !Number.isFinite(Number(raw))) delete x.inputs[k];
                            else x.inputs[k] = Number(raw);
                          })
                        }
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {Object.keys(model.assumptions ?? {}).length > 0 && (
            <table className="sobol scenario-assumptions">
              <caption>Assumptions (blank = base parameter)</caption>
              <thead>
                <tr><th scope="col">Assumption</th><th scope="col">Base</th><th scope="col">In {current}</th><th scope="col"><span className="sr-only">Actions</span></th></tr>
              </thead>
              <tbody>
                {Object.entries(model.assumptions ?? {}).map(([a, base]) => {
                  const o = s.assumptions?.[a];
                  const dist = o?.dist ?? base.dist;
                  const keys = paramKeys(dist, base);
                  const value = (k: string) => (o?.dist ? text(o.dist[k]) : text(o?.params?.[k]));
                  const setParam = (k: string, raw: string) => {
                    if (o?.dist) {
                      const d: Dist = { ...o.dist };
                      if (raw.trim() === "") return;
                      d[k] = param(raw);
                      return setOverride(current, a, { ...o, dist: d });
                    }
                    const params = { ...(o?.params ?? {}) };
                    if (raw.trim() === "") delete params[k];
                    else params[k] = param(raw);
                    setOverride(current, a, { params });
                  };
                  return (
                    <tr key={a} data-assumption={a}>
                      <th scope="row"><code>{a}</code></th>
                      <td className="muted">{describe(base)}</td>
                      <td>
                        {o?.dist && <div className="muted">replaced: {describeDist(o.dist)}</div>}
                        <div className="param-row">
                          {keys.map((k) => (
                            <label key={k} className="field inline compact">
                              <span>{k}</span>
                              <CommitInput
                                value={value(k)}
                                label={`${a} ${k} in ${current}`}
                                width={72}
                                placeholder={o?.dist ? undefined : text(dist?.[k] ?? base.process?.[k])}
                                onCommit={(raw) => setParam(k, raw)}
                              />
                            </label>
                          ))}
                        </div>
                      </td>
                      <td>
                        <button className="ghost small" onClick={() => setReplacing(a)}>Replace distribution…</button>
                        {o && <button className="ghost small" aria-label={`Reset ${a} in ${current}`} onClick={() => setOverride(current, a, null)}>Reset</button>}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </section>
      )}

      <section className="panel">
        <h3>
          Compare with the base
          <span className="muted">{trials ? `${trials.toLocaleString()} trials` : "the model's trials"}{seed != null ? ` · seed ${seed}` : ""}</span>
        </h3>
        <div className="certainty-bar">
          <button className="primary small" onClick={compare} disabled={busy || errors > 0 || names.length === 0} title={errors > 0 ? "Fix the model's errors first" : names.length === 0 ? "Add a scenario first" : undefined}>
            {busy ? "Running…" : "Compare scenarios"}
          </button>
          <button className="ghost small" onClick={() => onExport("scenarios-pdf")} disabled={!isTauri || errors > 0 || names.length === 0}>Export PDF…</button>
          <button className="ghost small" onClick={() => onExport("scenarios-xlsx")} disabled={!isTauri || errors > 0 || names.length === 0}>Export workbook…</button>
        </div>
        {error && <ErrorBanner error={error} />}
        {result && result.text !== modelText && <p className="warn" role="status">The scenarios have changed since this comparison; compare again to update it.</p>}
        {result && (
          <>
            <p className="lead-line" data-testid="scenarios-seed">
              {result.sc.scenarios.length} runs, {result.sc.trials.toLocaleString()} trials each, seed {result.sc.seed} for all (common random numbers)
            </p>
            <ul className="changes scenario-overrides">
              {result.sc.scenarios.slice(1).map((r) => (
                <li key={r.name}>
                  <b>{r.name}</b>{r.description ? ` — ${r.description}` : ""}
                  <span className="muted"> {r.overrides.join("; ") || "no changes"}</span>
                </li>
              ))}
            </ul>
            <CompareTables comparison={result.sc.comparison} model={model} headers={result.sc.scenarios.map((r) => r.name)} />
            <p className="hint">
              ● difference from the base beyond Monte Carlo error: more than {result.sc.comparison.z.toFixed(2)} standard errors of the difference, treating the runs as independent; they share random numbers, so the test is conservative. Median, P5 and P95 are not tested.
            </p>
          </>
        )}
      </section>

      {replacing && current && model.assumptions?.[replacing] && (
        <DistEditor
          name={replacing}
          assumption={{ ...model.assumptions[replacing], dist: s?.assumptions?.[replacing]?.dist ?? model.assumptions[replacing].dist ?? { type: "normal", mean: 0, sd: 1 } }}
          onClose={() => setReplacing(null)}
          onApply={(a) => {
            if (a.dist) setOverride(current, replacing, { dist: a.dist });
            setReplacing(null);
          }}
        />
      )}
    </div>
  );
}
