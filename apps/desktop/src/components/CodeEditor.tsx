import { useEffect, useRef } from "react";
import { EditorView, basicSetup } from "codemirror";
import { EditorState } from "@codemirror/state";
import { yaml } from "@codemirror/lang-yaml";
import { forceLinting, linter, lintGutter, type Diagnostic as CmDiagnostic } from "@codemirror/lint";
import type { Diagnostic, ParseError } from "../api";

type Props = {
  value: string;
  onChange: (text: string) => void;
  parseError: ParseError | null;
  diagnostics: Diagnostic[];
  /** Fixed at mount; remount (React `key`) to change it. */
  readOnly?: boolean;
  /** Move the cursor to this 1-based line and focus the editor; a new object jumps again. */
  jump?: { line: number } | null;
};

/// Find the line of a dotted model path such as `assumptions.cost.dist.sd` (best effort).
export function lineForPath(text: string, path: string): number | null {
  const keys = path.split(".").filter((k) => !/^\d+$/.test(k));
  const lines = text.split("\n");
  let from = 0;
  let found: number | null = null;
  for (const key of keys) {
    const re = new RegExp(`(^|[\\s{,])${key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*:`);
    const idx = lines.findIndex((l, i) => i >= from && re.test(l));
    if (idx < 0) break;
    found = idx;
    from = idx;
  }
  return found;
}

export function CodeEditor({ value, onChange, parseError, diagnostics, readOnly = false, jump }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const changeRef = useRef(onChange);
  changeRef.current = onChange;
  const diagRef = useRef({ parseError, diagnostics });
  diagRef.current = { parseError, diagnostics };

  useEffect(() => {
    if (!host.current) return;
    const lint = linter(
      (v) => {
        const doc = v.state.doc;
        const out: CmDiagnostic[] = [];
        const { parseError: pe, diagnostics: ds } = diagRef.current;
        const lineRange = (n: number) => {
          const l = doc.line(Math.min(Math.max(n, 1), doc.lines));
          return { from: l.from, to: l.to };
        };
        if (pe) out.push({ ...lineRange(pe.line ?? 1), severity: "error", message: pe.message.split("\n")[0] });
        for (const d of ds) {
          const line = lineForPath(doc.toString(), d.path);
          out.push({ ...lineRange((line ?? 0) + 1), severity: d.severity, message: `${d.code}: ${d.message}` });
        }
        return out;
      },
      { delay: 200 },
    );
    const v = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: value,
        extensions: [
          basicSetup,
          yaml(),
          lintGutter(),
          lint,
          EditorState.readOnly.of(readOnly),
          EditorView.updateListener.of((u) => u.docChanged && changeRef.current(u.state.doc.toString())),
          EditorView.theme({ "&": { height: "100%" }, ".cm-scroller": { fontFamily: "var(--mono)" } }),
        ],
      }),
    });
    view.current = v;
    return () => v.destroy();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // External text changes (sheet edits, templates, open file) replace the document.
  useEffect(() => {
    const v = view.current;
    if (v && v.state.doc.toString() !== value) {
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: value } });
    }
  }, [value]);

  // Re-lint when new diagnostics arrive from validation.
  useEffect(() => {
    if (view.current) forceLinting(view.current);
  }, [parseError, diagnostics]);

  useEffect(() => {
    const v = view.current;
    if (!v || !jump) return;
    const line = v.state.doc.line(Math.min(Math.max(jump.line, 1), v.state.doc.lines));
    v.dispatch({ selection: { anchor: line.from, head: line.to }, scrollIntoView: true });
    v.focus();
  }, [jump]);

  return <div ref={host} className="code-editor" />;
}
