import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Model } from "../api";
import { Banner } from "./ui";
import { ErrorBanner } from "./ErrorBanner";

/** `prepare_data` result (crates/eightball-mcp `prepare_data`). */
type Prepared = {
  columns: string[];
  rows: (number | string | null)[][];
  total_rows: number;
  steps: { step: number; kind: string; rows_in: number; rows_out: number }[];
};

const KINDS = ["compute", "recode", "filter", "sort", "aggregate", "pivot_wider", "pivot_longer", "rename", "select", "drop_missing", "fill_missing"] as const;
type Kind = (typeof KINDS)[number];
/** A step as edited: raw text fields (lists comma-separated), turned into model syntax by `toStep`. */
type Draft = { kind: Kind; f: Record<string, string>; descending?: boolean };
type Step = Record<string, unknown>;

const PREVIEW_ROWS = 20;

const list = (s = "") => s.split(",").map((x) => x.trim()).filter(Boolean);
/** Numbers stay numbers (`2024`, `-1.5`); anything else is text. */
const val = (s: string): number | string => (/^-?\d+(\.\d+)?$/.test(s.trim()) ? Number(s) : s.trim());
const pairs = (s = "") => list(s).map((p) => p.split("=").map((x) => x.trim()) as [string, string]);

/** Model syntax (a `prepare:` item) from a draft. */
export function toStep(d: Draft): Step {
  const f = d.f;
  const opt = (k: string, v: unknown) => (f[k]?.trim() ? { [k]: v } : {});
  switch (d.kind) {
    case "compute":
      return { compute: { name: f.name ?? "", expr: f.expr ?? "" } };
    case "recode":
      return {
        recode: {
          column: f.column ?? "",
          ...opt("name", f.name?.trim()),
          ...(f.mode === "bins"
            ? { bins: list(f.bins).map(Number), labels: list(f.labels).map(val) }
            : { map: Object.fromEntries(pairs(f.map).map(([k, v]) => [k, val(v ?? "")])) }),
          ...opt("default", val(f.default ?? "")),
        },
      };
    case "filter":
      if (f.mode === "expr" || !f.mode) return { filter: { expr: f.expr ?? "" } };
      return { filter: { column: f.column ?? "", [f.mode]: f.mode === "equals" ? val(f.values ?? "") : list(f.values).map(val) } };
    case "sort":
      return { sort: { by: list(f.by), ...(d.descending ? { descending: true } : {}) } };
    case "aggregate":
      return {
        aggregate: {
          by: list(f.by),
          columns: Object.fromEntries(
            list(f.columns).map((c) => {
              const m = /^(.+?)=\s*(\w+)\((.+)\)$/.exec(c);
              return m ? [m[1].trim(), { column: m[3].trim(), how: m[2] }] : [c, { column: "", how: "" }];
            }),
          ),
        },
      };
    case "pivot_wider": {
      const id = list(f.id);
      return { pivot_wider: { id: id.length === 1 ? id[0] : id, names_from: f.names_from ?? "", values_from: f.values_from ?? "" } };
    }
    case "pivot_longer":
      return { pivot_longer: { id: list(f.id), ...opt("columns", list(f.columns)), names_to: f.names_to ?? "", values_to: f.values_to ?? "" } };
    case "rename":
      return { rename: Object.fromEntries(pairs(f.map)) };
    case "select":
      return { select: list(f.columns) };
    case "drop_missing":
      return { drop_missing: f.columns?.trim() ? { columns: list(f.columns) } : {} };
    case "fill_missing":
      return { fill_missing: { column: f.column ?? "", ...(f.mode && f.mode !== "value" ? { method: f.mode } : { value: val(f.value ?? "") }) } };
  }
}

