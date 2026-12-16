import { useEffect, useRef, useState } from "react";
import { api, errorText, type Model } from "../api";
import { fmt, formatterFor } from "../format";
import { Banner } from "./ui";

type Props = { text: string; path: string | null; model: Model | null; errors: number; onChange: (m: Model) => void };

/** `decision_tree` model section (crates/eightball-model/src/types.rs `DecisionTree`). */
type Param = number | string;
type TreeNode =
  | { decision: { options: Record<string, string> } }
  | { chance: { branches: { p: Param; child: string }[] } }
  | { end: { payoff: Param } };
type Criterion = "expected_value" | { certainty_equivalent: { risk_tolerance: number } } | { cvar: { alpha: number } };
type DecisionTree = { root: string; criterion?: Criterion; nodes: Record<string, TreeNode> };

/** `decision_tree` result (crates/eightball-opt/src/tree.rs `TreeResult`). */
type NodeResult = {
  name: string; type: "decision" | "chance" | "end"; value: number; expected_value: number; probability: number;
  optimal_path: boolean; best?: string; options?: { label: string; child: string; value: number }[];
  branches?: { child: string; p: number; value: number }[];
};
type TreeResult = {
  value: number; expected_value: number; std_error?: number; policy: { node: string; option: string }[];
  nodes: NodeResult[];
  simulation?: { trials: number; seed: number; expressions: { path: string; expression: string; mean: number; std_error: number }[] };
  sensitivity: {
    node: string; branch: number; child: string; p: number; stable_from: number; stable_to: number;
    break_even: { p: number; value: number; changes: { node: string; from: string | null; to: string | null }[] }[];
  }[];
  evpi: { overall: number | null; nodes: { node: string; evpi: number }[] };
  warnings?: string[];
};

const STARTER: DecisionTree = {
  root: "choice",
  nodes: {
    choice: { decision: { options: { go: "outcome", stop: "nothing" } } },
    outcome: { chance: { branches: [{ p: 0.5, child: "win" }, { p: 0.5, child: "lose" }] } },
    win: { end: { payoff: 100 } },
    lose: { end: { payoff: -50 } },
    nothing: { end: { payoff: 0 } },
  },
};

const baseDir = (path: string | null) => (path ? path.replace(/[\\/][^\\/]*$/, "") : undefined);
const kindOf = (n: TreeNode) => ("decision" in n ? "decision" : "chance" in n ? "chance" : "end");
/** A number when the text is one, else an expression over model names. */
const param = (s: string): Param => (s.trim() !== "" && Number.isFinite(Number(s)) ? Number(s) : s.trim());

/** Text field that commits on blur or Enter, so half-typed numbers ("0.") do not round-trip. */
export function CommitInput({ value, onCommit, label, width, placeholder }: { value: string; onCommit: (v: string) => void; label: string; width?: number; placeholder?: string }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  return (
    <input
      value={draft}
      aria-label={label}
      placeholder={placeholder}
      style={{ width: width ?? 120 }}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => draft !== value && onCommit(draft)}
      onKeyDown={(e) => e.key === "Enter" && draft !== value && onCommit(draft)}
    />
  );
}

