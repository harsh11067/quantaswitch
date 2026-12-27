/**
 * The guard and the vault on testnet. As before, every attack is really
 * submitted, and must fail on chain with the exact error named here. Writes the
 * `v4` section of proof.json. Needs no secrets.
 *
 * The accounts here live on a fast clock, where a "day" lasts 15 seconds, or
 * this would take weeks. That is a setting of the account, not another code
 * path, and the stage score calls such an account a rehearsal.
 */
import { randomBytes, createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { Address, Asset, Keypair, Operation, TransactionBuilder, nativeToScVal, scValToNative, xdr } from "@stellar/stellar-sdk";
import { type AuthorizedCall, type OzSigner, PqKey, type QuantaSwitch, type TxResult, createContract, fromHex, invocation, landRefusal, ozEd25519, ozMlDsa, ozSignerScVal, sendAndWait, toHex, transferArgs } from "../packages/sdk/src/index.ts";
import {
  type By, type ChainMoment, FLAG, type Footprint, type GuardCall, type GuardMandate, GuardedAccount, type Keys, type Perimeter, ROLE, Vault, type VaultPolicy, type What, type Will,
  ModuleRegistry, OUTCOME_ERRORS, balanceOf, callScVal, createGuarded, dealKeys, foldTicker, footprintOf, guardSpecs, landGuardRefusal, outcomeArgs, ozWitness, paymentCall, stageOf, trapTag, vaultKeys,
} from "../packages/guard/src/index.ts";
import { PASSPHRASE, XLM, explorer, freshClient, loadDeployments, loadV2, loadV4, server } from "./lib.ts";

const d = loadDeployments();
const v4 = loadV4();
const token = d.native_token;
const DAY = 15n;
const G = (n: bigint) => n * XLM;

interface Row {
  id: string;
  name: string;
  expect: "ok" | "fail";
  error?: string;
  tx: string;
  explorer: string;
  cpu?: number;
  fee_stroops?: string;
  tx_bytes?: number;
}
const rows: Row[] = [];
const contracts: Record<string, string> = { guard: v4.guard, passport: v4.passport, module_registry: v4.modules, witness_verifier: v4.witness, outcome: v4.outcome };
const facts: Record<string, unknown> = {};

function add(r: Row) {
  rows.push(r);
  console.log(`${r.id.padStart(4)}  ${r.name}  ${r.expect === "ok" ? "\x1b[32m✔\x1b[0m" : `\x1b[31m✘ ${r.error}\x1b[0m`}`);
}
const ok = <T extends TxResult>(id: string, name: string, r: T): T => {
  add({ id, name, expect: "ok", tx: r.hash, explorer: explorer(r.hash), cpu: r.cpu, fee_stroops: `${r.fee}`, tx_bytes: r.bytes });
  return r;
};
const must = (what: string, yes: boolean) => {
  if (!yes) throw new Error(`not true: ${what}`);
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(w: ChainMoment): Promise<void> {
  for (;;) {
    const l = await server.getLatestLedger();
    if (BigInt(l.closeTime) >= w.secs && l.sequence >= w.ledger) return;
    await sleep(1_500);
  }
}
/** Several accounts in one transaction, paid by `payer`. */
async function classic(payer: Keypair, ops: xdr.Operation[], more: Keypair[] = []) {
  const b = new TransactionBuilder(await server.getAccount(payer.publicKey()), { fee: "10000", networkPassphrase: PASSPHRASE });
  ops.forEach((o) => b.addOperation(o));
  const tx = b.setTimeout(60).build();
  tx.sign(payer, ...more);
  const r = await sendAndWait(server, tx);
  if (r.status !== "SUCCESS") throw new Error("a classic transaction failed");
}
const fund = (payer: Keypair, who: Keypair[]) => classic(payer, who.map((k) => Operation.createAccount({ destination: k.publicKey(), startingBalance: "20" })));
/** What somebody has more than the 20 XLM that everybody starts with. */
const gained = async (qs: QuantaSwitch, who: Keypair) => (await balanceOf(qs, token, who.publicKey())) - G(20n);

const executeArgs = (target: string, fn: string, args: xdr.ScVal[]) => [Address.fromString(target).toScVal(), xdr.ScVal.scvSymbol(fn), xdr.ScVal.scvVec(args)];

/** An asset of our own that calls itself USDC. */
async function fakeDollar(qs: QuantaSwitch, payer: Keypair, to: string): Promise<string> {
  const issuer = Keypair.random();
  await fund(payer, [issuer]);
  const asset = new Asset("USDC", issuer.publicKey());
  await qs.submitter.submit({ func: xdr.HostFunction.hostFunctionTypeCreateContract(new xdr.CreateContractArgs({ contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAsset(asset.toXDRObject()), executable: xdr.ContractExecutable.contractExecutableStellarAsset() })), auth: [] });
  const id = asset.contractId(PASSPHRASE);
  await qs.invoke(id, "mint", [Address.fromString(to).toScVal(), nativeToScVal(G(500n), { type: "i128" })], { signers: { [issuer.publicKey()]: issuer } }, new Map());
  return id;
}

/** What the passport looks at before it calls an asset a lookalike. */
const tickerKeys = (assets: string[]): xdr.LedgerKey[] => {
  const data = (key: xdr.ScVal) => xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({ contract: Address.fromString(v4.passport).toScAddress(), key, durability: xdr.ContractDataDurability.persistent }));
  const folded = new Uint8Array(12);
  folded.set(new TextEncoder().encode(foldTicker("USDC")));
  return [...assets.map((x) => data(xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Record"), Address.fromString(x).toScVal()]))), data(xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Ticker"), xdr.ScVal.scvBytes(folded)]))];
};

/** Rows G1 to G9: an OpenZeppelin account, and a thief who has every key. */
async function guard() {
  const { qs, payer } = await freshClient();
  const [ed, pq, second, agentKey] = [Keypair.random(), PqKey.random(), PqKey.random(), Keypair.random()];
  const [g1, g2, thief, bob, haven, shop] = Array.from({ length: 6 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair, Keypair, Keypair];
  await fund(payer, [g1, g2, thief, bob, haven, shop]);
  const owners = [ozEd25519(d.oz_ed25519_verifier, ed), ozMlDsa(d.mldsa_verifier, pq)];
  const perimeter: Perimeter = {
    budgets: [{ token, per_day: G(100n) }],
    haven: haven.publicKey(),
    known: [bob.publicKey()],
    callable: [],
    known_only: true,
    passport: v4.passport,
    verified_only: false,
    trip_percent: 100,
    trip_count: 20,
    witness: [{ verifier: v4.witness, key: second.ref.pk_hash, flags: FLAG.all }],
    modules: [{ registry: v4.modules, auditors: [g1.publicKey()], min: 1 }],
    guardians: [g1.publicKey(), g2.publicKey()],
    pay_days: 1,
    control_days: 2,
    day_secs: DAY,
  };
  const { account: a, tx } = await createGuarded(qs, fromHex(v4.wasm.oz_wallet), v4.guard, [...owners, ozWitness(v4.witness, second, 0)], { threshold: 2, perimeter: [perimeter], mandate: [] });
  contracts.example_oz_account = a.id;
  ok("G1", "an unchanged OpenZeppelin account is born with the guard on its first rule", tx);
  await qs.transfer(token, payer.publicKey(), a.id, G(1_000n), payer);

  /** Both owner keys. This is what the thief has, too. */
  const all: Keys = { keys: owners };
  const seen = (flags: number): Keys => ({ keys: [...owners, ozWitness(v4.witness, second, flags)] });
  const pay = (to: string, amount: bigint) => paymentCall(token, a.id, to, amount);
  ok("G2", "the owner pays 10 XLM to somebody known, at once", await a.pay(token, bob.publicKey(), G(10n), all));

  const [plain, witnessed, executed] = await Promise.all([
    footprintOf(qs, await a.authorize(token, "transfer", transferArgs(a.id, bob.publicKey(), XLM), all)),
    // The haven needs no witness, but one may sign all the same.
    footprintOf(qs, await a.authorize(token, "transfer", transferArgs(a.id, haven.publicKey(), XLM), seen(0))),
    a.authorize(a.id, "execute", executeArgs(v4.guard, "announce", [Address.fromString(a.id).toScVal(), callScVal(pay(shop.publicKey(), XLM)), xdr.ScVal.scvVoid()]), seen(FLAG.newPayee)).then((c) => footprintOf(qs, c)),
  ]);
  const refused = async (id: string, name: string, error: string, call: AuthorizedCall | Promise<AuthorizedCall>, at: Footprint = plain, touches: string[] = [], payees: string[] = [], reads: xdr.LedgerKey[] = []) => {
    const r = await landGuardRefusal(qs, payer, await call, error, at, { touches: [a.id, a.guard, v4.passport, v4.witness, v4.modules, ...touches], reads: [...dealKeys(a.guard, a.id, { who: payees }), ...reads] });
    add({ id, name, expect: "fail", error: r.error, tx: r.hash, explorer: explorer(r.hash) });
  };
  const signed = (c: GuardCall, by: Keys = all) => a.authorize(c.contract, c.func, c.args, by);

  // Every key is stolen. The witness on the other device is not.
  await refused("G3", "a thief with BOTH owner keys pays themself", "NewPayee", signed(pay(thief.publicKey(), G(50n))), plain, [], [thief.publicKey()]);
  await refused("G3a", "the thief sends more than the daily budget to somebody known", "OverBudget", signed(pay(bob.publicKey(), G(101n))));
  const approve = { contract: token, func: "approve", args: [Address.fromString(a.id).toScVal(), Address.fromString(thief.publicKey()).toScVal(), nativeToScVal(G(900n), { type: "i128" }), nativeToScVal((await server.getLatestLedger()).sequence + 1_000, { type: "u32" })] };
  await refused("G3b", "the thief asks for an allowance instead of a payment", "Allowance", signed(approve));
  const door = a.ownCall("add_context_rule", { context_type: { tag: "Default" }, name: "door", valid_until: undefined, signers: [], policies: new Map() });
  door.args[3] = xdr.ScVal.scvVec([ozSignerScVal(ozEd25519(d.oz_ed25519_verifier, thief))]);
  door.args[4] = xdr.ScVal.scvMap([]);
  const known = new ModuleRegistry(qs, v4.modules);
  const words = async (m: string) => known.keyOf(m, g1.publicKey());
  // The auditor of this story has read OpenZeppelin's verifier and the guard. Not the ML-DSA verifier.
  for (const code of [d.wasm.oz_ed25519_verifier, v4.wasm.guard]) await known.attest({ who: g1.publicKey(), signer: g1 }, fromHex(code), { report: "https://github.com/harsh11067/quantaswitch/blob/main/docs/AUDIT.md", report_hash: new Uint8Array(32), until: BigInt(Math.floor(Date.now() / 1000) + 86_400) });
  await refused("G3c", "the thief adds a rule that the guard isn't on", "OpenRule", signed(door), plain, [d.oz_ed25519_verifier], [], [await words(d.oz_ed25519_verifier)]);
  const unknown = { contract: a.id, func: "add_signer", args: [nativeToScVal(0, { type: "u32" }), ozSignerScVal(ozMlDsa(d.mldsa_verifier, PqKey.random()))] };
  await refused("G3d", "a signer whose verifier no auditor of this account has read", "Unattested", signed(unknown), plain, [d.mldsa_verifier], [], [await words(d.mldsa_verifier)]);
  await refused("G3e", "the thief takes the guard off", "Settings", signed(a.ownCall("remove_policy", { context_rule_id: 0, policy_id: 0 })));
  await refused("G3f", "the thief announces a payment, without the witness", "WitnessMissing", a.authorize(a.id, "execute", executeArgs(v4.guard, "announce", [Address.fromString(a.id).toScVal(), callScVal(pay(thief.publicKey(), G(900n))), xdr.ScVal.scvVoid()]), all), executed);
  await refused("G3g", "the thief lies to the witness about what is signed", "WitnessBlind", a.authorize(a.id, "execute", executeArgs(v4.guard, "announce", [Address.fromString(a.id).toScVal(), callScVal(pay(thief.publicKey(), G(900n))), xdr.ScVal.scvVoid()]), seen(0)), executed);

  // A fake asset.
  const market = await createContract(qs, fromHex(loadV2().wasm.drill_market), []);
  const marketId = scValToNative(market.value!) as string;
  const fake = await fakeDollar(qs, payer, marketId);
  contracts.example_fake_usdc = fake;
  const bargain = { contract: marketId, func: "swap", args: [a.id, token, fake].map((x) => Address.fromString(x).toScVal()).concat(nativeToScVal(G(5n), { type: "i128" })) };
  await refused("G4", "a good price for something that only calls itself USDC", "FakeAsset", signed(bargain), plain, [fake, marketId], [token, fake], [...tickerKeys([a.id, token, fake, marketId]), ...dealKeys(a.guard, a.id, { uses: [[marketId, "swap"]] })]);

  // Saying it first.
  const rent = pay(shop.publicKey(), G(300n));
  ok("G5", "the owner announces 300 XLM to a new payee. A guardian stands behind it", await a.announce(rent, all, { address: g1.publicKey(), signer: g1 }));
  await refused("G5a", "the thief, with both keys, calls it off", "Backed", a.authorizeRefused(a.id, "execute", executeArgs(v4.guard, "cancel", [Address.fromString(a.id).toScVal(), Address.fromString(a.id).toScVal(), xdr.ScVal.scvVec([xdr.ScVal.scvU64((await a.state())!.notices[0]!.id)])]), all), executed);
  await until((await a.state())!.notices[0]!.ready);
  ok("G5b", "after a public day the payment goes through, exactly as announced", await a.carryOut(rent, all));

  const theft = pay(thief.publicKey(), G(600n));
  ok("G6", "a thief who has fooled the witness, too, announces 600 XLM to themself", await a.announce(theft, seen(FLAG.newPayee | FLAG.large)));
  ok("G6a", "a guardian presses stop: a day's freeze, and the announcement is gone", await a.asGuardian("stop", g2.publicKey(), {}, g2));
  await refused("G6b", "the thief pays somebody known from the frozen account", "Frozen", signed(pay(bob.publicKey(), XLM)));
  ok("G6c", "the owner still reaches the haven", await a.pay(token, haven.publicKey(), G(20n), all));
  const frozen = (await a.state())!.frozen_until;
  await until(frozen);
  await refused("G6d", "the day passes, but the theft was cancelled", "NewPayee", signed(theft), plain, [], [thief.publicKey()]);

  // An agent gets a purpose, not a key.
  const agent: OzSigner = ozEd25519(d.oz_ed25519_verifier, agentKey);
  const secret = new Uint8Array(randomBytes(32));
  const sha = (b: Uint8Array | string) => new Uint8Array(createHash("sha256").update(b).digest());
  const mandate: GuardMandate = { token, per_call: G(2n), per_day: G(5n), payees: [shop.publicKey()], functions: [], until: BigInt(Math.floor(Date.now() / 1000) + 3_600), purpose: sha("Buy API calls from the shop, at most 2 XLM each"), tag: trapTag(a.id, secret) };
  const hire = a.hireCall("shopping agent", agent, mandate);
  ok("G7", "the owner announces a rule for an agent: 2 XLM a call, 5 a day, one shop", await a.announce(hire, all, { address: g1.publicKey(), signer: g1 }));
  await until((await a.state())!.notices[0]!.ready);
  ok("G7a", "two public days later the agent is hired", await a.carryOut(hire, all));
  must("no rule of the account is without the guard", (await a.openRules()).length === 0);
  const bot: Keys = { rule: 1, keys: [agent] };
  ok("G7b", "the agent buys something for 2 XLM, with a key of its own", await a.pay(token, shop.publicKey(), G(2n), bot));
  const agents = await footprintOf(qs, await a.authorize(token, "transfer", transferArgs(a.id, shop.publicKey(), XLM), bot));
  await refused("G7c", "a prompt injection makes the agent pay the thief", "MandatePayee", signed(pay(thief.publicKey(), XLM), bot), agents, [], [thief.publicKey()]);
  await refused("G7d", "the agent pays the shop too much at once", "MandateOver", signed(pay(shop.publicKey(), G(3n)), bot), agents);
  await refused("G7e", "the agent calls a contract it has no business with", "MandateCall", signed({ contract: marketId, func: "swap", args: [Address.fromString(a.id).toScVal(), Address.fromString(token).toScVal(), Address.fromString(token).toScVal(), nativeToScVal(XLM, { type: "i128" })] }, bot), agents, [marketId]);
  ok("G8", "somebody reveals the tripwire's secret: the agent is out, and the account freezes", await a.tripWire(1, secret));
  await until((await a.state())!.frozen_until);
  await refused("G8a", "the freeze is over, but the agent's mandate isn't coming back", "MandateEnded", signed(pay(shop.publicKey(), XLM), bot), agents);

  // How it ends, not how it starts. A second account, where the market is listed.
  const spare = Keypair.random();
  const easy = await createGuarded(qs, fromHex(v4.wasm.oz_wallet), v4.guard, [ozEd25519(d.oz_ed25519_verifier, spare)], { threshold: 1, perimeter: [{ ...perimeter, callable: [marketId, v4.outcome], witness: [], modules: [], known: [marketId], budgets: [{ token, per_day: G(100n) }] }], mandate: [] });
  const trader = easy.account;
  const key: Keys = { keys: [ozEd25519(d.oz_ed25519_verifier, spare)] };
  await qs.transfer(token, payer.publicKey(), trader.id, G(200n), payer);
  await qs.transfer(token, payer.publicKey(), marketId, G(200n), payer);
  const swap: GuardCall = { contract: marketId, func: "swap", args: [Address.fromString(trader.id).toScVal(), Address.fromString(token).toScVal(), Address.fromString(token).toScVal(), nativeToScVal(G(5n), { type: "i128" })] };
  const theirs = (id: string, name: string, error: string, call: AuthorizedCall, at: Footprint, touches: string[], who: string[], uses: [string, string][]) =>
    landGuardRefusal(qs, payer, call, error, at, { touches: [trader.id, v4.guard, v4.passport, ...touches], reads: [...tickerKeys([token, marketId, ...who]), ...dealKeys(v4.guard, trader.id, { who: [token, marketId, ...who], uses })] })
      .then((r) => add({ id, name, expect: "fail", error: r.error, tx: r.hash, explorer: explorer(r.hash) }));
  const pays = await footprintOf(qs, await trader.authorize(token, "transfer", transferArgs(trader.id, marketId, XLM), key));
  // Being on the list isn't enough. What a function does is seen the first time it is used, in public.
  await theirs("G9", "the market is on the owner's list, but nobody has seen this account use it", "UnknownContract", await trader.authorizeRefused(marketId, "swap", swap.args, key), pays, [marketId], [], [[marketId, "swap"]]);
  const deadline = () => BigInt(Math.floor(Date.now() / 1000) + 300);
  const bound = [{ asset: token, min_change: 0n }];
  const run = () => trader.authorize(v4.outcome, "run", outcomeArgs(trader.id, [swap], bound, deadline()), key);
  // The same deal, said a day before. Its deadline has to outlive the day.
  const later = outcomeArgs(trader.id, [swap], bound, deadline());
  const first: GuardCall = { contract: v4.outcome, func: "run", args: later };
  await trader.announce(first, key);
  ok("G9a", "so the owner announces the deal, and what it does with the market", await trader.announce(swap, key));
  await until((await trader.state())!.notices.at(-1)!.ready);
  ok("G9b", "after a public day it goes through. From now on the account knows this market", await trader.carryOut(first, key));
  ok("G9c", "the next deal needs no wait. It is signed for its outcome: nothing may be missing afterwards", await qs.submitter.submit(await run()));
  // What the review of 27 December found: the market may pay whoever the call names.
  const names = swap.args.with(2, Address.fromString(thief.publicKey()).toScVal());
  await theirs("G9d", "a thief with every key has the known market name the thief", "NewPayee", await trader.authorizeRefused(marketId, "swap", names, key), pays, [marketId], [thief.publicKey()], [[marketId, "swap"]]);
  const honest = await run();
  const at = await footprintOf(qs, honest);
  await qs.invoke(marketId, "turn", [xdr.ScVal.scvU32(1)], {}, new Map());
  const ofOutcome = (code: number, id?: string) => (id === v4.outcome ? OUTCOME_ERRORS.get(code) : undefined);
  const broken = await landGuardRefusal(qs, payer, { ...honest, names: ofOutcome }, "Broken", at, { touches: [marketId, v4.outcome] });
  add({ id: "G9e", name: "the market turns crooked between signing and landing", expect: "fail", error: broken.error, tx: broken.hash, explorer: explorer(broken.hash) });

  const [p, risk, held] = await Promise.all([a.perimeter(), a.atRisk(), balanceOf(qs, token, a.id)]);
  const stage = stageOf({ perimeter: p, openRules: await a.openRules(), owners: { count: 2, threshold: 2, quantumSafe: 1 }, balances: { [token]: held }, atRisk: risk });
  must(`every check but the clock holds: ${stage.next?.id}`, stage.stage === 2 && stage.rehearsal);
  const stolen = await gained(qs, thief);
  must("the thief got nothing", stolen === 0n);
  facts.guard = { lost_to_a_thief_with_every_owner_key: `${stolen}`, held_at_the_end: `${held}`, stage: stage.stage, rehearsal: stage.rehearsal };
}

/** A vault, the people who have a say in it, and how to show a refusal. */
async function vaultOf(policy: VaultPolicy, funds: bigint, people: Record<string, Keypair>) {
  const { qs, payer } = await freshClient();
  await fund(payer, Object.values(people));
  const { vault, tx } = await Vault.create(qs, fromHex(v4.wasm.vault), policy);
  await qs.transfer(token, payer.publicKey(), vault.id, funds, payer);
  const by = (k: Keypair): By => ({ who: k.publicKey(), signer: k });
  const refused = async (id: string, name: string, error: string, call: AuthorizedCall, touches: string[] = []) => {
    const { next_id, estates } = await vault.state();
    const all = Object.values(people).map((k) => k.publicKey());
    const keys = vaultKeys(vault.id, { intents: Array.from({ length: Number(next_id) }, (_, i) => BigInt(i)), paid: [...all, token, ...touches], uses: [...touches.map((t) => [t, "swap"] as [string, string]), [token, "transfer"]], accounts: all, tokens: [token], released: Array.from({ length: estates + 1 }, (_, i) => [i, token] as [number, string]) });
    const r = await landRefusal(server, PASSPHRASE, payer, call, { touches: [vault.id, token, ...touches], keys, expect: error });
    add({ id, name, expect: "fail", error: r.error, tx: r.hash, explorer: explorer(r.hash) });
  };
  /** A call that is refused before it could be recorded. */
  const early = (fn: string, args: object, k: Keypair) => qs.authorizeUnrecorded(vault.id, fn, guardSpecs.vault.funcArgsToScVals(fn, args), k.publicKey(), k, vault.names);
  const bare = (fn: string, args: object): AuthorizedCall => ({ func: invocation(vault.id, fn, guardSpecs.vault.funcArgsToScVals(fn, args)), auth: [], names: vault.names });
  return { qs, payer, vault, tx, by, refused, early, bare };
}
const who = (k: Keypair) => k.publicKey();
const NONE = { payees: [], callable: [], passport: undefined, verified_only: false, will: [] };

/** Rows T1 to T8: money that belongs to several people. */
async function treasury() {
  const [anna, ben, cleo, dora, vera, fred, bob, thief, haven] = Array.from({ length: 9 }, () => Keypair.random()) as Keypair[] as [Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair];
  const crooked = await createContract((await freshClient()).qs, fromHex(loadV2().wasm.drill_market), []);
  const market = scValToNative(crooked.value!) as string;
  const policy: VaultPolicy = {
    ...NONE,
    members: [
      { who: who(anna), roles: ROLE.initiator | ROLE.approver },
      { who: who(ben), roles: ROLE.approver | ROLE.admin },
      { who: who(cleo), roles: ROLE.approver | ROLE.admin | ROLE.initiator },
      { who: who(dora), roles: ROLE.admin },
      { who: who(vera), roles: ROLE.verifier },
      { who: who(fred), roles: ROLE.freezer },
    ],
    tiers: [{ token, levels: [{ upto: G(100n), approvals: 1, hours: 0 }, { upto: G(400n), approvals: 2, hours: 24 }] }],
    payees: [who(bob)],
    callable: [market],
    haven: who(haven),
    first_hours: 24,
    separate: true,
    admin_approvals: 2,
    admin_hours: 48,
    verify: FLAG.newPayee | FLAG.large | FLAG.calls | FLAG.control,
    trip_percent: 0,
    trip_count: 20,
    day_secs: 60n,
  };
  const { qs, payer, vault: v, tx, by, refused, early, bare } = await vaultOf(policy, G(1_000n), { anna, ben, cleo, dora, vera, fred, bob, thief, haven });
  contracts.example_vault = v.id;
  ok("T1", "a vault for six people: no key alone can move anything", tx);
  const pay = (to: Keypair, n: bigint): What => ({ tag: "Pay", values: [{ token, to: who(to), amount: G(n) }] });

  // A listed contract is still a stranger until somebody has seen what it does.
  await qs.transfer(token, payer.publicKey(), market, G(100n), payer);
  const deal = (n: bigint): What => ({
    tag: "Run",
    values: [{ calls: [{ contract: market, func: "swap", args: [Address.fromString(v.id).toScVal(), Address.fromString(token).toScVal(), Address.fromString(token).toScVal(), nativeToScVal(G(n), { type: "i128" })], grants: [{ contract: token, func: "transfer", args: transferArgs(v.id, market, G(n)), grants: [] }] }], bounds: [{ asset: token, min_change: 0n }] }],
  });
  const { id: once } = await v.propose(by(anna), deal(1n));
  for (const k of [ben, cleo]) await v.approve(by(k), once);
  await v.attest(by(vera), once, (await v.needs(once)).flags);
  await refused("T5", "the market is on the list, and two admins and the verifier agree. The first deal waits all the same", "TooEarly", bare("run", { id: once }), [market]);

  const { id: rent } = await v.propose(by(anna), pay(bob, 50n));
  await refused("T2", "one person starts a payment, and tries to make it alone", "Signers", bare("run", { id: rent }));
  await refused("T2a", "they approve their own payment", "OwnIntent", await early("approve", { by: who(anna), id: rent }, anna));
  ok("T2b", "a second person approves", await v.approve(by(ben), rent));
  ok("T2c", "a stranger carries it out: 50 XLM to a known payee", await v.run(rent));

  // Splitting doesn't help.
  const { id: split } = await v.propose(by(anna), pay(bob, 51n));
  await v.approve(by(ben), split);
  await v.attest(by(vera), split, FLAG.large);
  const need = await v.needs(split);
  must(`the day's total decides, not the piece: ${need.approvals} approvals`, need.approvals === 2);
  await refused("T3", "51 more on the same day is 101 in total, so it needs a third person", "Signers", bare("run", { id: split }));

  // Two keys are stolen, which is enough for this amount.
  const { id: theft } = await v.propose(by(anna), pay(thief, 45n));
  await v.approve(by(ben), theft);
  await refused("T4", "a thief with TWO keys pays a new address: nobody else has read it", "WitnessMissing", bare("run", { id: theft }));
  await v.attest(by(vera), theft, 0);
  await refused("T4a", "the verifier was shown something harmless", "WitnessBlind", bare("run", { id: theft }));
  await v.attest(by(vera), theft, FLAG.newPayee);
  await refused("T4b", "the verifier is fooled as well: the first payment waits a day all the same", "TooEarly", bare("run", { id: theft }));
  ok("T4c", "one person whose only job is to say no rejects it", await v.reject(by(fred), theft));
  await refused("T4d", "the thief tries again", "NoSuchIntent", bare("run", { id: theft }));

  // How it ends.
  await until((await v.needs(once)).ready);
  ok("T5a", "after two public days the vault knows this market", await v.run(once));
  const { id: swap } = await v.propose(by(anna), deal(5n));
  const { id: swap2 } = await v.propose(by(anna), deal(5n));
  for (const id of [swap, swap2]) await v.approve(by(ben), id);
  ok("T5b", "the next deal needs no wait. It counts only if nothing is missing afterwards", await v.run(swap));
  const good = await qs.prepare(v.id, "run", guardSpecs.vault.funcArgsToScVals("run", { id: swap2 }), v.names);
  await qs.invoke(market, "turn", [xdr.ScVal.scvU32(1)], {}, new Map());
  await refused("T5c", "the market turns crooked after everybody has approved", "Broken", { func: good.func, auth: [], recorded: good.recorded, names: v.names }, [market]);

  // Changing the rules is the most dangerous thing of all.
  const coup: What = { tag: "Policy", values: [{ ...policy, members: [{ who: who(thief), roles: 7 }, { who: who(ben), roles: 7 }], admin_approvals: 1, tiers: [], verify: 0 }] };
  const { id: change } = await v.propose(by(ben), coup);
  await v.approve(by(cleo), change);
  await v.approve(by(dora), change);
  await v.attest(by(vera), change, FLAG.control);
  await refused("T6", "three admins' keys are stolen: the vault still says for two days what they are up to", "TooEarly", bare("run", { id: change }));
  ok("T6a", "one freezer stops everything", await v.freeze(by(fred)));
  await refused("T6b", "a payment from the frozen vault", "Frozen", bare("run", { id: split }));
  const before = await balanceOf(qs, token, who(haven));
  ok("T6c", "and brings all of it to the haven, the only place a freezer can send it", await v.sweep(by(fred), [token]));
  const saved = (await balanceOf(qs, token, who(haven))) - before;
  must("the haven has it all", saved === G(950n) && (await balanceOf(qs, token, v.id)) === 0n);

  // A key has been stolen, so its owner is replaced. It takes no luck.
  const next: What = { tag: "Policy", values: [{ ...policy, members: policy.members.map((m) => (m.who === who(anna) ? { ...m, who: who(bob) } : m)), payees: [] }] };
  const { id: rotate } = await v.propose(by(cleo), next);
  await v.approve(by(ben), rotate);
  await v.approve(by(dora), rotate);
  await v.attest(by(vera), rotate, FLAG.control);
  const n = await v.needs(rotate);
  await until(n.ready);
  await until((await v.state()).frozen_until);
  ok("T7", "two public days later, a member whose key was stolen is replaced", await v.run(rotate));
  await refused("T8", "the old key starts a payment", "WrongRole", await early("propose", { by: who(anna), what: pay(thief, 1n), note: new Uint8Array(32) }, anna));
  const stolen = await gained(qs, thief);
  must("the thief got nothing", stolen === 0n);
  facts.treasury = { stolen_keys: 5, lost: `${stolen}`, in_the_haven: `${saved}` };
}

/** Rows L1 to L8: what happens to the money when nobody comes back. */
async function legacy() {
  const [owner, mia, tom, friend] = Array.from({ length: 4 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair];
  const will: Will = {
    heirs: [{ who: who(mia), bps: 6_000 }, { who: who(tom), bps: 4_000 }],
    silent_days: 2,
    contest_days: 1,
    confirms: 2,
    stages: [{ after_days: 0, bps: 2_500 }, { after_days: 2, bps: 10_000 }],
    letter: new Uint8Array(createHash("sha256").update("a letter that only the heirs can read").digest()),
    pulse: [],
  };
  const policy: VaultPolicy = {
    ...NONE,
    members: [{ who: who(owner), roles: ROLE.initiator | ROLE.approver | ROLE.admin }, { who: who(friend), roles: ROLE.freezer }],
    tiers: [{ token, levels: [{ upto: G(100n), approvals: 1, hours: 0 }] }],
    haven: undefined,
    first_hours: 24,
    separate: false,
    admin_approvals: 1,
    admin_hours: 48,
    verify: 0,
    trip_percent: 0,
    trip_count: 0,
    will: [will],
    day_secs: 24n,
  };
  const { qs, vault: v, tx, by, refused, early, bare } = await vaultOf(policy, G(400n), { owner, mia, tom, friend });
  contracts.example_legacy_vault = v.id;
  ok("L1", "one person's vault, with two heirs and a friend", tx);
  await refused("L2", "an heir can't wait", "StillAlive", await early("estate_open", { by: who(mia) }, mia));
  const silent = async () => until({ secs: (await v.lastSeen()) + 48n, ledger: 0 });
  await silent();
  ok("L3", "after two silent days an heir says so, in public", await v.estateOpen(by(mia)));
  ok("L4", "the owner was only travelling. One tap ends it", await v.checkIn(by(owner)));
  await refused("L4a", "the heirs try to go on", "NoEstate", bare("settle", { token }));
  await silent();
  ok("L5", "silence again, and this time nobody answers", await v.estateOpen(by(tom)));
  await refused("L5a", "one heir alone isn't enough", "Signers", bare("settle", { token }));
  ok("L5b", "the friend agrees that it is time", await v.estateConfirm(by(friend)));
  await refused("L5c", "the owner is called for one more day", "TooEarly", bare("settle", { token }));
  await until((await v.state()).estate[0]!.ready);
  const had = await Promise.all([mia, tom].map((k) => balanceOf(qs, token, who(k))));
  ok("L6", "a quarter goes to the heirs, 60 to 40", await v.settle(token));
  const first = await Promise.all([mia, tom].map((k) => balanceOf(qs, token, who(k))));
  must("the shares are right", first[0]! - had[0]! === G(60n) && first[1]! - had[1]! === G(40n));
  await refused("L6a", "the rest has to wait: the owner could still come back", "NothingDue", bare("settle", { token }));
  const e = (await v.state()).estate[0]!;
  await until({ secs: e.ready.secs + 48n, ledger: 0 });
  ok("L7", "two days later the rest follows", await v.settle(token));
  const all = await Promise.all([mia, tom].map((k) => balanceOf(qs, token, who(k))));
  must("nothing is left behind", all[0]! - had[0]! === G(240n) && all[1]! - had[1]! === G(160n) && (await balanceOf(qs, token, v.id)) === 0n);
  facts.legacy = { given_to_heirs: `${G(400n)}` };
}

// Three stories that share nothing, so they run at the same time.
const wanted = process.argv.slice(2);
const stories = { guard, treasury, legacy };
const chosen = Object.entries(stories).filter(([name]) => wanted.length === 0 || wanted.includes(name));
const results = await Promise.allSettled(chosen.map(([, story]) => story()));
for (const [i, r] of results.entries()) if (r.status === "rejected") console.error(`\n${chosen[i]![0]}:`, r.reason);
if (results.some((r) => r.status === "rejected")) process.exit(1);
if (wanted.length === 0) {
  const order = (id: string) => [["G", "T", "L"].indexOf(id[0]!), Number.parseInt(id.slice(1), 10), id] as const;
  rows.sort((a, b) => { const [x, y] = [order(a.id), order(b.id)]; return x[0] - y[0] || x[1] - y[1] || (x[2] < y[2] ? -1 : 1); });
  const PROOF = new URL("../proof.json", import.meta.url);
  const proof = JSON.parse(readFileSync(PROOF, "utf8")) as object;
  writeFileSync(PROOF, `${JSON.stringify({ ...proof, v4: { generated_at: new Date().toISOString(), contracts, facts, rows } }, null, 2)}\n`);
  console.log(`\n${rows.length} rows, ${rows.filter((r) => r.expect === "fail").length} of them refused on chain. Written to proof.json.`);
}
