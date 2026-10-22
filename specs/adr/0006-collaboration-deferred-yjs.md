# ADR-0006: Realtime collaboration deferred; Yjs document from day one

- Status: Accepted (2025-10-22)
- Decision: v1 has no realtime collaboration (user chose option a). In-app model state is a Yjs document (undo/redo, change tracking) serialized to YAML on save. v2 adds LAN peer-to-peer sync via y-webrtc (option b) without a central server.
- Consequences: no rewrite needed for v2; v1 sharing = files + version history.
