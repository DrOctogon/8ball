// House primitives (e47s02). They render the existing class names, so tokens in App.css style them
// and existing tests and selectors keep working. Menu and Tabs are the existing accessible
// components, re-exported so a view imports its whole kit from here.
import { type ReactNode } from "react";
import { useDialog } from "./Modal";

export { MenuButton as Menu } from "./MenuButton";
export type { MenuItem } from "./MenuButton";
export { Tabs } from "./Tabs";

const cx = (...c: (string | false | undefined)[]) => c.filter(Boolean).join(" ");

/** A bordered group with an optional heading (`title`) and right-aligned `actions`. */
export function Panel({ title, hint, className, children, ...rest }: { title?: ReactNode; hint?: ReactNode; className?: string; children: ReactNode; "aria-label"?: string }) {
  return (
    <section className={cx("panel", className)} {...rest}>
      {title && <h3>{title}{hint && <> <span className="muted">{hint}</span></>}</h3>}
      {children}
    </section>
  );
}

/** One labelled number; render inside a `<dl className="stats-grid">`. */
export function Stat({ k, v, className }: { k: ReactNode; v: ReactNode; className?: string }) {
  return (
    <div className={cx("stat", className)}>
      <dt>{k}</dt>
      <dd>{v}</dd>
    </div>
  );
}

/** A message in the flow of a view. `bad` is announced as an alert; pass `role` to override. */
export function Banner({ tone, role, className, children }: { tone?: "warn" | "bad"; role?: "alert" | "status"; className?: string; children: ReactNode }) {
  return (
    <div className={cx("banner", tone, className)} role={role ?? (tone === "bad" ? "alert" : undefined)}>
      {children}
    </div>
  );
}

/** A labelled control: the label wraps the input, so the name is programmatic. */
export function Field({ label, inline, compact, className, children }: { label: ReactNode; inline?: boolean; compact?: boolean; className?: string; children: ReactNode }) {
  return (
    <label className={cx("field", inline && "inline", compact && "compact", className)}>
      <span>{label}</span>
      {children}
    </label>
  );
}

/** The frame every chart sits in: one border, radius and padding. */
export function ChartFrame({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cx("chart-box", className)}>{children}</div>;
}

/** A modal side drawer: focus trap, Esc to close, focus returns to the opener (see `useDialog`). */
export function Drawer({ label, eyebrow, title, onClose, foot, children }: { label: string; eyebrow?: ReactNode; title?: ReactNode; onClose: () => void; foot?: ReactNode; children: ReactNode }) {
  const trap = useDialog(onClose);
  return (
    <div className="drawer" {...trap} role="dialog" aria-modal="true" aria-label={label}>
      <header className="drawer-head">
        <div>
          {eyebrow && <div className="eyebrow">{eyebrow}</div>}
          {title && <h2>{title}</h2>}
        </div>
        <button className="ghost" onClick={onClose} aria-label="Close">✕</button>
      </header>
      <div className="drawer-body">{children}</div>
      {foot && <footer className="drawer-foot">{foot}</footer>}
    </div>
  );
}
