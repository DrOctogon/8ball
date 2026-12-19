# 8ball Excel add-in (prerelease since 2.0.0-rc.1)

A task-pane add-in for desktop Excel: read model inputs and decisions from workbook cells, run an 8ball model, and write a statistics table (output, mean, std, P5, P50, P95, certainty) back to the sheet. The engine runs on your machine through `8ball serve`; nothing leaves it.

Files: `manifest.xml` (Excel task-pane add-in, `ReadWriteDocument`), `taskpane.html` and `taskpane.js` (plain HTML/JS, no build step; Office.js comes from Microsoft's CDN). `8ball serve` embeds and serves the page, so the page and the engine API share the origin `https://localhost:4888`.

> **Status:** tested headlessly only (a mock Office/Excel object model against a real `8ball serve`, `taskpane.test.mjs`). Loading the add-in in Excel for Mac or Windows is a manual step: [docs/excel-addin-manual-check.md](../../docs/excel-addin-manual-check.md) (why no headless Excel harness, and the checklist).

## 1. Trust a localhost certificate (once)

Office loads add-in pages only over HTTPS with a certificate the OS trusts. Microsoft's tool creates one and adds its CA to your keychain / certificate store (Node.js required):

```sh
npx office-addin-dev-certs install
```

It writes `~/.office-addin-dev-certs/localhost.crt` and `localhost.key`; `8ball serve` uses them automatically. To use another certificate, pass `--tls-cert FILE --tls-key FILE` (PEM). `npx office-addin-dev-certs uninstall` removes the trust again.

## 2. Start the engine

```sh
8ball serve            # https://localhost:4888 when the certificate exists
```

It prints the task-pane URL and a random **session token**, then serves until you stop it (Ctrl-C). Every start makes a new token; it is not written to disk. Keep the terminal open while you use the add-in.

## 3. Sideload the manifest

**Excel for Mac:** copy the manifest into Excel's sideload folder, then restart Excel:

```sh
mkdir -p ~/Library/Containers/com.microsoft.Excel/Data/Documents/wef
cp integrations/excel/manifest.xml ~/Library/Containers/com.microsoft.Excel/Data/Documents/wef/8ball.xml
```

Open a workbook, then **Home → Add-ins** (or **Insert → Add-ins → My Add-ins**) and pick **8ball** under developer add-ins.

**Excel for Windows:** share a folder containing `manifest.xml` (folder Properties → Sharing, e.g. `\\MYPC\addins`). In Excel, **File → Options → Trust Center → Trust Center Settings → Trusted Add-in Catalogs**, add the share's network path as a catalog URL, tick **Show in Menu**, and restart Excel. Then **Home → Add-ins → More Add-ins → Shared Folder → 8ball**.

## 4. Run a model

In the task pane:

1. Paste the session token.
2. Enter the model file's full path (relative data paths resolve against its folder), or paste the model YAML.
3. Map cells to the model, one per line: `name = reference`, where the reference is a cell (`C4`, `Sheet1!C4`, `'My sheet'!C4`), a range (`Sheet1!C4:C9` gives a list) or a workbook name. **Inputs** replace values of the model's `inputs`; **Decisions** set decision variables (numbers only). Unknown names are errors.
4. Optionally set trials and seed, and where to write the table (blank = the selected cell).
5. **Run simulation.** The table has a header row and one row per model output; certainty is blank when the output declares no `certainty` range.

Example with the bundled `templates/futura-apartments.8ball.yaml`: type `550` in `Sheet1!C4`, map `rent_per_unit = Sheet1!C4`, select `E2` and run. The task pane remembers the fields (including the token) in its local storage.

## Security

- **Loopback only.** `8ball serve` binds `127.0.0.1` (or `--bind ::1`) and refuses any other address, so other machines cannot connect.
- **Token.** Every tool call needs `Authorization: Bearer <token>`; without the right token the answer is 401. Any local program that can read your terminal or the add-in's storage can use it while the server runs.
- **Origins.** Browsers may call the API only from the server's own origin (`https://localhost:<port>`, `https://127.0.0.1:<port>`) and origins you add with `--allow-origin URL` (repeatable; `*` is refused). Requests with any other `Origin` get 403, and CORS headers are never `*`.
- The tools are the [MCP](../../README.md) tool set: they read model and data files the token holder names, and some (`get_template` with `write_to`, `optimize` with `apply_to`, `import_excel` with `output_model`, `write_report`) write files. Bodies are limited to 8 MiB.
- `--http` serves plain HTTP (for scripts and tests); Office will not load the add-in page from it.

## HTTP API

`POST /v1/tools/<name>` with a JSON object of the MCP tool's arguments returns the tool's JSON result (200), `{"error": …}` with 422 when the tool fails, 400 for a malformed body, 401 without the token and 404 for other methods, paths or unknown tools. `GET /taskpane.html`, `/taskpane.js`, `/icon-32.png` and `/icon-80.png` serve the add-in.

```sh
curl -s -X POST http://localhost:4888/v1/tools/run_simulation -H "Authorization: Bearer $TOKEN" \
  -d '{"path": "templates/futura-apartments.8ball.yaml", "inputs": {"rent_per_unit": 550}}'
```

## Tests

```sh
cargo test -p eightball-cli --test serve             # endpoint: token, 404s, limits, origins, loopback, HTTPS
cargo build -p eightball-cli && node --test integrations/excel/taskpane.test.mjs
```

The node test uses `target/debug/8ball` (or `$CARGO_TARGET_DIR/debug/8ball`, or `EIGHTBALL_BIN`).
