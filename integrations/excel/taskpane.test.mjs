// Headless test of the task pane: the real taskpane.js against a mock Office/Excel object model
// and a real `8ball serve`. Run: node --test integrations/excel/
// Uses target/debug/8ball (cargo build -p eightball-cli) unless EIGHTBALL_BIN is set.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import vm from "node:vm";
import path from "node:path";

const here = path.dirname(new URL(import.meta.url).pathname);
const root = path.resolve(here, "../..");
const bin =
  process.env.EIGHTBALL_BIN ||
  path.join(process.env.CARGO_TARGET_DIR || path.join(root, "target"), "debug/8ball");
const futura = path.join(root, "templates/futura-apartments.8ball.yaml");
const html = readFileSync(path.join(here, "taskpane.html"), "utf8");
const script = readFileSync(path.join(here, "taskpane.js"), "utf8");

let server, base, token;

before(async () => {
  server = spawn(bin, ["serve", "--http", "--port", "0"], { stdio: ["ignore", "pipe", "ignore"] });
  const lines = createInterface({ input: server.stdout })[Symbol.asyncIterator]();
  base = new URL((await lines.next()).value.replace("url: ", "")).origin;
  token = (await lines.next()).value.replace("token: ", "");
});

after(() => server.kill());

// --- A small Excel object model: sheets of cells, workbook names, a selection. ---------------
const colNum = (s) => [...s].reduce((n, ch) => n * 26 + ch.charCodeAt(0) - 64, 0);
const colName = (n) => (n ? colName(Math.floor((n - 1) / 26)) + String.fromCharCode(65 + ((n - 1) % 26)) : "");
const cell = (a) => {
  const [, c, r] = /^([A-Z]+)(\d+)$/.exec(a);
  return [colNum(c), Number(r)];
};

function workbook(sheets, names, selected) {
  const pending = [];
  const range = (sheet, address) => {
    const [from, to = from] = address.split(":");
    const [c0, r0] = cell(from);
    const [c1, r1] = cell(to);
    const r = {
      load(what) {
        assert.equal(what, "values");
        pending.push(() => {
          r.values = [];
          for (let row = r0; row <= r1; row++) {
            const line = [];
            for (let col = c0; col <= c1; col++) line.push(sheets[sheet][`${colName(col)}${row}`] ?? "");
            r.values.push(line);
          }
        });
      },
      getCell: (dr, dc) => range(sheet, `${colName(c0 + dc)}${r0 + dr}`),
      getResizedRange: (dr, dc) => {
        const resized = range(sheet, `${from}:${colName(c1 + dc)}${r1 + dr}`);
        // Writing values stores them cell by cell, as Excel does on the next sync.
        Object.defineProperty(resized, "values", {
          set(rows) {
            assert.equal(rows.length, r1 + dr - r0 + 1);
            rows.forEach((line, i) => {
              assert.equal(line.length, c1 + dc - c0 + 1);
              line.forEach((v, j) => (sheets[sheet][`${colName(c0 + j)}${r0 + i}`] = v));
            });
          },
        });
        return resized;
      },
    };
    return r;
  };
  const at = (ref) => {
    const [sheet, address] = ref.split("!");
    return range(sheet, address);
  };
  const context = {
    workbook: {
      names: {
        getItemOrNullObject(name) {
          const item = { getRange: () => at(names[name]) };
          pending.push(() => (item.isNullObject = !(name in names)));
          return item;
        },
      },
      worksheets: {
        getItem: (sheet) => ({ getRange: (a) => range(sheet, a) }),
        getActiveWorksheet: () => ({ getRange: (a) => range("Sheet1", a) }),
      },
      getSelectedRange: () => at(selected),
    },
    async sync() {
      pending.splice(0).forEach((f) => f());
    },
  };
  return context;
}

/** Load taskpane.js into a page-like global scope (sharing `store` as local storage); returns the form elements, fetch calls and storage. */
function loadTaskPane(context, store = new Map()) {
  const ids = [...html.matchAll(/id="(\w+)"/g)].map((m) => m[1]);
  const elements = Object.fromEntries(ids.map((id) => [id, { value: "", textContent: "" }]));
  const calls = [];
  let ready;
  const page = {
    Office: { onReady: (cb) => (ready = cb) },
    Excel: { run: (fn) => fn(context) },
    document: {
      getElementById: (id) => elements[id] ?? assert.fail(`taskpane.html has no #${id}`),
    },
    localStorage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) },
    location: { href: `${base}/taskpane.html` },
    URL,
    fetch: async (url, init) => {
      calls.push({ url: String(url), init, body: JSON.parse(init.body) });
      return fetch(url, init);
    },
  };
  vm.runInNewContext(script, page);
  ready();
  return { elements, calls, store };
}

test("served task pane matches the checked-in page", async () => {
  assert.equal(await (await fetch(`${base}/taskpane.html`)).text(), html);
  assert.equal(await (await fetch(`${base}/taskpane.js`)).text(), script);
});