/// Decisions → Tree: edit the model's decision tree and see it rolled back (values, the optimal
/// path, break-even probabilities and EVPI), through the same engine as `8ball tree`.
export function TreeView({ text, path, model, errors, onChange }: Props) {
  const tree = model?.decision_tree as DecisionTree | undefined;
  const [trials, setTrials] = useState("");
  const [seed, setSeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [res, setRes] = useState<TreeResult | null>(null);
  const [newName, setNewName] = useState("");
  const [newKind, setNewKind] = useState<"decision" | "chance" | "end">("end");
  const request = useRef(0);

  // Roll back after every edit (debounced); a newer request discards older answers.
  useEffect(() => {
    if (!tree || errors > 0) return;
    const id = ++request.current;
    const timer = setTimeout(async () => {
      setBusy(true);
      try {
        const r = await api.engineCall<TreeResult>("decision_tree", {
          model: text, base_dir: baseDir(path), ...(trials ? { trials: Number(trials) } : {}), ...(seed ? { seed: Number(seed) } : {}),
        });
        if (id === request.current) { setRes(r); setError(null); }
      } catch (e) {
        if (id === request.current) { setRes(null); setError(errorText(e)); }
      } finally {
        if (id === request.current) setBusy(false);
      }
    }, 300);
    return () => clearTimeout(timer);
    // `model` follows `text` once validated; re-run then too.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, path, model, errors, trials, seed]);

  if (!model) return <div className="empty">Fix the YAML to edit the decision tree.</div>;
  const setTree = (t: DecisionTree | undefined) => {
    const m: Model = JSON.parse(JSON.stringify(model));
    if (t) m.decision_tree = t; else delete m.decision_tree;
    onChange(m);
  };
  if (!tree) {
    return (
      <div className="output-view tree-view" data-testid="tree-view">
        <section className="panel">
          <h3>Decision tree</h3>
          <p className="muted">This model has no <code>decision_tree</code>. Decision nodes choose an option, chance nodes branch with probabilities, end nodes pay off; payoffs and probabilities can be formulas over the model. See the <b>Product launch decision tree</b> templates.</p>
          <button className="primary" onClick={() => setTree(STARTER)}>Add a decision tree</button>
        </section>
      </div>
    );
  }

  const names = Object.keys(tree.nodes);
  const edit = (f: (t: DecisionTree) => void) => {
    const t: DecisionTree = JSON.parse(JSON.stringify(tree));
    f(t);
    setTree(t);
  };
  const criterion = tree.criterion ?? "expected_value";
  const critKind = typeof criterion === "string" ? criterion : Object.keys(criterion)[0];
  const setCriterion = (k: string) =>
    edit((t) => {
      t.criterion = k === "certainty_equivalent" ? { certainty_equivalent: { risk_tolerance: 1000 } } : k === "cvar" ? { cvar: { alpha: 0.1 } } : "expected_value";
    });
  const byName = new Map((res?.nodes ?? []).map((n) => [n.name, n]));
  const addNode = () => {
    const name = newName.trim();
    if (!name || tree.nodes[name]) return;
    const end = names.find((n) => "end" in tree.nodes[n]) ?? names[0];
    edit((t) => {
      t.nodes[name] = newKind === "decision" ? { decision: { options: { option: end } } }
        : newKind === "chance" ? { chance: { branches: [{ p: 1, child: end }] } }
        : { end: { payoff: 0 } };
    });
    setNewName("");
  };
  const removeNode = (name: string) =>
    edit((t) => {
      delete t.nodes[name];
      // Drop the options and branches that led to it.
      for (const n of Object.values(t.nodes)) {
        if ("decision" in n) for (const [l, c] of Object.entries(n.decision.options)) { if (c === name) delete n.decision.options[l]; }
        if ("chance" in n) n.chance.branches = n.chance.branches.filter((b) => b.child !== name);
      }
    });

  // Columns share one scale: branch probabilities, and the EVPI values.
  const fp = formatterFor(res?.sensitivity.flatMap((s) => [s.p, s.stable_from, s.stable_to, ...s.break_even.map((b) => b.p)]) ?? []);
  const fe = formatterFor([res?.evpi.overall, ...(res?.evpi.nodes.map((e) => e.evpi) ?? [])]);
  return (
    <div className="output-view tree-view" data-testid="tree-view">
      <section className="panel">
        <h3>Decision tree <span className="muted">rolled back after every edit; payoffs are maximized</span></h3>
        <div className="certainty-bar">
          <label className="field inline compact">
            <span>Root</span>
            <select value={tree.root} onChange={(e) => edit((t) => { t.root = e.target.value; })} aria-label="Root node">
              {names.map((n) => <option key={n}>{n}</option>)}
            </select>
          </label>
          <label className="field inline compact">
            <span>Criterion</span>
            <select value={critKind} onChange={(e) => setCriterion(e.target.value)} aria-label="Criterion">
              <option value="expected_value">Expected value</option>
              <option value="certainty_equivalent">Certainty equivalent (exponential utility)</option>
              <option value="cvar">CVaR (worst share)</option>
            </select>
          </label>
          {typeof criterion === "object" && "certainty_equivalent" in criterion && (
            <label className="field inline compact"><span>Risk tolerance</span>
              <CommitInput label="Risk tolerance" width={80} value={String(criterion.certainty_equivalent.risk_tolerance)} onCommit={(v) => edit((t) => { t.criterion = { certainty_equivalent: { risk_tolerance: Number(v) } }; })} />
            </label>
          )}
          {typeof criterion === "object" && "cvar" in criterion && (
            <label className="field inline compact"><span>Alpha</span>
              <CommitInput label="CVaR alpha" width={60} value={String(criterion.cvar.alpha)} onCommit={(v) => edit((t) => { t.criterion = { cvar: { alpha: Number(v) } }; })} />
            </label>
          )}
          <label className="field inline compact">
            <span>Trials</span>
            <input value={trials} onChange={(e) => setTrials(e.target.value.replace(/[^\d]/g, ""))} placeholder={String(model.settings?.trials ?? 1000)} aria-label="Tree trials" style={{ width: 70 }} />
          </label>
          <label className="field inline compact">
            <span>Seed</span>
            <input value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^\d]/g, ""))} placeholder={model.settings?.seed?.toString() ?? "random"} aria-label="Tree seed" style={{ width: 70 }} />
          </label>
          {busy && <span className="muted" role="status">Rolling back…</span>}
        </div>
        {errors > 0 && <p className="warn">Fix the problems listed under the model to roll the tree back.</p>}
        {error && <Banner tone="bad"><pre>{error}</pre></Banner>}
        {res && errors === 0 && (
          <>
            <div className="lead-line">
              Value <b data-testid="tree-value">{fmt(res.value)}</b>
              {res.std_error != null && <span> ± {fmt(res.std_error)} <span className="muted">(Monte Carlo standard error)</span></span>}
              <span className="muted" style={{ fontWeight: 400 }}> · expected value {fmt(res.expected_value)}</span>
            </div>
            <p className="hint" data-testid="tree-policy">
              Policy: {res.policy.map((c) => `${c.node} → ${c.option}`).join("; ")}
              {res.simulation && ` · simulated ${res.simulation.trials.toLocaleString()} trials (seed ${res.simulation.seed}): probabilities at their mean, payoffs per trial`}
            </p>
            <ul className="tree-outline" aria-label="Rolled-back tree">
              <Outline name={tree.root} byName={byName} onPath={true} via="" />
            </ul>
          </>
        )}
      </section>

      <section className="panel">
        <h3>Nodes</h3>
        {names.map((name) => {
          const node = tree.nodes[name];
          const kind = kindOf(node);
          const others = names.filter((n) => n !== name);
          // New options and branches point at an end node, which cannot close a cycle.
          const fresh = others.find((n) => "end" in tree.nodes[n]) ?? others[0];
          const childSelect = (value: string, label: string, set: (c: string) => void) => (
            <select value={value} aria-label={label} onChange={(e) => set(e.target.value)}>
              {!names.includes(value) && <option value={value}>{value} (missing)</option>}
              {others.map((n) => <option key={n}>{n}</option>)}
            </select>
          );
          return (
            <fieldset key={name} className="tree-node" data-node={name}>
              <legend><b>{name}</b> <span className="muted">{kind}{name === tree.root ? " · root" : ""}</span></legend>
              {"decision" in node && (
                <>
                  {Object.entries(node.decision.options).map(([label, child], i) => (
                    <div key={i} className="certainty-bar">
                      <CommitInput label={`${name} option ${i + 1} label`} value={label} onCommit={(v) => edit((t) => {
                        const d = t.nodes[name] as { decision: { options: Record<string, string> } };
                        const v2 = v.trim();
                        if (!v2 || (v2 !== label && v2 in d.decision.options)) return;
                        d.decision.options = Object.fromEntries(Object.entries(d.decision.options).map(([l, c]) => [l === label ? v2 : l, c]));
                      })} />
                      <span aria-hidden="true">→</span>
                      {childSelect(child, `${name} option ${i + 1} leads to`, (c) => edit((t) => { (t.nodes[name] as { decision: { options: Record<string, string> } }).decision.options[label] = c; }))}
                      <button className="small ghost" aria-label={`Remove option ${label} of ${name}`} onClick={() => edit((t) => { delete (t.nodes[name] as { decision: { options: Record<string, string> } }).decision.options[label]; })}>Remove</button>
                    </div>
                  ))}
                  <button className="small" disabled={!others.length} onClick={() => edit((t) => {
                    const o = (t.nodes[name] as { decision: { options: Record<string, string> } }).decision.options;
                    let k = Object.keys(o).length + 1;
                    while (`option ${k}` in o) k++;
                    o[`option ${k}`] = fresh;
                  })}>Add option to {name}</button>
                </>
              )}
              {"chance" in node && (
                <>
                  {node.chance.branches.map((b, i) => (
                    <div key={i} className="certainty-bar">
                      <label className="field inline compact"><span>p</span>
                        <CommitInput label={`${name} branch ${i + 1} probability`} width={140} value={String(b.p)} onCommit={(v) => edit((t) => { (t.nodes[name] as { chance: { branches: { p: Param }[] } }).chance.branches[i].p = param(v); })} />
                      </label>
                      <span aria-hidden="true">→</span>
                      {childSelect(b.child, `${name} branch ${i + 1} leads to`, (c) => edit((t) => { (t.nodes[name] as { chance: { branches: { child: string }[] } }).chance.branches[i].child = c; }))}
                      <button className="small ghost" aria-label={`Remove branch ${i + 1} of ${name}`} onClick={() => edit((t) => { (t.nodes[name] as { chance: { branches: unknown[] } }).chance.branches.splice(i, 1); })}>Remove</button>
                    </div>
                  ))}
                  <button className="small" disabled={!others.length} onClick={() => edit((t) => { (t.nodes[name] as { chance: { branches: { p: Param; child: string }[] } }).chance.branches.push({ p: 0, child: fresh }); })}>Add branch to {name}</button>
                </>
              )}
              {"end" in node && (
                <label className="field inline compact"><span>Payoff</span>
                  <CommitInput label={`${name} payoff`} width={200} value={String(node.end.payoff)} onCommit={(v) => edit((t) => { (t.nodes[name] as { end: { payoff: Param } }).end.payoff = param(v); })} />
                </label>
              )}
              <div>
                <button className="small ghost" disabled={name === tree.root} onClick={() => removeNode(name)} aria-label={`Remove node ${name}`}>Remove node</button>
              </div>
            </fieldset>
          );
        })}
        <div className="certainty-bar">
          <label className="field inline compact"><span>New node</span>
            <input value={newName} onChange={(e) => setNewName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addNode()} aria-label="New node name" style={{ width: 140 }} />
          </label>
          <select value={newKind} onChange={(e) => setNewKind(e.target.value as typeof newKind)} aria-label="New node type">
            <option value="decision">decision</option>
            <option value="chance">chance</option>
            <option value="end">end</option>
          </select>
          <button className="small" onClick={addNode} disabled={!newName.trim() || newName.trim() in tree.nodes}>Add node</button>
        </div>
        <p className="hint">A probability or payoff may be a number or a formula over the model's names (e.g. <code>profit - test_cost</code>); formulas that read assumptions are simulated. A new node must be linked from an option or branch.</p>
      </section>

      {res && errors === 0 && (
        <section className="panel">
          <h3>Break-even probabilities <span className="muted">each branch swept from 0 to 1, its siblings rescaled proportionally</span></h3>
          <table className="sobol" aria-label="Break-even probabilities">
            <thead><tr><th scope="col">Branch</th><th scope="col" className="num">p</th><th scope="col" className="num">Policy holds from</th><th scope="col" className="num">to</th><th scope="col">Where the policy changes</th></tr></thead>
            <tbody>
              {res.sensitivity.map((s) => (
                <tr key={`${s.node}:${s.branch}`}>
                  <td>{s.node} → {s.child}</td>
                  <td className="num">{fp.value(s.p)}</td>
                  <td className="num">{fp.value(s.stable_from)}</td>
                  <td className="num">{fp.value(s.stable_to)}</td>
                  <td>{s.break_even.map((b) => `${fp.value(b.p)}: ${b.changes.map((c) => `${c.node} ${c.from ?? "(not reached)"} → ${c.to ?? "(not reached)"}`).join(", ")}`).join("; ") || "never"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <h3>Value of perfect information <span className="muted">outcome known before the first decision</span></h3>
          <table className="sobol" aria-label="EVPI">
            <thead><tr><th scope="col">Chance node</th><th scope="col" className="num">EVPI</th></tr></thead>
            <tbody>
              {res.evpi.overall != null && <tr><td>every chance node (taken as independent)</td><td className="num" data-testid="evpi-overall">{fe.value(res.evpi.overall)}</td></tr>}
              {res.evpi.nodes.map((e) => <tr key={e.node}><td>{e.node}</td><td className="num">{fe.value(e.evpi)}</td></tr>)}
            </tbody>
          </table>
          {res.warnings?.map((w) => <p key={w} className="hint">{w}</p>)}
        </section>
      )}
    </div>
  );
}

/** One node of the rolled-back tree and its subtree; `onPath` marks the optimal path. */
function Outline({ name, byName, onPath, via }: { name: string; byName: Map<string, NodeResult>; onPath: boolean; via: string }) {
  const n = byName.get(name);
  if (!n) return null;
  const kids: { child: string; via: string; onPath: boolean; best?: boolean }[] = n.options
    ? n.options.map((o) => ({ child: o.child, via: o.label, onPath: onPath && o.label === n.best, best: o.label === n.best }))
    : (n.branches ?? []).map((b) => ({ child: b.child, via: `p ${fmt(b.p)}`, onPath }));
  return (
    <li className={onPath ? "on-path" : undefined} data-node={name}>
      <span className="tree-line">
        {via && <span className="muted">{via}: </span>}
        <b>{name}</b> <span className="muted">{n.type}</span> <span className="num">{fmt(n.value)}</span>
        {onPath && <span className="sr-only"> (on the optimal path)</span>}
      </span>
      {kids.length > 0 && (
        <ul>
          {kids.map((k) => (
            <Outline key={k.via + k.child} name={k.child} byName={byName} onPath={k.onPath} via={k.best ? `★ ${k.via}` : k.via} />
          ))}
        </ul>
      )}
    </li>
  );
}
