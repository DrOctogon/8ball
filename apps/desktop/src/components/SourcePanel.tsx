import type { Assumption, Model } from "../api";
import { useDialog } from "./Modal";

type Props = {
  name: string;
  assumption: Assumption;
  model: Model;
  /** Show the view where this source is defined. */
  onOpenView: () => void;
  /** Swap the source for a distribution (opens the distribution editor; nothing changes until Apply). */
  onReplace: () => void;
  onClose: () => void;
};

const AGGREGATES: Record<string, string> = {
  sum: "the sum over the forecast horizon",
  mean: "the average per period",
  last: "the last period",
};

/// An assumption whose values come from a forecast or an estimate: shows that source. It is never
/// opened as a distribution, which would replace the source with an invented Normal on Apply.
export function SourcePanel({ name, assumption, model, onOpenView, onReplace, onClose }: Props) {
  const trap = useDialog(onClose);
  const fc = assumption.from_forecast;
  const est = assumption.from_estimate;
  const spec = fc ? (model.forecasts as Record<string, { series: string; horizon: number }> | undefined)?.[fc.forecast] : undefined;
  const estSpec = est ? (model.estimates as Record<string, { kind: string; data: string }> | undefined)?.[est.estimate] : undefined;
  return (
    <div className="drawer source-panel" {...trap} role="dialog" aria-modal="true" aria-label={`Source of ${name}`}>
      <header className="drawer-head">
        <div>
          <div className="eyebrow">{fc ? "Forecast-backed assumption" : "Estimate-backed assumption"}</div>
          <h2>{name}</h2>
        </div>
        <button className="ghost" onClick={onClose} aria-label="Close">✕</button>
      </header>
      <div className="drawer-body">
        <dl className="source-facts">
          {fc && (
            <>
              <div><dt>Forecast</dt><dd>{fc.forecast}</dd></div>
              <div><dt>Series</dt><dd>{spec?.series ?? "not found in this model"}</dd></div>
              <div><dt>Horizon</dt><dd>{spec ? `${spec.horizon} periods` : "—"}</dd></div>
              <div><dt>Aggregate</dt><dd>{fc.aggregate === "period" ? `period ${fc.period ?? "?"}` : AGGREGATES[fc.aggregate ?? "sum"] ?? fc.aggregate}</dd></div>
            </>
          )}
          {est && (
            <>
              <div><dt>Estimate</dt><dd>{est.estimate}{estSpec ? ` (${estSpec.kind} on ${estSpec.data})` : ""}</dd></div>
              <div><dt>Parameter</dt><dd>{est.parameter}</dd></div>
              <div><dt>Drawn as</dt><dd>{est.dist === "t" ? "Student t (estimate, standard error, residual df)" : "Normal (estimate, standard error)"}</dd></div>
            </>
          )}
        </dl>
        <p className="muted">
          Every trial draws from this source, so there is no distribution to edit here. Change the source in {fc ? "Forecasting → Time series" : "Data → Estimate"}, or replace it with a distribution of your own.
        </p>
      </div>
      <footer className="drawer-foot">
        <button className="ghost" onClick={onClose}>Close</button>
        <button onClick={() => { onClose(); onOpenView(); }}>{fc ? "Open in Time series" : "Open in Estimate"}</button>
        <button onClick={onReplace}>Replace with a distribution…</button>
      </footer>
    </div>
  );
}
