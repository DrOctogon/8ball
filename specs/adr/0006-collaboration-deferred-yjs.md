# ADR-0006: Collaboration deferred (original Yjs proposal)

- Status: Deferral accepted (2026-10-22); Yjs implementation not delivered

**Implementation clarification (2026-10-29):** model state uses React/model text and file-backed history, not Yjs. The original Yjs/no-rewrite proposal below is not an implemented guarantee. LAN collaboration remains future work; current v2 development focuses on forecasting, backtests and reconciliation.

## Original proposal

- Decision: v1 has no realtime collaboration (user chose option a). In-app model state is a Yjs document (undo/redo, change tracking) serialized to YAML on save. v2 adds LAN peer-to-peer sync via y-webrtc (option b) without a central server.
- Consequences: no rewrite needed for v2; v1 sharing = files + version history.
