import { Component, type ReactNode } from "react";
import { rescue } from "../rescue";

/// Top-level safety net: a render error shows this screen instead of a blank window, and the model text survives.
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    const details = `${error.name}: ${error.message}\n${error.stack ?? ""}`;
    return (
      <div className="crash" role="alert">
        <h1>8ball hit a problem</h1>
        <p>Something went wrong while drawing the screen. Your model text is kept below. Copy it before you reload, or try again to keep working on it.</p>
        <textarea readOnly rows={14} aria-label="Your model text" value={rescue.text} />
        <div className="crash-actions">
          <button className="primary" onClick={() => this.setState({ error: null })}>Try again</button>
          <button onClick={() => void navigator.clipboard.writeText(rescue.text)}>Copy model text</button>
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
}
