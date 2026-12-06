# Share and report

Compare runs, write PDF and Excel reports, see what changed between two models, and share a model on the local network.

## Reports for managers

### Compare scenarios

`8ball compare` puts two or more saved runs side by side. A run is a result JSON file (`8ball run --json > a.json`, the `results.json` that `run --out DIR` writes, or that folder) or, with `--model`, a history entry id or branch of that model (`8ball run MODEL --record` records one):

```sh run
8ball run templates/futura-apartments.8ball.yaml --seed 1 --json > base.json
# … edit the model …
8ball run templates/futura-apartments.8ball.yaml --seed 2 --json > cheaper-rent.json
8ball compare base.json cheaper-rent.json          # --json for machine output
# => baseline
8ball run templates/futura-apartments.8ball.yaml --seed 1 --record
8ball history branch templates/futura-apartments.8ball.yaml cheaper-rent   # … then edit the model …
8ball run templates/futura-apartments.8ball.yaml --seed 2 --record
8ball compare --model templates/futura-apartments.8ball.yaml main cheaper-rent   # or entry ids from `history log`
# => beyond Monte Carlo error
```

For every output it prints the mean, median, standard deviation, P5, P95 and certainty of each run and, for every run after the first (the baseline), the difference from the baseline. A difference marked `*` is beyond Monte Carlo error: larger than 1.96 standard errors of the difference, √(SE₁² + SE₂²), treating the runs as independent samples of their trial counts:

| Statistic | Standard error of one run |
|---|---|
| mean | sd / √n |
| standard deviation | sd / √(2(n − 1)) (exact for normal outputs) |
| certainty c | √(c(1 − c) / n) |
| median, P5, P95 | not tested |

A percentile's standard error depends on the density at that percentile, which saved summaries do not keep, and a normal-density guess can be off several-fold in skewed tails, so percentile differences are shown but never flagged (`beyond_error: null`); `8ball bootstrap` measures them from the trials. Runs that share a seed (common random numbers) or use Latin hypercube or Sobol sampling have less error than this, so the test is conservative: a flagged difference is real, an unflagged one may still be.

The same comparison is the MCP tool `compare_runs` (`runs`: file paths, history entries of `model_path`, or `run_simulation` results; optional `labels`), Python `eightball.compare(result_a, "b.json", labels=[...], model=None)` and, in the desktop app, **History**: tick two or more runs and choose **Compare runs** (the oldest ticked run is the baseline).

### PDF report

`8ball report MODEL --pdf report.pdf` (with or without `-o report.html`; one run feeds both) writes the report as an A4 PDF with the HTML report's content: the model's name and description, then per output the certainty, VaR/CVaR and drawdown sentences, a histogram (bars inside the certainty range in blue), the statistics table (mean, median, standard deviation, P5, P95, minimum, maximum, skewness, certainty, VaR/CVaR, drawdowns), process capability, the by-period table and a tornado of contribution to variance; then assumptions, forecasts with interval coverage, warnings, data sources and the reproducibility line, with page numbers. Charts are vector paths; text is in an embedded subset of Liberation Sans (SIL Open Font License 1.1, `crates/eightball-report/fonts/`) with a ToUnicode map, so it can be searched, copied and extracted. The writer is pure Rust (`pdf-writer`, `subsetter`, `miniz_oxide`). MCP `write_report` takes `pdf` (and `output` becomes optional), Python `model.report(pdf="r.pdf")`, and the desktop app has **File → Export PDF…**.

### Results workbook

`8ball report MODEL --xlsx results.xlsx` (combinable with `-o` and `--pdf`) writes an Excel workbook of the run:

| Sheet | Contents |
|---|---|
| Inputs | each model input (numbers, booleans and text as cells; lists and tables as JSON text) and the decision values used |
| Assumptions | name, description, distribution, and the simulated mean, standard deviation, minimum and maximum |
| Outputs | one column per output: trials, mean, median, standard deviation, variance, skewness, kurtosis, coefficient of variation, minimum, maximum, range, mean standard error, invalid trials, certainty and its range, VaR/CVaR, Cp/Cpk/defects per million where declared, then P1 to P99 in steps of 1 |
| Sensitivity | output, assumption, rank correlation and contribution to variance |
| Charts | native Excel charts per output: a histogram (30 bins, data to the right of the charts) and a tornado of contribution to variance (from the Sensitivity sheet) |
| Run | model, date, run id, model hash, seed, trials, sampling, engine, platform and warnings |

