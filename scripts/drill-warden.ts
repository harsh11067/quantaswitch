/**
 * The real watchtower against a thief who has every owner key of a guarded
 * account, on testnet, about three minutes. The owner made the tower one of two
 * guardians and does nothing during the theft. Meanwhile a family's vault goes
 * quiet, and the tower asks for a sign of life. A "day" of these accounts lasts
 * less than a minute.
 *
 *   npm run drill:warden -- --telegram    also sends the alerts to the chat in .env
 *
 * ALERTS=<file> keeps the alerts as Telegram would get them, for the video.
 */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { Keypair } from "@stellar/stellar-sdk";
import { type ChainMoment, type GuardMandate, type Keys, type Perimeter, ROLE, Vault, type VaultPolicy, balanceOf, createGuarded, dealKeys, footprintOf, landGuardRefusal, paymentCall, trapTag } from "../packages/guard/src/index.ts";
import { fromHex, ozEd25519, transferArgs } from "../packages/sdk/src/index.ts";
import { RpcChain } from "../packages/watchtower/src/chain.ts";
import { type Alert, type AlertSink, Warden, Watchtower, digestGuarded } from "../packages/watchtower/src/index.ts";
import { telegram, telegramHtml } from "../packages/watchtower/src/sinks.ts";
import { SqliteStore } from "../packages/watchtower/src/store.ts";
import { RpcWards } from "../packages/watchtower/src/wards.ts";
import { XLM, explorer, freshClient, loadDeployments, loadV4, server } from "./lib.ts";

const d = loadDeployments();
const v4 = loadV4();
const token = d.native_token;
const say = (what: string, tx?: string) => console.log(`✔ ${what}${tx ? `\n  ${explorer(tx)}` : ""}`);
const sha = (b: Uint8Array | string) => new Uint8Array(createHash("sha256").update(b).digest());
async function until(w: ChainMoment, early = 0n): Promise<void> {
  for (;;) {
    const l = await server.getLatestLedger();
    if (BigInt(l.closeTime) + early >= w.secs && (early > 0n || l.sequence >= w.ledger)) return;
    await new Promise((r) => setTimeout(r, 1_500));
  }
}

