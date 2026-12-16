import { useState } from "react";
import type { Assumption, Model, Output } from "../api";
import { describeDist, describeProcess } from "../dists";
import { fmt } from "../format";

type Props = {
  model: Model;
  /** Latest run means per node, for the value column. */
  means: Record<string, number>;
  /** `note` describes a destructive edit so the app can offer Undo. */
  onChange: (m: Model, note?: string) => void;
  onEditAssumption: (name: string) => void;
  selectedOutput: string | null;
  onSelectOutput: (name: string) => void;
};

const NAME_RE = /^[A-Za-z_][A-Za-z0-9_]*$/;
const CELL_LIKE = /^[A-Za-z]{1,3}[0-9]+$/;

function nameProblem(name: string, model: Model): string | null {
  if (!NAME_RE.test(name)) return "Use letters, digits and _";
  if (CELL_LIKE.test(name)) return "Looks like a cell reference (try adding _)";
  const taken = ["inputs", "assumptions", "formulas", "decisions"].some((s) =>
    Object.keys((model[s] as Record<string, unknown>) ?? {}).some((k) => k.toLowerCase() === name.toLowerCase()),
  );
  return taken ? "Name already used" : null;
}

function clone(m: Model): Model {
  return JSON.parse(JSON.stringify(m));
}

