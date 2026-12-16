import { Component, useEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../api";
import { rescue } from "../rescue";

function CrashScreen({ error, onRetry }: { error: Error; onRetry: () => void }) {
  const details = `${error.name}: ${error.message}\n${error.stack ?? ""}`;
  const heading = useRef<HTMLHeadingElement>(null);
  const copyModel = useRef<HTMLButtonElement>(null);
  const [blocked, setBlocked] = useState(false);
  useEffect(() => heading.current?.focus(), []);
  // The app's own close guard is gone with the app: closing now would lose the rescued text.
  useEffect(() => {
    if (!isTauri) return;
    const un = getCurrentWindow().onCloseRequested((e) => {
      if (rescue.text === rescue.savedText) return;
      e.preventDefault();
      setBlocked(true);
      copyModel.current?.focus();
    });
    return () => {
      un.then((f) => f());
    };
  }, []);
  return (
    <div className="crash">
      <div role="alert">
        <h1 ref={heading} tabIndex={-1}>8ball hit a problem</h1>
        <p>Something went wrong while drawing the screen. Your model text is kept below. Copy it before you reload, or try again to keep working on it.</p>
      </div>
      {blocked && (
        <p role="alert">
          You have unsaved changes. Copy your model text first.{" "}
          <button onClick={() => void getCurrentWindow().destroy()}>Close anyway</button>
        </p>
      )}
      <textarea readOnly rows={14} aria-label="Your model text" value={rescue.text} />
      <div className="crash-actions">
        <button className="primary" onClick={onRetry}>Try again</button>
        <button ref={copyModel} onClick={() => void navigator.clipboard.writeText(rescue.text)}>Copy model text</button>
        <button onClick={() => void navigator.clipboard.writeText(details)}>Copy details</button>
        <button onClick={() => location.reload()}>Reload</button>
      </div>
      <details>
        <summary>Details</summary>
        <pre>{details}</pre>
      </details>
    </div>
  );
}

/// Top-level safety net: a render error shows this screen instead of a blank window, and the model text survives.
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render(): ReactNode {
    const { error } = this.state;
    return error ? <CrashScreen error={error} onRetry={() => this.setState({ error: null })} /> : this.props.children;
  }
}
