import { useEffect, useRef, useState } from "react";

export type MenuItem = { label: string; hint?: string; action: () => void; disabled?: boolean } | "separator";

/// A button that opens a menu: ↑/↓ move, Enter runs, Esc closes and returns focus to the button.
export function MenuButton({ label, items }: { label: string; items: MenuItem[] }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const entries = () => Array.from(menu.current?.querySelectorAll<HTMLButtonElement>("[role=menuitem]:not(:disabled)") ?? []);

  useEffect(() => {
    if (!open) return;
    entries()[0]?.focus();
    const away = (e: MouseEvent) => !menu.current?.parentElement?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  const close = () => {
    setOpen(false);
    button.current?.focus();
  };

  return (
    <div className="menu-wrap">
      <button ref={button} className="ghost" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        {label} ▾
      </button>
      {open && (
        <div
          ref={menu}
          className="menu"
          role="menu"
          aria-label={label}
          onKeyDown={(e) => {
            const list = entries();
            const i = list.indexOf(document.activeElement as HTMLButtonElement);
            if (e.key === "ArrowDown") list[(i + 1) % list.length]?.focus();
            else if (e.key === "ArrowUp") list[(i - 1 + list.length) % list.length]?.focus();
            else if (e.key === "Home") list[0]?.focus();
            else if (e.key === "End") list[list.length - 1]?.focus();
            else if (e.key === "Escape" || e.key === "Tab") close();
            else return;
            e.preventDefault();
            e.stopPropagation();
          }}
        >
          {items.map((it, i) =>
            it === "separator" ? (
              <div key={i} role="separator" className="menu-sep" />
            ) : (
              <button
                key={it.label}
                role="menuitem"
                tabIndex={-1}
                disabled={it.disabled}
                onClick={() => {
                  close();
                  it.action();
                }}
              >
                <span>{it.label}</span>
                {it.hint && <kbd>{it.hint}</kbd>}
              </button>
            ),
          )}
        </div>
      )}
    </div>
  );
}
