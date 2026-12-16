// node --experimental-strip-types --test src/format.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { MINUS, currencyOf, digitsFor, displayName, fmt, formatterFor, pct } from "./format.ts";

test("minus is U+2212 everywhere, never a hyphen, never on a rounded zero", () => {
  assert.equal(fmt(-1234.5, { format: "currency" }), `${MINUS}$1,235`);
  assert.equal(pct(-0.138), `${MINUS}13.8%`);
  assert.equal(pct(-0.00001), "0.0%");
  assert.equal(fmt(-0.436), `${MINUS}0.4360`);
  assert.equal(fmt(-Infinity), `${MINUS}∞`);
  for (const s of [fmt(-5), pct(-0.5), formatterFor([-2e6, 3e6], { format: "currency" }).axis(-1.3e6)]) assert.ok(!s.includes("-"), s);
});

test("currency comes from the model", () => {
  assert.equal(currencyOf({ units: { currency: "EUR" } }), "EUR");
  assert.equal(currencyOf({}), undefined);
  assert.equal(fmt(1500, { format: "currency", currency: "EUR" }), "€1,500");
  assert.equal(fmt(1500, { format: "currency", currency: "GBP" }), "£1,500");
  assert.equal(fmt(1500, { format: "currency" }), "$1,500");
  assert.equal(fmt(49.62, { format: "currency", currency: "USD millions" }), "$49.62");
  assert.equal(fmt(49.62, { format: "currency", currency: "EUR millions" }), "€49.62");
  assert.match(fmt(10, { format: "currency", currency: "CHF" }), /^(CHF|Fr\.).10\.00$/);
});

test("one decimal count per column: $500.0 never sits beside $4,500", () => {
  const col = [500, 4500, 3782.4];
  const f = formatterFor(col, { format: "currency" });
  assert.deepEqual(col.map(f.value), ["$500", "$4,500", "$3,782"]);
  const small = formatterFor([3.5, 12.25], { format: "currency" });
  assert.deepEqual([3.5, 12.25].map(small.value), ["$3.50", "$12.25"]);
  assert.equal(digitsFor([1.5, 1.52]), 3); // narrow spread gets finer decimals
});

test("integer-aware", () => {
  const f = formatterFor([31, 39]);
  assert.deepEqual([31, 39].map(f.value), ["31", "39"]);
  assert.equal(f.axis(30), "30");
});

test("compact axis labels", () => {
  const f = formatterFor([1.3e6, 2e6], { format: "currency" });
  assert.equal(f.axis(1.3e6), "$1.3M");
  assert.equal(f.axis(-1.3e6), `${MINUS}$1.3M`);
  assert.equal(f.axis(4500), "$4.5K");
  assert.equal(formatterFor([0, 2e9]).axis(1.2e9), "1.2B");
  assert.equal(fmt(1.2e9), "1,200,000,000"); // not 1.200e+9
});

test("display name is label first, id second", () => {
  const m = { outputs: { profit: { label: "Profit or loss per month" } }, assumptions: { rent: {} } };
  assert.deepEqual(displayName(m, "profit"), { primary: "Profit or loss per month", secondary: "profit" });
  assert.deepEqual(displayName(m, "rent"), { primary: "rent" });
});
