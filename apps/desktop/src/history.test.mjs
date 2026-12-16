import assert from "node:assert/strict";
import { test } from "node:test";
import { pushSnapshot } from "./history.ts";

test("keeps at most maxCount snapshots, dropping the oldest", () => {
  const s = [];
  for (let i = 0; i < 5; i++) pushSnapshot(s, String(i), 3, 1000);
  assert.deepEqual(s, ["2", "3", "4"]);
});

test("drops the oldest while the total length is over the cap, but keeps the newest", () => {
  const s = [];
  pushSnapshot(s, "a".repeat(10), 200, 25);
  pushSnapshot(s, "b".repeat(10), 200, 25);
  pushSnapshot(s, "c".repeat(10), 200, 25);
  assert.deepEqual(s.map((t) => t[0]), ["b", "c"]);
  pushSnapshot(s, "d".repeat(100), 200, 25);
  assert.deepEqual(s.map((t) => t[0]), ["d"]);
});
