import { useEffect, useState } from "react";
import { api, errorText, type AiBuilt, type AiFinding, type AiStatus, type Dist, type DistPreview, type Model } from "../api";
import { describeDist } from "../dists";
import { fmt } from "../format";
import { Help } from "./Help";
import { ErrorBanner } from "./ErrorBanner";

type Props = { text: string; path: string | null; model: Model | null; onUse: (yaml: string) => void; onChange: (m: Model) => void; onClose: () => void };
/** A number field's value, or undefined when empty. */
const num = (s: string) => (s.trim() === "" ? undefined : Number(s));

const KEY = "8ball.llm";

/// The assistant drawer: build or change models from a description, explain results, review.
/// Uses a local model by default; a cloud model only when the user names one.
export function AssistantPanel({ text, path, model, onUse, onChange, onClose }: Props) {
  const [llm, setLlm] = useState(() => localStorage.getItem(KEY) ?? "");
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [request, setRequest] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [built, setBuilt] = useState<AiBuilt | null>(null);
  const [explanation, setExplanation] = useState<string | null>(null);
  const [findings, setFindings] = useState<AiFinding[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [words, setWords] = useState(false);
  const [judgement, setJudgement] = useState("");
  const [q, setQ] = useState({ low: "", likely: "", high: "", min: "", max: "" });
  const [elicited, setElicited] = useState<{ dist: Dist; preview: DistPreview } | null>(null);
  const assumptions = Object.keys(model?.assumptions ?? {});
  const [target, setTarget] = useState("");
  const into = assumptions.includes(target) ? target : assumptions[0] ?? "";
  const [used, setUsed] = useState<string | null>(null);
  const noLlm = !status || !!status.error || !status.provider;
  const quantilesReady = [q.low, q.likely, q.high].every((v) => v.trim() !== "" && Number.isFinite(Number(v)));
  const elicit = () => {
    setUsed(null);
    setElicited(null);
    return run(
      "elicit",
      async () => {
        const dist = await api.aiElicit(words ? { judgement } : { low: num(q.low), likely: num(q.likely), high: num(q.high), min: num(q.min), max: num(q.max) }, llm);
        return { dist, preview: await api.preview(dist) };
      },
      setElicited,
    );
  };
  const useElicited = () => {
    if (!model || !into || !elicited) return;
    const m: Model = JSON.parse(JSON.stringify(model));
    m.assumptions![into] = { ...m.assumptions![into], dist: elicited.dist };
    onChange(m);
    setUsed(`${into} now uses ${describeDist(elicited.dist)}.`);
  };

  const refresh = () => api.aiStatus(llm).then(setStatus, (e) => setError(errorText(e)));
  useEffect(() => {
    localStorage.setItem(KEY, llm);
    const t = setTimeout(refresh, 300);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [llm]);

  const run = async <T,>(label: string, f: () => Promise<T>, done: (v: T) => void) => {
    setBusy(label);
    setError(null);
    try {
      done(await f());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <aside className="drawer assistant" aria-label="Assistant">
      <div className="drawer-head">
        <div>
          <div className="eyebrow">Assistant</div>
          <h2>{status?.provider ?? "No model connected"}</h2>
        </div>
        <button className="ghost" onClick={onClose} aria-label="Close assistant">✕</button>
      </div>
      <div className="drawer-body">
        <label className="field">
          <span>Model</span>
          <input
            value={llm}
            onChange={(e) => setLlm(e.target.value)}
            placeholder="auto (local: Ollama, LM Studio, llama.cpp)"
            aria-label="LLM"
          />
        </label>
        <div className="hint">
          {status?.error ? (
            <span className="warn">{status.error}</span>
          ) : status?.cloud ? (
            <span className="warn">Cloud model: your model text and results are sent to this provider.</span>
          ) : (
            "Runs on this computer. Examples: ollama:qwen2.5:7b · lmstudio:<model> · anthropic:<model> (ANTHROPIC_API_KEY)"
          )}
          {status && status.local.length > 0 && (
            <div>Local servers: {status.local.map(([u, m]) => `${u} (${m.length} models)`).join(", ")}</div>
          )}
        </div>

        <h3>Build or change the model</h3>
        <textarea
          rows={4}
          value={request}
          onChange={(e) => setRequest(e.target.value)}
          placeholder="e.g. A coffee shop: daily customers 150–300, spend per visit about $7, rent $6k a month. Will we make money in year one?"
          aria-label="Model request"
        />
        <div className="drawer-actions">
          <button className="primary small" disabled={!request || !!busy} onClick={() => run("build", () => api.aiBuild(request, undefined, llm), setBuilt)}>
            New model
          </button>
          <button className="ghost small" disabled={!request || !!busy} onClick={() => run("build", () => api.aiBuild(request, text, llm), setBuilt)}>
            Change current model
          </button>
          {busy === "build" && <span className="muted">thinking…</span>}
        </div>
        {built && (
          <div className="panel">
            <div className="certainty-bar">
              <b>{built.ok ? "Valid model" : "Model still has errors"}</b>
              <span className="muted">{built.attempts} attempt(s)</span>
              <div className="spacer" />
              <button className="primary small" disabled={!built.ok} onClick={() => onUse(built.yaml)}>Use this model</button>
            </div>
            <pre className="yaml-preview">{built.yaml}</pre>
            {built.problems.map((p) => <div key={p} className={p.startsWith("error") ? "bad" : "warn"}>{p}</div>)}
          </div>
        )}

        <h3>Understand the current model</h3>
        <div className="drawer-actions">
          <button className="ghost small" disabled={!!busy} onClick={() => run("explain", () => api.aiExplain(text, path, llm), setExplanation)}>
            Explain results
          </button>
          <button className="ghost small" disabled={!!busy} onClick={() => run("review", () => api.aiReview(text, llm), setFindings)}>
            Review model
          </button>
          {(busy === "explain" || busy === "review") && <span className="muted">thinking…</span>}
        </div>
        {explanation && <p className="explanation">{explanation}</p>}
        {findings && (
          <ul className="findings">
            {findings.length === 0 && <li className="muted">No findings.</li>}
            {findings.map((f, i) => (
              <li key={i}>
                <span className={`kind ${f.severity}`}>{f.severity}</span> <code>{f.path}</code> {f.issue}
                {f.suggestion && <div className="muted">→ {f.suggestion}</div>}
              </li>
            ))}
          </ul>
        )}

        <h3>
          Expert judgement to a distribution <Help term="elicit" label="elicitation" guide="build-a-model.md#expert-judgement-to-a-distribution" />
        </h3>
        <div className="segmented" role="radiogroup" aria-label="Judgement as">
          <button role="radio" aria-checked={!words} className={!words ? "active" : ""} onClick={() => setWords(false)}>Low · likely · high</button>
          <button role="radio" aria-checked={words} className={words ? "active" : ""} onClick={() => setWords(true)}>In words</button>
        </div>
        {words ? (
          <>
            <textarea rows={3} value={judgement} onChange={(e) => setJudgement(e.target.value)} placeholder="e.g. Most likely about 1,200 units a month; could be as low as 800 or, rarely, 2,000." aria-label="Judgement in words" />
            {noLlm && (
              <p className="warn" role="note">
                Words need an LLM, and none is connected. Start a local server (Ollama, LM Studio or llama.cpp) or enter a model under Model above, e.g. ollama:qwen2.5:7b. Low · likely · high works without one.
              </p>
            )}
          </>
        ) : (
          <div className="param-grid">
            {([["low", "Low (P10)"], ["likely", "Most likely (P50)"], ["high", "High (P90)"], ["min", "Hard minimum (optional)"], ["max", "Hard maximum (optional)"]] as const).map(([k, label]) => (
              <label key={k} className="field">
                <span>{label}</span>
                <input value={q[k]} onChange={(e) => setQ({ ...q, [k]: e.target.value })} inputMode="decimal" aria-label={label} />
              </label>
            ))}
          </div>
        )}
        <div className="drawer-actions">
          <button className="primary small" disabled={!!busy || (words ? !judgement.trim() || noLlm : !quantilesReady)} onClick={elicit}>Make distribution</button>
          {busy === "elicit" && <span className="muted">thinking…</span>}
        </div>
        {elicited && (
          <div className="panel" data-testid="elicited">
            <b>{describeDist(elicited.dist)}</b>
            <div className="muted">P5 {fmt(elicited.preview.p5)} · P50 {fmt(elicited.preview.p50)} · P95 {fmt(elicited.preview.p95)} · mean {fmt(elicited.preview.mean)}</div>
            {into ? (
              <div className="drawer-actions">
                <label className="field inline compact">
                  <span>Use for assumption</span>
                  <select value={into} onChange={(e) => setTarget(e.target.value)} aria-label="Assumption for the elicited distribution">
                    {assumptions.map((a) => <option key={a} value={a}>{a}</option>)}
                  </select>
                </label>
                <button className="small" onClick={useElicited}>Use</button>
              </div>
            ) : (
              <p className="muted">Add an assumption to the model to use this distribution.</p>
            )}
            {used && <p role="status">{used}</p>}
          </div>
        )}
        {error && <ErrorBanner error={error} />}
      </div>
    </aside>
  );
}
