# Surface parity

<!-- Generated from specs/parity.yaml by `EIGHTBALL_WRITE_PARITY=1 cargo test -p eightball-cli --bin 8ball parity`; do not edit. -->

Every capability of 8ball and its entry point on each surface: the model file (a section or field), the `8ball` command line, the MCP server (`8ball mcp`; `8ball serve` offers the same tools to the Excel add-in), the Python package, the R package and the desktop app (a view, a command palette entry, or the app command or engine tool the UI calls). *n/a* marks a surface where the capability does not apply and **gap** one where it should exist and does not yet; the reasons follow the table. The registry is [specs/parity.yaml](../specs/parity.yaml); CI checks that every entry point exists and that every CLI command and MCP tool is listed.

| Capability | Model file | CLI | MCP | Python | R | Desktop |
|---|---|---|---|---|---|---|
| Validate a model | *n/a* | `validate` | `validate_model` | `Model.validate` | `eb_validate` | `tauri:validate_model` |
| Model format (JSON Schema) | `schema` | `schema` | `model_schema` | `schema` | `eb_schema` | *n/a* |
| Content hash of a model | *n/a* | `hash` | `validate_model` | *n/a* | `eb_validate` | *n/a* |
| Canonical formatting of model files | *n/a* | `fmt` | *n/a* | *n/a* | *n/a* | *n/a* |
| Example models (templates) | *n/a* | *n/a* | `list_templates`, `get_template` | `templates`, `Model.from_template` | `eb_template` | `command:templates` |
| Import a spreadsheet model | *n/a* | `import-excel` | `import_excel` | `import_excel` | `eb_import_excel` | `command:import-excel` |
| What changed between two models | *n/a* | `diff` | `diff_models` | `diff` | `eb_diff` | `engine:diff_models` |
| Monte Carlo simulation | `settings` | `run` | `run_simulation` | `Model.run` | `eb_run` | `command:run` |
| Named scenarios with common random numbers | `scenarios` | `scenarios`, `run --scenario` | `run_scenarios`, `run_simulation(scenario)` | `Model.scenarios`, `Model.run(scenario)` | `eb_scenarios`, `eb_run(scenario)` | `view:scenarios` |
| HTML report | *n/a* | `report --output` | `write_report(output)` | `Model.report(output)` | `eb_report(file)` | `command:report` |
| PDF report | *n/a* | `report --pdf` | `write_report(pdf)` | `Model.report(pdf)` | `eb_report(file)` | `command:report-pdf` |
| Results workbook (Excel) | *n/a* | `report --xlsx` | `write_report(xlsx)` | `Model.report(xlsx)` | `eb_report(file)` | `command:report-xlsx` |
| Scenario comparison report (PDF, workbook) | `scenarios` | `scenarios --pdf`, `scenarios --xlsx` | `write_report(scenarios)` | `Model.report(scenarios)` | `eb_scenarios(pdf, xlsx)` | `view:scenarios` |
| Compare saved runs | *n/a* | `compare` | `compare_runs` | `compare` | `eb_compare` | `tauri:history_compare` |
| Replay a run from its receipt | *n/a* | `replay` | *n/a* | *n/a* | `eb_replay` | *n/a* |
| Tornado and spider sensitivity | *n/a* | `tornado` | `sensitivity(method)` | `Model.tornado` | `eb_tornado` | `view:tornado` |
| Variance-based (Sobol) sensitivity | *n/a* | `sensitivity` | `sensitivity(method, samples)` | `Model.sobol` | `eb_sensitivity` | `tauri:sensitivity` |
| Scenario discovery (PRIM) | *n/a* | `discover` | `scenario_discovery` | `Model.discover` | `eb_discover` | **gap** |
| Bootstrap precision of output statistics | *n/a* | `bootstrap` | `bootstrap` | `Model.bootstrap` | `eb_bootstrap` | **gap** |
| Two-dimensional simulation | *n/a* | `sim2d` | `two_dimensional_simulation` | `Model.simulate_2d` | `eb_sim2d` | `engine:two_dimensional_simulation` |
| Optimization under uncertainty | `optimize` | `optimize` | `optimize` | `Model.optimize` | `eb_optimize` | `view:optimize` |
| Efficient frontier | `optimize.objectives` | `frontier` | `efficient_frontier` | `Model.frontier` | `eb_frontier` | `tauri:frontier` |
| Decision table | `decisions` | `decision-table` | `decision_table` | `Model.decision_table` | `eb_decision_table` | `engine:decision_table` |
| Value of information (EVPI, EVPPI) | `decisions` | `voi` | `value_of_information` | `Model.value_of_information` | `eb_voi` | **gap** |
| Decision tree rollback | `decision_tree` | `tree` | `decision_tree` | `Model.decision_tree` | `eb_tree` | `view:tree` |
| Time-series forecast | `forecasts` | `forecast` | `forecast_data` | `forecast` | `eb_forecast` | `view:timeseries` |
| Hierarchical forecast | `forecasts.hierarchy` | `forecast-hierarchy` | `forecast_hierarchy` | `forecast_hierarchy` | `eb_forecast_hierarchy` | `engine:forecast_hierarchy` |
| Forecast reconciliation | `forecasts.hierarchy` | `reconcile` | `reconcile_forecasts` | `reconcile` | `eb_reconcile` | `engine:reconcile_forecasts` |
| ABC/XYZ classification and demand patterns | *n/a* | `classify` | `classify_items` | `classify` | `eb_classify` | `view:classify` |
| Fit distributions to data | *n/a* | `fit` | `fit_distribution` | `fit` | `eb_fit` | **gap** |
| Hypothesis tests | *n/a* | `test` | `statistical_test` | `test` | `eb_test` | `engine:statistical_test` |
| Linear and logistic regression | *n/a* | `regress` | `regression` | `regress` | `eb_regress` | `view:regression` |
| Price elasticity | `estimates.kind` | `estimate elasticity` | `estimate_elasticity` | `estimate_elasticity` | `eb_estimate_elasticity` | `view:estimate` |
| Promotion lift | `estimates.kind` | `estimate lift` | `estimate_lift` | `estimate_lift` | `eb_estimate_lift` | `view:estimate` |
| Download a public series | `data.fetch` | `fetch` | `fetch_data` | `fetch` | `eb_fetch` | `tauri:fetch_save` |
| Refresh fetched data snapshots | `data.fetch` | `data refresh` | `refresh_data` | `Model.refresh_data` | `eb_data_refresh` | `tauri:refresh_data` |
| Admitted public data sources | *n/a* | `data sources` | `list_data_sources` | `data_sources` | `eb_data_sources` | `view:sources` |
| Resample a dated series to calendar periods | `data.resample` | `data resample` | `resample_data` | `resample` | `eb_data_resample` | **gap** |
| Prepare data (clean and reshape) | `data.prepare` | `data prepare` | `prepare_data(file, steps)` | `prepare` | `eb_data_prepare` | `view:prepare` |
| Preview a model's prepared data entry | `data.prepare` | `data preview` | `prepare_data(entry)` | `Model.preview_data` | `eb_data_preview` | `view:prepare` |
| Model history (snapshots, branches, diffs) | *n/a* | `history snapshot`, `history log`, `history branch`, `history switch`, `history show`, `history restore`, `history diff` | *n/a* | *n/a* | *n/a* | `view:history` |
| Attribute result changes to model changes | *n/a* | `history explain` | *n/a* | *n/a* | *n/a* | `tauri:history_explain` |
| Build, explain and review models with an LLM | *n/a* | `ask`, `explain`, `review` | *n/a* | *n/a* | *n/a* | `command:assistant` |
| Expert judgement to a distribution | *n/a* | `elicit` | **gap** | **gap** | *n/a* | **gap** |
| Encrypted model and data files (.age) | *n/a* | `encrypt`, `decrypt` | *n/a* | `Model.load(passphrase)` | *n/a* | `tauri:set_passphrase` |
| API keys and passphrase in the OS keychain | *n/a* | `credentials` | *n/a* | *n/a* | *n/a* | *n/a* |
| Foundation-model weights (Chronos) | `forecasts.chronos_model` | `models` | *n/a* | *n/a* | *n/a* | *n/a* |
| MCP server (stdio) and HTTP server for the Excel add-in | *n/a* | `mcp`, `serve` | *n/a* | *n/a* | *n/a* | *n/a* |
| Share a model read-only on the local network | *n/a* | `share`, `follow` | *n/a* | *n/a* | *n/a* | `command:share`, `command:follow` |

