import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri, type Change, type Comparison, type Explanation, type HistoryEntry, type HistoryView, type Model, type ModelDiff } from "../api";
import { currencyOf, displayName, formatterFor, type Formatter } from "../format";
import { CompareView } from "./CompareView";
import { Modal } from "./Modal";
import { Banner } from "./ui";

type Props = {
  path: string | null;
  text: string;
  model: Model | null;
  selected: string | null;
  /** Bumped by the parent after saves and runs so the log refreshes. */
  version: number;
  onLoadText: (text: string) => void;
};

function ago(ms: number): string {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(ms).toLocaleDateString();
}

const signed = (v: number | null | undefined, f: Formatter) => (v == null ? "—" : `${v > 0 ? "+" : ""}${f.value(v)}`);

const SYMBOL = { added: "+", removed: "−", changed: "~" } as const;

/// History → Diff with…: pick another model file (a native dialog; a path field in the dev
/// bridge) and list what changed from it to the current model, as `8ball diff` does.
function DiffWith({ text }: { text: string }) {
  const [asking, setAsking] = useState<{ error: string | null } | null>(null);
  const [diff, setDiff] = useState<{ file: string; result: ModelDiff } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const run = async (file: string) => {
    try {
      const result = await api.engineCall<ModelDiff>("diff_models", { old_path: file, new_model: text });
      setDiff({ file, result });
      setAsking(null);
      setError(null);
    } catch (e) {
      if (asking) setAsking({ error: errorText(e) });
      else setError(errorText(e));
    }
  };
  const pick = async () => {
    if (!isTauri) return setAsking({ error: null });
    const p = await open({ filters: [{ name: "8ball model", extensions: ["yaml", "yml", "json", "age"] }] });
    if (typeof p === "string") void run(p);
  };
  const c = diff?.result.counts;
  return (
    <>
      <button className="ghost small" onClick={pick} title="Compare the current model with another model file">Diff with…</button>
      {error && <p className="warn" role="alert">{error}</p>}
      {diff && (
        <section className="panel model-diff" aria-label="Model diff">
          <h3>
            Changes from <code>{diff.file.split(/[\\/]/).pop()}</code> to this model
            <span className="muted">{c!.added} added · {c!.removed} removed · {c!.changed} changed</span>
            <button className="ghost small" onClick={() => setDiff(null)}>Close</button>
          </h3>
          {diff.result.changes.length === 0 ? (
            <p className="muted">No model changes.</p>
          ) : (
            <ul className="changes">
              {diff.result.changes.map((ch) => (
                <li key={ch.path} className={ch.kind}>
                  <span aria-hidden="true">{SYMBOL[ch.kind]} </span>
                  <span className="sr-only">{ch.kind}: </span>
                  {ch.summary}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
      {asking && (
        <Modal onClose={() => setAsking(null)}>
          <form
            className="palette passphrase"
            role="dialog"
            aria-modal="true"
            aria-labelledby="diff-with-title"
            onSubmit={(e) => {
              e.preventDefault();
              void run(String(new FormData(e.currentTarget).get("file") ?? "").trim());
            }}
          >
            <h3 id="diff-with-title">Diff with another model</h3>
            <p className="muted">Lists what changed from that model to the current one.</p>
            <input name="file" aria-label="Model file path" placeholder="/path/to/model.8ball.yaml" autoFocus required />
            {asking.error && <Banner tone="bad">{asking.error}</Banner>}
            <div className="actions">
              <button type="button" className="ghost" onClick={() => setAsking(null)}>Cancel</button>
              <button type="submit">Diff</button>
            </div>
          </form>
        </Modal>
      )}
    </>
  );
}

/// Saved versions and runs of this model, with diffs and change attribution.
export function HistoryPanel({ path, text, model, selected, version, onLoadText }: Props) {
  const [view, setView] = useState<HistoryView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picked, setPicked] = useState<HistoryEntry | null>(null);
  const [changes, setChanges] = useState<Change[] | null>(null);
  const [explanation, setExplanation] = useState<Explanation | null>(null);
  const [busy, setBusy] = useState(false);
  const [branchName, setBranchName] = useState("");
  const [toCompare, setToCompare] = useState<string[]>([]);
  const [comparison, setComparison] = useState<Comparison | null>(null);

  const refresh = useCallback(() => {
    if (!path) return;
    api.historyLog(path).then(setView, (e) => setError(errorText(e)));
  }, [path]);
  useEffect(refresh, [refresh, version]);

  useEffect(() => {
    setChanges(null);
    setExplanation(null);
    if (path && picked) api.historyDiff(path, picked.id, text).then(setChanges, (e) => setError(errorText(e)));
  }, [path, picked, text]);

  if (!path) {
    return (
      <div className="empty">
        <p>Save the model to keep its history.</p>
        <p className="muted">Every save and every run is recorded next to the file in <code>.8ball/</code>, so you can compare versions and see why results changed.</p>
        <div className="diff-with">
          <DiffWith text={text} />
        </div>
      </div>
    );
  }

  const outputs = Object.keys(model?.outputs ?? {});
  const out = selected && outputs.includes(selected) ? selected : outputs[0];
  const format = out ? model?.outputs?.[out]?.format : undefined;
  const currency = currencyOf(model);

  const explain = () => {
    if (!picked) return;
    setBusy(true);
    api.historyExplain(path, picked.id, text).then(
      (e) => {
        setExplanation(e);
        setBusy(false);
      },
      (e) => {
        setError(errorText(e));
        setBusy(false);
      },
    );
  };

  const newBranch = () => {
    const n = branchName.trim();
    if (!n) return;
    api.historySnapshot(path, text, "branch point")
      .then(() => api.historyBranch(path, n))
      .then(() => {
        setBranchName("");
        refresh();
      }, (e) => setError(errorText(e)));
  };

  const switchTo = (name: string) =>
    api.historySwitch(path, name).then((t) => {
      onLoadText(t);
      refresh();
    }, (e) => setError(errorText(e)));

  const oe = explanation?.outputs.find((o) => o.output === out);
  // One scale for the "mean" column and one for the deltas (their own spread, signed).
  const fMean = formatterFor((view?.entries ?? []).map((e) => (out ? e.run?.outputs[out]?.mean : undefined)), { format, currency });
  const deltas = oe ? [oe.total.delta_mean, oe.total.delta_p5, oe.total.delta_p95, oe.interaction_mean, ...oe.contributions.flatMap((c) => (c.note ? [] : [c.delta_mean, c.delta_p95]))] : [];
  const fDelta = formatterFor(deltas, { format, currency });

  const toggleCompare = (id: string) => setToCompare((ids) => (ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id]));
  const compare = () => {
    // Oldest first: the earliest selected run is the baseline.
    const ids = (view?.entries ?? []).filter((e) => toCompare.includes(e.id)).sort((a, b) => a.time_ms - b.time_ms).map((e) => e.id);
    api.historyCompare(path, ids).then(setComparison, (e) => setError(errorText(e)));
  };

  return (
    <div className="output-view">
      <div className="certainty-bar">
        <label className="field inline">
          <span>Branch</span>
          <select value={view?.current ?? "main"} onChange={(e) => switchTo(e.target.value)}>
            {Object.keys(view?.branches ?? { main: "" }).map((b) => <option key={b}>{b}</option>)}
          </select>
        </label>
        <label className="field inline">
          <input value={branchName} onChange={(e) => setBranchName(e.target.value)} placeholder="new branch name" onKeyDown={(e) => e.key === "Enter" && newBranch()} />
        </label>
        <button className="ghost small" onClick={newBranch} disabled={!branchName.trim()}>Branch from here</button>
        <button className="small" onClick={compare} disabled={toCompare.length < 2} title="Tick two or more runs to compare them">
          Compare {toCompare.length >= 2 ? `${toCompare.length} runs` : "runs"}
        </button>
      </div>
      <div className="diff-with">
        <DiffWith text={text} />
      </div>
      {error && <p className="warn">{error}</p>}
      <ol className="history">
        {(view?.entries ?? []).map((e) => {
          const s = out ? e.run?.outputs[out] : undefined;
          return (
            <li key={e.id} className={picked?.id === e.id ? "active" : ""} onClick={() => setPicked(e)}>
              {e.run ? (
                <input
                  type="checkbox"
                  aria-label={`Compare run ${e.id.slice(0, 7)} (${e.message})`}
                  checked={toCompare.includes(e.id)}
                  onClick={(ev) => ev.stopPropagation()}
                  onChange={() => toggleCompare(e.id)}
                />
              ) : <span />}
              <span className={`kind ${e.run ? "run" : "snap"}`}>{e.run ? "run" : "save"}</span>
              <span className="msg">{e.message}</span>
              <span className="muted">{ago(e.time_ms)}</span>
              <span className="num">{s ? `mean ${fMean.value(s.mean)}` : ""}</span>
              <code className="muted">{e.id.slice(0, 7)}</code>
            </li>
          );
        })}
        {view && view.entries.length === 0 && <li className="muted">No history yet. Save or run the model.</li>}
      </ol>
      {comparison && <CompareView comparison={comparison} model={model} onClose={() => setComparison(null)} />}

      {picked && (
        <section className="panel">
          <h3>
            Changes since <code>{picked.id.slice(0, 7)}</code>
            <span className="muted">{picked.message}</span>
            <button className="ghost small" onClick={() => api.historyText(path, picked.id).then(onLoadText)}>Restore this version</button>
            <button className="primary small" onClick={explain} disabled={busy || !changes?.length}>{busy ? "Explaining…" : "Explain the difference"}</button>
          </h3>
          {changes && changes.length === 0 && <p className="muted">No model changes.</p>}
          {changes && changes.length > 0 && (
            <ul className="changes">
              {changes.map((c) => (
                <li key={c.path} className={c.kind}>
                  <code>{c.path}</code> <span className="muted">{c.detail}</span>
                </li>
              ))}
            </ul>
          )}
          {oe && (
            <>
              <p className="lead-line">
                {displayName(model, out!).primary}: mean {signed(oe.total.delta_mean, fDelta)}, P5 {signed(oe.total.delta_p5, fDelta)}, P95 {signed(oe.total.delta_p95, fDelta)}
                <span className="muted"> · same seed, {explanation!.trials.toLocaleString()} trials</span>
              </p>
              <table className="sobol">
                <thead>
                  <tr><th>Change</th><th className="num">Δ mean</th><th className="num">Δ P95</th><th>Detail</th></tr>
                </thead>
                <tbody>
                  {oe.contributions.filter((c) => c.note || (c.delta_mean ?? 0) !== 0 || (c.delta_p95 ?? 0) !== 0).map((c) => (
                    <tr key={c.change}>
                      <td><code>{c.change}</code></td>
                      <td className="num">{c.note ? "" : signed(c.delta_mean, fDelta)}</td>
                      <td className="num">{c.note ? "" : signed(c.delta_p95, fDelta)}</td>
                      <td className="muted">{c.note ?? c.detail}</td>
                    </tr>
                  ))}
                  {oe.interaction_mean != null && Math.abs(oe.interaction_mean) > 1e-9 && (
                    <tr>
                      <td><i>changes acting together</i></td>
                      <td className="num">{signed(oe.interaction_mean, fDelta)}</td>
                      <td />
                      <td className="muted">interactions and edits that only work together</td>
                    </tr>
                  )}
                </tbody>
              </table>
            </>
          )}
        </section>
      )}
    </div>
  );
}
