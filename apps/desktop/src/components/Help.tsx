import { useEffect, useId, useRef, useState } from "react";

/** Short plain-language explanations of the terms analysts meet in the app. */
export const GLOSSARY = {
  certainty: "Certainty is the share of simulated trials that land inside the range you set: the chance of hitting that target.",
  monte_carlo: "Monte Carlo draws every assumption independently at random in each trial. Simple and unbiased.",
  latin_hypercube: "Latin hypercube spreads the draws evenly over each assumption's range, so results settle with fewer trials.",
  sobol: "Sobol sampling uses a low-discrepancy sequence that fills the space of assumptions very evenly; good for smooth models.",
  sobol_indices: "Sobol indices split the forecast's variance between the assumptions. First order: an assumption alone. Total: including its interactions with others.",
  seed: "The seed fixes the random numbers, so the same model and seed give exactly the same results. Leave it empty for a fresh random run.",
  tornado: "A tornado chart moves one assumption at a time from its low (P10) to its high (P90) value while the others stay at their median, and shows how far the forecast swings. The widest bar matters most. A spider chart shows the same sweep as lines.",
  cvar: "VaR is the value you beat in most cases at the chosen confidence; CVaR (expected shortfall) is the average of the cases worse than the VaR.",
  islands: "Islands run several independent optimizer populations that occasionally swap their best solutions, which helps escape local optima. 1 means off.",
  conformal: "Conformal intervals are widened or narrowed using the forecast's own backtest errors, so an 80% interval really covers about 80% of past values.",
} as const;

export type Term = keyof typeof GLOSSARY;

/// A "?" disclosure next to a term: the explanation is visible text, reachable by keyboard and screen readers.
export function Help({ term, label }: { term: Term; label: string }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  return (
    <span className="help" ref={ref}>
      <button
        type="button"
        className="help-toggle"
        aria-expanded={open}
        aria-controls={id}
        aria-label={`What is ${label}?`}
        onClick={() => setOpen((v) => !v)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && open) {
            e.stopPropagation();
            setOpen(false);
          }
        }}
      >
        ?
      </button>
      <span id={id} role="note" className="help-text" hidden={!open}>
        {GLOSSARY[term]}
      </span>
    </span>
  );
}
