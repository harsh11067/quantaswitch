/**
 * An unchanged OpenZeppelin account with the guard on it, and a thief who has
 * all of its owners' keys. Everything here is sent to testnet, refusals too.
 */
import {
  type ChainMoment, FLAG, type Footprint, GUARD_ERRORS, type GuardCall, type GuardMandate, type GuardNotice, type GuardPreview, GuardedAccount, type Keys, ModuleRegistry, type Perimeter, REASON, type StageReport,
  balanceOf, callHash, callScVal, createGuarded, dealKeys, describeCall, foldTicker, footprintOf, landGuardRefusal, ozWitness, trapTag, paymentCall, stageOf,
} from "@quantaswitch/guard";
import { type AuthorizedCall, PqKey, type QuantaSwitch, type TxResult, createContract, fromHex, ozEd25519, ozMlDsa, ozSignerScVal, toHex, transferArgs } from "@quantaswitch/sdk";
import { Address, Keypair, StrKey, nativeToScVal, scValToNative, xdr } from "@stellar/stellar-sdk";
import { XLM, d, short, xlm } from "./config.ts";
import { ChainClock, START, people } from "./ledger.ts";
import { server, visitorClient } from "./net.ts";
import { step } from "./store.ts";

const v4 = d.v4;
const token = d.native_token;
/** A day of these accounts, in seconds. */
export const FAST_DAY = 30;
export const HELD = 500n * XLM;
const G = (n: number) => BigInt(n) * XLM;
const addr = (a: string) => Address.fromString(a).toScVal();
const i128 = (n: bigint) => nativeToScVal(n, { type: "i128" });

export type Actor = "thief" | "owner" | "guardian" | "agent" | "anyone";
export interface Turn {
  who: Actor;
  what: string;
  tx: string;
  /** The guard's name for its refusal. */
  error?: string;
}
export interface Waiting {
  id: bigint;
  what: string;
  mine: boolean;
  backed: boolean;
  /** Browser time, in ms. */
  ready: number;
  open: boolean;
}
export interface Board {
  held: bigint;
  /** What a thief with every key could take today. */
  atRisk: bigint;
  stolen: bigint;
  frozenUntil?: number;
  waiting: Waiting[];
  agent?: { spent: bigint; ended: boolean };
  stage: StageReport;
}
export type Move = "allowance" | "door" | "unguard" | "alone" | "blind" | "market" | "fooled";
export const MOVES: [Move, string][] = [
  ["allowance", "Ask for an allowance"],
  ["market", "Go through a market"],
  ["door", "Add your own key"],
  ["unguard", "Take the guard off"],
  ["alone", "Announce a theft"],
  ["blind", "Lie to the second reader"],
];

/** What the passport looks at before it calls something a lookalike. */
const passportKeys = (assets: string[], ticker: string): xdr.LedgerKey[] => {
  const data = (...key: xdr.ScVal[]) => xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({ contract: Address.fromString(v4.passport).toScAddress(), key: xdr.ScVal.scvVec(key), durability: xdr.ContractDataDurability.persistent }));
  const folded = new Uint8Array(12);
  folded.set(new TextEncoder().encode(foldTicker(ticker)));
  return [...assets.map((x) => data(xdr.ScVal.scvSymbol("Record"), addr(x))), data(xdr.ScVal.scvSymbol("Ticker"), xdr.ScVal.scvBytes(folded))];
};

export class Arena {
  readonly account: GuardedAccount;
  readonly known: string;
  readonly haven: string;
  readonly thief: string;
  /** Somebody the owner has never paid. */
  readonly friend: string;
  /** A market on the owner's list. */
  readonly market: string;
  readonly perDay: bigint;
  readonly log: Turn[] = [];
  readonly clock = new ChainClock();
  readonly #qs: QuantaSwitch;
  readonly #payer: Keypair;
  readonly #keys: Keys["keys"];
  readonly #second: PqKey;
  readonly #guardian: Keypair;
  readonly #other: Keypair;
  readonly #perimeter: Perimeter;
  readonly #said = new Map<string, { call: GuardCall; what: string; mine: boolean }>();
  /** The market has been used once, after a day in public. */
  #traded = false;
  #plain?: Footprint;
  #inside?: Footprint;
  #agentPrint?: Footprint;
  #agent?: { key: Keypair; secret: Uint8Array; shop: string; hire: GuardCall; hired: boolean };