## Not applicable and gaps

- **Validate a model**
  - Model file n/a: checks the model file itself
- **Model format (JSON Schema)**
  - Desktop n/a: the sheet and forms build valid models; the schema is for tools that write model files
- **Content hash of a model**
  - Model file n/a: hashes the model file itself
  - Python n/a: a model's hash is in every run receipt (Result.receipt)
  - Desktop n/a: the hash is in every run receipt
- **Canonical formatting of model files**
  - Model file n/a: rewrites the model file itself
  - MCP n/a: formatting files in place is a command-line tool for editors and CI
  - Python n/a: formatting files in place is a command-line tool for editors and CI
  - R n/a: formatting files in place is a command-line tool for editors and CI
  - Desktop n/a: the desktop saves canonical YAML
- **Example models (templates)**
  - Model file n/a: templates are model files
  - CLI n/a: the templates are model files in templates/ of the repository and release archives
- **Import a spreadsheet model**
  - Model file n/a: creates a model file
- **What changed between two models**
  - Model file n/a: compares two model files
- **HTML report**
  - Model file n/a: a report is written from a run of the model
- **PDF report**
  - Model file n/a: a report is written from a run of the model
- **Results workbook (Excel)**
  - Model file n/a: a report is written from a run of the model
- **Compare saved runs**
  - Model file n/a: compares saved runs
