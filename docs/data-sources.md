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
| `alfred` | Federal Reserve Bank of St. Louis (ALFRED) | https://fred.stlouisfed.org/docs/api/terms_of_use.html | none | as FRED (500 ms) | Source: Federal Reserve Bank of St. Louis, ALFRED, https://alfred.stlouisfed.org/ | FRED terms of use; third-party series may carry their own copyright | per series (31 days) |
| `world_bank` | World Bank | https://www.worldbank.org/en/about/legal/terms-of-use-for-datasets | none | not published (500 ms) | Source: World Bank, World Development Indicators, https://data.worldbank.org/ | CC BY 4.0 | yearly (365 days) |
| `edgar` | U.S. Securities and Exchange Commission (EDGAR) | https://www.sec.gov/os/accessing-edgar-data | none; set `EIGHTBALL_CONTACT` (the SEC asks for a contact in the User-Agent) | 10 requests/s (100 ms) | Source: U.S. Securities and Exchange Commission, EDGAR, https://www.sec.gov/edgar | U.S. government public data | quarterly filings (92 days) |
| `alpha_vantage` | Alpha Vantage | https://www.alphavantage.co/terms_of_service/ | `ALPHAVANTAGE_API_KEY` | free tier 25 requests/day (12 s) | Data provided by Alpha Vantage, https://www.alphavantage.co/ | Alpha Vantage terms of service (no redistribution) | daily (1 day) |
| `polygon` | Polygon.io | https://polygon.io/terms | `POLYGON_API_KEY` | free tier 5 requests/min (12 s) | Data provided by Polygon.io, https://polygon.io/ | Polygon.io terms of service (no redistribution) | daily (1 day) |
| `tiingo` | Tiingo | https://www.tiingo.com/about/terms | `TIINGO_API_KEY` | free tier hourly and daily quotas (1 s) | Data provided by Tiingo, https://www.tiingo.com/ | Tiingo terms of service (no redistribution) | daily (1 day) |
| `prometheus` | Your own Prometheus-compatible server | https://prometheus.io/docs/prometheus/latest/querying/api/ | optional `bearer_token_env` (a credential name) | your server (no gap) | Prometheus query_range evaluations from a user-selected server | Your own data | none (no staleness check) |

`alfred` has a catalog row ahead of its connector (e20s06, as-known-then vintages).

