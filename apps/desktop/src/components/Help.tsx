import { useEffect, useId, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isTauri } from "../api";

export const GUIDE = "https://github.com/DrOctogon/8ball/blob/main/docs/guide/";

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
  fit: "Fitting tries many distribution families on your observed values and ranks them by how closely each matches the data (Anderson–Darling by default; lower is better). The best fit can become an assumption's distribution.",
  bootstrap: "The bootstrap shows how precise a statistic of one run is: it recomputes the statistic many times on trials drawn again from the run (or on repeated runs with new seeds). A wide interval means more trials are needed.",
  discover: "Scenario discovery (PRIM) searches for the ranges of assumptions where an outcome you care about, such as a loss, happens most often. Coverage: the share of those outcomes inside the ranges. Density: how often the outcome happens inside them.",
  voi: "Value of information is how much it would be worth to learn an uncertain quantity before deciding. EVPI: knowing everything; EVPPI: knowing one assumption. Research the assumption with the largest EVPPI first.",
  resample: "Resampling turns a dated series into calendar periods (weeks, months, quarters, years) by summing, averaging or picking values within each period. Periods with no values stay missing.",
  elicit: "Elicitation turns an expert's judgement (a low, most likely and high value, read as the 10th, 50th and 90th percentiles) into a smooth metalog distribution you can use for an assumption.",
} as const;

export type Term = keyof typeof GLOSSARY;

/// A "?" disclosure next to a term: the explanation is visible text, reachable by keyboard and screen readers.
/// `guide`: a docs/guide page and anchor, linked from the explanation.
export function Help({ term, label, guide }: { term: Term; label: string; guide?: string }) {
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
        {guide && (
          <>
            {" "}
            <a
              href={GUIDE + guide}
              target="_blank"
              rel="noreferrer"
              onClick={(e) => {
                if (!isTauri) return;
                e.preventDefault();
                void openUrl(GUIDE + guide);
              }}
            >
              More in the guide
            </a>
          </>
        )}
      </span>
    </span>
  );
}