  private constructor(o: { account: GuardedAccount; qs: QuantaSwitch; payer: Keypair; keys: Keys["keys"]; second: PqKey; guardian: Keypair; other: Keypair; perimeter: Perimeter; thief: string; perDay: bigint }) {
    this.account = o.account;
    this.known = o.perimeter.known[0]!;
    this.market = o.perimeter.callable[0]!;
    this.haven = o.perimeter.haven!;
    this.thief = o.thief;
    this.friend = o.payer.publicKey();
    this.perDay = o.perDay;
    this.#qs = o.qs;
    this.#payer = o.payer;
    this.#keys = o.keys;
    this.#second = o.second;
    this.#guardian = o.guardian;
    this.#other = o.other;
    this.#perimeter = o.perimeter;
  }

  static async open(perDay: number): Promise<Arena> {
    const { key: payer, qs } = await visitorClient();
    const [guardian, other, thief, known, haven] = Array.from({ length: 5 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair, Keypair];
    step("Creating a thief, a landlord, a haven and two guardians");
    await people(payer, [guardian, other, thief, known, haven]);
    step("Opening a market that the owner likes");
    const market = scValToNative((await createContract(qs, fromHex(d.v2.wasm.drill_market), [])).value!) as string;
    const second = PqKey.random();
    const keys = [ozEd25519(d.oz_ed25519_verifier, Keypair.random()), ozMlDsa(d.mldsa_verifier, PqKey.random())];
    const perimeter: Perimeter = {
      budgets: [{ token, per_day: G(perDay) }],
      haven: haven.publicKey(),
      known: [known.publicKey(), market],
      callable: [market],
      known_only: true,
      passport: v4.passport,
      verified_only: false,
      trip_percent: 100,
      trip_count: 10,
      witness: [{ verifier: v4.witness, key: second.ref.pk_hash, flags: FLAG.all }],
      modules: [{ registry: v4.modules, auditors: [guardian.publicKey()], min: 1 }],
      guardians: [guardian.publicKey(), other.publicKey()],
      pay_days: 1,
      control_days: 2,
      day_secs: BigInt(FAST_DAY),
    };
    step("Putting the guard on an OpenZeppelin account");
    const { account, tx } = await createGuarded(qs, fromHex(v4.wasm.oz_wallet), v4.guard, [...keys, ozWitness(v4.witness, second, 0)], { threshold: 2, perimeter: [perimeter], mandate: [] });
    const arena = new Arena({ account, qs, payer, keys, second, guardian, other, perimeter, thief: thief.publicKey(), perDay: G(perDay) });
    arena.#told("owner", "Created an OpenZeppelin account with the guard on it", tx);
    step(`Paying in ${xlm(HELD)} XLM`);
    arena.#told("owner", `Paid in ${xlm(HELD)} XLM`, await qs.transfer(token, payer.publicKey(), account.id, HELD, payer));
    return arena;
  }

  #told(who: Actor, what: string, tx: TxResult): void {
    this.log.push({ who, what, tx: tx.hash });
  }
  get #all(): Keys {
    return { keys: this.#keys };
  }
  /** Both owners' keys, and the second reader has seen these dangers. */
  #seen = (flags: number): Keys => ({ keys: [...this.#keys, ozWitness(v4.witness, this.#second, flags)] });
  #pay = (to: string, amount: bigint) => paymentCall(token, this.account.id, to, amount);
  #execute = (fn: string, args: xdr.ScVal[]) => [addr(v4.guard), xdr.ScVal.scvSymbol(fn), xdr.ScVal.scvVec(args)];
  #announceArgs = (call: GuardCall) => this.#execute("announce", [addr(this.account.id), callScVal(call), xdr.ScVal.scvVoid()]);