const [{ qs, payer }, tower] = await Promise.all([freshClient(), freshClient()]);
const [ed, ed2, bait, friend, thief, shop, haven, mia] = Array.from({ length: 8 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair];
await Promise.all([friend, thief, shop, haven, mia].map((k) => server.fundAddress(k.publicKey())));

const secret = crypto.getRandomValues(new Uint8Array(32));
const store = new SqliteStore(":memory:");
store.setLastLedger((await server.getLatestLedger()).sequence);
const chain = new RpcChain(tower.qs, tower.payer, d.factory, undefined, undefined, v4.guard);
const wards = new RpcWards(tower.qs, tower.payer, { guard: v4.guard, vaultWasm: v4.wasm.vault, tokens: [token] }, (id) => chain.extendTtl(id));
const alerts: Alert[] = [];
const traps: Record<string, Uint8Array[]> = {};
const sinks: AlertSink[] = [async (a) => void alerts.push(a)];
if (process.argv.includes("--telegram")) {
  const { TELEGRAM_BOT_TOKEN: bot, TELEGRAM_CHAT_ID: chat } = process.env;
  assert(bot && chat, "Put a bot's token in .env and run npm run telegram:link first");
  sinks.push(telegram(bot, chat));
}
const watchtower = new Watchtower(chain, store, sinks, { warden: new Warden(wards, store, { lumens: token, traps }) });
const about = (id: string) => alerts.filter((a) => a.account === id && a.severity !== "info");

const perimeter: Perimeter = {
  budgets: [{ token, per_day: 100n * XLM }], haven: haven.publicKey(), known: [shop.publicKey()], callable: [], known_only: true, passport: undefined, verified_only: false,
  trip_percent: 0, trip_count: 0, witness: [], modules: [], guardians: [wards.helper, friend.publicKey()], pay_days: 3, control_days: 3, day_secs: 40n,
};
const owners = [ozEd25519(d.oz_ed25519_verifier, ed), ozEd25519(d.oz_ed25519_verifier, ed2)];
const all: Keys = { keys: owners };
const { account: a, tx } = await createGuarded(qs, fromHex(v4.wasm.oz_wallet), v4.guard, owners, { threshold: 2, perimeter: [perimeter], mandate: [] });
traps[a.id] = [secret];
say("an OpenZeppelin account whose owner made this tower and a friend its guardians", tx.hash);
await qs.transfer(token, payer.publicKey(), a.id, 1_000n * XLM, payer);

await watchtower.tick();
assert(store.guarded().includes(a.id), "the tower didn't find the account");
assert.deepEqual(about(a.id), [], "an alarm without a reason");
say("the tower found it by itself and has nothing to report");

const mandate: GuardMandate = { token, per_call: 2n * XLM, per_day: 5n * XLM, payees: [shop.publicKey()], functions: [], until: BigInt(Math.floor(Date.now() / 1000) + 3_600), purpose: sha("a trap"), tag: trapTag(a.id, secret) };
const agent = ozEd25519(d.oz_ed25519_verifier, bait);
const plant = a.hireCall("backup", agent, mandate);
say("the owner announces a key that is a trap, and the friend stands behind it", (await a.announce(plant, all, { address: friend.publicKey(), signer: friend })).hash);
const theft = paymentCall(token, a.id, thief.publicKey(), 900n * XLM);
say("the thief, with both owner keys, announces 900 of 1,000 XLM to themself", (await a.announce(theft, all)).hash);

await watchtower.tick();
const [planted, stolen] = (await a.state())!.notices;
const heard = about(a.id);
assert.equal(heard.length, 2);
assert(heard.some((x) => x.severity === "critical" && x.text.includes(`Send 900 XLM to ${thief.publicKey()}`)), "it didn't say what the thief wants");
assert(!heard.some((x) => x.text.startsWith("Warden:")), "it didn't give the owner time");
say(`alert: ${heard.find((x) => x.severity === "critical")!.text}`);

// While that waits: a vault with heirs, and nobody at home.
const policy: VaultPolicy = {
  members: [{ who: payer.publicKey(), roles: ROLE.initiator | ROLE.approver | ROLE.admin }, { who: wards.helper, roles: ROLE.freezer }], tiers: [{ token, levels: [{ upto: 100n * XLM, approvals: 1, hours: 0 }] }],
  payees: [], callable: [], haven: undefined, first_hours: 24, separate: false, admin_approvals: 1, admin_hours: 24, verify: 0, trip_percent: 0, trip_count: 0, passport: undefined, verified_only: false,
  will: [{ heirs: [{ who: mia.publicKey(), bps: 10_000 }], silent_days: 2, contest_days: 1, confirms: 2, stages: [{ after_days: 0, bps: 10_000 }], letter: new Uint8Array(32), pulse: [] }], day_secs: 24n,
};
const { vault } = await Vault.create(qs, fromHex(v4.wasm.vault), policy);

await until(stolen!.ready, 55n);
await watchtower.tick();
const did = about(a.id).find((x) => x.text.startsWith("Warden: called it off"));
assert(did, "it let the theft through");
say(`alert: ${did.text}`);
assert.equal((await a.state())!.notices.length, 1, "what the friend stands behind must stay");
const asked = about(vault.id)[0];
assert(asked, "nobody asked the owner of the vault for a sign of life");
say(`alert: ${asked.text}`);
say("the owner of the vault checks in", (await vault.checkIn({ who: payer.publicKey(), signer: payer })).hash);

await until(stolen!.ready);
const plain = await footprintOf(qs, await a.authorize(token, "transfer", transferArgs(a.id, shop.publicKey(), XLM), all));
const refused = await landGuardRefusal(qs, payer, await a.authorize(theft.contract, theft.func, theft.args, all), "NewPayee", plain, { touches: [a.id, a.guard], reads: dealKeys(a.guard, a.id, { who: [thief.publicKey()] }) });
say("the day of the theft comes, and the account refuses it: NewPayee", refused.hash);

await until(planted!.ready);
say("the trap is set", (await a.carryOut(plant, all)).hash);
say("somebody uses the planted key", (await a.pay(token, shop.publicKey(), XLM, { rule: 1, keys: [agent] })).hash);
await watchtower.tick();
const shut = about(a.id).find((x) => x.text.startsWith("Warden: froze"));
assert(shut, "it didn't notice the trap");
say(`alert: ${shut.text}`);
await assert.rejects(a.pay(token, shop.publicKey(), XLM, all), /Frozen/);
say("nothing leaves the account anymore: Frozen");

const before = alerts.filter((x) => x.text.startsWith("Warden:")).length;
await watchtower.tick();
assert.equal(alerts.filter((x) => x.text.startsWith("Warden:")).length, before, "it acted twice");
say("a second look acts on nothing twice");
const history = store.history(a.id, 0);
say(`its weekly digest: ${digestGuarded(await wards.guarded(a.id, history), history, await wards.now(), token)}`);
const left = await balanceOf(qs, token, a.id);
assert.equal(left, 999n * XLM);
if (process.env.ALERTS) writeFileSync(process.env.ALERTS, JSON.stringify(alerts.filter((x) => x.account === a.id).map((x) => telegramHtml(x)), null, 2));
console.log(`\nThe thief had every owner key for the whole time. The account still holds ${left / XLM} of 1,000 XLM. The missing one went to the shop.`);
