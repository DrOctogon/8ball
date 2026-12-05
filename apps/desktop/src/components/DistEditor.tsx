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

const GROUPS = ["Basic", "Continuous", "Discrete"] as const;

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
  // Parameters given as formulas can't be previewed before a run, but are still valid.
  const hasFormula = Object.entries(dist).some(([k, v]) => k !== "type" && typeof v === "string");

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
  const setParam = (key: string, raw: string) => {
    const n = Number(raw);
    setDist({ ...dist, [key]: raw.trim() !== "" && !Number.isNaN(n) ? n : raw });
  };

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
            <label className="field">
              <span>Truncate min</span>
              <input value={tmin} onChange={(e) => setTmin(e.target.value)} placeholder="none" inputMode="decimal" />
            </label>
            <label className="field">
              <span>Truncate max</span>
              <input value={tmax} onChange={(e) => setTmax(e.target.value)} placeholder="none" inputMode="decimal" />
            </label>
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
              <div className="preview-empty">{hasFormula ? "Preview needs numeric parameters; formula parameters are evaluated during the run." : (error ?? "…")}</div>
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
        <button className="primary" onClick={apply} disabled={(!!error && !hasFormula) || (marking && !/^[A-Za-z_][A-Za-z0-9_]*$/.test(newName.trim()))}>Apply</button>
      </footer>
    </div>
  );
}
