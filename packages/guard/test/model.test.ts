import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { lines, line, request, Dice } from "../src/traffic.ts";
import { announce, decide, dangers, FLAG, step, stepsOk, share } from "../src/model.ts";

const vectors = JSON.parse(readFileSync(new URL("../../../vectors/kernel.json", import.meta.url), "utf8"));

test("the model still gives the answers that the contracts were held to", () => {
  expect([...lines(0)].slice(0, 40).map((l) => l.trimEnd())).toEqual(vectors.first);
  for (const b of [0, 7, 39]) {
    const h = createHash("sha256");
    for (const l of lines(b)) h.update(l);
    expect(h.digest("hex")).toBe(vectors.blocks[b]);
  }
});

test("the traffic reaches every answer", () => {
  const d = new Dice(5);
  const seen = new Set<string>();
  for (let n = 0; n < 50_000; n++) {
    const i = request(d);
    for (const a of [decide(i), announce(i)]) seen.add(a.is === "yes" ? `yes ${+a.usesNotice}${+a.learnsPayee}${+a.trips}` : line(a));
  }
  expect([...seen].filter((s) => s.startsWith("no")).length).toBe(9);
  expect([...seen].filter((s) => s.startsWith("wait")).length).toBe(8);
  expect([...seen].filter((s) => s.startsWith("yes")).sort()).toEqual(["yes 000", "yes 001", "yes 100", "yes 101", "yes 110", "yes 111"]);
});

test("the helpers for several people", () => {
  const steps = [{ upto: 50n, approvals: 1, hours: 0 }, { upto: 150n, approvals: 2, hours: 4 }];
  expect(stepsOk(steps)).toBe(true);
  expect(stepsOk([...steps].reverse())).toBe(false);
  expect(step(steps, 40n, 11n)?.approvals).toBe(2);
  expect(step(steps, 100n, 51n)).toBeUndefined();
  expect([share(100n, 3_333, 0n, false), share(100n, 0, 66n, true)]).toEqual([33n, 34n]);
  expect(dangers({ ...request(new Dice(1)), act: { is: "opaque" } })).toBe(FLAG.all);
});
