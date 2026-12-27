import { QuantaError } from "@quantaswitch/sdk";
import { expect, it } from "vitest";
import { type Intent, type Needs, Vault, type VaultPolicy, type VaultState, openUntil } from "../src/index.ts";

const DAY = 86_400n;
const NOW = 1_000n * DAY;
const policy = { admin_hours: 48, day_secs: DAY } as VaultPolicy;

/** A vault that answers like the contract: an intent that ran out stays on record, but asking what it needs fails. */
class Fake extends Vault {
  asked = 0;
  readonly all: Intent[];
  constructor(all: Intent[]) {
    super(undefined as never, "C");
    this.all = all;
    this.intent = async (id) => (this.asked++, this.all[Number(id)]);
    this.state = async () => ({ next_id: BigInt(all.length) }) as VaultState;
    this.needs = async (id) => {
      if (openUntil(policy, all[Number(id)]!) <= NOW) throw new QuantaError("Expired", "");
      return { flags: Number(id) } as Needs;
    };
  }
  override policy = async () => policy;
}
const from = (daysAgo: bigint, status: 0 | 1 | 2 = 0) => ({ at: { secs: NOW - daysAgo * DAY, ledger: 1 }, status }) as Intent;
const ids = async (v: Fake) => (await v.open(NOW)).map((o) => Number(o.id));

it("one that ran out doesn't hide the others", async () => {
  expect(await ids(new Fake([from(30n), from(2n), from(1n, 1), from(0n)]))).toEqual([3, 1]);
});

it("a hundred small ones don't bury the one that matters", async () => {
  expect(await ids(new Fake([from(3n), ...Array.from({ length: 100 }, () => from(1n))]))).toContain(0);
});

it("it stops at the first that has run out", async () => {
  const v = new Fake([...Array.from({ length: 200 }, () => from(40n, 1)), from(1n)]);
  expect(await ids(v)).toEqual([200]);
  expect(v.asked).toBe(20);
});

it("a network failure is no answer", async () => {
  const v = new Fake([from(1n)]);
  v.needs = async () => { throw new TypeError("fetch failed"); };
  await expect(v.open(NOW)).rejects.toThrow("fetch failed");
});
