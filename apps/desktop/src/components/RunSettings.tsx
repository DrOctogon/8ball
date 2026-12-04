import { useEffect, useRef, useState } from "react";
import type { Sampling } from "../api";
import { GLOSSARY } from "./Help";

/// "Run settings" popover next to Trials: sampling method and seed, each with a visible explanation.
export function RunSettings({ sampling, setSampling, seed, setSeed, modelSampling, modelSeed }: {
  sampling: Sampling | "";
  setSampling: (s: Sampling | "") => void;
  seed: string;
  setSeed: (s: string) => void;
  modelSampling?: Sampling;
  modelSeed?: number;
}) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !wrap.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  const effective = sampling || modelSampling || "monte_carlo";
  const seedText = seed || modelSeed?.toString();
  return (
    <div className="menu-wrap" ref={wrap}>
      <button
        ref={button}
        className="ghost"
        aria-expanded={open}
        aria-controls="run-settings"
        onClick={() => setOpen((v) => !v)}
        title={`${effective.replace("_", " ")} · seed ${seedText ?? "random"}`}
      >
        Run settings ▾
      </button>
      {open && (
        <div
          id="run-settings"
          className="menu popover"
          role="dialog"
          aria-label="Run settings"
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.stopPropagation();
            setOpen(false);
            button.current?.focus();
          }}
        >
          <label className="field">
            <span>Sampling</span>
            <select autoFocus value={sampling} onChange={(e) => setSampling(e.target.value as Sampling | "")} aria-describedby="sampling-hint">
              <option value="">Model default ({(modelSampling ?? "monte_carlo").replace("_", " ")})</option>
              <option value="monte_carlo">Monte Carlo</option>
              <option value="latin_hypercube">Latin hypercube</option>
              <option value="sobol">Sobol</option>
            </select>
          </label>
          <p className="hint" id="sampling-hint">{GLOSSARY[effective]}</p>
          <label className="field">
            <span>Seed</span>
            <input value={seed} onChange={(e) => setSeed(e.target.value.replace(/[^\d]/g, ""))} placeholder={modelSeed?.toString() ?? "random"} inputMode="numeric" aria-describedby="seed-hint" />
          </label>
          <p className="hint" id="seed-hint">{GLOSSARY.seed}</p>
        </div>
      )}
    </div>
  );
}