/// Spreadsheet-like view of the model: one row per named node, editable in place.
export function ModelSheet({ model, means, onChange, onEditAssumption, selectedOutput, onSelectOutput }: Props) {
  const [adding, setAdding] = useState<null | "inputs" | "assumptions" | "formulas">(null);
  const [newName, setNewName] = useState("");
  const outputs = model.outputs ?? {};

  const update = (f: (m: Model) => void, note?: string) => {
    const m = clone(model);
    f(m);
    onChange(m, note);
  };

  const toggleOutput = (name: string) =>
    update((m) => {
      m.outputs = { ...(m.outputs ?? {}) };
      if (m.outputs[name]) delete m.outputs[name];
      else m.outputs[name] = {} as Output;
    });

  const remove = (section: "inputs" | "assumptions" | "formulas", name: string) =>
    update((m) => {
      const sec = m[section] as Record<string, unknown>;
      delete sec[name];
      if (m.outputs) delete m.outputs[name];
    }, `Deleted ${name}`);

  const add = () => {
    const name = newName.trim();
    if (!adding || nameProblem(name, model)) return;
    update((m) => {
      if (adding === "inputs") m.inputs = { ...(m.inputs ?? {}), [name]: 0 };
      if (adding === "formulas") m.formulas = { ...(m.formulas ?? {}), [name]: "0" };
      if (adding === "assumptions")
        m.assumptions = { ...(m.assumptions ?? {}), [name]: { dist: { type: "normal", mean: 0, sd: 1 } } as Assumption };
    });
    if (adding === "assumptions") setTimeout(() => onEditAssumption(name), 0);
    setAdding(null);
    setNewName("");
  };

  const OutputToggle = ({ name }: { name: string }) => (
    <button
      className={`out-toggle ${outputs[name] ? "on" : ""}`}
      title={outputs[name] ? "Tracked as a forecast — click to stop tracking" : "Track as a forecast"}
      onClick={(e) => {
        e.stopPropagation();
        toggleOutput(name);
      }}
    >
      ◆
    </button>
  );

  const Value = ({ name }: { name: string }) => <td className="num">{name in means ? fmt(means[name]) : ""}</td>;

  const AddRow = ({ section, label }: { section: "inputs" | "assumptions" | "formulas"; label: string }) =>
    adding === section ? (
      <tr className="add-row">
        <td colSpan={5}>
          <input
            autoFocus
            aria-label={`New ${label} name`}
            value={newName}
            placeholder="name"
            onChange={(e) => setNewName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") add();
              if (e.key === "Escape") setAdding(null);
            }}
          />
          <span className="hint">{newName && nameProblem(newName.trim(), model)}</span>
        </td>
      </tr>
    ) : (
      <tr className="add-row">
        <td colSpan={5}>
          <button className="link" onClick={() => setAdding(section)}>+ {label}</button>
        </td>
      </tr>
    );

  return (
    <div className="sheet">
      <table>
        <colgroup>
          <col style={{ width: 28 }} />
          <col style={{ width: "26%" }} />
          <col />
          <col style={{ width: 110 }} />
          <col style={{ width: 28 }} />
        </colgroup>
        <tbody>
          <tr className="section"><th colSpan={5}>Inputs</th></tr>
          {Object.entries(model.inputs ?? {}).map(([name, v]) => (
            <tr key={name} data-node={`inputs.${name}`} tabIndex={-1}>
              <td><span className="dot input" /></td>
              <td className="name" title={name}>{name}</td>
              <td>
                {typeof v === "number" ? (
                  <input
                    className="cell"
                    aria-label={`Input ${name}`}
                    defaultValue={String(v)}
                    key={String(v)}
                    inputMode="decimal"
                    onBlur={(e) => {
                      const n = Number(e.target.value);
                      if (!Number.isNaN(n) && n !== v) update((m) => (m.inputs![name] = n));
                    }}
                    onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
                  />
                ) : (
                  <span className="muted">{JSON.stringify(v)}</span>
                )}
              </td>
              <Value name={name} />
              <td><button className="del" onClick={() => remove("inputs", name)} title="Delete" aria-label={`Delete ${name}`}>×</button></td>
            </tr>
          ))}
          <AddRow section="inputs" label="Input" />

          <tr className="section"><th colSpan={5}>Assumptions</th></tr>
          {Object.entries(model.assumptions ?? {}).map(([name, a]) => (
            <tr key={name} data-node={`assumptions.${name}`} tabIndex={-1} className={a.process ? "" : "clickable"} onClick={() => !a.process && onEditAssumption(name)} title={a.process ? "Edit processes in the YAML tab" : "Edit distribution"}>
              <td><span className="dot assumption" /></td>
              <td className="name" title={a.label ? `${name} — ${a.label}` : name}>
                {name}
                {a.label && <div className="sub">{a.label}</div>}
              </td>
              <td className="dist">
                {a.process ? (
                  describeProcess(a.process)
                ) : (
                  // The row's click handler opens the editor; this button makes it reachable by keyboard.
                  <button className="dist-edit">
                    <span className="sr-only">Edit distribution of {name}: </span>
                    {describeDist(a.dist)}
                  </button>
                )}
                {a.truncate && <span className="tag">truncated</span>}
                {(a.per_period || a.process) && <span className="tag">per period</span>}
              </td>
              <Value name={name} />
              <td><button className="del" onClick={(e) => { e.stopPropagation(); remove("assumptions", name); }} title="Delete" aria-label={`Delete ${name}`}>×</button></td>
            </tr>
          ))}
          <AddRow section="assumptions" label="Assumption" />

          <tr className="section"><th colSpan={5}>Formulas</th></tr>
          {Object.entries(model.formulas ?? {}).map(([name, src]) => (
            <tr key={name} data-node={`formulas.${name}`} tabIndex={-1} className={selectedOutput === name ? "selected" : ""} onClick={() => outputs[name] && onSelectOutput(name)}>
              <td><OutputToggle name={name} /></td>
              <td className="name" title={name}>{name}</td>
              <td>
                <input
                  className="cell formula"
                  aria-label={`Formula ${name}`}
                  title={src}
                  defaultValue={src}
                  key={src}
                  spellCheck={false}
                  onBlur={(e) => e.target.value !== src && update((m) => (m.formulas![name] = e.target.value))}
                  onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
                />
              </td>
              <Value name={name} />
              <td><button className="del" onClick={(e) => { e.stopPropagation(); remove("formulas", name); }} title="Delete" aria-label={`Delete ${name}`}>×</button></td>
            </tr>
          ))}
          <AddRow section="formulas" label="Formula" />

          {Object.keys(model.decisions ?? {}).length > 0 && (
            <>
              <tr className="section"><th colSpan={5}>Decisions</th></tr>
              {Object.entries(model.decisions ?? {}).map(([name, d]) => (
                <tr key={name} data-node={`decisions.${name}`} tabIndex={-1}>
                  <td><span className="dot decision" /></td>
                  <td className="name" title={name}>{name}</td>
                  <td className="muted">{d.type} {"min" in d ? `${d.min} … ${d.max}` : ""}</td>
                  <td />
                  <td />
                </tr>
              ))}
            </>
          )}
        </tbody>
      </table>
    </div>
  );
}