/** A draft from model syntax. */
export function fromStep(s: Step): Draft {
  const kind = Object.keys(s)[0] as Kind;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const b = s[kind] as any;
  const join = (v: unknown) => [v ?? []].flat().map(String).join(", ");
  const kv = (o: Record<string, unknown> = {}) => Object.entries(o).map(([k, v]) => `${k}=${v}`).join(", ");
  switch (kind) {
    case "compute":
      return { kind, f: { name: b.name, expr: b.expr } };
    case "recode":
      return { kind, f: { column: b.column, name: b.name ?? "", mode: b.bins ? "bins" : "map", map: kv(b.map), bins: join(b.bins), labels: join(b.labels), default: b.default == null ? "" : String(b.default) } };
    case "filter": {
      const mode = b.expr != null ? "expr" : b.equals != null ? "equals" : b.in ? "in" : "not_in";
      return { kind, f: { mode, expr: b.expr ?? "", column: b.column ?? "", values: join(b.equals ?? b.in ?? b.not_in) } };
    }
    case "sort":
      return { kind, f: { by: join(b.by) }, descending: !!b.descending };
    case "aggregate":
      return { kind, f: { by: join(b.by), columns: Object.entries(b.columns ?? {}).map(([k, c]) => `${k}=${(c as { how: string }).how}(${(c as { column: string }).column})`).join(", ") } };
    case "pivot_wider":
      return { kind, f: { id: join(b.id), names_from: b.names_from, values_from: b.values_from } };
    case "pivot_longer":
      return { kind, f: { id: join(b.id), columns: join(b.columns), names_to: b.names_to, values_to: b.values_to } };
    case "rename":
      return { kind, f: { map: kv(b) } };
    case "select":
      return { kind, f: { columns: join(b) } };
    case "drop_missing":
      return { kind, f: { columns: join(b?.columns) } };
    case "fill_missing":
      return { kind, f: { column: b.column, mode: b.method ?? "value", value: b.value == null ? "" : String(b.value) } };
  }
}

const blank = (kind: Kind): Draft => ({ kind, f: kind === "recode" ? { mode: "map" } : kind === "filter" ? { mode: "equals" } : kind === "fill_missing" ? { mode: "value" } : {} });

/** One labelled text field of a step form. */
function Field({ n, label, value, onChange, hint, wide }: { n: number; label: string; value: string; onChange: (v: string) => void; hint?: string; wide?: boolean }) {
  return (
    <label className="field">
      <span>{label}</span>
      <input value={value} onChange={(e) => onChange(e.target.value)} placeholder={hint} aria-label={`Step ${n} ${label}`} style={{ width: wide ? 260 : 130 }} />
    </label>
  );
}

function Mode({ n, label, value, options, onChange }: { n: number; label: string; value: string; options: [string, string][]; onChange: (v: string) => void }) {
  return (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)} aria-label={`Step ${n} ${label}`}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
    </label>
  );
}

