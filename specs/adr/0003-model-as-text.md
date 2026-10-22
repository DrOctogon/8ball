# ADR-0003: Model-as-text is the source of truth

- Status: Accepted (2025-10-22)
- Decision: Models persist as `.8ball.yaml` validated by a generated JSON Schema. The spreadsheet grid is a view that maps cells ↔ named nodes. Both grid-first and code-first authoring are supported (user requirement).
- Rationale: git-diffable, reproducible, agent-writable, reviewable; avoids opaque binary workbooks.
- Consequences: grid features that do not map to named nodes (free-form scratch cells) live in a `grid.scratch` section and are not part of the computation graph unless named.
