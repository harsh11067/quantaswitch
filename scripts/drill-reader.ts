/**
 * The second reader as it is meant to be used, on testnet, in about a minute: a
 * separate Rust program that gets the raw request as text. The wallet's page
 * lies about what the owners sign. The program reads what is really there, and
 * without its signature the account does nothing dangerous.
 *
 * Needs the program: `cargo build --release -p qs-verify`, or QS_VERIFY=<path>.
 */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Address, Keypair, xdr } from "@stellar/stellar-sdk";
import { FLAG, type GuardCall, type Keys, callScVal, createGuarded, footprintOf, landGuardRefusal, paymentCall } from "../packages/guard/src/index.ts";
import { type AuthorizedCall, type OzSigner, PqKey, fromHex, ozEd25519, ozMlDsa } from "../packages/sdk/src/index.ts";
import { XLM, explorer, freshClient, loadDeployments, loadV4, server } from "./lib.ts";

const program = process.env.QS_VERIFY ?? new URL("../target/release/qs-verify", import.meta.url).pathname;
assert(existsSync(program), "build it first: cargo build --release -p qs-verify");
const keyFile = join(mkdtempSync(join(tmpdir(), "qs-")), "key");
/** What the other device does with a text that somebody carried there. */
const device = (input: string, ...args: string[]) => {
  const r = spawnSync(program, [...args, "--key", keyFile], { input, encoding: "utf8" });
  return { ok: r.status === 0, out: r.stdout, told: `${r.stdout}\n${r.stderr}` };
};
const say = (what: string, tx?: string) => console.log(`✔ ${what}${tx ? `\n  ${explorer(tx)}` : ""}`);

const d = loadDeployments();
const v4 = loadV4();
const token = d.native_token;
const { qs, payer } = await freshClient();
const [alice, thief, haven, friend] = Array.from({ length: 4 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair];
await Promise.all([alice, thief, haven, friend].map((k) => server.fundAddress(k.publicKey())));

const printed = device("", "keygen").told;
const key = fromHex(/\b[0-9a-f]{64}\b/.exec(printed)![0]);
const reader: OzSigner = { verifier: v4.witness, keyData: key, sign: () => assert.fail("this key is on the other device") };
const owners = [ozEd25519(d.oz_ed25519_verifier, Keypair.random()), ozMlDsa(d.mldsa_verifier, PqKey.random())];
const all: Keys = { keys: owners };
const { account: a, tx } = await createGuarded(qs, fromHex(v4.wasm.oz_wallet), v4.guard, [...owners, reader], {
  threshold: 2, mandate: [],
  perimeter: [{
    budgets: [{ token, per_day: 100n * XLM }], haven: haven.publicKey(), known: [], callable: [], known_only: true, passport: v4.passport, verified_only: false, trip_percent: 0, trip_count: 0,
    witness: [{ verifier: v4.witness, key, flags: FLAG.all }], modules: [], guardians: [friend.publicKey()], pay_days: 1, control_days: 2, day_secs: 20n,
  }],
});
say("an OpenZeppelin account that wants a second reader for everything dangerous", tx.hash);
await qs.transfer(token, payer.publicKey(), a.id, 1_000n * XLM, payer);

const addr = (s: string) => Address.fromString(s).toScVal();
const announce = (c: GuardCall) =>
  a.authorize(a.id, "execute", [addr(v4.guard), xdr.ScVal.scvSymbol("announce"), xdr.ScVal.scvVec([addr(a.id), callScVal(c), xdr.ScVal.scvVoid()])], all);
const text = (c: AuthorizedCall) => Buffer.from(c.auth[0]!.toXdr()).toString("base64");
const back = (c: AuthorizedCall, line: string): AuthorizedCall => ({ ...c, auth: [xdr.SorobanAuthorizationEntry.fromXdr(line.trim(), "base64")] });

// The page says "50 XLM to Alice". This is what it has the owners sign.
const wanted = paymentCall(token, a.id, alice.publicKey(), 150n * XLM);
const theft = await announce(paymentCall(token, a.id, thief.publicKey(), 900n * XLM));
const shown = device(text(theft), "inspect");
assert(shown.ok, shown.told);
assert(shown.told.includes("ANNOUNCE") && shown.told.includes(`PAY 900 XLM to ${thief.publicKey()}`), shown.told);
assert(!shown.told.includes(alice.publicKey()));
assert(shown.told.includes("NEW DESTINATION") && shown.told.includes("OVER THE BUDGET"), shown.told);
say("the page says 150 XLM to Alice. The program on the other device says:");
console.log(shown.told.split("\n").map((l) => `    ${l}`).join("\n").trimEnd());

// The machine is told to agree to payments to Alice only.
const strict = ["sign", "--unattended", "--allow", "new-payee,large", "--payee", alice.publicKey()];
const no = device(text(theft), ...strict);
assert(!no.ok && no.out.trim() === "", no.told);
say(`told to agree to Alice only, it doesn't sign: ${no.told.trim().split("\n").at(-1)!.trim()}`);

const honest = await announce(wanted);
const yes = device(text(honest), ...strict);
assert(yes.ok, yes.told);
const both = back(honest, yes.out);
const at = await footprintOf(qs, both);
const touches = [a.id, v4.guard, v4.passport, v4.witness];
const alone = await landGuardRefusal(qs, payer, theft, "WitnessMissing", at, { touches });
say("the lie, sent without the program's signature: WitnessMissing", alone.hash);
say("the truth, with the owners' signatures and the program's", (await qs.submitter.submit(both)).hash);

const ready = (await a.state())!.notices[0]!.ready;
for (;;) {
  const l = await server.getLatestLedger();
  if (BigInt(l.closeTime) >= ready.secs && l.sequence >= ready.ledger) break;
  await new Promise((r) => setTimeout(r, 1_500));
}
const due = await a.authorize(token, "transfer", wanted.args, all);
const last = device(text(due), ...strict);
assert(last.ok && device(text(due), "inspect").told.includes("Its wait is over"), "it doesn't know that this was announced");
say("the day in public is over, and the program sees that. Alice gets her 150 XLM", (await qs.submitter.submit(back(due, last.out))).hash);
