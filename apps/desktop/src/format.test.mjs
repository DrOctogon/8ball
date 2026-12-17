// node --experimental-strip-types --test src/format.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { MINUS, currencyOf, currencySymbol, digitsFor, displayName, fmt, formatterFor, pValue, pct, setLocale, statFormat } from "./format.ts";

setLocale("en-US"); // tests must not depend on the machine's locale

// The base branch's fmt (adbc8eb), verbatim, to prove per-value callers outside this branch render the same.
function baseFmt(v, opts = {}) {
  if (v == null || Number.isNaN(v)) return "—";
  if (!Number.isFinite(v)) return v > 0 ? "∞" : "−∞";
  if (opts.format === "percent") return `${(v * 100).toFixed(opts.digits ?? 1)}%`;
  if (v === 0) return opts.format === "currency" ? "$0" : "0";
  const a = Math.abs(v);
  if (a !== 0 && (a >= 1e9 || a < 1e-3)) return v.toExponential(3);
  const digits = opts.digits ?? (a >= 1000 ? 0 : a >= 100 ? 1 : a >= 1 ? 2 : 4);
  const s = v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
  return opts.format === "currency" ? (v < 0 ? `−$${s.slice(1)}` : `$${s}`) : s.replace("-", "−");
}

test("per-value fmt without digits is unchanged from the base except the minus sign (B1)", () => {
  // Excluded on purpose: >= 1e9 (audit 5: no 1.200e+9) and percent values that round to zero (no "-0.0%").
  const values = [0, 1, -1, 0.5, -0.5, 0.0004, -0.00004, 2.3e-5, 1e-3, 0.001234, 0.04, 0.4356, 3.14159, 12.5, 99.99, 100, 436.5, -436.5, 999.99, 1000, 4500.6, -2541.2, 123456.789, 5e8, 999999999, 1e-7, -1e-7];
  for (const v of values) {
    for (const format of [undefined, "currency"]) {
      assert.equal(fmt(v, { format }), baseFmt(v, { format }).replaceAll("-", MINUS), `${v} ${format}`);
    }
    assert.equal(pct(v), baseFmt(v, { format: "percent" }).replace("-", MINUS).replace(/^−(0\.0%)$/, "$1"), `${v} percent`);
  }
  assert.equal(fmt(2.3e-5), "2.300e−5"); // never "0.0000"
  assert.equal(fmt(-0.00004), "−4.000e−5");
});

test("minus is U+2212 everywhere, never a hyphen, never on a rounded zero", () => {
  assert.equal(fmt(-1234.5, { format: "currency" }), `${MINUS}$1,235`);
  assert.equal(fmt(-5), `${MINUS}5.00`);
  assert.equal(pct(-0.138), `${MINUS}13.8%`);
  assert.equal(pct(-0.00001), "0.0%");
  assert.equal(fmt(-0.436), `${MINUS}0.4360`);
  assert.equal(fmt(-Infinity), `${MINUS}∞`);
  assert.equal(fmt(Infinity), "∞");
  assert.equal(fmt(-0), "0");
  assert.equal(fmt(NaN), "—");
  assert.equal(fmt(null), "—");
  assert.equal(fmt(-0.001, { format: "currency", digits: 2 }), "$0.00");
  assert.equal(pValue(2e-7), "2.00e−7");
  assert.equal(pValue(null), "—");
  assert.equal(pValue(Number.NaN), "—");
  assert.ok(formatterFor([-2e6, 3e6], { format: "currency" }).axis(-1.3e6).startsWith(MINUS));
});

test("column digits are honoured for zero and tiny values (M4)", () => {
  const f = formatterFor([0, 3.5, 12.25], { format: "currency" });
  assert.deepEqual([0, 3.5, 12.25].map(f.value), ["$0.00", "$3.50", "$12.25"]);
  assert.equal(fmt(4.5e-13, { format: "currency", digits: 2 }), "$0.00"); // float noise in a delta
  assert.equal(fmt(0, { digits: 3 }), "0.000");
  assert.equal(fmt(0, { format: "percent", digits: 1 }), "0.0%");
});

