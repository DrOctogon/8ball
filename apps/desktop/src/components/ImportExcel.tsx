import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, type Assumption, type ExcelCell, type ImportReport, type Model, type UncertainCell } from "../api";
import { describeDist } from "../dists";
import { fmt } from "../format";
import { DistEditor } from "./DistEditor";

type Imported = { yaml: string; model: Model; report: ImportReport };
/** An imported input cell, or a marked (uncertain) one. */
type InputRow = { cell: string; node: string; value?: number; mark?: UncertainCell };

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
/** "depends on refused cell Model!B8" groups as one reason, as `8ball import-excel` prints it. */
const groupReason = (r: string) => (r.startsWith("depends on refused cell") ? "depends on a refused cell" : r);
const sheetOf = (cell: string) => cell.slice(0, cell.lastIndexOf("!"));

/// File → Import Excel…: pick a workbook's output cells, import, read the report, mark uncertain
/// inputs (re-imported with their distributions and names, as `--uncertain` does), then load.
export function ImportExcel({ initialPath, onLoad, onClose }: { initialPath: string | null; onLoad: (yaml: string) => void; onClose: () => void }) {
  const [path, setPath] = useState(initialPath ?? "");
  const [cells, setCells] = useState<ExcelCell[] | null>(null);
  const [outputs, setOutputs] = useState<Set<string>>(new Set());
  const [iterate, setIterate] = useState(false);
  const [imported, setImported] = useState<Imported | null>(null);
  const [marks, setMarks] = useState<UncertainCell[]>([]);
  const [marking, setMarking] = useState<InputRow | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const returnFocus = useRef<string | null>(null);
  const dialog = useRef<HTMLDivElement>(null);
  // A workbook chosen in the native dialog opens straight to its cells: focus the dialog.
  useEffect(() => {
    if (!dialog.current?.contains(document.activeElement)) dialog.current?.focus();
  }, []);

  const readCells = async (p: string) => {
    setBusy(true);
    setError(null);
    try {
      const c = await api.excelCells(p);
      setCells(c);
      setOutputs(new Set(c.filter((x) => x.default_output).map((x) => x.cell)));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    if (initialPath) void readCells(initialPath);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const runImport = async (next: UncertainCell[]) => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.importExcel(path, [...outputs], next, iterate);
      const v = await api.validate(r.model);
      if (!v.model) throw { kind: "error", message: "the imported model did not parse" };
      setImported({ yaml: r.model, model: v.model, report: r.report });
      setMarks(next);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  // Return focus to the row's button after the distribution editor closes and the re-import ends
  // (the button is disabled while it runs).
  useEffect(() => {
    if (marking || busy || !returnFocus.current) return;
    document.querySelector<HTMLElement>(`.import-excel [data-cell="${CSS.escape(returnFocus.current)}"] button`)?.focus();
    returnFocus.current = null;
  }, [marking, busy]);

  const bySheet = useMemo(() => {
    const m = new Map<string, ExcelCell[]>();
    cells?.forEach((c) => m.set(sheetOf(c.cell), [...(m.get(sheetOf(c.cell)) ?? []), c]));
    return [...m];
  }, [cells]);

  const groups = useMemo(() => {
    const m = new Map<string, ImportReport["cells"]>();
    imported?.report.cells.forEach((c) => m.set(groupReason(c.reason), [...(m.get(groupReason(c.reason)) ?? []), c]));
    return [...m];
  }, [imported]);

  const inputs: InputRow[] = useMemo(() => {
    if (!imported) return [];
    return Object.entries(imported.report.names).flatMap(([cell, node]): InputRow[] => {
      const mark = marks.find((m) => m.cell === cell);
      const v = imported.model.inputs?.[node];
      if (mark) return [{ cell, node, mark }];
      return typeof v === "number" ? [{ cell, node, value: v }] : [];
    });
  }, [imported, marks]);

  const applyMark = (row: InputRow, a: Assumption, name: string) => {
    const mark: UncertainCell = { cell: row.cell, name, dist: a.dist!, ...(a.truncate ? { truncate: a.truncate } : {}) };
    returnFocus.current = row.cell;
    setMarking(null);
    void runImport([...marks.filter((m) => m.cell !== row.cell), mark]);
  };
  const unmark = (cell: string) => {
    returnFocus.current = cell;
    void runImport(marks.filter((m) => m.cell !== cell));
  };

  if (marking) {
    const v = marking.value ?? 0;
    const assumption: Assumption = marking.mark
      ? { dist: marking.mark.dist, truncate: marking.mark.truncate }
      : { dist: { type: "normal", mean: v, sd: v === 0 ? 1 : Math.abs(v) / 10 } };
    return (
      <DistEditor
        name={marking.mark?.name ?? marking.node}
        assumption={assumption}
        marking
        onClose={() => {
          returnFocus.current = marking.cell;
          setMarking(null);
        }}
        onApply={(a, name) => applyMark(marking, a, name)}
      />
    );
  }

  const s = imported?.report.summary;
  const workbook = path.split(/[\\/]/).pop() || "workbook";
  return (
    <div className="overlay">
      <div
        ref={dialog}
        tabIndex={-1}
        className="palette import-excel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="import-excel-title"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          }
        }}
      >
        <div className="import-head">
          <h2 id="import-excel-title">Import Excel{cells ? `: ${workbook}` : ""}</h2>
          {!cells && (
            <form
              className="row"
              onSubmit={(e) => {
                e.preventDefault();
                if (path.trim()) void readCells(path.trim());
              }}
            >
              <label className="field grow">
                <span>Workbook path (.xlsx, .xlsm, .xls, .ods)</span>
                <input className="path-input" value={path} onChange={(e) => setPath(e.target.value)} autoFocus spellCheck={false} required />
              </label>
              <button type="submit" disabled={busy}>Open workbook</button>
            </form>
          )}
        </div>
        <div className="import-body">
          {error && <p className="banner bad" role="alert">{error}</p>}
          {busy && !cells && <p className="muted">Reading the workbook…</p>}
          {cells && !imported && (
            <>
              <p className="muted">
                Choose the output cells: the import follows their precedents across sheets. Pre-selected: the formula cells on the first sheet that no other formula reads.
              </p>
              {bySheet.map(([sheet, list]) => (
                <fieldset key={sheet} className="sheet-cells">
                  <legend>{sheet}</legend>
                  {list.map((c) => (
                    <label key={c.cell} className="check">
                      <input
                        type="checkbox"
                        checked={outputs.has(c.cell)}
                        onChange={(e) => {
                          const next = new Set(outputs);
                          if (e.target.checked) next.add(c.cell);
                          else next.delete(c.cell);
                          setOutputs(next);
                        }}
                      />
                      <span className="cell-ref">{c.cell.slice(sheet.length + 1)}</span> <code title={c.formula}>{c.formula}</code>
                    </label>
                  ))}
                </fieldset>
              ))}
              {cells.length === 0 && <p className="muted">The workbook has no formula cells.</p>}
            </>
          )}
          {imported && s && (
            <>
              <p className="import-summary" role="status">
                {plural(s.formula_cells, "formula cell")}: {s.converted} converted, {s.approximated} approximated, {s.folded} folded, {s.presentation} presentation, {s.refused} refused, {s.not_imported} not imported
              </p>
              <p className="muted">
                Model: {plural(Object.keys(imported.model.inputs ?? {}).length, "input")}, {plural(Object.keys(imported.model.assumptions ?? {}).length, "assumption")},{" "}
                {plural(Object.keys(imported.model.formulas ?? {}).length, "formula")}, {plural(Object.keys(imported.model.outputs ?? {}).length, "output")}
              </p>
              {groups.length > 0 && (
                <section aria-labelledby="import-cells-title">
                  <h3 id="import-cells-title">Cells not converted exactly, by reason</h3>
                  {groups.map(([reason, list]) => (
                    <details key={reason} className="reason-group">
                      <summary>
                        {reason} ({plural(list.length, "cell")}, {list[0].status})
                      </summary>
                      <ul>
                        {list.map((c) => (
                          <li key={c.cell}>
                            <span className="cell-ref">{c.cell}</span> <code>{c.formula ?? "(constant)"}</code>
                            {c.reason !== reason && <span className="muted"> — {c.reason}</span>}
                          </li>
                        ))}
                      </ul>
                    </details>
                  ))}
                </section>
              )}
              <section aria-labelledby="import-inputs-title">
                <h3 id="import-inputs-title">Inputs</h3>
                <p className="muted">Make an input uncertain to simulate it. Its name keys its random numbers, so the same distribution under another name draws other values.</p>
                {inputs.length === 0 ? (
                  <p className="muted">No numeric inputs.</p>
                ) : (
                  <table className="forecasts import-inputs">
                    <thead>
                      <tr><th scope="col">Cell</th><th scope="col">Name</th><th scope="col">Value</th><th scope="col"><span className="sr-only">Action</span></th></tr>
                    </thead>
                    <tbody>
                      {inputs.map((r) => (
                        <tr key={r.cell} data-cell={r.cell}>
                          <td className="cell-ref">{r.cell}</td>
                          <td><code>{r.mark?.name ?? r.node}</code></td>
                          <td>{r.mark ? describeDist(r.mark.dist) : fmt(r.value!)}</td>
                          <td className="actions-cell">
                            <button className="small" disabled={busy} onClick={() => setMarking(r)} aria-label={`${r.mark ? "Edit uncertain" : "Make uncertain"} ${r.cell}`}>
                              {r.mark ? "Edit…" : "Make uncertain…"}
                            </button>
                            {r.mark && <button className="ghost small" disabled={busy} onClick={() => unmark(r.cell)} aria-label={`Make ${r.cell} certain again`}>Undo</button>}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </section>
            </>
          )}
        </div>
        <div className="actions">
          {imported ? (
            <button className="ghost" onClick={() => { setImported(null); setMarks([]); }}>Back to outputs</button>
          ) : cells && !initialPath ? (
            <button className="ghost" onClick={() => setCells(null)}>Other workbook</button>
          ) : null}
          <div className="spacer" />
          {cells && !imported && (
            <label className="check" title="Solve circular references (e.g. interest ↔ debt) by iteration, as Excel does with iterative calculation on">
              <input type="checkbox" checked={iterate} onChange={(e) => setIterate(e.target.checked)} /> Solve circular references
            </label>
          )}
          <button className="ghost" onClick={onClose}>Cancel</button>
          {imported ? (
            <button className="primary" onClick={() => onLoad(imported.yaml)} disabled={busy}>Load model</button>
          ) : (
            cells && <button className="primary" onClick={() => runImport([])} disabled={busy || outputs.size === 0}>Import</button>
          )}
        </div>
      </div>
    </div>
  );
}
