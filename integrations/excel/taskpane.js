// 8ball Excel add-in task pane. Served by `8ball serve`, so the page and the engine API share
// one origin. Plain script (no build step); the functions are globals so tests can drive them.
"use strict";

const STAT_HEADER = ["output", "mean", "std", "P5", "P50", "P95", "certainty"];

/** `name = ref` lines → [{ name, ref }]; blank lines and `#` comments are skipped. */
function parseMapping(text) {
  return (text || "")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith("#"))
    .map((l) => {
      const i = l.indexOf("=");
      if (i < 1 || !l.slice(i + 1).trim()) {
        throw new Error(`mapping "${l}": write name = cell, e.g. rent_per_unit = Sheet1!C4`);
      }
      return { name: l.slice(0, i).trim(), ref: l.slice(i + 1).trim() };
    });
}

/** A cell address (`C4`, `Sheet1!C4`, `'My sheet'!C4:C9`), a workbook name, or blank = selection. */
async function rangeOf(context, ref) {
  if (!ref) return context.workbook.getSelectedRange();
  const bang = ref.lastIndexOf("!");
  if (bang >= 0) {
    const sheet = ref.slice(0, bang).replace(/^'(.*)'$/, "$1").replace(/''/g, "'");
    return context.workbook.worksheets.getItem(sheet).getRange(ref.slice(bang + 1));
  }
  const named = context.workbook.names.getItemOrNullObject(ref);
  await context.sync();
  return named.isNullObject
    ? context.workbook.worksheets.getActiveWorksheet().getRange(ref)
    : named.getRange();
}

/** Read mapped cells: one cell → its value, several → a list. Decisions must be numbers. */
async function readMapped(context, mapping, numbersOnly) {
  const ranges = [];
  for (const m of mapping) {
    const r = await rangeOf(context, m.ref);
    r.load("values");
    ranges.push(r);
  }
  await context.sync();
  const out = {};
  mapping.forEach((m, i) => {
    const cells = ranges[i].values.flat();
    if (cells.some((v) => v === "" || v === null)) throw new Error(`${m.name}: ${m.ref} is empty`);
    if (numbersOnly && cells.some((v) => typeof v !== "number")) {
      throw new Error(`${m.name}: ${m.ref} must hold a number`);
    }
    out[m.name] = cells.length === 1 ? cells[0] : cells;
  });
  return out;
}

/** Header plus one row per output: mean, std, P5, P50, P95 and certainty (blank when undefined). */
function statisticsTable(result) {
  const rows = result.outputs.map((o) => {
    const pct = (p) => {
      const hit = (o.percentiles || []).find(([q]) => Math.abs(q - p) < 1e-9);
      return hit ? hit[1] : "";
    };
    return [
      o.name,
      o.summary ? o.summary.mean : "",
      o.summary ? o.summary.std : "",
      pct(0.05),
      pct(0.5),
      pct(0.95),
      o.certainty ? o.certainty.certainty : "",
    ];
  });
  return [STAT_HEADER, ...rows];
}

async function callTool(token, name, args) {
  const res = await fetch(new URL(`/v1/tools/${name}`, location.href), {
    method: "POST",
    headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
    body: JSON.stringify(args),
  });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(body.error || `8ball returned HTTP ${res.status}`);
  return body;
}

/** Read the mapped cells, run the model through `8ball serve`, write the statistics table. */
async function runFromSheet(opts) {
  if (!opts.token) throw new Error("Paste the token printed by `8ball serve`.");
  if (!opts.path && !opts.yaml) throw new Error("Give a model file path or paste the model YAML.");
  const inputs = parseMapping(opts.inputs);
  const decisions = parseMapping(opts.decisions);
  return Excel.run(async (context) => {
    const args = opts.path ? { path: opts.path } : { model: opts.yaml };
    args.inputs = await readMapped(context, inputs, false);
    args.decisions = await readMapped(context, decisions, true);
    if (opts.trials) args.trials = Number(opts.trials);
    if (opts.seed !== undefined && opts.seed !== "") args.seed = Number(opts.seed);
    const result = await callTool(opts.token, "run_simulation", args);
    const rows = statisticsTable(result);
    const target = await rangeOf(context, opts.target);
    target.getCell(0, 0).getResizedRange(rows.length - 1, STAT_HEADER.length - 1).values = rows;
    await context.sync();
    return { result, rows };
  });
}

Office.onReady(() => {
  const $ = (id) => document.getElementById(id);
  const fields = ["token", "path", "yaml", "inputs", "decisions", "trials", "seed", "target"];
  for (const f of fields) $(f).value = localStorage.getItem(`8ball.${f}`) || $(f).value;
  $("run").onclick = async () => {
    const opts = {};
    for (const f of fields) {
      opts[f] = $(f).value.trim();
      localStorage.setItem(`8ball.${f}`, opts[f]);
    }
    $("status").textContent = "Running…";
    try {
      const { result, rows } = await runFromSheet(opts);
      $("status").textContent = `Done: ${rows.length - 1} output(s), ${result.receipt.trials_run} trials.`;
    } catch (e) {
      $("status").textContent = `Error: ${e.message}`;
    }
  };
});
