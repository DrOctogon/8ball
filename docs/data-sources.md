# Data sources

8ball fetches public time series from a short list of admitted sources (`8ball fetch`, MCP `fetch_data`, Python `fetch()`, and `fetch:` on a model's data entries). This page is the admission gate and the list. The same table is in code (`eightball_connectors::catalog()`); a test fails if a source is missing here.

## Admission gate

A source is admitted only if all of these hold:

1. **Primary publisher.** The data comes from the organisation that produces it (a statistics office, central bank, regulator or international body), not a re-seller or scraper. The market-data vendors below (Alpha Vantage, Polygon, Tiingo) predate the gate and are kept because the user brings their own key and account with the vendor.
2. **Terms allow programmatic use.** The publisher's terms permit automated downloads for the user's own analysis.
3. **Free, or the publisher's own free key.** No paid tier is needed; when a key is needed it is the publisher's own free key, stored with `8ball credentials set` or an environment variable.
4. **Time-series shaped.** The API returns dated observations that map to `date,value` (or `id,timestamp,value`) without scraping.
5. **Stable API.** A documented, versioned or long-standing endpoint that answers non-browser clients (no browser challenge; see the e20 spike).

## Admitted sources

| Source | Publisher | Terms | Key | Rate limit (8ball's minimum gap) | Attribution | Licence | Update cadence |
|---|---|---|---|---|---|---|---|
| `fred` | Federal Reserve Bank of St. Louis (FRED) | https://fred.stlouisfed.org/docs/api/terms_of_use.html | optional `FRED_API_KEY` (without it, the public CSV download) | 120 requests/min with a key (500 ms) | Source: Federal Reserve Bank of St. Louis, FRED, https://fred.stlouisfed.org/ | FRED terms of use; third-party series may carry their own copyright | per series, mostly monthly (31 days) |
| `alfred` | Federal Reserve Bank of St. Louis (ALFRED), via `fred` with `vintage` | https://fred.stlouisfed.org/docs/api/terms_of_use.html | none (keyless CSV); with the optional `FRED_API_KEY`, the FRED API's real-time period | as FRED (500 ms) | Source: Federal Reserve Bank of St. Louis, ALFRED, https://alfred.stlouisfed.org/ | FRED terms of use; third-party series may carry their own copyright | per series (31 days) |
| `world_bank` | World Bank | https://www.worldbank.org/en/about/legal/terms-of-use-for-datasets | none | not published (500 ms) | Source: World Bank, World Development Indicators, https://data.worldbank.org/ | CC BY 4.0 | yearly (365 days) |
| `edgar` | U.S. Securities and Exchange Commission (EDGAR) | https://www.sec.gov/os/accessing-edgar-data | none; set `EIGHTBALL_CONTACT` (the SEC asks for a contact in the User-Agent) | 10 requests/s (100 ms) | Source: U.S. Securities and Exchange Commission, EDGAR, https://www.sec.gov/edgar | U.S. government public data | quarterly filings (92 days) |
| `alpha_vantage` | Alpha Vantage | https://www.alphavantage.co/terms_of_service/ | `ALPHAVANTAGE_API_KEY` | free tier 25 requests/day (12 s) | Data provided by Alpha Vantage, https://www.alphavantage.co/ | Alpha Vantage terms of service (no redistribution) | daily (1 day) |
| `polygon` | Polygon.io | https://polygon.io/terms | `POLYGON_API_KEY` | free tier 5 requests/min (12 s) | Data provided by Polygon.io, https://polygon.io/ | Polygon.io terms of service (no redistribution) | daily (1 day) |
| `tiingo` | Tiingo | https://www.tiingo.com/about/terms | `TIINGO_API_KEY` | free tier hourly and daily quotas (1 s) | Data provided by Tiingo, https://www.tiingo.com/ | Tiingo terms of service (no redistribution) | daily (1 day) |
| `sdmx_ecb` | European Central Bank (ECB Data Portal), via `sdmx` with `agency: ecb` | https://www.ecb.europa.eu/stats/ecb_statistics/governance_and_quality_framework/html/usage_policy.en.html | none | not published; transient 503s seen (500 ms) | Source: ECB statistics, https://data.ecb.europa.eu/ | free reuse including commercial, source quoted | per dataflow; FX reference rates daily (1 day) |
| `sdmx_eurostat` | Eurostat, via `sdmx` with `agency: eurostat` | https://ec.europa.eu/eurostat/web/main/help/copyright-notice | none | not published (500 ms) | Source: Eurostat, https://ec.europa.eu/eurostat | CC BY 4.0 | per dataset, mostly monthly (31 days) |
| `sdmx_imf` | International Monetary Fund, via `sdmx` with `agency: imf` | https://www.imf.org/external/terms.htm | none | not published (1 s) | Source: International Monetary Fund, IMF Data, https://data.imf.org/ | IMF terms of use (copyright IMF; check reuse terms for your purpose) — terms page not re-read (blocks non-browser clients) | per dataset, CPI monthly (31 days) |
| `sdmx_bis` | Bank for International Settlements, via `sdmx` with `agency: bis` | https://www.bis.org/terms_conditions.htm | none | not published (500 ms) | Source: BIS, https://data.bis.org/ | BIS terms and conditions — page not re-read (script-rendered) | per dataset (31 days) |
| `bls` | U.S. Bureau of Labor Statistics | https://www.bls.gov/developers/termsOfService.htm | optional `BLS_API_KEY` (free registration) | keyless 25 queries/day and 10 years per query; with a key 500/day and 20 years (1 s) | Source: U.S. Bureau of Labor Statistics, https://www.bls.gov/ | U.S. government public domain | monthly (31 days) |
| `treasury` | Bureau of the Fiscal Service, U.S. Department of the Treasury | https://fiscaldata.treasury.gov/api-documentation/ | none | not published; first response can be slow (500 ms) | Source: U.S. Treasury, Fiscal Data, https://fiscaldata.treasury.gov/ | U.S. government public domain | per dataset (31 days) |
| `fx` | European Central Bank euro reference rates, served by Frankfurter (open-source service) | https://frankfurter.dev/license/ | none | not published (500 ms) | Source: European Central Bank euro foreign exchange reference rates, via Frankfurter (https://frankfurter.dev/) | ECB statistics usage policy (free reuse including commercial, source quoted); Frankfurter is MIT-licensed open source | business days (1 day) |
| `holidays_nager` | Nager.Date (nager.at), via `holidays` with `provider: nager` | https://date.nager.at/legal/termsofservice | none | not published (500 ms) | Public holidays from Nager.Date, https://date.nager.at/ | Nager.Date terms of service: free for private and non-profit use; **commercial use requires sponsoring nager.at** (the code is MIT) | yearly (365 days) |
| `holidays_govuk` | UK Government (GOV.UK bank holidays), via `holidays` with `provider: govuk` | https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/ | none | not published (500 ms) | Contains public sector information licensed under the Open Government Licence v3.0 (GOV.UK bank holidays, https://www.gov.uk/bank-holidays) | Open Government Licence v3.0 | yearly (365 days) |
| `nasa_power` | NASA Langley Research Center (POWER Project) | https://power.larc.nasa.gov/docs/referencing/ | none | not published; answers 429 when overloaded (1 s) | Source: NASA Langley Research Center (LaRC) POWER Project, https://power.larc.nasa.gov/ | U.S. government public domain; cite the POWER Project (service, version, date accessed) | daily; the latest days are fill values until processed (1 day) |
| `open_meteo` | Open-Meteo | https://open-meteo.com/en/terms | optional `OPEN_METEO_API_KEY` (paid subscription; uses the `customer-` endpoints) | free tier under 600 calls/min, 5,000/hour, 10,000/day (200 ms) | Weather data by Open-Meteo.com, https://open-meteo.com/ | CC BY 4.0 data; free API tier is non-commercial only — commercial use needs an API key (subscription) | daily (1 day) |
| `eia` | U.S. Energy Information Administration | https://www.eia.gov/about/copyrights_reuse.php | `EIA_API_KEY` (free registration at https://www.eia.gov/opendata/register.php) | not published; keys over the hourly/per-second tolerance are suspended for a while (500 ms) | Source: U.S. Energy Information Administration, https://www.eia.gov/ | U.S. government public domain (EIA asks for "Source: U.S. Energy Information Administration (date)") | per route, mostly monthly (31 days) |
| `gb_carbon` | National Energy System Operator (Carbon Intensity API) | https://carbonintensity.org.uk/ | none | not published; at most 31 days per request, 8ball asks for 14 (500 ms) | Source: National Energy System Operator, Carbon Intensity API, https://carbonintensity.org.uk/ | CC BY 4.0 | half-hourly, read as daily means (1 day) |
| `url` | the URL's publisher (user-chosen) | https://github.com/DrOctogon/8ball/blob/main/docs/data-sources.md#generic-url-source | none; URLs with credentials are refused | the publisher's (500 ms) | `Data from <url> (check the publisher's terms)` | the publisher's terms — the user is responsible (see [Generic URL source](#generic-url-source)) | none (no staleness check) |
| `pageviews` | Wikimedia Foundation | https://foundation.wikimedia.org/wiki/Policy:Wikimedia_Foundation_API_Usage_Guidelines | none; Wikimedia asks for a descriptive User-Agent with a contact (set `EIGHTBALL_CONTACT`) | not published; no high-rate or concurrent requests (100 ms) | Source: Wikimedia Foundation pageviews, https://wikimedia.org/api/rest_v1/ | CC0 (Wikimedia analytics datasets, https://dumps.wikimedia.org/legal.html) | daily (1 day) |
| `prometheus` | Your own Prometheus-compatible server | https://prometheus.io/docs/prometheus/latest/querying/api/ | optional `bearer_token_env` (a credential name) | your server (no gap) | Prometheus query_range evaluations from a user-selected server | Your own data | none (no staleness check) |

OECD (`sdmx.oecd.org`) is not admitted: its API answers non-browser clients with a Cloudflare challenge (403). Many OECD series are also published by the IMF, Eurostat or BIS.

`fx` and the holiday providers are not primary publishers: Frankfurter serves the ECB's reference rates unchanged (also available from `sdmx_ecb`, flow `EXR`), and Nager.Date compiles national calendars. Frankfurter's `api.frankfurter.app` now redirects to `api.frankfurter.dev/v1` (the ECB-only API, deprecated in favour of v2 but kept available), which 8ball calls directly. For commercial work in the UK prefer `provider: govuk` (OGL).

`alfred` is `fred` with `vintage: YYYY-MM-DD`: the values as published on that date. Without a key 8ball reads `alfred.stlouisfed.org/graph/alfredgraph.csv?id=SERIES&vintage_date=DATE`; checked live (GDPC1, 2026-12): a date between two releases returns the latest release on or before it (2019-12-31 gives the 2019-12-20 values; the column is still named `GDPC1_20191231`), and a date before the first vintage, or an unknown series, is a 404. With `FRED_API_KEY` it reads the FRED API with `realtime_start` = `realtime_end` = the date, which means the same.

## Generic URL source

`{source: url, url, format: csv|json, json_path?, time, value}` (CLI `8ball fetch url`) reads one series from any CSV or JSON file on the web: open-data portals, Our World in Data charts, a publisher's one-off file. It is not admitted through the gate above: **you choose the publisher, so you are responsible for checking and following its terms** (licence, attribution, rate limits). The snapshot metadata records the URL and the attribution `Data from <url> (check the publisher's terms)`; add the publisher's own attribution where you publish results.

- `https://` only (`http://` only for `localhost`/`127.0.0.1`, for testing). Redirects are followed.
- No credentials: URLs with a user name or password, or with a query parameter named like a credential (`key`, `sig`, or containing `token`, `apikey`, `api_key`, `password`, `secret`, `signature`), are refused, because the URL is stored in the snapshot metadata. Use a dedicated connector with a key setting, or download the file yourself.
- Responses larger than 64 MiB are refused.
- CSV: the first row is the header; `time` and `value` name the columns.
- JSON: `json_path` is a dotted path to an array of objects, with optional `[n]` and `[*]` steps (`data.items[*]`, `results[0].observations`); without it the file itself must be the array. `time` and `value` name fields of each object.
- Values may be numbers or numeric strings; anything else (empty, `null`, `n/a`) is a missing value.
- Times must be ISO-like (`2024`, `2024-03`, `2024-03-01`, `2024-03-01T05:00`) so rows sort by date; other formats (`03/01/2024`) are refused.

Worked examples (checked 2026-12-04):

```sh
# Our World in Data (CC BY 4.0; cite "Our World in Data" and the underlying source named on the chart page)
8ball fetch url --url "https://ourworldindata.org/grapher/co2-emissions-per-capita.csv?v=1&csvType=filtered&useColumnShortNames=true&country=~GBR" \
  --time year --value emissions_total_per_capita

# data.gov: "Gasoline Retail Prices Weekly Average by Region" (NY Open Data, listed at
# https://catalog.data.gov/dataset/gasoline-retail-prices-weekly-average-by-region-beginning-january-2017),
# read through the portal's CSV resource endpoint, which gives ISO dates
8ball fetch url --url 'https://data.ny.gov/resource/nqur-w4p7.csv?$select=date,new_york_state_average_gal&$order=date&$limit=5000' \
  --time date --value new_york_state_average_gal
```

## Politeness and keys

- Every request carries `User-Agent: 8ball/<version> (<EIGHTBALL_CONTACT>)`.
- Requests to one source are spaced by at least its minimum gap (per process).
- A `429 Too Many Requests` or `503 Service Unavailable` answer is retried up to 3 tries in total, waiting for `Retry-After` (seconds, at most 60) or 1 s then 2 s. Prometheus requests (your own server) are not retried.
- Keys come only from the OS keychain (`8ball credentials set`) or the environment. They are never written to snapshots, snapshot metadata, model files or logs, and are removed from error messages.

## Snapshots and refresh

A data entry can name the request it was fetched with. Its `source` file is then the snapshot: runs, validation and reports only read the file and never touch the network.

```yaml
data:
  cpi:
    source: data/cpi.csv          # the snapshot (written by refresh)
    time: date
    value: cpi
    fetch: { source: fred, series: CPIAUCSL }
    max_age_days: 45              # optional; default: twice the source's update cadence
    units: index 1982-1984=100    # optional overrides of what the connector reports
    adjustment: sa                # sa | nsa | unknown
```

Refresh rewrites the snapshot from the request:

- CLI: `8ball data refresh MODEL [NAME...]` (all fetch-backed entries by default; `--json` for machine output)
- MCP: `refresh_data` with `path` (or `model` and `base_dir`) and optional `names`
- Python: `Model.load("model.8ball.yaml").refresh_data(names=None)`
- Desktop: **Refresh data** in the Time series view (**Forecasting → Time series**), for a model forecast whose data entry has `fetch:`

Each refresh writes the CSV (`date,<value column>`; `id,timestamp,value` for Prometheus) and a sidecar `<source>.meta.json`:

| Field | Meaning |
|---|---|
| `request` | the `fetch:` request (it never holds a key) |
| `url` | the request URL without credentials |
| `fetched_at` | UTC time, RFC 3339 |
| `sha256` | SHA-256 of the CSV bytes |
| `units`, `adjustment` (`sa`, `nsa`, `unknown`), `currency`, `frequency` | from the data entry when set, else from the connector when it knows them |
| `attribution`, `licence`, `cadence_days` | from the source's row above |
| `description` | what the connector says the series is (holiday calendars list the holiday names) |
| `vintages_sha256` | SHA-256 of `<source>.vintages.csv`, when a forecast backtests the entry on vintages (below) |

Checks on `8ball validate`, `8ball run` and every other run:

- a `fetch:` entry whose snapshot file is missing is an error (`E015`) that names `8ball data refresh MODEL NAME`;
- a snapshot older than `max_age_days`, else twice the source's cadence, is a warning (`W008`);
- a CSV whose SHA-256 differs from its metadata (edited by hand) or that has no metadata is a warning (`W009`);
- for an entry backtested with `vintages: true`, a missing `<source>.vintages.csv` is an error (`E015`) and one that does not match `vintages_sha256` a warning (`W009`).

The attribution of every fetch-backed entry is printed in the `8ball run` footer, in the HTML report and in the run JSON (`attribution`). Models without `fetch:` entries give the same results as before.

## Preparing data

A data entry's `prepare:` lists steps that clean and reshape the table after it is read (after the fetch snapshot is read, before `resample`). The file is never changed: every run, refresh or new file re-runs the same steps, so results are reproducible.

```yaml
data:
  west_sales:
    source: data/store-sales.csv
    time: month
    value: units
    prepare:
      - filter: { column: region, equals: West }        # or in: [West, North] / not_in: [...]
      - compute: { name: units, expr: units * pack_size }
      - aggregate: { by: [month], columns: { units: { column: units, how: sum } } }
      - sort: { by: [month] }
```

| Step | Form | What it does |
|---|---|---|
| `compute` | `{name, expr}` | New column (or replaces `name`) from an 8ball formula over the columns, row by row: `(price - cost) / price`, `IF(units > 8, 1, 0)`, `ROUND(x, 2)`. Missing values are NaN; results that are not finite (division by zero) are missing. |
| `recode` | `{column, name?, map: {old: new}, default?}` | Replaces values by the map, matched on the cell's text (`10`, not `10.0`). Unmatched values get `default`, else stay. `name` writes a new column instead of replacing `column`. |
| `recode` | `{column, name?, bins: [edges], labels: [...], default?}` | Bins numbers: a value in `(edges[i], edges[i+1]]` gets `labels[i]` (right-closed, like `pandas.cut`). Values outside the edges get `default`, else are missing. |
| `filter` | `{expr}` | Keeps rows where the formula is true (non-zero). A comparison with a missing value is false (`<>` is true). |
| `filter` | `{column, equals \| in \| not_in}` | Keeps rows whose text equals the value / is in the list / is not in it. Exact and case-sensitive; missing never matches (so `not_in` drops missing rows too). |
| `sort` | `{by: [cols], descending?}` | Stable sort (ties keep file order); missing values last in either direction; numbers before text. |
| `aggregate` | `{by: [cols], columns: {out: {column, how}}}` | One row per distinct `by` combination, in first-seen order (missing is a group of its own). `how`: `sum`, `mean`, `min`, `max`, `median` (numbers; missing skipped; a group with no values is missing), `count` (non-missing values), `first`, `last` (first/last non-missing value). |
| `pivot_wider` | `{id, names_from, values_from}` | Long to wide: one row per distinct `id` (a column or a list), one new column per distinct value of `names_from` (first-seen order) holding `values_from`. Other columns are dropped. Two rows with the same id and name are an error. |
| `pivot_longer` | `{id, columns?, names_to, values_to}` | Wide to long: each of `columns` (default: every column not in `id`) becomes rows with its name in `names_to` and its value in `values_to`, column by column. |
| `rename` | `{old: new}` | Renames columns. |
| `select` | `[cols]` | Keeps these columns in this order. |
| `drop_missing` | `{columns?}` | Drops rows with a missing value in any of `columns` (default: any column). |
| `fill_missing` | `{column, value}` or `{column, method}` | Fills missing values with `value` (number or text), or `method: previous` (last value carried forward), `next` (next value carried back) or `mean` (the column's mean). |

Expressions are 8ball formulas (the language of `formulas:`), so they are numeric: a column name in an expression must be a valid name (rename others first), and a text column (most values not numbers, dates included) cannot be used in a calculation. To test text, use `filter` with `column`/`equals`/`in`/`not_in`, or `recode` it into a number with `name:`.

**Errors name the step and column**, e.g. `data 'sales': prepare step 2 (sort): no column 'unit' (have: region, month, units)`. `8ball validate` checks each step's form (`E012` at `data.<name>.prepare[i]`); columns are checked when the data is read. `vintages: true` backtests refuse an entry with `prepare:` (the as-published values are read raw).

The same steps in pandas (fixtures `oracles/fixtures/prepare.json` from `oracles/gen_prepare.py`, matched exactly, floats to 1e-12): `compute` is `DataFrame.eval`; `recode` is `Series.map` with a default or `pandas.cut(right=True)`; `filter` is boolean indexing (`not_in` is `s.notna() & ~s.isin(...)`); `sort` is `sort_values(kind="stable", na_position="last")`; `aggregate` is `groupby(by, sort=False, dropna=False).agg(...)` with `sum(min_count=1)`; `pivot_wider` is `pivot` with rows and columns in first-seen order; `pivot_longer` is `melt`; `drop_missing` is `dropna(subset=...)`; `fill_missing` is `fillna`, `ffill`, `bfill` or `fillna(mean())`.

Try steps outside a model, or see what a run reads:

- `8ball data prepare FILE --steps steps.yaml [-o out.csv] [--sheet S] [--json]` runs a YAML list of steps on a file and writes CSV (rows in → out per step on stderr). Text that a spreadsheet would run as a formula (`=`, `+`, `-`, `@` first) is refused in the CSV.
- `8ball data preview MODEL ENTRY [--rows N]` prints rows in → out per step and the first rows of a data entry as runs read it.
- The desktop **Data → Prepare** view: choose a model data entry (or a file), add, reorder and remove steps with a form for each kind, and see the first 20 rows and rows in → out per step update as you type; **Save steps to model** writes the entry's `prepare:`. The **Forecasting → Time series** view reads a model forecast's data entry (and `events_from` entries) with their steps.
- MCP `prepare_data` (a `file`, or a model with `entry`; `steps` replace the entry's; `rows` limits the rows returned), Python `eightball.prepare(path, steps, rows=None)` and `Model.preview_data(entry, steps=None, rows=None)` return `columns`, `rows`, `total_rows` and `steps` (rows in → out); R `eb_data_prepare(data, steps)` and `eb_data_preview(model, entry, rows)` return them as a data frame.

## Aligning frequencies

Fetched series rarely share a calendar: daily sales, monthly CPI, weekly fuel prices. Two tools line them up.

### `resample:` on a data entry

```yaml
data:
  sales:
    source: data/daily-sales.csv
    time: date
    value: units
    resample: { to: monthly, how: sum }    # to: daily | weekly | monthly | quarterly | yearly
                                           # how: sum | mean | last | first | max | min
  fuel:
    source: data/fuel.csv
    time: date
    value: price
    resample: { to: weekly, how: mean, week_end: fri }   # mon … sun, default sun
```

The series is downsampled when it is read, for forecasts and regressors (`8ball validate` rejects it on a hierarchy forecast's entry, with `vintages`, and `week_end` without `to: weekly`; `events_from` reads the raw dates). Rules:

- **Calendar periods, labelled `YYYY-MM-DD`.** Weeks are labelled by their **last** day (`week_end`, default Sunday); months, quarters (January, April, July, October) and years by their **first** day, the same period-start convention the connectors write. A daily row belongs to the period that contains its date (time of day is ignored).
- **Missing stays missing.** Missing values are skipped. A period inside the range with no values (a gap in the file, or only empty cells) is missing, not zero, for every `how`, including `sum`; the forecast fills it like any missing value. The range runs from the period of the first row to the period of the last.
- **`first`/`last`** are the first and last non-missing values by date (file order within a day).
- **No upsampling.** Resampling to a finer frequency than the data's (monthly to daily) is refused with an error; the same frequency is allowed (to merge duplicate days or move week ends).

The same rules in pandas (the test fixtures in `oracles/fixtures/resample.json` come from `oracles/gen_resample.py`, matched to 1e-12):

| `to` | pandas rule | label |
|---|---|---|
| `daily` | `'D'` | the date |
| `weekly` | `'W-SUN'` (`'W-MON'` … with `week_end`) | week's last day (pandas default for `W-*`) |
| `monthly` | `'MS'` | first day of the month |
| `quarterly` | `'QS'` (`'QS-JAN'`) | first day of the quarter |
| `yearly` | `'YS'` | 1 January |

`how: sum` is `resample(rule).sum(min_count=1)` (plain `.sum()` gives 0 for empty periods); the others are `.mean()`, `.first()`, `.last()`, `.max()`, `.min()`. Note pandas' `'M'`/`'ME'`, `'Q'` and `'Y'` label by period **end**: use the start rules above to compare.

Ad hoc, outside a model: `8ball data resample FILE --time COL --value COL --to monthly --how mean [--week-end sun] [--sheet S] [--out FILE]` writes `<time>,<value>` CSV (`--json` for the series); MCP `resample_data` (`file`, `to`, `how`, optional `time`, `value`, `sheet`, `week_end`), Python `eightball.resample(path, to, how, ...)` and R `eb_data_resample(data, to, how, ...)` return the same series. MCP `forecast_data` and Python `forecast(..., resample={"to": "monthly", "how": "sum"})` resample the series and its regressor columns before forecasting (not for panels). In the desktop app, **Data → Resample** resamples a file ad hoc and exports the CSV; a data entry's `resample` is set in the model file (the Time series view reads the file with the entry's `prepare:` steps, without resampling).

### Regressors from other data entries (as-of join)

```yaml
forecasts:
  sales_fc:
    series: sales                 # monthly, labelled 2024-01-01, 2024-02-01, …
    horizon: 12
    regressors: [{ series: cpi }] # another entry with its own dates
```

A regressor whose dated rows are not the series' rows, and whose row count differs from the series', is aligned by date: each period of the series takes the **latest regressor value dated on or before the period's label** (no look-ahead; `pandas.merge_asof(left, right, on="date", direction="backward")`). Periods before the regressor's first row are missing; a missing regressor value is taken as missing; of several rows on one date the last wins. `lag` then shifts the aligned values by whole periods as before. Mind the labels: with period-start labels a monthly regressor labelled at month end (`2024-01-31`) is first used for February.

Regressors are used row for row as before (so existing models give bit-identical results) when they have exactly the same labels as the series, when their labels start with the series' labels (known-future rows after it), when either side has no `time` column, or when they have **the same number of rows** as the series. In that last case with different dates the pairing is in order, not by date, and `W012` says so: give both the same dates, or resample both, to match by date.

Known future values keep working: for `chronos_model: chronos-2-small` the join continues past the last period of the series for up to `horizon` periods, while the regressor has rows dated on or before each future period's label (covariates that end earlier are refused as before). Other methods forecast each regressor themselves and use only the aligned history.

### Warnings

`8ball validate`, every run (`warnings`) and MCP `validate_model` warn, for each forecast regressor:

- `W010` when the series and the regressor both have known **units** and they differ, or both have a known **seasonal adjustment** (`sa`/`nsa`) and it differs. Units and adjustment come from the data entry (`units:`, `adjustment:`), else its snapshot metadata.
- `W011` when the regressor is **coarser** than the series (monthly CPI against weekly sales) and the regressor has no `resample:`: the as-of join repeats each value until the next, so consider resampling the series to the regressor's frequency. Frequencies are inferred from the dates after any resampling.
- `W012` when the regressor has dates, as many rows as the series, but different dates: rows are paired in order (as before v3), not by date.

## Holidays as forecast events

A forecast can take its events from a data entry of dates, such as fetched holidays:

```yaml
data:
  sales: { source: data/sales.csv, time: month, value: units }
  holidays:
    source: data/us-holidays.csv  # date,holiday (value 1)
    time: date
    value: holiday
    fetch: { source: holidays, country: US, from_year: 2018, to_year: 2027 }
forecasts:
  sales_fc:
    series: sales
    horizon: 12
    events_from: holidays         # or a list of data entries
```

Each `events_from` entry is one event, named after the entry. Every dated row (a row whose value is 0 is skipped) is an occurrence in the period of the forecast series that contains the date: the same date for daily data (a holiday on a day the series has no row is ignored), the containing week, month or quarter otherwise. Dates outside the history and the horizon are ignored, and several dates in one period are one occurrence. The occurrences then work exactly like an explicit `events:` entry with those periods: they are excluded from fitting, their average effect is estimated, and it is added back where they fall in the horizon (the results are bit-for-bit those of the equivalent `events:` list). All holidays of one entry share one effect; for separate effects, split them into several entries. `8ball validate` rejects an unknown entry or one without `time`; like `events`, `events_from` is not available with `rolling_windows` validation or hierarchies.

Outside a model: `8ball forecast data.csv --events-from us-holidays.csv` (repeatable; the event is named after the file), MCP `forecast_data` with `events_from` (a file path or a list), Python `forecast(..., events_from="us-holidays.csv")`, and the desktop Time series view (**+ Events from data…** lists the model's dated data entries).

## As-known-then backtests (ALFRED vintages)

Statistics get revised, so a backtest on today's values flatters a forecast: each window is fitted on numbers its forecaster never saw. For a series fetched from FRED, `vintages: true` on a `holdout` or `rolling_windows` validation fits every window on the values as published at the time:

```yaml
data:
  gdp: { source: data/gdp.csv, time: date, value: gdp, fetch: { source: fred, series: GDPC1 } }
forecasts:
  gdp_fc:
    series: gdp
    horizon: 4
    validation: { kind: rolling_windows, size: 8, stride: 2, vintages: true }
```

- **Cut-off.** A window's cut-off is the date of its first held-out period (`holdout`: the first of the last `size` periods; `rolling_windows`: every `stride`-th of the last `size`).
- **Refresh.** `8ball data refresh` fetches, besides the snapshot, the ALFRED vintage on or before every cut-off (one request each, spaced like every FRED request) and writes them to `<source>.vintages.csv` (`cutoff,date,value`), recording its SHA-256 in the metadata (`vintages_sha256`). Changing `size` or `stride`, or a refresh that adds periods, moves the cut-offs: refresh again (a run without a vintage for a cut-off stops and names the refresh command).
- **Fit.** The window at each cut-off is fitted on that vintage, matched to the snapshot's periods by date. Periods the vintage does not have yet (publication lag: on 2019-01-01 the 2018 Q4 GDP estimate was not out) are missing and filled like any missing value (carried forward at the end). Errors are still scored against today's values, and the final forecast uses today's values.
- **Reports.** The run summary (`forecasts[].backtest_vintages`), the `8ball run` note (`backtest on as-published vintages` or `backtest on revised data`), the HTML report and the desktop **Results → Distribution** **Forecasts** table (column **Backtest data**) say whether a validated forecast was backtested on vintages; a FRED-backed forecast validated on today's values is flagged as backtested on revised data (other sources have no vintages to switch to, so they get no flag).
- **Limits.** Only FRED series have vintages (no other admitted publisher serves as-of values, see the e20 spike); `vintages` is set in the model file (the desktop Time series view previews the backtest on today's values). Revisions can be large: GDPC1 was rebased from 2012 to 2017 dollars in 2023, so a 2019 vintage is about 8% below today's values for the same quarter.

## Enrichment workflows

To add public data to a model: pick a source, add a fetch-backed data entry, refresh it, then use it.

1. **Pick a source.** `8ball data sources` (`--json` for the full rows), MCP `list_data_sources`, Python `eightball.data_sources()` or **Data → Data sources** in the desktop list every row of the table above: publisher, whether a key is needed (`none`, `optional`, `required`, and its credential name), licence, attribution, cadence and an example request. Check the licence for your purpose: the Open-Meteo free API tier and Nager.Date are non-commercial (use `nasa_power` for weather and `holidays` with `provider: govuk` for UK bank holidays in commercial work).
2. **Add a fetch-backed entry** (`fetch:` with the request, `source:` the snapshot path; see [Snapshots and refresh](#snapshots-and-refresh)) and **refresh** it (`8ball data refresh`, MCP `refresh_data`, `Model.refresh_data()`).
3. **Use it**: as a forecast `series` behind a `from_forecast` assumption, as `regressors`, or as `events_from`; align frequencies with `resample` and check `W010`/`W011`/`W012` ([Aligning frequencies](#aligning-frequencies)).
4. **Credit it**: runs print the attribution of every fetch-backed entry; keep it where you publish results.

The desktop catalog (**Data → Data sources**, also reached from **Data sources…** in the Time series view) lists the sources, prefills a JSON request with the chosen source's example (a JSON text area, not a per-field form), previews the first rows fetched (nothing is written), and **Add to model and refresh** adds the entry (name and snapshot path, `time: date`, `value:` the entry name) and writes its snapshot next to the saved model.

For agents, the MCP prompt `enrich_model` (arguments `model_path`, optional `goal`) walks through the same steps with `list_data_sources`, `fetch_data`, `refresh_data`, `validate_model` and `run_simulation`.

### Templates

Fourteen templates show the patterns. Each ships its snapshot and metadata in `templates/data`, so it runs offline and gives the same results for its seed; `8ball data refresh` fetches the data again. Their entries set `max_age_days: 3650` so the frozen example snapshots do not warn as stale (`W008`); remove it in your own copy.

| Template | Source and pattern | Snapshot (fetched 2026-12-04 unless stated) |
|---|---|---|
| `fx-exposed-cash-flow` | `fx` EUR/USD, daily rates `resample`d to monthly means, forecast 12 months; USD value of EUR revenue, partly hedged, with a budget certainty | `eur-usd.csv`: ECB reference rates via Frankfurter, business days 2022-01-03 … 2026-11-30 (1,257 values) |
| `weather-driven-demand` | `nasa_power` daily temperature (monthly mean) as a regressor of daily sales (monthly sum), multiple linear regression; winter-quarter contract | `chicago-temperature.csv`: NASA POWER T2M at 41.88, −87.63, daily 2023-01-01 … 2026-11-30 (1,430 values); sales `daily-drinks-demand.csv` are synthetic (formula in the template) |
| `holiday-aware-sales` | `holidays` with `provider: govuk` as `events_from` of daily sales; December forecast with two bank holidays | `uk-bank-holidays.csv`: GOV.UK England and Wales bank holidays 2024–2026 (24 dates, OGL v3.0); sales `daily-shop-sales.csv` are synthetic |
| `cpi-indexed-contract` | `bls` CPI-U (CUUR0000SA0, not seasonally adjusted) forecast 36 months; total value of a CPI-indexed contract with percentiles | `cpi-u.csv`: BLS monthly 2018-01 … 2026-10 (106 months; October 2025 was not published and is empty) |
| `beauty-ingredient-cost-risk` | `bls` PPI for flavor and perfume materials (WPU061403997, not seasonally adjusted) and `fx` EUR/USD (monthly means), both forecast 12 months and correlated; gross margin at risk (VaR/CVaR) of a fragranced body-care brand, with a forward and fixed-price-contract hedge chosen under a CVaR floor | `ppi-fragrance-materials.csv`: BLS monthly 2018-01 … 2026-10 (106 months); EUR/USD shares `eur-usd.csv` with `fx-exposed-cash-flow` |
| `winery-frost-yield-risk` | `nasa_power` daily minimum temperature (T2M_MIN); frost nights (≤ 0 °C) in March-April per season, counted from the snapshot (checked by `crates/eightball-cli/tests/winery_templates.rs`), as an empirical distribution drawn per year | `napa-daily-min-temperature.csv`: NASA POWER T2M_MIN at 38.30, −122.29 (Napa), daily 1996-01-01 … 2025-12-31 (10,958 values), fetched 2026-12-08 |
| `winery-packaging-cost-lock` | `bls` PPI for glass container manufacturing (PCU327213327213, not seasonally adjusted) forecast 12 months; glass budget variance with a fixed-price-contract share chosen under a CVaR floor | `ppi-glass-containers.csv`: BLS monthly 2016-01 … 2026-10 (130 months), fetched 2026-12-08 |
| `beverage-ingredient-cost-risk` | `bls` PPI for aluminum cans and can components (WPU103103) and refined sugar products (WPU0253), both not seasonally adjusted, forecast 12 months; gross profit at risk (VaR/CVaR) of a drink brand, with can contract and sugar forward shares chosen under a CVaR floor | `ppi-aluminum-cans.csv` and `ppi-refined-sugar.csv`: BLS monthly 2018-01 … 2026-10 (106 months each), fetched 2026-12-08 |
| `re-res-single-family-rental` | `fred` MORTGAGE30US (Freddie Mac PMMS), USSTHPI (FHFA all-transactions house price index) and RRVRUSQ156N (Census rental vacancy rate); the latest rate centres the mortgage rate, the 1997-2026 third-quarter yearly HPI changes are an empirical distribution drawn per year, the vacancy range is the rate's 10-year low, latest value and record (all checked against the snapshots by `crates/eightball-cli/tests/real_estate_templates.rs`) | `mortgage-rate-30y.csv`: weekly 1971-04-02 … 2026-12-03; `fhfa-house-price-index.csv`: quarterly 1975 Q1 … 2026 Q3; `rental-vacancy-rate.csv`: quarterly 1956 Q1 … 2026 Q3; all fetched 2026-12-08 without a key (FRED CSV) |
| `re-res-small-multifamily-value-add`, `re-res-rent-vs-buy` | the same FRED snapshots: rental vacancy (value-add), the latest PMMS rate and FHFA yearly changes (rent vs buy) | as above |
| `re-res-build-to-rent` | `fred` WPUIP2311001, BLS PPI for net inputs to residential construction (goods), not seasonally adjusted; the 2001-2026 October-to-October changes are an empirical distribution of cost escalation; plus the rental vacancy snapshot | `ppi-residential-construction-inputs.csv`: monthly 1986-06 … 2026-10, fetched 2026-12-08 from FRED (the BLS API's daily limit had been reached) |
| `re-com-industrial-development` | `fred` PCU236221236221, BLS PPI for new warehouse building construction, not seasonally adjusted, forecast 12 months (damped trend, chosen on a 12-month holdout); hard-cost escalation is the forecast's 12-month mean over the latest value | `fred-ppi-warehouse-construction.csv`: monthly 2004-12 … 2026-10, fetched 2026-12-08 |
| `re-com-refinance-rate-risk` | `fred` GS10, 10-year Treasury constant maturity (monthly average, percent), forecast 24 months (single exponential smoothing, chosen on a 24-month holdout); the last forecast month is the Treasury at the loan's maturity | `fred-gs10.csv`: monthly 1953-04 … 2026-11, fetched 2026-12-08 |
