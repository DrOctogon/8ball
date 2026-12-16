import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Assumption, type Dist, type DistPreview } from "../api";
import { DISTS, defaultDist, specFor } from "../dists";
import { fmt } from "../format";
import { Chart, themeColors } from "./Chart";
import { useDialog } from "./Modal";

type Props = {
  name: string;
  assumption: Assumption;
  /** Marking an imported input uncertain: the name is editable (it keys the sampling stream); no label or per-period draw. */
  marking?: boolean;
  onApply: (a: Assumption, name: string) => void;
  onClose: () => void;
};

const GROUPS = ["Basic", "Continuous", "Discrete", "Data & mixtures"] as const;

/// A number when the text is numeric, else the text (a formula over other names).
const numeric = (raw: string): number | string => {
  const n = Number(raw);
  return raw.trim() !== "" && !Number.isNaN(n) ? n : raw;
};
const hasFormulaIn = (d: Dist) => Object.entries(d).some(([k, v]) => k !== "type" && typeof v === "string");
type Component = { weight: number | string; dist: Dist };

/// Kernel density: inline values or a data entry, and the bandwidth rule or width.
function KdeFields({ dist, onChange }: { dist: Dist; onChange: (d: Dist) => void }) {
  const [text, setText] = useState(Array.isArray(dist.values) ? (dist.values as number[]).join(", ") : "");
  const parse = (t: string) => t.split(/[\s,;]+/).filter(Boolean).map(Number);
  const set = (patch: Record<string, unknown>) => {
    const next: Dist = { ...dist, ...patch };
    for (const [k, v] of Object.entries(patch)) if (v === undefined) delete next[k];
    onChange(next);
  };
  const bw = dist.bandwidth ?? "scott";
  const rule = typeof bw === "number" ? "width" : String(bw);
  const fromData = typeof dist.data === "string";
  return (
    <>
      <label className="field wide">
        <span>Values</span>
        <textarea rows={3} value={text} disabled={fromData} placeholder="12.1, 9.8, 14.3, …" spellCheck={false}
          onChange={(e) => { setText(e.target.value); set({ values: parse(e.target.value), data: undefined }); }} />
      </label>
      <label className="field">
        <span>Or data entry</span>
        <input value={String(dist.data ?? "")} placeholder="none" spellCheck={false} title="Name of a data entry; its value column is read when the model runs"
          onChange={(e) => set(e.target.value.trim() ? { data: e.target.value.trim(), values: undefined } : { data: undefined, values: parse(text) })} />
      </label>
      <label className="field">
        <span>Bandwidth</span>
        <select value={rule} onChange={(e) => set({ bandwidth: e.target.value === "width" ? 1 : e.target.value })}>
          <option value="scott">Scott</option>
          <option value="silverman">Silverman</option>
          <option value="width">Fixed width</option>
        </select>
      </label>
      {rule === "width" && (
        <label className="field">
          <span>Kernel std. dev.</span>
          <input value={String(bw)} inputMode="decimal" onChange={(e) => set({ bandwidth: numeric(e.target.value) })} />
        </label>
      )}
    </>
  );
}

/// Mixture: weighted components, each a gallery distribution with its own parameters.
function MixtureFields({ dist, onChange }: { dist: Dist; onChange: (d: Dist) => void }) {
  const comps = (dist.components as Component[] | undefined) ?? [];
  const setComps = (next: Component[]) => onChange({ ...dist, components: next });
  const update = (i: number, c: Component) => setComps(comps.map((x, j) => (j === i ? c : x)));
  return (
    <div className="mixture wide">
      {comps.map((c, i) => (
        <fieldset key={i} className="component">
          <legend>Component {i + 1}</legend>
          <label className="field">
            <span>Weight</span>
            <input value={String(c.weight)} inputMode="decimal" onChange={(e) => update(i, { ...c, weight: numeric(e.target.value) })} />
          </label>
          <label className="field">
            <span>Distribution</span>
            <select value={c.dist.type} onChange={(e) => update(i, { ...c, dist: defaultDist(e.target.value) })}>
              {DISTS.filter((d) => d.params.length).map((d) => <option key={d.type} value={d.type}>{d.label}</option>)}
            </select>
          </label>
          {specFor(c.dist.type)?.params.map((ps) => (
            <label key={ps.key} className="field">
              <span>{ps.label}</span>
              <input value={String(c.dist[ps.key] ?? "")} inputMode="decimal" title="A number, or a formula using other names"
                onChange={(e) => update(i, { ...c, dist: { ...c.dist, [ps.key]: numeric(e.target.value) } })} />
            </label>
          ))}
          <button className="ghost" disabled={comps.length <= 1} onClick={() => setComps(comps.filter((_, j) => j !== i))}>Remove</button>
        </fieldset>
      ))}
      <button onClick={() => setComps([...comps, { weight: 1, dist: defaultDist("normal") }])}>Add component</button>
    </div>
  );
}