function StepForm({ n, d, set }: { n: number; d: Draft; set: (d: Draft) => void }) {
  const f = d.f;
  const field = (k: string, label: string, hint?: string, wide?: boolean) => (
    <Field n={n} label={label} value={f[k] ?? ""} hint={hint} wide={wide} onChange={(v) => set({ ...d, f: { ...f, [k]: v } })} />
  );
  const mode = (label: string, options: [string, string][]) => (
    <Mode n={n} label={label} value={f.mode ?? options[0][0]} options={options} onChange={(v) => set({ ...d, f: { ...f, mode: v } })} />
  );
  switch (d.kind) {
    case "compute":
      return <>{field("name", "New column")}{field("expr", "Formula", "(price - cost) / price", true)}</>;
    case "recode":
      return (
        <>
          {field("column", "Column")}
          {mode("Recode by", [["map", "values"], ["bins", "bins"]])}
          {f.mode === "bins" ? <>{field("bins", "Edges", "0, 10, 100")}{field("labels", "Labels", "low, high")}</> : field("map", "Values", "West=W, East=E", true)}
          {field("default", "Otherwise", "keep")}
          {field("name", "Write to", "same column")}
        </>
      );
    case "filter":
      return (
        <>
          {mode("Keep rows where", [["equals", "column equals"], ["in", "column is one of"], ["not_in", "column is not one of"], ["expr", "formula is true"]])}
          {f.mode === "expr" ? field("expr", "Formula", "units > 0", true) : <>{field("column", "Column")}{field("values", f.mode === "equals" ? "Value" : "Values", f.mode === "equals" ? "West" : "West, North")}</>}
        </>
      );
    case "sort":
      return (
        <>
          {field("by", "By columns", "region, units")}
          <label className="field inline">
            <input type="checkbox" checked={!!d.descending} onChange={(e) => set({ ...d, descending: e.target.checked })} aria-label={`Step ${n} descending`} />
            <span>Descending</span>
          </label>
        </>
      );
    case "aggregate":
      return <>{field("by", "Group by", "region, month")}{field("columns", "Columns", "total=sum(units), n=count(store)", true)}</>;
    case "pivot_wider":
      return <>{field("id", "Id columns")}{field("names_from", "Names from")}{field("values_from", "Values from")}</>;
    case "pivot_longer":
      return <>{field("id", "Id columns")}{field("columns", "Columns", "all others")}{field("names_to", "Names to")}{field("values_to", "Values to")}</>;
    case "rename":
      return field("map", "Renames", "old=new, units=qty", true);
    case "select":
      return field("columns", "Keep columns", "month, units", true);
    case "drop_missing":
      return field("columns", "Columns", "any column", true);
    case "fill_missing":
      return (
        <>
          {field("column", "Column")}
          {mode("Fill with", [["value", "a value"], ["previous", "previous value"], ["next", "next value"], ["mean", "column mean"]])}
          {(f.mode ?? "value") === "value" && field("value", "Value", "0")}
        </>
      );
  }
}

const cellText = (c: number | string | null) => (c == null ? "" : String(c));