test("runs futura-apartments from sheet cells and writes the statistics table", async () => {
  const sheets = { Sheet1: { C4: 600 }, Results: {} };
  const { elements: el, calls } = loadTaskPane(workbook(sheets, {}, "Sheet1!A1"));
  el.token.value = token;
  el.path.value = futura;
  el.inputs.value = "# rent from the sheet\nrent_per_unit = Sheet1!C4\n";
  el.seed.value = "3";
  el.target.value = "Results!B2";
  await el.run.onclick();
  assert.match(el.status.textContent, /^Done: 1 output\(s\), 1000 trials/, el.status.textContent);

  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, `${base}/v1/tools/run_simulation`);
  assert.equal(calls[0].init.headers.Authorization, `Bearer ${token}`);
  assert.deepEqual(calls[0].body, { path: futura, inputs: { rent_per_unit: 600 }, decisions: {}, seed: 3 });

  const r = sheets.Results;
  assert.deepEqual(
    ["B2", "C2", "D2", "E2", "F2", "G2", "H2"].map((a) => r[a]),
    ["output", "mean", "std", "P5", "P50", "P95", "certainty"],
  );
  assert.equal(r.B3, "profit");
  // 35 units × $600 − $15,000 ≈ $6,000 a month; P5 < P50 < P95; profit is almost certain.
  assert.ok(Math.abs(r.C3 - 6000) < 300, `mean ${r.C3}`);
  assert.ok(r.D3 > 0 && r.E3 < r.F3 && r.F3 < r.G3, JSON.stringify(r));
  assert.ok(r.H3 > 0.95 && r.H3 <= 1, `certainty ${r.H3}`);
  assert.equal(r.B4, undefined);
});

test("pasted YAML with a decision from a workbook name, written at the selection", async () => {
  const yaml = `schema: 8ball/v0
name: Price
assumptions:
  demand: { dist: { type: uniform, min: 90, max: 110 } }
inputs:
  unit_cost: 2
decisions:
  price: { type: continuous, min: 1, max: 20 }
formulas:
  margin: demand * (price - unit_cost)
outputs:
  margin: {}
`;
  const sheets = { Sheet1: { A1: 7, A2: 3, A3: 4 } };
  const { elements: el, calls } = loadTaskPane(workbook(sheets, { Price: "Sheet1!A1" }, "Sheet1!D5"));
  el.token.value = token;
  el.yaml.value = yaml;
  el.inputs.value = "unit_cost = A2";
  el.decisions.value = "price = Price";
  el.trials.value = "500";
  await el.run.onclick();
  assert.match(el.status.textContent, /^Done/, el.status.textContent);
  assert.deepEqual(calls[0].body.decisions, { price: 7 });
  assert.deepEqual(calls[0].body.inputs, { unit_cost: 3 });
  assert.equal(calls[0].body.trials, 500);
  assert.equal(sheets.Sheet1.D6, "margin");
  assert.ok(Math.abs(sheets.Sheet1.E6 - 400) < 20, `mean ${sheets.Sheet1.E6}`);
  assert.equal(sheets.Sheet1.J6, ""); // no certainty range declared
});

test("reports a wrong token and empty or non-numeric cells without writing", async () => {
  const sheets = { Sheet1: { A1: "abc" } };
  const run = async (fields) => {
    const { elements: el } = loadTaskPane(workbook(sheets, {}, "Sheet1!C1"));
    Object.assign(el.token, { value: token });
    el.path.value = futura;
    for (const [k, v] of Object.entries(fields)) el[k].value = v;
    await el.run.onclick();
    return el.status.textContent;
  };
  assert.match(await run({ token: "nope" }), /Error: missing or wrong token/);
  assert.match(await run({ inputs: "rent_per_unit = B9" }), /Error: rent_per_unit: B9 is empty/);
  assert.match(await run({ decisions: "x = A1" }), /Error: x: A1 must hold a number/);
  assert.match(await run({ inputs: "rent_per_unit" }), /Error: mapping "rent_per_unit"/);
  assert.match(await run({ inputs: "nope = A1" }), /Error: unknown input 'nope'/);
  assert.deepEqual(Object.keys(sheets.Sheet1), ["A1"]);
});

test("a quoted sheet name and a range read as a list; fields are remembered", async () => {
  const yaml = `schema: 8ball/v0
name: Plan
inputs:
  units: [1, 1, 1]
assumptions:
  price: { dist: { type: uniform, min: 9, max: 11 } }
formulas:
  revenue: SUM(units) * price
outputs:
  revenue: {}
`;
  const sheets = { "Q1 plan": { B2: 1, B3: 2, B4: 3 }, Sheet1: {} };
  const context = workbook(sheets, {}, "Sheet1!A1");
  const { elements: el, calls, store } = loadTaskPane(context);
  el.token.value = token;
  el.yaml.value = yaml;
  el.inputs.value = "units = 'Q1 plan'!B2:B4";
  el.target.value = "'Q1 plan'!D2";
  await el.run.onclick();
  assert.match(el.status.textContent, /^Done/, el.status.textContent);
  assert.deepEqual(calls[0].body.inputs, { units: [1, 2, 3] });
  assert.equal(sheets["Q1 plan"].D3, "revenue");
  assert.ok(Math.abs(sheets["Q1 plan"].E3 - 60) < 2, `mean ${sheets["Q1 plan"].E3}`);
  // A reopened task pane restores every field from local storage.
  const reopened = loadTaskPane(context, store).elements;
  assert.equal(reopened.token.value, token);
  assert.equal(reopened.inputs.value, "units = 'Q1 plan'!B2:B4");
  assert.equal(reopened.target.value, "'Q1 plan'!D2");
});

test("asks for the token and a model before calling the engine", async () => {
  const { elements: el, calls } = loadTaskPane(workbook({ Sheet1: {} }, {}, "Sheet1!A1"));
  await el.run.onclick();
  assert.match(el.status.textContent, /^Error: Paste the token printed by `8ball serve`/);
  el.token.value = token;
  await el.run.onclick();
  assert.match(el.status.textContent, /^Error: Give a model file path or paste the model YAML/);
  assert.equal(calls.length, 0);
});