/// Distribution gallery: pick a type, set parameters, see the shape update live.
export function DistEditor({ name, assumption, marking, onApply, onClose }: Props) {
  const [newName, setNewName] = useState(name);
  const [dist, setDist] = useState<Dist>(assumption.dist ?? defaultDist("normal"));
  const [label, setLabel] = useState(assumption.label ?? "");
  const [tmin, setTmin] = useState<string>(assumption.truncate?.min?.toString() ?? "");
  const [tmax, setTmax] = useState<string>(assumption.truncate?.max?.toString() ?? "");
  const [perPeriod, setPerPeriod] = useState(!!assumption.per_period);
  const [preview, setPreview] = useState<DistPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const spec = specFor(dist.type);
  const trap = useDialog(onClose);
  // Parameters given as formulas (and kernel densities over a data entry) can't be previewed
  // before a run, but are still valid.
  const hasFormula =
    dist.type === "mixture"
      ? ((dist.components as Component[] | undefined) ?? []).some((c) => hasFormulaIn(c.dist))
      : dist.type !== "kde" && hasFormulaIn(dist);
  const fromData = dist.type === "kde" && typeof dist.data === "string";

  // A truncation bound that is not a number would be dropped silently: mark it and hold Apply.
  const badBound = (t: string) => t.trim() !== "" && !Number.isFinite(Number(t));
  const badTruncate = badBound(tmin) || badBound(tmax);
  const truncate = useMemo(() => {
    const min = tmin.trim() === "" ? null : Number(tmin);
    const max = tmax.trim() === "" ? null : Number(tmax);
    return min == null && max == null ? undefined : { min, max };
  }, [tmin, tmax]);

  useEffect(() => {
    const t = setTimeout(() => {
      api.preview(dist, truncate).then(
        (p) => {
          setPreview(p);
          setError(null);
        },
        (e) => {
          setPreview(null);
          setError(errorText(e));
        },
      );
    }, 120);
    return () => clearTimeout(t);
  }, [dist, truncate]);

  const c = themeColors();
  const option = useMemo(
    () =>
      preview && {
        animation: false,
        grid: { left: 8, right: 8, top: 8, bottom: 24, containLabel: true },
        xAxis: { type: "value", scale: true, axisLabel: { color: c.muted, formatter: (v: number) => fmt(v) }, splitLine: { show: false } },
        yAxis: { type: "value", show: false },
        tooltip: { trigger: "axis", valueFormatter: (v: number) => fmt(v, { digits: 4 }) },
        series: [
          preview.discrete
            ? { type: "bar", data: preview.points, itemStyle: { color: c.assumption }, barMaxWidth: 14 }
            : { type: "line", data: preview.points, showSymbol: false, smooth: true, lineStyle: { color: c.assumption, width: 2 }, areaStyle: { color: c.assumption, opacity: 0.18 } },
        ],
      },
    [preview, c.assumption, c.muted],
  );

  // Switching type keeps the current scale: new parameters are seeded from the current
  // distribution's mean, spread and range (as Crystal Ball does) instead of generic defaults.
  const choose = (type: string) => {
    if (type === dist.type) return;
    const next = defaultDist(type);
    const spec = specFor(type);
    if (preview && spec) {
      const lo = preview.points[0]?.[0] ?? preview.p5;
      const hi = preview.points[preview.points.length - 1]?.[0] ?? preview.p95;
      const seed: Record<string, number> = {
        mean: preview.mean, midpoint: preview.mean, mode: preview.p50, sd: preview.sd,
        scale: preview.sd, min: lo, max: hi, location: lo > 0 ? lo : 0,
      };
      for (const ps of spec.params) {
        const v = seed[ps.key];
        if (v == null || !Number.isFinite(v)) continue;
        if (type === "uniform_discrete" || ps.integer) next[ps.key] = Math.round(v);
        else next[ps.key] = Number(v.toPrecision(4));
      }
      // Shapes that need positivity keep their defaults when the data are not positive.
      if (["lognormal", "pareto"].includes(type) && !(preview.mean > 0)) Object.assign(next, defaultDist(type));
    }
    setDist(next);
  };
  const setParam = (key: string, raw: string) => setDist({ ...dist, [key]: numeric(raw) });

  const apply = () => {
    const a: Assumption = { ...assumption, dist, truncate, per_period: perPeriod || undefined };
    if (label.trim()) a.label = label.trim();
    else delete a.label;
    if (!truncate) delete a.truncate;
    if (!perPeriod) delete a.per_period;
    onApply(a, newName.trim());
  };

  return (
    <div className="drawer" {...trap} role="dialog" aria-modal="true" aria-label={marking ? `Make ${name} uncertain` : `Define assumption ${name}`}>
      <header className="drawer-head">
        <div>
          <div className="eyebrow">{marking ? "Make uncertain" : "Define assumption"}</div>
          {marking ? (
            <label className="field">
              <span>Assumption name</span>
              <input autoFocus value={newName} onChange={(e) => setNewName(e.target.value)} spellCheck={false} />
            </label>
          ) : (
            <h2>{name}</h2>
          )}
        </div>
        <button className="ghost" onClick={onClose} aria-label="Close">✕</button>
      </header>
      <div className="drawer-body">
        <div className="gallery">
          {GROUPS.map((g) => (
            <section key={g}>
              <div className="eyebrow">{g}</div>
              <div className="gallery-grid">
                {DISTS.filter((d) => d.group === g).map((d) => (
                  <button key={d.type} className={`chip ${d.type === dist.type ? "active" : ""}`} onClick={() => choose(d.type)} title={d.blurb}>
                    {d.label}
                  </button>
                ))}
              </div>
            </section>
          ))}
        </div>
        <div className="dist-detail">
          <p className="muted">{spec?.blurb ?? `Custom definition (${dist.type}); edit it in YAML.`}</p>
          {!marking && (
            <label className="field">
              <span>Label</span>
              <input value={label} onChange={(e) => setLabel(e.target.value)} placeholder={name} />
            </label>
          )}
          <div className="param-grid">
            {spec?.params.map((ps) => (
              <label key={ps.key} className="field">
                <span>{ps.label}</span>
                <input
                  value={String(dist[ps.key] ?? "")}
                  onChange={(e) => setParam(ps.key, e.target.value)}
                  inputMode="decimal"
                  title="A number, or a formula using other names"
                />
              </label>
            ))}
            {dist.type === "kde" && <KdeFields key={dist.type} dist={dist} onChange={setDist} />}
            {dist.type === "mixture" && <MixtureFields dist={dist} onChange={setDist} />}
            <label className="field">
              <span>Truncate min</span>
              <input value={tmin} onChange={(e) => setTmin(e.target.value)} placeholder="none" inputMode="decimal" aria-invalid={badBound(tmin) || undefined} />
            </label>
            <label className="field">
              <span>Truncate max</span>
              <input value={tmax} onChange={(e) => setTmax(e.target.value)} placeholder="none" inputMode="decimal" aria-invalid={badBound(tmax) || undefined} />
            </label>
            {badTruncate && <div className="cell-error wide" role="alert">A truncation bound must be a number (or empty for none).</div>}
          </div>
          {!marking && (
            <label className="check">
              <input type="checkbox" checked={perPeriod} onChange={(e) => setPerPeriod(e.target.checked)} />
              Draw again every period (timeline models)
            </label>
          )}
          <div className="preview">
            {option ? (
              <Chart option={option} height={180} />
            ) : (
              <div className="preview-empty">{fromData ? "Preview needs listed values; the data entry is read during the run." : hasFormula ? "Preview needs numeric parameters; formula parameters are evaluated during the run." : (error ?? "…")}</div>
            )}
            {preview && (
              <dl className="mini-stats">
                <div><dt>Mean</dt><dd>{fmt(preview.mean)}</dd></div>
                <div><dt>Std. dev.</dt><dd>{fmt(preview.sd)}</dd></div>
                <div><dt>P5</dt><dd>{fmt(preview.p5)}</dd></div>
                <div><dt>Median</dt><dd>{fmt(preview.p50)}</dd></div>
                <div><dt>P95</dt><dd>{fmt(preview.p95)}</dd></div>
              </dl>
            )}
          </div>
        </div>
      </div>
      <footer className="drawer-foot">
        <button className="ghost" onClick={onClose}>Cancel</button>
        <button className="primary" onClick={apply} disabled={badTruncate || (!!error && !hasFormula && !fromData) || (marking && !/^[A-Za-z_][A-Za-z0-9_]*$/.test(newName.trim()))}>Apply</button>
      </footer>
    </div>
  );
}