- **Replay a run from its receipt**
  - Model file n/a: re-runs a receipt against its model file
  - MCP n/a: receipt files are written by `8ball run --out`; MCP runs reproduce with the receipt's seed
  - Python n/a: receipt files are written by `8ball run --out`; Python runs reproduce with the receipt's seed
  - Desktop n/a: receipt files are written by `8ball run --out`; the desktop records runs in History
- **Tornado and spider sensitivity**
  - Model file n/a: an analysis of the model
- **Variance-based (Sobol) sensitivity**
  - Model file n/a: an analysis of the model
- **Scenario discovery (PRIM)**
  - Model file n/a: an analysis of the model
  - Desktop **gap**: no desktop view yet (follow-up after e31)
- **Bootstrap precision of output statistics**
  - Model file n/a: an analysis of the model
  - Desktop **gap**: no desktop view yet (follow-up after e31)
- **Two-dimensional simulation**
  - Model file n/a: an analysis of the model
- **Value of information (EVPI, EVPPI)**
  - Desktop **gap**: no desktop view yet; Decisions → Tree shows the EVPI of decision trees (follow-up after e31)
- **ABC/XYZ classification and demand patterns**
  - Model file n/a: an analysis of a data file
- **Fit distributions to data**
  - Model file n/a: an analysis of a data file; the fitted `dist` goes into an assumption
  - Desktop **gap**: no fit-from-data in the distribution editor yet (follow-up after e31)
- **Hypothesis tests**
  - Model file n/a: an analysis of a data file
- **Linear and logistic regression**
  - Model file n/a: an analysis of a data file
- **Admitted public data sources**
  - Model file n/a: the catalog of sources a data entry's `fetch` can use
- **Resample a dated series to calendar periods**
  - Desktop **gap**: no resampling view yet; a data entry's `resample:` is edited in YAML (follow-up after e31)
- **Model history (snapshots, branches, diffs)**
  - Model file n/a: history is stored next to the model file
  - MCP n/a: versioning of model files for people at the CLI and desktop; scripts and agents use their own version control
  - Python n/a: versioning of model files for people at the CLI and desktop; scripts use their own version control
  - R n/a: versioning of model files for people at the CLI and desktop; scripts use their own version control
- **Attribute result changes to model changes**
  - Model file n/a: compares versions of the model file
  - MCP n/a: works on the model history, which is CLI and desktop only
  - Python n/a: works on the model history, which is CLI and desktop only
  - R n/a: works on the model history, which is CLI and desktop only
- **Build, explain and review models with an LLM**
  - Model file n/a: a conversation about the model
  - MCP n/a: the MCP client is itself the assistant
  - Python n/a: LLM conversation for people at the CLI and desktop; scripts call the analyses directly
  - R n/a: LLM conversation for people at the CLI and desktop; scripts call the analyses directly
- **Expert judgement to a distribution**
  - Model file n/a: the elicited `dist` goes into an assumption
  - MCP **gap**: no MCP tool for numeric elicitation (follow-up after e31)
  - Python **gap**: needs the MCP tool (follow-up after e31)
  - R n/a: `8ball elicit` prints the distribution as YAML, not JSON; R scripts write the metalog `dist` directly
  - Desktop **gap**: the app registers ai_elicit but no view calls it (follow-up after e31)
- **Encrypted model and data files (.age)**
  - Model file n/a: applies to the file, not its content
  - MCP n/a: reads .age files with the passphrase from EIGHTBALL_PASSPHRASE or the keychain; encrypting is a CLI step
  - R n/a: the CLI reads .age files with EIGHTBALL_PASSPHRASE or the keychain; encrypting is a CLI step
- **API keys and passphrase in the OS keychain**
  - Model file n/a: secrets never go into model files
  - MCP n/a: keychain set-up is interactive, at the command line
  - Python n/a: keychain set-up is interactive, at the command line
  - R n/a: keychain set-up is interactive, at the command line
  - Desktop n/a: keychain set-up is interactive, at the command line
- **Foundation-model weights (Chronos)**
  - MCP n/a: weights are installed once per machine with `8ball models install`; forecast_data uses them
  - Python n/a: weights are installed once per machine with `8ball models install`; forecast() uses them
  - R n/a: weights are installed once per machine with `8ball models install`; eb_forecast uses them
  - Desktop n/a: weights are installed once per machine with `8ball models install`
- **MCP server (stdio) and HTTP server for the Excel add-in**
  - Model file n/a: serves every capability
  - MCP n/a: this is the MCP server
  - Python n/a: Python calls the same tools in-process (eightball.call)
  - R n/a: R drives the CLI directly
  - Desktop n/a: the desktop calls the engine in-process
- **Share a model read-only on the local network**
  - Model file n/a: shares the model file
  - MCP n/a: pairing on the local network is for people, with a code read aloud
  - Python n/a: pairing on the local network is for people, with a code read aloud
  - R n/a: pairing on the local network is for people, with a code read aloud
