# Data

Fetch, prepare and resample data. The admitted public sources, data preparation and frequency alignment are described in [data sources](../data-sources.md).

## Public data sources

See [data sources](../data-sources.md): every admitted source with its terms, keys and licence, fetch-backed data entries, [preparing data](../data-sources.md#preparing-data) and [aligning frequencies](../data-sources.md#aligning-frequencies).

Fetched-data templates (snapshots included, see [data sources](../data-sources.md#templates)): `fx-exposed-cash-flow`, `weather-driven-demand`, `holiday-aware-sales`, `cpi-indexed-contract`, `beauty-ingredient-cost-risk`.

## Import monitoring metrics

This command explicitly contacts your server; it is not required for the offline examples above:

```sh norun contacts a metrics server
8ball fetch prometheus --endpoint http://127.0.0.1:8428 --query 'up' \
  --start 1704067200 --end 1704070800 --step 60 --out metrics.csv
8ball forecast metrics.csv --id id --time timestamp --value value --horizon 12
```

Python:

```python
from eightball import fetch

metadata = fetch("prometheus", "metrics.csv", endpoint="http://127.0.0.1:8428",
                 query="up", start=1704067200, end=1704070800, step=60)
```

MCP: `fetch_data` with `request: {source: "prometheus", endpoint, query, start, end, step}` and `output: "metrics.csv"`.

Each unique label set becomes a canonical JSON identifier. CSV columns are `id,timestamp,value`; timestamps are numeric Unix seconds. These are `query_range` evaluations at the requested step, not a raw stored-sample export. Canonical NaN/±Inf values become empty cells. Missing evaluations remain absent; check and resample the expected grid before forecasting. Empty matrices produce a header-only CSV, not a fabricated zero series.

Desktop: **Data → Data sources** (also **Data sources…** in the Time series view) → **Use prometheus** opens a form (endpoint, PromQL query, start, end, step in Unix seconds, optional credential name). **Preview** shows the first long-format rows; then **Save CSV…** writes the same file as `8ball fetch prometheus --out`, or **Add to model and refresh** adds a fetch-backed data entry (`time: timestamp`, `value: value`) and writes its snapshot next to the saved model.

VictoriaMetrics path prefixes such as `/select/0/prometheus` are accepted. Compatibility with Prometheus-like APIs is implemented and tested against scripted local HTTP responses, not certified against every server product/version.

### Credentials and bounds

- Optional `bearer_token_env` / `--bearer-token-env` names an environment/keychain credential; it is not the token itself. Custom names such as `METRICS_TOKEN` are not new aliases for `8ball credentials set`; provision them through your environment/secrets manager or the corresponding OS-store entry.
- Authenticated remote requests require HTTPS. HTTP is allowed only for literal loopback IPs and bypasses inherited proxies for those authenticated requests.
- URLs must not contain userinfo, query parameters or fragments. Redirects are disabled; TLS verification remains enabled.
- Nonempty warnings or recognized partial-result markers fail closed with sanitized messages.
- Bounds: 8 MiB compressed and decoded response, 1,000 series, 100,000 samples, at most 100,000 requested evaluations per series, 32 MiB expanded CSV, 30-second timeout.

## Resample a dated series

Daily sales and a monthly plan? `8ball data resample FILE --to monthly --how sum`, MCP `resample_data` and Python `resample()` turn a dated series into calendar periods; a data entry's `resample:` does it inside a model (see [aligning frequencies](../data-sources.md#aligning-frequencies)). Weeks are labelled by their last day (`--week-end`, default Sunday), months, quarters and years by their first day; periods without values stay missing.

In the desktop app, **Data → Resample** takes the data file (and sheet, date and value columns when not the first ones), the periods and how to combine values (sum, mean, last, first, max, min), and shows the resampled series as a chart and a table. **Export CSV…** saves it as `8ball data resample --out` does.
