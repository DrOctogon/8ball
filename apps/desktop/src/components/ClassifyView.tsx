import { useMemo, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { api, errorText, isTauri } from "../api";
import { fmt, formatterFor, pct } from "../format";
import { Banner } from "./ui";
import { ErrorBanner } from "./ErrorBanner";

/** `classify_items` row (crates/eightball-forecast/src/classify.rs `ItemClass`); `cv` is null when infinite. */
type ItemClass = {
  id: string; periods: number; total: number; share: number; cumulative_share: number;
  abc: "A" | "B" | "C"; mean: number; cv: number | null; xyz: "X" | "Y" | "Z";
  demand?: { class: string; adi: number; cv2: number; zero_share: number };
};
type SortKey = "id" | "abc" | "xyz" | "total" | "share" | "cumulative_share" | "mean" | "cv" | "demand";

const COLUMNS: [SortKey, string, boolean][] = [
  ["id", "Item", false],
  ["abc", "ABC", false],
  ["xyz", "XYZ", false],
  ["total", "Total", true],
  ["share", "Share", true],
  ["cumulative_share", "Cumulative", true],
  ["mean", "Mean", true],
  ["cv", "CV", true],
  ["demand", "Demand", false],
];
// Tool defaults (the CLI's --a/--b/--x/--y).
const CUTOFFS = { a: 0.8, b: 0.95, x: 0.5, y: 1.0 };

const sortValue = (r: ItemClass, k: SortKey): string | number =>
  k === "demand" ? r.demand?.class ?? "" : k === "cv" ? r.cv ?? Infinity : r[k];

/** The same CSV as `8ball classify --out`, including its refusal of formula-like ids. */
function classesCsv(rows: ItemClass[]): string {
  let csv = "id,abc,xyz,total,share,cumulative_share,mean,cv,demand_class\n";
  for (const r of rows) {
    if (/^[=+\-@]/.test(r.id)) throw new Error(`item id "${r.id}" looks like a spreadsheet formula; not exported`);
    const id = /[,"\n]/.test(r.id) ? `"${r.id.replace(/"/g, '""')}"` : r.id;
    // shortcut: JS number text equals Rust's `{}` except below 1e-6 (exponent); fine for shares/totals.
    csv += `${id},${r.abc},${r.xyz},${r.total},${r.share},${r.cumulative_share},${r.mean},${r.cv ?? "inf"},${r.demand?.class ?? ""}\n`;
  }
  return csv;
}

/// ABC/XYZ classification of items in a long-format file: the 3×3 matrix with counts and the
/// per-item table, exportable as CSV.
export function ClassifyView() {
  const [file, setFile] = useState("");
  const [sheet, setSheet] = useState("");
  const [id, setId] = useState("");
  const [value, setValue] = useState("");
  const [time, setTime] = useState("");
  const [cut, setCut] = useState(CUTOFFS);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [rows, setRows] = useState<ItemClass[] | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: "total", desc: true });
  const [exportPath, setExportPath] = useState("");
  const [note, setNote] = useState<string | null>(null);

  const choose = async () => {
    const p = await open({ multiple: false, filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "ods", "json", "parquet", "sqlite", "sqlite3", "db"] }] });
    if (typeof p === "string") setFile(p);
  };

  const run = async () => {
    setBusy(true);
    setError(null);
    setNote(null);
    try {
      setRows(await api.engineCall<ItemClass[]>("classify_items", {
        file, id, ...cut,
        ...(sheet ? { sheet } : {}),
        ...(value ? { value } : {}),
        ...(time ? { time } : {}),
      }));
    } catch (e) {
      setRows(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const exportCsv = async () => {
    if (!rows) return;
    setError(null);
    try {
      const csv = classesCsv(rows);
      const p = isTauri ? await save({ defaultPath: "classes.csv", filters: [{ name: "CSV", extensions: ["csv"] }] }) : exportPath.trim();
      if (!p) return;
      await api.writeText(p, csv);
      setNote(`Exported ${rows.length} items → ${p}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : errorText(e));
    }
  };

  const matrix = useMemo(() => {
    const m: Record<string, number> = {};
    for (const r of rows ?? []) m[r.abc + r.xyz] = (m[r.abc + r.xyz] ?? 0) + 1;
    return m;
  }, [rows]);

  const sorted = useMemo(() => {
    if (!rows) return [];
    const dir = sort.desc ? -1 : 1;
    return [...rows].sort((p, q) => {
      const a = sortValue(p, sort.key), b = sortValue(q, sort.key);
      return dir * (typeof a === "number" && typeof b === "number" ? a - b : String(a).localeCompare(String(b)));
    });
  }, [rows, sort]);
  const fTotal = formatterFor((rows ?? []).map((r) => r.total));
  const fMean = formatterFor((rows ?? []).map((r) => r.mean));

  const cutField = (k: keyof typeof CUTOFFS, label: string) => (
    <label className="field inline compact">
      <span>{label}</span>
      <input type="number" step="0.05" min={0} value={cut[k]} onChange={(e) => setCut({ ...cut, [k]: Number(e.target.value) })} aria-label={`Cut-off ${k}`} style={{ width: 60 }} />
    </label>
  );

  return (
    <div className="output-view classify" data-testid="classify-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>File</span>
          <input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="long-format data file" aria-label="Classification data file" />
        </label>
        {isTauri && <button onClick={choose}>Browse…</button>}
        <label className="field inline compact"><span>Sheet</span><input value={sheet} onChange={(e) => setSheet(e.target.value)} placeholder="first" aria-label="Sheet or table" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Item column</span><input value={id} onChange={(e) => setId(e.target.value)} aria-label="Item ID column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Value</span><input value={value} onChange={(e) => setValue(e.target.value)} placeholder="auto" aria-label="Value column" style={{ width: 80 }} /></label>
        <label className="field inline compact"><span>Period</span><input value={time} onChange={(e) => setTime(e.target.value)} placeholder="auto" aria-label="Period column" style={{ width: 80 }} /></label>
      </div>
      <div className="certainty-bar">
        {cutField("a", "A below")}
        {cutField("b", "B below")}
        {cutField("x", "X CV ≤")}
        {cutField("y", "Y CV ≤")}
        <button className="primary" onClick={run} disabled={busy || !file || !id}>{busy ? "Classifying…" : "Classify"}</button>
      </div>
      <p className="hint">
        ABC by cumulative share of the summed value (A while the share before the item is below A, B below B); XYZ by the coefficient of variation per period. Same as <code>8ball classify</code>.
      </p>
      {error && <ErrorBanner error={error} />}
      {!rows && !error && (
        <div className="chart-empty small">
          Sort items by how much they matter (ABC) and how steady their demand is (XYZ). Enter a file with one row per item and period, name the item column, then press Classify.
        </div>
      )}
      {rows && (
        <>
          <section className="panel">
            <h3>ABC/XYZ matrix <span className="muted">{rows.length} items</span></h3>
            <table className="sobol abc-matrix" aria-label="ABC/XYZ matrix">
              <thead><tr><th scope="col">Class</th>{["X", "Y", "Z"].map((x) => <th scope="col" key={x} className="num">{x}</th>)}<th scope="col" className="num">Total</th></tr></thead>
              <tbody>
                {["A", "B", "C"].map((a) => (
                  <tr key={a}>
                    <th scope="row">{a}</th>
                    {["X", "Y", "Z"].map((x) => <td key={x} className="num" data-cell={a + x}>{matrix[a + x] ?? 0}</td>)}
                    <td className="num">{["X", "Y", "Z"].reduce((s, x) => s + (matrix[a + x] ?? 0), 0)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
          <section className="panel">
            <h3>
              Items
              <span className="certainty-bar" style={{ marginLeft: "auto" }}>
                {!isTauri && <input className="path-input" value={exportPath} onChange={(e) => setExportPath(e.target.value)} placeholder="/path/to/classes.csv" aria-label="Export path" />}
                <button className="ghost small" onClick={exportCsv} disabled={!isTauri && !exportPath.trim()}>Export CSV…</button>
              </span>
            </h3>
            <table className="sobol" aria-label="Item classes">
              <thead>
                <tr>
                  {COLUMNS.map(([k, label, num]) => (
                    <th key={k} className={num ? "num" : ""} aria-sort={sort.key === k ? (sort.desc ? "descending" : "ascending") : "none"}>
                      <button className="ghost small" onClick={() => setSort({ key: k, desc: sort.key === k ? !sort.desc : num })}>
                        {label}{sort.key === k ? (sort.desc ? " ▼" : " ▲") : ""}
                      </button>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {sorted.map((r) => (
                  <tr key={r.id}>
                    <td>{r.id}</td>
                    <td>{r.abc}</td>
                    <td>{r.xyz}</td>
                    <td className="num">{fTotal.value(r.total)}</td>
                    <td className="num">{pct(r.share)}</td>
                    <td className="num">{pct(r.cumulative_share)}</td>
                    <td className="num">{fMean.value(r.mean)}</td>
                    <td className="num">{r.cv == null ? "∞" : fmt(r.cv, { digits: 3 })}</td>
                    <td>{r.demand?.class ?? ""}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
          {note && <Banner role="status"><pre>{note}</pre></Banner>}
        </>
      )}
    </div>
  );
}