test("currency comes from the model (m2)", () => {
  assert.equal(currencyOf({ units: { currency: "EUR" } }), "EUR");
  assert.equal(currencyOf({}), undefined);
  assert.equal(currencySymbol("EUR"), "€");
  assert.equal(currencySymbol("GBP thousands"), "£");
  assert.equal(currencySymbol("USD millions"), "$");
  assert.equal(currencySymbol("EUR millions"), "€");
  assert.equal(currencySymbol("Mio EUR"), "€");
  assert.equal(currencySymbol("€"), "€");
  assert.equal(currencySymbol("£ thousands"), "£");
  assert.equal(currencySymbol("jpy"), "¥");
  assert.equal(currencySymbol("pounds"), "$"); // no code, no symbol: keep the default
  assert.equal(currencySymbol(undefined), "$");
  assert.equal(fmt(1500, { format: "currency", currency: "GBP" }), "£1,500");
  assert.equal(fmt(-49.62, { format: "currency", currency: "EUR millions" }), `${MINUS}€49.62`);
  assert.equal(fmt(10, { format: "currency", currency: "CHF", digits: 2 }), `${currencySymbol("CHF")}10.00`);
  assert.match(currencySymbol("CHF"), /^(CHF|Fr\.)\u00a0?$/);
});

test("one decimal count per column: $500.0 never sits beside $4,500", () => {
  const col = [500, 4500, 3782.4];
  assert.deepEqual(col.map(formatterFor(col, { format: "currency" }).value), ["$500", "$4,500", "$3,782"]);
  const small = [3.5, 12.25];
  assert.deepEqual(small.map(formatterFor(small, { format: "currency" }).value), ["$3.50", "$12.25"]);
  assert.equal(digitsFor([1.5, 1.52]), 3); // narrow spread gets finer decimals
  assert.equal(digitsFor([1234.5, 1236.1], "currency"), 2); // never exactly one decimal on money (m5)
  assert.equal(digitsFor([1234.5, 1240.1], "currency"), 2);
  assert.equal(digitsFor([-5, 40000.5], "currency"), 0);
  const mixed = [-436.5, 250.25, 4000];
  assert.deepEqual(mixed.map(formatterFor(mixed, { format: "currency" }).value), [`${MINUS}$437`, "$250", "$4,000"]);
});

test("integer-aware, and format: integer means whole numbers (m4)", () => {
  const f = formatterFor([31, 39]);
  assert.deepEqual([31, 39].map(f.value), ["31", "39"]);
  assert.equal(digitsFor([12.4, 99.6], "integer"), 0);
  assert.equal(formatterFor([12.4, 99.6], { format: "integer" }).value(12.4), "12");
});

test("axis labels take their decimals from the tick (M3)", () => {
  const ints = formatterFor([0, 1]); // an integer-valued series
  assert.deepEqual([0, 0.2, 0.4, 0.6, 0.8, 1].map(ints.axis), ["0", "0.2", "0.4", "0.6", "0.8", "1"]);
  const rate = formatterFor([0.02, 0.04]);
  assert.deepEqual([0.025, 0.03, 0.035].map(rate.axis), ["0.025", "0.03", "0.035"]);
  const p = formatterFor([0.05, 0.1], { format: "percent" });
  assert.deepEqual([0.05, 0.07, 0.1, 0.125].map(p.axis), ["5%", "7%", "10%", "12.5%"]); // 0.07*100 = 7.000000000000001
  assert.equal(formatterFor([0, 100]).axis(30), "30");
});

test("compact axis labels", () => {
  const f = formatterFor([1.3e6, 2e6], { format: "currency" });
  assert.equal(f.axis(1.3e6), "$1.3M");
  assert.equal(f.axis(-1.3e6), `${MINUS}$1.3M`);
  assert.equal(f.axis(4500), "$4.5K");
  assert.equal(formatterFor([0, 2e9]).axis(1.2e9), "1.2B");
  assert.equal(fmt(1.2e9), "1,200,000,000"); // deliberate change from 1.200e+9 (audit 5)
});

test("decision-table statistics pick their own format (M1)", () => {
  assert.equal(statFormat("prob_above", "currency"), "percent");
  assert.equal(statFormat("cpk", "currency"), undefined);
  assert.equal(statFormat("variance", "currency"), undefined);
  assert.equal(statFormat("mean", "currency"), "currency");
  assert.equal(statFormat("cvar", undefined), undefined);
});

test("display name is label first, id second", () => {
  const m = { outputs: { profit: { label: "Profit or loss per month" } }, assumptions: { rent: {} } };
  assert.deepEqual(displayName(m, "profit"), { primary: "Profit or loss per month", secondary: "profit" });
  assert.deepEqual(displayName(m, "rent"), { primary: "rent" });
});
