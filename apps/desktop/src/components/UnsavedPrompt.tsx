import { useState } from "react";
import { Modal } from "./Modal";

/// "Save changes to X?" before anything replaces or closes a changed model. Save runs `onSave`
/// (which decides whether the model was really saved), Don't save carries on, Cancel (or Esc) keeps working.
export function UnsavedPrompt({ name, onSave, onDiscard, onCancel }: {
  name: string;
  onSave: () => Promise<void>;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <Modal onClose={onCancel}>
      <div className="palette passphrase unsaved" role="alertdialog" aria-modal="true" aria-labelledby="unsaved-title" aria-describedby="unsaved-body">
        <h3 id="unsaved-title">Save changes to {name}?</h3>
        <p id="unsaved-body" className="muted">Your changes will be lost if you don't save them.</p>
        <div className="actions">
          <button className="ghost" onClick={onCancel} disabled={busy}>Cancel</button>
          <button onClick={onDiscard} disabled={busy}>Don't save</button>
          <button
            className="primary"
            autoFocus
            disabled={busy}
            onClick={() => {
              setBusy(true);
              void onSave().finally(() => setBusy(false));
            }}
          >
            Save
          </button>
        </div>
      </div>
    </Modal>
  );
}
