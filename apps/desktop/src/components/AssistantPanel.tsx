import { useEffect, useState } from "react";
import { api, errorText, type AiBuilt, type AiFinding, type AiStatus } from "../api";

type Props = { text: string; path: string | null; onUse: (yaml: string) => void; onClose: () => void };

const KEY = "8ball.llm";

/// The assistant drawer: build or change models from a description, explain results, review.
/// Uses a local model by default; a cloud model only when the user names one.
export function AssistantPanel({ text, path, onUse, onClose }: Props) {
  const [llm, setLlm] = useState(() => localStorage.getItem(KEY) ?? "");
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [request, setRequest] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [built, setBuilt] = useState<AiBuilt | null>(null);
  const [explanation, setExplanation] = useState<string | null>(null);
  const [findings, setFindings] = useState<AiFinding[] | null>(null);
  const [error, setError] = useState<string | null>(null);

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
        {error && <div className="banner bad" role="alert"><pre>{error}</pre></div>}
      </div>
    </aside>
  );
}
