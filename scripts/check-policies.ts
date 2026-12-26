/**
 * The web app says in words what is wrong with a vault's rules before anybody
 * pays for finding out. This asks the contract on testnet about the same rules
 * and compares. Nothing is sent, and no key is needed. About a minute.
 *
 *   node scripts/check-policies.ts [how many] [seed]
 */
import { Account, Address, Keypair, Networks, Operation, TransactionBuilder, rpc, scValToNative } from "@stellar/stellar-sdk";
import { readFileSync } from "node:fs";
import { FLAG, ROLE, VAULT_ERRORS, type VaultPolicy, policyProblems, vaultArgs } from "../packages/guard/src/index.ts";
import { Dice } from "../packages/guard/src/traffic.ts";
import { fromHex } from "../packages/sdk/src/index.ts";

const d = JSON.parse(readFileSync(new URL("../deployments.json", import.meta.url), "utf8"));
const server = new rpc.Server("https://soroban-testnet.stellar.org");
const [count = 250, seed = 7] = process.argv.slice(2).map(Number);
const dice = new Dice(seed);
const pick = <T>(list: readonly T[]): T => list[dice.roll(list.length)]!;

const G = Array.from({ length: 30 }, (_, i) => Keypair.fromRawEd25519Seed(new Uint8Array(32).fill(i + 1)).publicKey());
const token = d.native_token as string;
const other = d.v4.assets.USDC as string;
const { initiator: I, approver: A, admin: D, verifier: V, freezer: F } = ROLE;

const base = (): VaultPolicy => ({
  members: [{ who: G[0]!, roles: I | A }, { who: G[1]!, roles: A | D }, { who: G[2]!, roles: A | D }, { who: G[3]!, roles: D }, { who: G[4]!, roles: V }, { who: G[5]!, roles: F }],
  tiers: [{ token, levels: [{ upto: 100n, approvals: 1, hours: 0 }, { upto: 400n, approvals: 2, hours: 24 }] }],
  payees: [], callable: [], haven: G[6]!, passport: undefined, verified_only: false, first_hours: 24, separate: true,
  admin_approvals: 2, admin_hours: 48, verify: FLAG.newPayee, trip_percent: 0, trip_count: 20, day_secs: 86_400n,
  will: [{ heirs: [{ who: G[7]!, bps: 6_000 }, { who: G[8]!, bps: 4_000 }], silent_days: 180, contest_days: 30, confirms: 2, stages: [{ after_days: 0, bps: 2_500 }, { after_days: 30, bps: 10_000 }], letter: new Uint8Array(32), pulse: [] }],
});

/** Each changes one thing, mostly to a value next to a limit. */
const TWISTS: ((p: VaultPolicy) => void)[] = [
  (p) => { const n = pick([6, 15, 16, 17]); while (p.members.length < n) p.members.push({ who: G[8 + p.members.length]!, roles: A }); },
  (p) => { pick(p.members).roles = pick([0, I, A, D, V, F, I | A, A | D, V | F, I | V, 32, 63]); },
  (p) => { p.members.splice(pick([0, 1, 2, 3, 4, 5]), 1); },
  (p) => { pick(p.members).who = pick([G[0]!, G[20]!]); },
  (p) => { p.separate = false; },
  (p) => { p.admin_approvals = pick([0, 1, 2, 3, 4]); },
  (p) => { p.admin_hours = pick([0, 1, 23, 24, 25, 720, 721]); },
  (p) => { p.first_hours = pick([0, 24, 48, 49, 720]); },
  (p) => { if (p.tiers[0]) p.tiers[0].levels = pick([[], [{ upto: 0n, approvals: 1, hours: 0 }], [{ upto: 5n, approvals: 0, hours: 0 }], [{ upto: 5n, approvals: 2, hours: 0 }, { upto: 9n, approvals: 1, hours: 0 }], [{ upto: 5n, approvals: 1, hours: 9 }, { upto: 9n, approvals: 1, hours: 8 }], [{ upto: 5n, approvals: 1, hours: 0 }, { upto: 5n, approvals: 1, hours: 0 }], [{ upto: 5n, approvals: 3, hours: 0 }], [{ upto: 5n, approvals: 1, hours: 48 }], [{ upto: 5n, approvals: 1, hours: 49 }]]); },
  (p) => { const n = pick([4, 5]); if (p.tiers[0]) p.tiers[0].levels = Array.from({ length: n }, (_, i) => ({ upto: BigInt(i + 1), approvals: 1, hours: 0 })); },
  (p) => { p.tiers.push({ token: pick([token, other]), levels: [{ upto: 1n, approvals: 1, hours: 0 }] }); },
  (p) => { const n = pick([7, 8]); for (let i = 0; i < n; i++) p.tiers.push({ token: G[10 + i]!, levels: [{ upto: 1n, approvals: 1, hours: 0 }] }); },
  (p) => { p.tiers = []; },
  (p) => { p.payees = G.slice(0, pick([1, 24, 25])); },
  (p) => { p.callable = pick([[token], [other], G.slice(0, 12), G.slice(0, 13)]); },
  (p) => { p.verify = pick([0, FLAG.all, FLAG.all + 1]); },
  (p) => { p.trip_percent = pick([0, 9, 10, 100, 101]); },
  (p) => { p.trip_count = pick([0, 1, 2, 3]); },
  (p) => { p.verified_only = true; p.passport = pick([undefined, d.v4.passport as string]); },
  (p) => { p.day_secs = pick([23n, 24n, 86_400n, 86_401n]); },
  (p) => { p.haven = undefined; },
  (p) => { p.will = pick([[], [p.will[0]!, p.will[0]!]]); },
  (p) => { const w = p.will[0]; if (w) w.heirs = pick([[], [{ who: G[7]!, bps: 10_000 }], [{ who: G[7]!, bps: 9_999 }], [{ who: G[7]!, bps: 5_000 }, { who: G[7]!, bps: 5_000 }], [{ who: G[7]!, bps: 0 }, { who: G[8]!, bps: 10_000 }], Array.from({ length: 8 }, (_, i) => ({ who: G[i + 7]!, bps: 1_250 })), Array.from({ length: 10 }, (_, i) => ({ who: G[i + 7]!, bps: 1_000 }))]); },
  (p) => { const w = p.will[0]; if (w) w.stages = pick([[], [{ after_days: 0, bps: 10_000 }], [{ after_days: 0, bps: 9_999 }], [{ after_days: 3_650, bps: 10_000 }], [{ after_days: 3_651, bps: 10_000 }], [{ after_days: 0, bps: 0 }, { after_days: 1, bps: 10_000 }], [{ after_days: 1, bps: 500 }, { after_days: 1, bps: 10_000 }], [{ after_days: 0, bps: 500 }, { after_days: 1, bps: 500 }, { after_days: 2, bps: 10_000 }], ...[6, 7].map((n) => Array.from({ length: n }, (_, i) => ({ after_days: i, bps: i === n - 1 ? 10_000 : i + 1 })))]); },
  (p) => { const w = p.will[0]; if (w) w.silent_days = pick([0, 1, 3_650, 3_651]); },
  (p) => { const w = p.will[0]; if (w) w.contest_days = pick([0, 1, 365, 366]); },
  (p) => { const w = p.will[0]; if (w) w.confirms = pick([0, 1, 3, 4]); },
  (p) => { const w = p.will[0]; if (w) w.pulse = G.slice(0, pick([1, 2])).map((account) => ({ guard: d.v4.guard as string, account })); },
  (p) => { p.members.at(-1)!.who = G[7]!; if (p.will[0]) p.will[0].confirms = pick([2, 3]); },
];

