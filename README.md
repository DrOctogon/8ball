# 8ball

Open-source (MIT), local-first tool for **Monte Carlo simulation**, **time-series forecasting**, and **optimization under uncertainty** — for financial analysts, data scientists, and AI agents. It aims at parity with Oracle Crystal Ball, Crystal Ball Predictor and OptQuest.

Status: pre-release (milestones M0–M4 done; M5 agents/AI in progress). Interfaces: desktop app (Tauri), `8ball` CLI, MCP server.

## Command line

```sh
8ball validate model.8ball.yaml          # schema, formulas, lint
8ball run model.8ball.yaml --seed 1      # simulate; --json for machine output
8ball tornado model.8ball.yaml           # one-at-a-time sensitivity
8ball sensitivity model.8ball.yaml       # Sobol indices
8ball forecast data.csv --horizon 12     # Predictor-style forecasting (--all for every column)
8ball optimize model.8ball.yaml          # OptQuest-style optimization (--apply out.yaml)
8ball report model.8ball.yaml -o r.html  # self-contained HTML report
8ball schema                             # JSON Schema of the model format
```

Example models are in `templates/`.

## AI agents (MCP)

`8ball mcp` serves the Model Context Protocol over stdio. Tools: `model_schema`, `list_templates`, `get_template`, `validate_model`, `run_simulation`, `sensitivity`, `optimize`, `forecast_data`, `fit_distribution`, `write_report`. Everything runs locally.

Claude Desktop / Claude Code (`claude_desktop_config.json` or `claude mcp add 8ball -- 8ball mcp`):

```json
{ "mcpServers": { "8ball": { "command": "8ball", "args": ["mcp"] } } }
```

## Specs

- `specs/product/vision.md` — vision, users, principles
- `specs/product/parity-matrix.md` — feature parity vs Crystal Ball / Predictor / SPSS guides
- `specs/product/SCOPE_v1.md` — v1 in/out of scope, performance targets, success criteria
- `specs/tech-architecture/architecture.md` — system design, crates, dependencies, testing
- `specs/tech-architecture/model-format.md` — `.8ball.yaml` model format
- `specs/adr/` — architecture decision records
- `specs/release-plan.md` — milestones M0–M6
- `specs/state.yaml` — decisions log and open questions

Reference user guides (vendor PDFs) are in `docs/reference/` and are not covered by the project license.
