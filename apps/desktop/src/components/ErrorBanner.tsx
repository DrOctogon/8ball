import { explainError, type Explained } from "../errors";
import { Banner } from "./ui";

/// An error in plain language: cause, next step and (optionally) Retry, with the raw text under Details.
export function ErrorBanner({ error, explained = explainError(error ?? ""), onRetry, onDismiss, action }: { error?: string; explained?: Explained; onRetry?: () => void; onDismiss?: () => void; action?: { label: string; run: () => void } }) {
  return (
    <Banner tone="bad" className="error-banner">
      <p className="error-main">{explained.message}</p>
      {explained.next && <p className="error-next">{explained.next}</p>}
      {((onRetry && explained.retry) || onDismiss || action) && (
        <div className="error-actions">
          {onRetry && explained.retry && <button className="small" onClick={onRetry}>Retry</button>}
          {action && <button className="small" onClick={action.run}>{action.label}</button>}
          {onDismiss && <button className="ghost small" onClick={onDismiss}>Dismiss</button>}
        </div>
      )}
      {explained.details && (
        <details>
          <summary>Details</summary>
          <pre>{explained.details}</pre>
        </details>
      )}
    </Banner>
  );
}
