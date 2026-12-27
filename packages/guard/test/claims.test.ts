import { existsSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

interface Claim { claim: string; limit: string; tests: string[]; rows: string[] }
const read = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");
const claims = JSON.parse(read("claims.json")) as Claim[];
const proof = JSON.parse(read("proof.json"));
const rows = new Map<string, string>([...proof.rows, ...proof.v2.rows, ...proof.v4.rows].map((r: { id: string; tx?: string }) => [r.id, r.tx ?? ""]));

test.each(claims.map((c) => [c.claim, c] as const))("%s", (_, c) => {
  expect(c.limit).not.toBe("");
  expect(c.tests.length).toBeGreaterThan(1);
  for (const t of c.tests) {
    const [file, name] = t.split("::");
    const path = `contracts/tests/tests/suite/${file}.rs`;
    expect(existsSync(new URL(`../../../${path}`, import.meta.url)), path).toBe(true);
    const source = read(path);
    const at = source.indexOf(`fn ${name}(`);
    expect(at, t).toBeGreaterThan(0);
    // It really runs: a test attribute stands right before it.
    expect(source.slice(Math.max(0, at - 120), at), t).toContain("#[test]");
  }
  for (const r of c.rows) expect(rows.get(r), `row ${r}`).toMatch(/^[0-9a-f]{64}$/);
});
