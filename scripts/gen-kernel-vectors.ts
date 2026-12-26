/** Writes vectors/kernel.json: what the TypeScript kernel answers, as one hash per 10,000 requests. */
import { writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { BLOCKS, PER_BLOCK, lines } from "../packages/guard/src/traffic.ts";

const blocks = Array.from({ length: BLOCKS }, (_, b) => {
  const h = createHash("sha256");
  for (const l of lines(b)) h.update(l);
  return h.digest("hex");
});
const first = [...lines(0)].slice(0, 40).map((l) => l.trimEnd());
writeFileSync("vectors/kernel.json", `${JSON.stringify({ perBlock: PER_BLOCK, first, blocks }, null, 1)}\n`);
console.log(`${BLOCKS * PER_BLOCK} requests in vectors/kernel.json`);