  name = (a: string): string => {
    const names: Record<string, string> = { [this.known]: "the landlord", [this.haven]: "the haven", [this.market]: "the market", [this.thief]: "the thief", [this.friend]: "a friend", [this.account.id]: "this account", [token]: "XLM", ...(this.#agent && { [this.#agent.shop]: "the shop" }) };
    return names[a] ?? short(a);
  };
  /** Only payments are described here. "Sends 5 XLM to the shop" */
  describe = (c: GuardCall) => describeCall(c, { name: this.name, money: (_, n) => `${xlm(n)} XLM` }, this.account.id).replace(/^Send /, "Sends ");

  async board(): Promise<Board> {
    const [held, risk, state, openRules, loot] = await Promise.all([
      balanceOf(this.#qs, token, this.account.id), this.account.atRisk(), this.account.state(), this.account.openRules(), balanceOf(this.#qs, token, this.thief), this.clock.read(),
    ]);
    const rule = this.#agent?.hired ? await this.account.rule(1) : undefined;
    const frozen = state && !this.clock.passed(state.frozen_until) ? this.clock.when(state.frozen_until) : undefined;
    return {
      held,
      atRisk: risk.find((c) => c.token === token)?.per_day ?? 0n,
      stolen: loot - G(START),
      frozenUntil: frozen,
      waiting: (state?.notices ?? []).filter((n) => !this.clock.passed(n.expires)).map((n) => this.#waiting(n)),
      agent: rule && { spent: rule.used[0]?.total ?? 0n, ended: !rule.mandate[0]?.until },
      stage: stageOf({ perimeter: this.#perimeter, openRules, owners: { count: 2, threshold: 2, quantumSafe: 1 }, balances: { [token]: held }, atRisk: risk }),
    };
  }
  #waiting(n: GuardNotice): Waiting {
    const said = this.#said.get(toHex(n.call));
    return { id: n.id, what: said?.what ?? "Something announced elsewhere", mine: said?.mine ?? false, backed: n.backed, ready: this.clock.when(n.ready), open: this.clock.passed(n.ready) };
  }

  /** What the guard would say, asked on chain before anybody signs. */
  preview = (to: string, amount: bigint): Promise<GuardPreview> => this.account.preview(this.#pay(to, amount));

  // ---- the thief ----------------------------------------------------------------

  async #footprints(): Promise<{ plain: Footprint; inside: Footprint }> {
    const a = this.account;
    this.#plain ??= await footprintOf(this.#qs, await a.authorize(token, "transfer", transferArgs(a.id, this.haven, XLM), this.#seen(0)));
    this.#inside ??= await footprintOf(this.#qs, await a.authorize(a.id, "execute", this.#announceArgs(this.#pay(this.thief, XLM)), this.#seen(FLAG.newPayee)));
    return { plain: this.#plain, inside: this.#inside };
  }
  async #refused(who: Actor, what: string, error: string, call: AuthorizedCall, at: Footprint, extra: { touches?: string[]; reads?: xdr.LedgerKey[] } = {}): Promise<void> {
    const a = this.account;
    const r = await landGuardRefusal(this.#qs, this.#payer, call, error, at, { touches: [a.id, a.guard, v4.passport, v4.witness, v4.modules, ...(extra.touches ?? [])], reads: extra.reads });
    this.log.push({ who, what, tx: r.hash, error: r.error });
  }

  /** Whoever holds the keys tries to pay. The guard doesn't know who that is. */
  async pay(who: "thief" | "owner", to: string, amount: bigint): Promise<boolean> {
    if (!StrKey.isValidEd25519PublicKey(to) && !StrKey.isValidContract(to)) throw new Error("That isn't a Stellar address. It should start with G or C and have 56 characters.");
    if (StrKey.isValidEd25519PublicKey(to) && !(await server.getAccount(to).then(() => true, () => false))) throw new Error("There is no such account on testnet, so nobody could pay it.");
    if (to === this.account.id) throw new Error("That is the account itself.");
    const call = this.#pay(to, amount);
    const what = `${this.describe(call)}, signed with both keys`;
    const { plain } = await this.#footprints();
    const { now, reason } = await this.account.preview(call);
    if (now) {
      this.#told(who, what, await this.account.carryOut(call, this.#all));
      return true;
    }
    const signed = await this.account.authorize(token, "transfer", call.args, this.#all);
    await this.#refused(who, what, GUARD_ERRORS.get(reason) ?? "Unknown", signed, plain, { reads: dealKeys(v4.guard, this.account.id, { who: [to] }) });
    return false;
  }

  async rob(move: Move): Promise<void> {
    const a = this.account;
    const { plain, inside } = await this.#footprints();
    const loot = this.#pay(this.thief, G(400));
    switch (move) {
      case "allowance": {
        const until = (await server.getLatestLedger()).sequence + 1_000;
        const args = [addr(a.id), addr(this.thief), i128(G(400)), nativeToScVal(until, { type: "u32" })];
        return this.#refused("thief", "Asks for an allowance of 400 XLM instead of a payment", "Allowance", await a.authorize(token, "approve", args, this.#all), plain);
      }
      case "door": {
        const mine = ozEd25519(d.oz_ed25519_verifier, Keypair.random());
        const registry = new ModuleRegistry(this.#qs, v4.modules);
        const c: GuardCall = { contract: a.id, func: "add_signer", args: [nativeToScVal(0, { type: "u32" }), ozSignerScVal(mine)] };
        const reads = [await registry.keyOf(d.oz_ed25519_verifier, this.#guardian.publicKey())];
        const { reason } = await a.preview(c);
        return this.#refused("thief", "Adds a key of their own to the account", GUARD_ERRORS.get(reason) ?? "Unknown", await a.authorize(c.contract, c.func, c.args, this.#all), plain, { touches: [d.oz_ed25519_verifier], reads });
      }
      case "unguard": {
        const c = a.ownCall("remove_policy", { context_rule_id: 0, policy_id: 0 });
        return this.#refused("thief", "Takes the guard off the account", "Settings", await a.authorize(c.contract, c.func, c.args, this.#all), plain);
      }
      case "alone":
        return this.#refused("thief", "Announces a payment of 400 XLM to themself. No second reader has seen it", "WitnessMissing", await a.authorize(a.id, "execute", this.#announceArgs(loot), this.#all), inside);
      case "blind":
        return this.#refused("thief", "Shows the second reader something harmless, and announces the theft", "WitnessBlind", await a.authorize(a.id, "execute", this.#announceArgs(loot), this.#seen(0)), inside);
      case "market": {
        const deal = (gets: string): GuardCall => ({ contract: this.market, func: "swap", args: [addr(a.id), addr(token), addr(gets), i128(5n * XLM)] });
        const honest = deal(token);
        if (!this.#traded) {
          step("Before the theft: the owner says in public that they will use this market");
          const { flags } = await a.preview(honest);
          this.#told("owner", "Announces a first deal at a market. The second reader agrees", await a.announce(honest, this.#seen(flags)));
          step(`Waiting for the public day, ${FAST_DAY} seconds here`);
          this.#remember(honest, "a first deal at the market", true);
          await this.clock.until((await a.state())!.notices.at(-1)!.ready);
          this.#told("owner", "The first deal goes through. The account knows this market now", await a.carryOut(honest, this.#seen(flags)));
          this.#traded = true;
        }
        step("The thief writes their own name into the next deal");
        const call = deal(this.thief);
        const { reason } = await a.preview(call);
        const uses: [string, string][] = [[this.market, "swap"]];
        const reads = [...passportKeys([token, this.market, this.thief], "USDC"), ...dealKeys(v4.guard, a.id, { who: [token, this.market, this.thief], uses })];
        return this.#refused("thief", "Goes through the market the owner uses, with the thief's own name in the deal", GUARD_ERRORS.get(reason) ?? "Unknown", await a.authorizeRefused(call.contract, call.func, call.args, this.#all), plain, { touches: [this.market], reads });
      }
      case "fooled": {
        const { flags } = await a.preview(loot);
        this.#told("thief", "Has fooled the second reader as well, and announces 400 XLM to themself", await a.announce(loot, this.#seen(flags)));
        this.#remember(loot, "400 XLM to the thief", false);
        return;
      }
    }
  }
  #remember(call: GuardCall, what: string, mine: boolean): void {
    this.#said.set(toHex(callHash(call)), { call, what, mine });
  }

  /** Makes a payment that was announced. Refused until its day is over, or if somebody stopped it. */
  async collect(w: Pick<Waiting, "what" | "mine">): Promise<void> {
    const said = [...this.#said.values()].findLast((s) => s.what === w.what);
    if (!said) throw new Error("This page didn't announce that, so it can't carry it out.");
    const who = w.mine ? "owner" : "thief";
    const { now, reason } = await this.account.preview(said.call);
    if (now) return this.#told(who, `Carries out what was announced: ${w.what}`, await this.account.carryOut(said.call, this.#all));
    const { plain } = await this.#footprints();
    await this.#refused(who, `Tries to collect: ${w.what}`, GUARD_ERRORS.get(reason) ?? "Unknown", await this.account.authorize(said.call.contract, said.call.func, said.call.args, this.#all), plain, { reads: dealKeys(v4.guard, this.account.id, { who: [this.thief] }) });
  }

  /** A good offer for something that only has the right name. Both owners sign. */
  async buy(fake: string): Promise<{ tx: string; error: string }> {
    const a = this.account;
    step("Opening a market that sells it");
    const market = scValToNative((await createContract(this.#qs, fromHex(d.v2.wasm.drill_market), [])).value!) as string;
    step("Both owners sign the deal");
    const { plain } = await this.#footprints();
    const args = [addr(a.id), addr(token), addr(fake), i128(5n * XLM)];
    const signed = await a.authorizeRefused(market, "swap", args, this.#all);
    await this.#refused("owner", "Buys something that calls itself USDC, with both keys", "FakeAsset", signed, plain, { touches: [fake, market], reads: [...passportKeys([a.id, token, fake, market], "USDC"), ...dealKeys(v4.guard, a.id, { who: [token, fake], uses: [[market, "swap"]] })] });
    const { tx, error } = this.log.at(-1)!;
    return { tx, error: error! };
  }

  // ---- the owner and a guardian ---------------------------------------------------

  /** The first payment to somebody. The owner's other device has read it, and a guardian stands behind it. */
  async announce(to: string, amount: bigint): Promise<void> {
    if (!StrKey.isValidEd25519PublicKey(to) && !StrKey.isValidContract(to)) throw new Error("That isn't a Stellar address. It should start with G or C and have 56 characters.");
    const call = this.#pay(to, amount);
    const { flags } = await this.account.preview(call);
    const what = `${xlm(amount)} XLM to ${this.name(to)}`;
    this.#told("owner", `Announces ${what}. The second reader agrees, and a guardian stands behind it`, await this.account.announce(call, this.#seen(flags), { address: this.#guardian.publicKey(), signer: this.#guardian }));
    this.#remember(call, what, true);
  }
  async stop(): Promise<void> {
    // Nobody can keep an account frozen alone: the same guardian has to wait before the next stop.
    const tired = (await this.account.state())?.stops.map((s) => s.by) ?? [];
    const g = [this.#guardian, this.#other].find((k) => !tired.includes(k.publicKey())) ?? this.#guardian;
    this.#told("guardian", "Presses stop. The account is frozen for a day, and everything that no guardian stood behind is gone", await this.account.asGuardian("stop", g.publicKey(), {}, g));
  }
  async cancel(w: Waiting): Promise<void> {
    this.#told("guardian", `Calls it off: ${w.what}`, await this.account.asGuardian("cancel", this.#guardian.publicKey(), { ids: [w.id] }, this.#guardian));
  }
  /** Where money can always go, also from a frozen account. */
  async toHaven(): Promise<void> {
    const held = await balanceOf(this.#qs, token, this.account.id);
    this.#told("owner", `Brings all ${xlm(held)} XLM to the haven`, await this.account.pay(token, this.haven, held, this.#all));
  }

  // ---- an agent -------------------------------------------------------------------

  get hired(): boolean {
    return this.#agent?.hired ?? false;
  }
  get shop(): string {
    return this.#agent?.shop ?? "";
  }
  /** An agent gets a rule of its own, with a purpose. The rule has to be public first, like any other. */
  async hire(purpose: string, perCall: number, perDay: number): Promise<void> {
    const [key, shop] = [Keypair.random(), Keypair.random()];
    step("Opening a shop");
    await people(this.#payer, [shop]);
    const secret = crypto.getRandomValues(new Uint8Array(32));
    const sha = async (b: Uint8Array<ArrayBuffer>) => new Uint8Array(await crypto.subtle.digest("SHA-256", b));
    const now = BigInt((await server.getLatestLedger()).closeTime);
    const mandate: GuardMandate = {
      token, per_call: G(perCall), per_day: G(perDay), payees: [shop.publicKey()], functions: [], until: now + 86_400n,
      purpose: await sha(new TextEncoder().encode(purpose)), tag: trapTag(this.account.id, secret),
    };
    const call = this.account.hireCall("agent", ozEd25519(d.oz_ed25519_verifier, key), mandate);
    step("Asking an auditor about the programs that this installs");
    const registry = new ModuleRegistry(this.#qs, v4.modules);
    const auditor = { who: this.#guardian.publicKey(), signer: this.#guardian };
    for (const code of [d.wasm.oz_ed25519_verifier, v4.wasm.guard]) await registry.attest(auditor, fromHex(code), { report: "https://github.com/harsh11067/quantaswitch/blob/main/docs/AUDIT.md", report_hash: new Uint8Array(32), until: now + 86_400n });
    step("Announcing the agent's rule");
    const { flags } = await this.account.preview(call);
    this.#told("owner", `Announces an agent: ${perCall} XLM a call, ${perDay} a day, one shop, for a day`, await this.account.announce(call, this.#seen(flags), { address: auditor.who, signer: this.#guardian }));
    this.#agent = { key, secret, shop: shop.publicKey(), hire: call, hired: false };
    this.#remember(call, "A rule for the agent", true);
    const notice = (await this.account.state())!.notices.find((n) => toHex(n.call) === toHex(callHash(call)))!;
    step("Two public days have to pass. That is a minute here");
    await this.clock.until(notice.ready);
    step("Hiring the agent");
    this.#told("owner", "Two days later the agent gets its key", await this.account.carryOut(call, this.#all));
    this.#agent.hired = true;
  }
  /** The agent does whatever it is told, like a language model that has read the wrong page. */
  async obey(to: string, amount: bigint): Promise<boolean> {
    const agent = this.#agent!;
    const by: Keys = { rule: 1, keys: [ozEd25519(d.oz_ed25519_verifier, agent.key)] };
    const call = this.#pay(to, amount);
    this.#agentPrint ??= await footprintOf(this.#qs, await this.account.authorize(token, "transfer", transferArgs(this.account.id, agent.shop, XLM), by));
    const signed = await this.account.authorize(token, "transfer", call.args, by);
    try {
      this.#told("agent", this.describe(call), await this.#qs.submitter.submit(signed));
      return true;
    } catch (e) {
      const error = (e as { code?: string }).code;
      if (!error || error === "Unknown") throw e;
      await this.#refused("agent", this.describe(call), error, signed, this.#agentPrint, { reads: dealKeys(v4.guard, this.account.id, { who: [to] }) });
      return false;
    }
  }
  /** For an MCP client. The key is good for this mandate on testnet, and for nothing else. */
  get config(): string {
    const { key, secret } = this.#agent!;
    const env = { QS_ACCOUNT: this.account.id, QS_RULE: "1", QS_AGENT_KEY: key.secret(), OWNER_BACKUP_SECRET: toHex(secret) };
    return JSON.stringify({ mcpServers: { quantaswitch: { command: "node", args: ["/path/to/quantaswitch/packages/agent/src/main.ts"], env } } }, null, 2);
  }
  /** The secret was hidden next to the agent's key. Whoever finds it and shows it off ends the agent. */
  async tripWire(): Promise<void> {
    this.#told("anyone", "Shows the secret that lay beside the agent's key. The agent is out, and the account freezes", await this.account.tripWire(1, this.#agent!.secret));
  }
}

let open: Arena | undefined;
/** The account stays the same while this page is open, on every page that uses it. */
export const arena = (): Arena | undefined => open;
export const newArena = async (perDay: number): Promise<Arena> => (open = await Arena.open(perDay));

export const reasonName = (reason: number): string | undefined => GUARD_ERRORS.get(reason);
export const isNever = (reason: number): boolean => reason === REASON.opaque || reason === REASON.fakeAsset || reason === REASON.allowanceTooLong;
export type { ChainMoment };