Numbers are full precision (currency and percent outputs get number formats); percentiles are those of the run's trials (Excel's PERCENTILE.INC rule), equal to `run --json` where both report one. Written with `rust_xlsxwriter` (MIT/Apache-2.0). MCP `write_report` takes `xlsx`, Python `model.report(xlsx="r.xlsx")`, and the desktop app has **File → Export workbook…**.

`oracles/check_reports.py` checks both exports with independent readers: pypdf extracts the PDF's text and openpyxl reads the workbook, and every statistic of `8ball run --json` (same seed and trials) must be there (`uv run --with pypdf --with openpyxl python oracles/check_reports.py target/debug/8ball`).

## Model diff

`8ball diff OLD NEW` says what changed between two model files (YAML, JSON or encrypted `.age`), one sentence per change: `+` added, `−` removed, `~` changed. Formatting, comments and key order are not changes.

```sh run
8ball diff crates/eightball-store/tests/fixtures/diff-old.8ball.yaml crates/eightball-store/tests/fixtures/diff-new.8ball.yaml
# => 5 added, 3 removed, 13 changed
# ~ Model name: Shop plan → Shop plan v2
# ~ Setting trials: 1000 → 5000
# + New setting seed: 42
# ~ Input price: 10 → 12
# − Removed input fee (was 20)
# ~ Assumption units (normal): sd 100 → 150
# ~ Assumption cost: triangular(min 4, mode 5, max 7) → uniform(min 4, max 7)
# ~ Formula profit: revenue - cost * units - fee → (revenue - cost * units) * (1 - tax_rate)
# ~ Data entry sales: fetch.series: RSXFS → RSAFS; prepare.1.sort.descending: (added) true; prepare.2: (added) {"drop_missing":{}}
# + New scenario boom (1 override)
# …
```

Inputs, assumptions, formulas, outputs, decisions, data entries, forecasts, estimates, scenarios and settings are compared entry by entry; every other top-level field (name, description, timeline, correlations, optimization, decision tree, grid, metadata) as a whole, with the fields inside it that changed. An assumption that keeps its distribution family lists the parameters that changed; one that changes family shows both distributions. Lists (prepare steps, correlation pairs, list inputs) are compared element by element, numbered from 0. Long values are cut at 60 characters. `--json` returns `counts` (added, removed, changed) and `changes`, each with `path` (`assumptions.units`), `kind`, `section`, `name`, `summary` (the sentence) and `detail` (the changed fields). `8ball history diff` and **History** in the desktop app use the same comparison. MCP `diff_models` (`old_path` or `old_model`, `new_path` or `new_model`) returns the `--json` output without the file names, Python `eightball.diff(old, new)` takes a `Model`, a path or model text for each side, R `eb_diff(old, new)` returns a data frame of changes, and in the desktop app **History → Diff with…** picks another model file and lists, in sentences, what changed from it to the open model.

## LAN model sharing

```sh norun serves until stopped; needs a second machine on the LAN
8ball share futura.8ball.yaml          # prints url: http://192.168.1.20:4889 and code: 482913
8ball follow http://192.168.1.20:4889 --code 482913 --out futura-shared.8ball.yaml
```

`share` serves one saved model file read-only; `follow` writes a read-only local copy (temp file + rename) and prints a line for each saved change, which arrives within about a second (long-poll `GET /v1/model?since=<version>`, file checked every 0.3 s). In the desktop, **File → Share on LAN** shares the open model's saved file and shows the URL and code (**Stop sharing** ends it); **File → Open shared model…** takes a URL and code and opens the model read-only with the banner "Following <host> — read-only", re-reading it every 2 s. Unsaved edits are not shared. **One editor at a time:** to edit, the follower uses **Make a copy** (save it under a new name); to hand over, the new editor shares that copy and the others follow it instead. There is no merging or real-time co-editing.

**Security limits.** Nothing listens unless you share. `share` binds this machine's private LAN address (or the one given by `--bind`; only private, link-local, IPv6 unique-local or loopback addresses are accepted) and drops connections from outside those ranges; `follow` refuses URLs whose host is not such an address and does not use proxy settings. Traffic is **plain HTTP**: anyone on the network path can read the model, and the pairing code is the only guard. The API has no write endpoint; request headers are capped at 8 KB and the model at 8 MiB. The code is compared in constant time, and after 10 wrong codes (from anyone) the share locks until it is started again with a new code. Encrypted `.age` models are refused, because sharing would send their plaintext. There is no mDNS discovery: followers type the URL. Tested with both processes on one machine (127.0.0.1), not yet between two machines.