/// Data preparation steps of a model data entry (or a file): add, reorder and remove steps with
/// a live preview of the first rows and rows in → out per step; writes `prepare:` to the model.
export function PrepareView({ model, text, path, onChange }: { model: Model | null; text: string; path: string | null; onChange: (m: Model) => void }) {
  const data = (model?.data ?? {}) as Record<string, { source: string; prepare?: Step[] }>;
  const entries = Object.keys(data);
  const [entry, setEntry] = useState(entries[0] ?? "");
  const [file, setFile] = useState("");
  const [sheet, setSheet] = useState("");
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [addKind, setAddKind] = useState<Kind>("filter");
  const [res, setRes] = useState<Prepared | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const useFile = entry === "";

  useEffect(() => {
    if (entry && !data[entry]) setEntry(entries[0] ?? "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [entries.join("\n")]);

  // Load the entry's saved steps when another entry is chosen.
  const saved = JSON.stringify(data[entry]?.prepare ?? []);
  useEffect(() => {
    setDrafts((data[entry]?.prepare ?? []).map(fromStep));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [entry]);

  const steps = useMemo(() => drafts.map(toStep), [drafts]);
  const args = useFile
    ? (file.trim() ? { file: file.trim(), ...(sheet.trim() ? { sheet: sheet.trim() } : {}), steps, rows: PREVIEW_ROWS } : null)
    : { model: text, base_dir: path ? path.replace(/[\\/][^\\/]*$/, "") : undefined, entry, steps, rows: PREVIEW_ROWS };
  const key = JSON.stringify(args);
  useEffect(() => {
    if (!args) {
      setRes(null);
      return;
    }
    let live = true;
    const t = setTimeout(() => {
      api.engineCall<Prepared>("prepare_data", args).then(
        (r) => {
          if (!live) return;
          setRes(r);
          setError(null);
        },
        (e) => {
          // Keep the last good preview while a step is half typed.
          if (live) setError(errorText(e));
        },
      );
    }, 250);
    return () => {
      live = false;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  const set = (i: number, d: Draft) => setDrafts(drafts.map((x, k) => (k === i ? d : x)));
  const move = (i: number, by: number) => {
    const next = [...drafts];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    setDrafts(next);
  };
  const apply = () => {
    if (!model) return;
    const m: Model = JSON.parse(JSON.stringify(model));
    const d = (m.data as Record<string, { prepare?: Step[] }>)[entry];
    if (steps.length) d.prepare = steps;
    else delete d.prepare;
    onChange(m);
    setNote(`Saved ${steps.length} step${steps.length === 1 ? "" : "s"} to data entry '${entry}'.`);
  };
  const changed = !useFile && JSON.stringify(steps) !== saved;
  const counts = res?.steps ?? [];

  return (
    <div className="output-view prepare" data-testid="prepare-view">
      <div className="certainty-bar">
        <label className="field inline compact">
          <span>Data</span>
          <select value={entry} onChange={(e) => { setEntry(e.target.value); setNote(null); }} aria-label="Data to prepare">
            {entries.map((n) => <option key={n} value={n}>{n} ({data[n].source})</option>)}
            <option value="">a file…</option>
          </select>
        </label>
        {useFile && (
          <>
            <label className="field inline compact"><span>File</span><input className="path-input" value={file} onChange={(e) => setFile(e.target.value)} placeholder="data file" aria-label="Data file to prepare" /></label>
            <label className="field inline compact"><span>Sheet</span><input value={sheet} onChange={(e) => setSheet(e.target.value)} placeholder="first" aria-label="Sheet or table" style={{ width: 80 }} /></label>
          </>
        )}
      </div>
      <p className="hint">
        Steps run in order every time the data is read (before <code>resample</code>); the file is never changed. Formulas use the column names. Same as a data entry's <code>prepare:</code> and <code>8ball data prepare</code>.
      </p>

      <section className="panel">
        <h3>Steps {res && <span className="muted">{counts[0]?.rows_in ?? res.total_rows} rows read</span>}</h3>
        {drafts.length === 0 && <p className="muted">No steps: the data is used as read.</p>}
        <ol className="prepare-steps">
          {drafts.map((d, i) => {
            const n = i + 1;
            const c = counts[i];
            return (
              <li key={i} className="prepare-step" aria-label={`Step ${n}: ${d.kind}`}>
                <div className="certainty-bar">
                  <strong>{n}. {d.kind.replace("_", " ")}</strong>
                  <span className="muted" data-testid={`step-${n}-rows`}>{c ? `${c.rows_in} → ${c.rows_out} rows` : ""}</span>
                  <span style={{ marginLeft: "auto" }} />
                  <button className="ghost small" onClick={() => move(i, -1)} disabled={i === 0} aria-label={`Move step ${n} up`}>↑</button>
                  <button className="ghost small" onClick={() => move(i, 1)} disabled={i === drafts.length - 1} aria-label={`Move step ${n} down`}>↓</button>
                  <button className="ghost small" onClick={() => setDrafts(drafts.filter((_, k) => k !== i))} aria-label={`Remove step ${n}`}>✕</button>
                </div>
                <div className="certainty-bar"><StepForm n={n} d={d} set={(x) => set(i, x)} /></div>
              </li>
            );
          })}
        </ol>
        <div className="certainty-bar">
          <label className="field inline compact">
            <span>Step</span>
            <select value={addKind} onChange={(e) => setAddKind(e.target.value as Kind)} aria-label="Step kind">
              {KINDS.map((k) => <option key={k} value={k}>{k.replace("_", " ")}</option>)}
            </select>
          </label>
          <button onClick={() => setDrafts([...drafts, blank(addKind)])}>Add step</button>
          {!useFile && <button className="primary" onClick={apply} disabled={!changed || !model}>Save steps to model</button>}
        </div>
      </section>

      {error && <ErrorBanner error={error} />}
      {note && <Banner role="status">{note}</Banner>}
      {res && (
        <section className="panel">
          <h3>Preview <span className="muted">first {res.rows.length} of {res.total_rows} rows</span></h3>
          <table className="sobol" aria-label="Prepared data preview">
            <thead><tr>{res.columns.map((c, k) => <th scope="col" key={k}>{c}</th>)}</tr></thead>
            <tbody>
              {res.rows.map((r, i) => <tr key={i}>{r.map((c, k) => <td key={k} className={typeof c === "number" ? "num" : ""}>{cellText(c)}</td>)}</tr>)}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}
