import { useEffect, useRef, useState, type KeyboardEvent, type MouseEventHandler, type ReactNode, type RefObject } from "react";

const FOCUSABLE = "a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, [tabindex]:not([tabindex='-1'])";

type Open = { ref: RefObject<HTMLElement | null>; opener: HTMLElement | null };
/** Open modal dialogs, innermost last: only it holds the focus. */
const stack: Open[] = [];

const focusables = (el: HTMLElement) => [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => x.getClientRects().length > 0);

/**
 * Modal dialog behaviour, spread on the dialog element: Tab and Shift+Tab cycle inside it, Esc
 * closes it, and on close focus returns to the element that had it when the dialog opened.
 */
export function useDialog<T extends HTMLElement = HTMLDivElement>(onClose: () => void) {
  const ref = useRef<T>(null);
  // Read while rendering: by the time effects run, an autoFocus child already has the focus.
  // Opened from another dialog that closes (the command palette): fall back to that one's opener.
  const [[opener, fallback]] = useState(() => {
    const active = document.activeElement as HTMLElement | null;
    return [active, stack.find((d) => d.ref.current?.contains(active))?.opener ?? null] as const;
  });
  useEffect(() => {
    const el = ref.current;
    const entry = { ref, opener };
    stack.push(entry);
    if (el && !el.contains(document.activeElement)) (focusables(el)[0] ?? el).focus();
    // Focus that leaves the innermost dialog (a click on the backdrop, then Tab) goes back in.
    const guard = (e: FocusEvent) => {
      const top = ref.current;
      if (stack[stack.length - 1] === entry && top && !top.contains(e.target as Node)) (focusables(top)[0] ?? top).focus();
    };
    document.addEventListener("focusin", guard);
    return () => {
      document.removeEventListener("focusin", guard);
      stack.splice(stack.indexOf(entry), 1);
      // Closed, and no other dialog took the focus: back to the opener.
      const active = document.activeElement;
      const target = opener?.isConnected ? opener : fallback?.isConnected ? fallback : null;
      if (!el?.isConnected && (!active || active === document.body)) target?.focus();
    };
  }, [opener, fallback]);
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key !== "Tab" || !ref.current) return;
    const items = focusables(ref.current);
    const i = items.indexOf(document.activeElement as HTMLElement);
    const next = e.shiftKey ? (i <= 0 ? items[items.length - 1] : null) : i === -1 || i === items.length - 1 ? items[0] : null;
    if (next || !items.length) {
      e.preventDefault();
      next?.focus();
    }
  };
  return { ref, onKeyDown, tabIndex: -1 };
}

/** A modal dialog's backdrop holding its focus trap (see `useDialog`); the dialog element goes inside. */
export function Modal({ onClose, onMouseDown, children }: { onClose: () => void; onMouseDown?: MouseEventHandler; children: ReactNode }) {
  const dialog = useDialog(onClose);
  return (
    <div className="overlay" {...dialog} onMouseDown={onMouseDown}>
      {children}
    </div>
  );
}
