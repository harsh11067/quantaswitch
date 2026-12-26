import { Keypair } from "@stellar/stellar-sdk";
import { expect, test } from "vitest";
import { FLAG, ROLE, type VaultPolicy, policyProblems } from "../src/index.ts";

// `npm run check:policies` compares hundreds of these with the contract itself.
const who = Array.from({ length: 9 }, () => Keypair.random().publicKey());
const good = (): VaultPolicy => ({
  members: [{ who: who[0]!, roles: ROLE.initiator | ROLE.approver }, { who: who[1]!, roles: ROLE.approver | ROLE.admin }, { who: who[2]!, roles: ROLE.approver | ROLE.admin }, { who: who[3]!, roles: ROLE.verifier }, { who: who[4]!, roles: ROLE.freezer }],
  tiers: [{ token: who[8]!, levels: [{ upto: 10n, approvals: 1, hours: 0 }, { upto: 40n, approvals: 1, hours: 24 }] }],
  payees: [], callable: [], haven: undefined, passport: undefined, verified_only: false, first_hours: 24, separate: true, admin_approvals: 1, admin_hours: 48,
  verify: FLAG.newPayee, trip_percent: 0, trip_count: 0, day_secs: 86_400n,
  will: [{ heirs: [{ who: who[5]!, bps: 6_000 }, { who: who[6]!, bps: 4_000 }], silent_days: 180, contest_days: 30, confirms: 3, stages: [{ after_days: 0, bps: 10_000 }], letter: new Uint8Array(32), pulse: [] }],
});

test("a sound policy has no problems", () => expect(policyProblems(good())).toEqual([]));

test.each<[string, (p: VaultPolicy) => void]>([
  ["same address", (p) => { p.members[1]!.who = p.members[0]!.who; }],
  ["another role", (p) => { p.members[3]!.roles |= ROLE.freezer; }],
  ["able to start", (p) => { p.members[0]!.roles = ROLE.approver; }],
  ["never fewer approvals", (p) => { p.tiers[0]!.levels.reverse(); }],
  ["needs 3 approvals, but only 2", (p) => { p.tiers[0]!.levels[1]!.approvals = 3; p.admin_approvals = 1; }],
  ["needs 2 admins, but only 1", (p) => { p.admin_approvals = 2; }],
  ["never be easier", (p) => { p.admin_hours = 23; }],
  ["be the reader", (p) => { p.members.splice(3, 1); }],
  ["between 24 seconds", (p) => { p.day_secs = 23n; }],
  ["add up to 100%", (p) => { p.will[0]!.heirs[0]!.bps = 5_999; }],
  ["last one everything", (p) => { p.will[0]!.stages[0]!.bps = 9_999; }],
  ["4 people would have to agree, but only 3", (p) => { p.will[0]!.confirms = 4; }],
])("it says: %s", (says, spoil) => {
  const p = good();
  spoil(p);
  expect(policyProblems(p).join(" ")).toContain(says);
});
