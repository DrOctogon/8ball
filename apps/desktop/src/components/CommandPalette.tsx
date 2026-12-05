import { useMemo, useState } from "react";
import { Modal } from "./Modal";

export type Command = { id: string; label: string; hint?: string; action: () => void };

/// ⌘K palette: type to filter, ↑/↓ to choose, Enter to run.
export function CommandPalette({ commands, onClose }: { commands: Command[]; onClose: () => void }) {
  const [q, setQ] = useState("");
  const [i, setI] = useState(0);
  const list = useMemo(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    return commands.filter((c) => words.every((w) => c.label.toLowerCase().includes(w)));
  }, [q, commands]);
  const pick = (c?: Command) => {
    if (!c) return;
    onClose();
    c.action();
  };
  return (
    <Modal onClose={onClose} onMouseDown={onClose}>
      <div className="palette" role="dialog" aria-modal="true" aria-label="Command palette" onMouseDown={(e) => e.stopPropagation()}>
        <input
          autoFocus
          value={q}
          placeholder="Type a command…"
          onChange={(e) => {
            setQ(e.target.value);
            setI(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setI((x) => Math.min(x + 1, list.length - 1));
            else if (e.key === "ArrowUp") setI((x) => Math.max(x - 1, 0));
            else if (e.key === "Enter") pick(list[i]);
            else return;
            e.preventDefault();
          }}
        />
        <ul>
          {list.map((c, k) => (
            <li key={c.id} className={k === i ? "active" : ""} onMouseEnter={() => setI(k)} onClick={() => pick(c)}>
              <span>{c.label}</span>
              {c.hint && <kbd>{c.hint}</kbd>}
            </li>
          ))}
          {list.length === 0 && <li className="muted">No matching command</li>}
        </ul>
      </div>
    </Modal>
  );
}
