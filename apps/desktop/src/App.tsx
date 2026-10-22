import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import futura from "../../../templates/futura-apartments.8ball.yaml?raw";
import "./App.css";

type Diagnostic = {
  severity: "error" | "warning";
  code: string;
  path: string;
  message: string;
};

type ValidationResult = {
  ok: boolean;
  content_hash: string | null;
  parse_error: { message: string; line: number | null; column: number | null } | null;
  diagnostics: Diagnostic[];
  model: {
    name: string;
    inputs?: Record<string, unknown>;
    assumptions?: Record<string, { dist?: { type: string }; from_forecast?: unknown }>;
    formulas?: Record<string, string>;
    outputs?: Record<string, { label?: string }>;
    decisions?: Record<string, { type: string }>;
  } | null;
};

const isTauri = "__TAURI_INTERNALS__" in window;

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

export default function App() {
  const [text, setText] = useState<string>(futura);
  const debounced = useDebounced(text, 150);
  const [result, setResult] = useState<ValidationResult | null>(null);

  useEffect(() => {
    if (!isTauri) return;
    invoke<ValidationResult>("validate_model", { text: debounced, format: "yaml" })
      .then(setResult)
      .catch((e) => console.error(e));
  }, [debounced]);

  const counts = useMemo(() => {
    const m = result?.model;
    return [
      ["Inputs", Object.keys(m?.inputs ?? {}).length],
      ["Assumptions", Object.keys(m?.assumptions ?? {}).length],
      ["Formulas", Object.keys(m?.formulas ?? {}).length],
      ["Outputs", Object.keys(m?.outputs ?? {}).length],
      ["Decisions", Object.keys(m?.decisions ?? {}).length],
    ] as const;
  }, [result]);

  return (
    <div className="shell">
      <header className="bar">
        <span className="brand">8ball</span>
        <span className="model-name">{result?.model?.name ?? "Untitled model"}</span>
        <span className={`status ${result?.ok ? "ok" : "bad"}`}>
          {!isTauri ? "engine offline" : result == null ? "…" : result.ok ? "valid" : "has errors"}
        </span>
      </header>
      <main className="split">
        <section className="pane editor-pane">
          <div className="pane-title">Model · .8ball.yaml</div>
          <textarea
            className="editor"
            spellCheck={false}
            value={text}
            onChange={(e) => setText(e.target.value)}
            aria-label="Model source"
          />
        </section>
        <aside className="pane side">
          <div className="pane-title">Structure</div>
          <dl className="counts">
            {counts.map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
          {result?.model?.assumptions && (
            <ul className="nodes">
              {Object.entries(result.model.assumptions).map(([name, a]) => (
                <li key={name}>
                  <code>{name}</code>
                  <span className="tag">{a.dist?.type ?? "forecast"}</span>
                </li>
              ))}
            </ul>
          )}
          <div className="pane-title">Problems</div>
          {result?.parse_error && (
            <p className="diag error">
              {result.parse_error.line != null && <b>line {result.parse_error.line}: </b>}
              <span className="pre">{result.parse_error.message}</span>
            </p>
          )}
          {result?.diagnostics.map((d, i) => (
            <p key={i} className={`diag ${d.severity}`}>
              <b>{d.code}</b> <code>{d.path}</code> — {d.message}
            </p>
          ))}
          {result && !result.parse_error && result.diagnostics.length === 0 && (
            <p className="muted">No problems.</p>
          )}
          {result?.content_hash && (
            <p className="hash" title="SHA-256 of canonical model JSON">
              {result.content_hash.slice(0, 16)}
            </p>
          )}
        </aside>
      </main>
    </div>
  );
}
