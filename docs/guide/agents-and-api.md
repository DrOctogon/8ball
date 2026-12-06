# Agents and API

Every workflow in this guide is also available to programs. Which entry point each capability has on each surface is in [the parity table](../parity.md).

## MCP (AI agents)

`8ball mcp` serves the tools over standard input/output. Client setup is in [INSTALL.md](../../INSTALL.md#mcp-server). Tool names and arguments are given next to each CLI command in this guide, for example `forecast_data`, `run_scenarios` or `import_excel`.

The server also offers guided agent workflows as prompts: `forecast_pipeline`, `inventory_plan`, `decision_under_uncertainty` and `enrich_model`.

`8ball serve` offers the same tools over loopback HTTP(S) at `POST /v1/tools/<name>` with a session token; see [Excel add-in](excel.md#excel-add-in).

## Python

Install a wheel or build the package as described in [INSTALL.md](../../INSTALL.md#python-package). The Python examples in this guide assume the local `eightball` extension was installed with `maturin develop`; see [CONTRIBUTING.md](../../CONTRIBUTING.md). Function names are given next to each CLI command, for example `forecast()`, `Model.scenarios()` or `eightball.diff()`.

## R

The `eightball` R package (`integrations/r/eightball`) drives `8ball --json` for every analysis command and returns lists and data frames: one `eb_*` function per command, such as `eb_run()`, `eb_report()`, `eb_optimize()` and `eb_forecast()`. Installation is in [INSTALL.md](../../INSTALL.md#r-package-unreleased-v2); functions and examples are in the [R README](../../integrations/r/eightball/README.md).