/** What the contract's constructor says. Anything but a yes or its own no is an error here. */
async function contractSays(p: VaultPolicy): Promise<boolean> {
  const tx = new TransactionBuilder(new Account(G[0]!, "0"), { fee: "100", networkPassphrase: Networks.TESTNET })
    .addOperation(Operation.createCustomContract({ address: Address.fromString(G[0]!), wasmHash: fromHex(d.v4.wasm.vault), constructorArgs: vaultArgs(p) }))
    .setTimeout(60).build();
  for (let attempt = 1; ; attempt++) {
    const sim = await server.simulateTransaction(tx).catch((e: unknown) => ({ error: `network: ${e}` }));
    if (!("error" in sim)) return true;
    // A constructor's own error only shows in the events. The error itself says that it failed.
    const said = "events" in sim ? sim.events.map((e) => { const { body } = e.event; return body.v0.data; }) : [];
    const codes = [...JSON.stringify([sim.error, said.map((v) => scValToNative(v) as unknown)], (_, x: unknown) => (typeof x === "bigint" ? `${x}` : x)).matchAll(/Contract, #(\d+)|"contract","code":(\d+)/g)].map((m) => VAULT_ERRORS.get(Number(m[1] ?? m[2])));
    if (codes.includes("InvalidPolicy")) return false;
    if (attempt === 5 || !sim.error.startsWith("network")) throw new Error(`${sim.error} ${JSON.stringify(said)}`.slice(0, 1_500));
    await new Promise((r) => setTimeout(r, 1_000 * attempt));
  }
}

const policies = Array.from({ length: count }, (_, n) => {
  const p = base();
  // Every change alone first, then two or three at once.
  if (n < TWISTS.length * 4) TWISTS[n % TWISTS.length]!(p);
  else for (let k = 0; k < pick([2, 3]); k++) pick(TWISTS)(p);
  return p;
});
let [yes, no, wrong] = [0, 0, 0];
let next = 0;
await Promise.all(Array.from({ length: 6 }, async () => {
  for (let n = next++; n < policies.length; n = next++) {
    const p = policies[n]!;
    const here = policyProblems(p);
    const there = await contractSays(p);
    there ? yes++ : no++;
    if (there !== (here.length === 0)) {
      wrong++;
      console.log(`✘ ${n}: the contract says ${there ? "yes" : "no"}, the page says ${here.join(" ") || "yes"}`, JSON.stringify(p, (_, x) => (typeof x === "bigint" ? `${x}` : x)));
    }
  }
}));
console.log(`${yes + no} sets of rules: the contract takes ${yes} and refuses ${no}. The page disagrees about ${wrong}.`);
process.exitCode = wrong ? 1 : 0;
