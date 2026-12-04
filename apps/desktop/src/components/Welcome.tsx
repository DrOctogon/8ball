export const WELCOME_KEY = "8ball.welcomeDismissed";

/// First-launch start screen: how 8ball works in three steps and where to begin.
export function Welcome({ exampleName, canOpenFile, onTemplates, onOpenFile, onBlank, onClose }: {
  exampleName: string;
  canOpenFile: boolean;
  onTemplates: () => void;
  onOpenFile: () => void;
  onBlank: () => void;
  onClose: () => void;
}) {
  return (
    <div className="overlay">
      <div
        className="palette welcome"
        role="dialog"
        aria-modal="true"
        aria-labelledby="welcome-title"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          }
        }}
      >
        <h2 id="welcome-title">Welcome to 8ball</h2>
        <p className="muted">Simulate what could happen, not just one best guess.</p>
        <ol className="how-it-works">
          <li><b>Define uncertain inputs.</b> Give each assumption you are unsure about a range or distribution instead of a single number.</li>
          <li><b>Run.</b> 8ball recalculates the model thousands of times with different values.</li>
          <li><b>Read the certainty.</b> See the range of outcomes and the chance of hitting your target, and which assumptions drive it.</li>
        </ol>
        <div className="welcome-actions">
          <button className="primary" autoFocus onClick={onTemplates}>Browse templates</button>
          {canOpenFile && <button onClick={onOpenFile}>Open a file…</button>}
          <button onClick={onBlank}>New blank model</button>
          <button className="ghost" onClick={onClose}>Explore {exampleName}</button>
        </div>
        <p className="hint">This screen is shown once. Reopen it from the File menu or the command palette (⌘K).</p>
      </div>
    </div>
  );
}
