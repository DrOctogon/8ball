import { useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isTauri, type Template } from "../api";
import { GUIDE } from "./Help";
import { Modal } from "./Modal";

export const CATEGORIES = [
  "Getting started",
  "Finance & risk",
  "Operations & inventory",
  "Pricing & revenue",
  "Forecasting & data",
  "Quality & process",
  "Beauty & cosmetics",
  "Wine",
  "Beverages",
  "Real estate",
  "Decision analysis",
  "Other",
] as const;
export type Category = (typeof CATEGORIES)[number];

// Frontend-only grouping: the templates registry has no categories. Unknown ids fall back to "Other".
const CATEGORY_BY_ID: Record<string, Category> = {
  "futura-apartments": "Real estate",
  "vision-research": "Getting started",
  "saas-dcf": "Finance & risk",
  "saas-dcf-scenarios": "Finance & risk",
  "european-option": "Finance & risk",
  "portfolio-var": "Finance & risk",
  "cvar-allocation": "Finance & risk",
  "inventory-order": "Operations & inventory",
  "reorder-point": "Operations & inventory",
  "sq-policy": "Operations & inventory",
  "spare-parts": "Operations & inventory",
  "segment-pricing": "Pricing & revenue",
  "seat-protection": "Pricing & revenue",
  "competitive-pricing": "Pricing & revenue",
  "airline-capacity": "Forecasting & data",
  "toledo-gas": "Forecasting & data",
  "tropical-shampoo": "Forecasting & data",
  "shop-hierarchy-plan": "Forecasting & data",
  "fx-exposed-cash-flow": "Forecasting & data",
  "weather-driven-demand": "Forecasting & data",
  "holiday-aware-sales": "Forecasting & data",
  "promo-price-demand": "Forecasting & data",
  "cpi-indexed-contract": "Forecasting & data",
  "loan-process-quality": "Quality & process",
  "loan-process-improvement": "Quality & process",
  "product-launch-decision-tree": "Decision analysis",
  "product-launch-decision-tree-simulated": "Decision analysis",
};

export function categoryOf(id: string): Category {
  if (id.startsWith("beauty-") || id.startsWith("nail-")) return "Beauty & cosmetics";
  if (id.startsWith("winery-")) return "Wine";
  if (id.startsWith("beverage-")) return "Beverages";
  if (id.startsWith("re-")) return "Real estate";
  if (id.startsWith("da-")) return "Decision analysis";
  return CATEGORY_BY_ID[id] ?? "Other";
}

/** Step-by-step docs/guide tutorials for a category. */
export const TUTORIAL_BY_CATEGORY: Partial<Record<Category, string>> = {
  Wine: "tutorial-winery.md",
  Beverages: "tutorial-beverage.md",
  "Real estate": "tutorial-real-estate.md",
  "Decision analysis": "decision-analysis.md",
};

/** The model's top-level one-line `description:` (plain or quoted), or "". */
export function describeTemplate(text: string): string {
  // shortcut: block scalars (`description: >`) show no description; parse YAML if a template ever uses one.
  const v = /^description:[ \t]*(.*)$/m.exec(text)?.[1].trim() ?? "";
  return /^[>|]/.test(v) ? "" : v.replace(/^(["'])(.*)\1$/, "$2");
}

/// Template gallery: search, category filter and a one-line description per template.
export function TemplateGallery({ templates, initialCategory, onOpen, onBlank, onClose }: {
  templates: Template[];
  initialCategory?: Category;
  onOpen: (t: Template) => void;
  onBlank: () => void;
  onClose: () => void;
}) {
  const [q, setQ] = useState("");
  const [category, setCategory] = useState<Category | null>(initialCategory ?? null);
  const items = useMemo(() => templates.map((t) => ({ t, category: categoryOf(t.id), description: describeTemplate(t.text) })), [templates]);
  const present = CATEGORIES.filter((c) => items.some((i) => i.category === c));
  const tutorial = category && TUTORIAL_BY_CATEGORY[category];
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = items.filter(
    (i) => (!category || i.category === category) && words.every((w) => `${i.t.name} ${i.description} ${i.category}`.toLowerCase().includes(w)),
  );
  return (
    <Modal onClose={onClose} onMouseDown={onClose}>
      <div className="palette gallery-dialog" role="dialog" aria-modal="true" aria-labelledby="gallery-title" onMouseDown={(e) => e.stopPropagation()}>
        <div className="gallery-head">
          <h2 id="gallery-title">Templates</h2>
          <p className="muted">Start from a worked example and change it to fit your case.</p>
          <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search templates…" aria-label="Search templates" />
          <div className="gallery-grid" role="group" aria-label="Category">
            <button className={`chip ${category === null ? "active" : ""}`} aria-pressed={category === null} onClick={() => setCategory(null)}>All</button>
            {present.map((c) => (
              <button key={c} className={`chip ${category === c ? "active" : ""}`} aria-pressed={category === c} onClick={() => setCategory(c)}>{c}</button>
            ))}
          </div>
          {tutorial && (
            <p className="muted">
              Step by step for {category}:{" "}
              <a
                href={GUIDE + tutorial}
                target="_blank"
                rel="noreferrer"
                onClick={(e) => {
                  if (!isTauri) return;
                  e.preventDefault();
                  void openUrl(GUIDE + tutorial);
                }}
              >
                Tutorial
              </a>
            </p>
          )}
        </div>
        <ul className="template-list" aria-label="Templates">
          {shown.map(({ t, category: c, description }) => (
            <li key={t.id}>
              <button className="template-card" data-template={t.id} onClick={() => onOpen(t)}>
                <span className="template-name">{t.name}</span>
                <span className="template-category">{c}</span>
                {description && <span className="template-desc">{description}</span>}
              </button>
            </li>
          ))}
          {shown.length === 0 && <li className="muted empty-note">No template matches. Try fewer words or another category.</li>}
        </ul>
        <div className="actions">
          <button className="ghost" onClick={onBlank}>Start from a blank model</button>
          <div className="spacer" />
          <button className="ghost" onClick={onClose}>Close</button>
        </div>
      </div>
    </Modal>
  );
}
