/** Client for `quanta-guard` on an OpenZeppelin smart account. */
import {
  type AuthorizedCall, type CallOptions, type ErrorNames, type ForeignSigner, type OzSigner, type PqKey, type QuantaSwitch, type Signer, type TxResult,
  concat, createContract, ozSign, ozSignerScVal, transferArgs, utf8,
  functionMark, nameMark,
} from "@quantaswitch/sdk";
import { sha256 } from "@noble/hashes/sha2.js";
import { Address, type Keypair, nativeToScVal, scValToNative, xdr } from "@stellar/stellar-sdk";
import { FLAG } from "./model.ts";
import { GUARD_ERRORS, WALLET_ERRORS, ask, guardSpecs, maybe, namesOf } from "./specs.ts";

export interface Cap { token: string; per_day: bigint }
export interface GuardWitness { verifier: string; key: Uint8Array; flags: number }
export interface GuardModules { registry: string; auditors: string[]; min: number }
/** The rules of one account, for all its keys together. */
export interface Perimeter {
  budgets: Cap[];
  haven: string | undefined;
  known: string[];
  callable: string[];
  known_only: boolean;
  passport: string | undefined;
  verified_only: boolean;
  trip_percent: number;
  trip_count: number;
  witness: GuardWitness[];
  modules: GuardModules[];
  guardians: string[];
  pay_days: number;
  control_days: number;
  day_secs: bigint;
}
export interface GuardFunction { contract: string; func: string }
/** What an agent gets instead of a key: a purpose. */
export interface GuardMandate {
  token: string;
  per_call: bigint;
  per_day: bigint;
  payees: string[];
  functions: GuardFunction[];
  until: bigint;
  purpose: Uint8Array;
  tag: Uint8Array;
}
export interface GuardInstall { threshold: number; perimeter: Perimeter[]; mandate: GuardMandate[] }
export interface GuardCall { contract: string; func: string; args: xdr.ScVal[] }
export interface ChainMoment { secs: bigint; ledger: number }
export interface GuardNotice { id: bigint; call: Uint8Array; ready: ChainMoment; expires: ChainMoment; backed: boolean }
export interface GuardState {
  spent: { amount: bigint; resets: ChainMoment }[];
  payments: number;
  resets: ChainMoment;
  frozen_until: ChainMoment;
  seen: bigint;
  next_id: bigint;
  rules: number;
  notices: GuardNotice[];
  stops: { by: string; at: bigint }[];
}
export interface GuardRule { threshold: number; mandate: GuardMandate[]; used: { spent: { amount: bigint; resets: ChainMoment }; payments: number; total: bigint; last: bigint }[] }
export interface GuardPreview { now: boolean; wait_secs: bigint | undefined; reason: number; flags: number }

export const WITNESS_CONTEXT_OZ = utf8("quantaswitch-witness-v4");

/** What a witness signs: exactly this request, and exactly these dangers. */
export const ozWitnessMessage = (digest: Uint8Array, flags: number) => sha256(concat(utf8("QS4W"), digest, be32(flags)));
const be32 = (n: number) => new Uint8Array([n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]);

/** A second reader as a signer of an OpenZeppelin account. `flags` is what it has seen. */
export const ozWitness = (verifier: string, key: PqKey, flags: number): OzSigner => ({
  verifier,
  keyData: key.ref.pk_hash,
  sign(digest) {
    const { pk, sig } = key.sign(ozWitnessMessage(digest, flags), WITNESS_CONTEXT_OZ);
    return concat(be32(flags), pk, sig);
  },
});

const addr = (a: string) => Address.fromString(a).toScVal();
/** `Call` as the contract hashes it. */
export const callScVal = (c: GuardCall): xdr.ScVal =>
  xdr.ScVal.scvMap([
    new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol("args"), val: xdr.ScVal.scvVec(c.args) }),
    new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol("contract"), val: addr(c.contract) }),
    new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol("func"), val: xdr.ScVal.scvSymbol(c.func) }),
  ]);
export const callHash = (c: GuardCall) => sha256(callScVal(c).toXdr());
export const paymentCall = (token: string, from: string, to: string, amount: bigint): GuardCall => ({ contract: token, func: "transfer", args: transferArgs(from, to, amount) });

/**
 * Whom an account has dealt with, and which functions it has used. The guard
 * looks here before it refuses somebody or something new.
 */
export function dealKeys(guard: string, account: string, { who = [], uses = [] }: { who?: string[]; uses?: [contract: string, func: string][] }): xdr.LedgerKey[] {
  const key = (name: string, mark: Uint8Array) =>
    xdr.LedgerKey.contractData(
      new xdr.LedgerKeyContractData({
        contract: Address.fromString(guard).toScAddress(),
        key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(name), addr(account), xdr.ScVal.scvBytes(mark)]),
        durability: xdr.ContractDataDurability.persistent,
      }),
    );
  // The passport looks what is behind each name. An account has no contract to look at.
  const accounts = who.map((a) => Address.fromString(a).toScAddress()).flatMap((a) => (a.type === "scAddressTypeAccount" ? [xdr.LedgerKey.account(new xdr.LedgerKeyAccount({ accountId: a.accountId }))] : []));
  return [...accounts, ...who.flatMap((a) => [key("Paid", nameMark(a)), key("Named", nameMark(a))]), ...uses.map(([contract, func]) => key("Used", functionMark(contract, func)))];
}

/** `sha256("QSTW" ‖ xdr(account) ‖ secret)`, the tag of a mandate whose key is a trap. */
export const trapTag = (account: string, secret: Uint8Array): Uint8Array => sha256(concat(utf8("QSTW"), addr(account).toXdr(), secret));

const installType = guardSpecs.guard.getFunc("install").inputs[0]!.type;
export const installScVal = (i: GuardInstall): xdr.ScVal => guardSpecs.guard.nativeToScVal(i, installType);

/** The map of policies that OpenZeppelin's constructor and `add_context_rule` take. */
export const guardPolicies = (guard: string, install: GuardInstall): xdr.ScVal => xdr.ScVal.scvMap([new xdr.ScMapEntry({ key: addr(guard), val: installScVal(install) })]);

/** Arguments that create an OpenZeppelin account with the guard on its first rule. */
export const walletArgs = (signers: OzSigner[], guard: string, install: GuardInstall): xdr.ScVal[] => [xdr.ScVal.scvVec(signers.map(ozSignerScVal)), guardPolicies(guard, install)];

/** Who signs, under which of the account's rules. */
export interface Keys { rule?: number; keys: OzSigner[] }
type Others = NonNullable<CallOptions["signers"]>;

/** Calls in one authorization entry. OpenZeppelin wants a rule for each. */
const size = (i: xdr.SorobanAuthorizedInvocation): number => 1 + i.subInvocations.reduce((n, s) => n + size(s), 0);

/** An OpenZeppelin account that has had the guard from its first moment. */
export async function createGuarded(qs: QuantaSwitch, wasm: Uint8Array, guard: string, owners: OzSigner[], install: GuardInstall): Promise<{ account: GuardedAccount; tx: TxResult }> {
  const tx = await createContract(qs, wasm, walletArgs(owners, guard, install));
  return { account: new GuardedAccount(qs, scValToNative(tx.value!) as string, guard), tx };
}

export class GuardedAccount {
  readonly qs: QuantaSwitch;
  readonly id: string;
  readonly guard: string;
  readonly names: ErrorNames;

  constructor(qs: QuantaSwitch, id: string, guard: string) {
    this.qs = qs;
    this.id = id;
    this.guard = guard;
    this.names = namesOf(new Map([[guard, GUARD_ERRORS], [id, WALLET_ERRORS]]));
  }

  #ask<T>(fn: string, args: object = { account: this.id }): Promise<T> {
    return ask(this.qs, guardSpecs.guard, this.guard, fn, args, this.names);
  }
  async perimeter(): Promise<Perimeter | undefined> {
    const p = await this.#ask<Perimeter | null>("perimeter");
    return p ? { ...p, haven: maybe(p.haven), passport: maybe(p.passport) } : undefined;
  }
  state = async () => maybe(await this.#ask<GuardState | null>("state"));
  rule = async (rule_id: number) => maybe(await this.#ask<GuardRule | null>("rule", { account: this.id, rule_id }));
  /** What a stolen key could still take today. */
  atRisk = () => this.#ask<Cap[]>("at_risk");
  /** Rules of the account that don't carry the guard. Should be empty. */
  openRules = () => this.#ask<number[]>("open_rules");
  /** What the guard would say, before anybody signs. */
  async preview(call: GuardCall): Promise<GuardPreview> {
    const args = [addr(this.id), callScVal(call)];
    const v = await this.qs.read(this.guard, "preview", args, this.names);
    const p = guardSpecs.guard.funcResToNative("preview", v) as { unwrap?: () => GuardPreview } & GuardPreview;
    const it = p.unwrap ? p.unwrap() : p;
    return { ...it, wait_secs: it.wait_secs ?? undefined };
  }

  /** Any call that needs this account's authorization. */
  async authorize(contract: string, func: string, args: xdr.ScVal[], by: Keys, others: Others = {}): Promise<AuthorizedCall> {
    const { ledger, auth, ...rest } = await this.qs.prepare(contract, func, args, this.names, Object.keys(others).length > 0);
    const signed = await Promise.all(
      auth.map((entry) => {
        const c = entry.credentials;
        if (c.type === "sorobanCredentialsSourceAccount") return entry;
        const a = c.type === "sorobanCredentialsAddress" ? c.address : c.type === "sorobanCredentialsAddressV2" ? c.addressV2 : undefined;
        if (!a) throw new Error(`unsupported credentials: ${c.type}`);
        const who = Address.fromScAddress(a.address).toString();
        const signer = who === this.id ? this.signer(by, size(entry.rootInvocation)) : others[who];
        if (!signer) throw new Error(`${who} must authorize ${func}, but has no signer`);
        return this.qs.signEntry(entry, signer, ledger + 60);
      }),
    );
    return { ...rest, auth: signed };
  }
  /** Signs a call that is refused before anything could be recorded. Only good for showing that. */
  authorizeRefused = (contract: string, func: string, args: xdr.ScVal[], by: Keys): Promise<AuthorizedCall> =>
    this.qs.authorizeUnrecorded(contract, func, args, this.id, this.signer(by), this.names);
  signer = ({ rule = 0, keys }: Keys, calls = 1): ForeignSigner => ozSign(this.id, Array<number>(calls).fill(rule), keys);

  async call(contract: string, func: string, args: xdr.ScVal[], by: Keys, others?: Others): Promise<TxResult> {
    return this.qs.submitter.submit(await this.authorize(contract, func, args, by, others));
  }
  pay = (token: string, to: string, amount: bigint, by: Keys) => this.call(token, "transfer", transferArgs(this.id, to, amount), by);
  /** Makes a call that was announced, exactly as it was. */
  carryOut = (c: GuardCall, by: Keys) => this.call(c.contract, c.func, c.args, by);

  /** The guard is called through the account's own `execute`, or it would have to answer while it is asking. */
  execute = (contract: string, func: string, args: xdr.ScVal[], by: Keys, others?: Others) =>
    this.call(this.id, "execute", [addr(contract), xdr.ScVal.scvSymbol(func), xdr.ScVal.scvVec(args)], by, others);
  #guard = (fn: string, args: object, by: Keys, others?: Others) => this.execute(this.guard, fn, guardSpecs.guard.funcArgsToScVals(fn, args), by, others);

  /** Says in public what is going to happen. With a guardian, no thief can cancel it. */
  announce(call: GuardCall, by: Keys, guardian?: { address: string; signer: Signer | ForeignSigner | Keypair }): Promise<TxResult> {
    const args = [addr(this.id), callScVal(call), guardian ? addr(guardian.address) : xdr.ScVal.scvVoid()];
    return this.execute(this.guard, "announce", args, by, guardian && { [guardian.address]: guardian.signer });
  }
  cancel = (ids: bigint[], by: Keys) => this.#guard("cancel", { account: this.id, by: this.id, ids }, by);
  stop = (by: Keys) => this.#guard("stop", { account: this.id, by: this.id }, by);
  revoke = (rule_id: number, by: Keys) => this.#guard("revoke", { account: this.id, rule_id }, by);
  set = (perimeter: Perimeter, by: Keys) => this.#guard("set", { account: this.id, perimeter }, by);
  setCall = (perimeter: Perimeter): GuardCall => ({ contract: this.guard, func: "set", args: guardSpecs.guard.funcArgsToScVals("set", { account: this.id, perimeter }) });
  thaw = (by: Keys, guardian: string, signer: Signer | ForeignSigner | Keypair) => this.#guard("thaw", { account: this.id, by: guardian }, by, { [guardian]: signer });

  /** A guardian acts alone. Without `signer`, it is who pays the fee. */
  asGuardian(fn: "stop" | "back" | "cancel", guardian: string, more: { id?: bigint; ids?: bigint[] } = {}, signer?: Signer | ForeignSigner | Keypair): Promise<TxResult> {
    const args = guardSpecs.guard.funcArgsToScVals(fn, { account: this.id, by: guardian, ...more });
    return this.qs.invoke(this.guard, fn, args, { signers: signer && { [guardian]: signer } }, this.names);
  }
  /** Somebody used a key that nobody should have. */
  tripWire = (rule_id: number, secret: Uint8Array) =>
    this.qs.invoke(this.guard, "trip_wire", guardSpecs.guard.funcArgsToScVals("trip_wire", { account: this.id, rule_id, secret }), {}, this.names);

  /** The account's own function that gives an agent its rule. Announce it first. */
  hireCall(name: string, agent: OzSigner, mandate: GuardMandate): GuardCall {
    const args = [
      xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Default")]), nativeToScVal(name), xdr.ScVal.scvVoid(), xdr.ScVal.scvVec([ozSignerScVal(agent)]),
      guardPolicies(this.guard, { threshold: 1, perimeter: [], mandate: [mandate] }),
    ];
    return { contract: this.id, func: "add_context_rule", args };
  }
  ownCall = (func: string, args: object): GuardCall => ({ contract: this.id, func, args: guardSpecs.wallet.funcArgsToScVals(func, args) });
}

export const DANGER_WORDS: [number, string][] = [
  [FLAG.newPayee, "pays somebody for the first time"],
  [FLAG.large, "is more than may leave at once"],
  [FLAG.allowance, "lets somebody take money later"],
  [FLAG.calls, "uses a contract in a way you never have"],
  [FLAG.control, "changes who controls the account"],
  [FLAG.code, "changes the account's program"],
  [FLAG.asset, "deals with an asset nobody vouches for"],
];
export const dangerWords = (flags: number) => DANGER_WORDS.filter(([f]) => flags & f).map(([, w]) => w);

/** Every refusal in words, by its name in the contract. */
export const REFUSALS: Record<string, string> = {
  Signers: "Not enough owners have signed.",
  Frozen: "The account is frozen. Only the haven can be paid.",
  Amount: "The amount makes no sense.",
  NewPayee: "It pays or names somebody new. The first time has to be announced.",
  NoBudget: "This token has no daily budget, so it has to be announced.",
  OverBudget: "That is more than may leave today.",
  Allowance: "Letting somebody take money later has to be announced.",
  AllowanceTooLong: "Nobody may take money for longer than a week.",
  UnknownContract: "The account has never used this contract in this way, or its code has changed since. The first time has to be announced.",
  UnknownAsset: "Nobody vouches for an asset in this deal.",
  FakeAsset: "An asset in this deal pretends to be another one.",
  Settings: "Changes of the account have to be public first.",
  Unattested: "No auditor knows the program this would install.",
  Opaque: "This can't be read, or is never allowed.",
  WitnessMissing: "The second reader hasn't seen it.",
  WitnessBlind: "The second reader saw something else than what is there.",
  OpenRule: "A new rule without the guard would be a door around it.",
  NotAGuardian: "Only a guardian can do that.",
  NoSuchNotice: "There is no such announcement.",
  NoticesFull: "Too much is announced already.",
  Backed: "A guardian stands behind it, so only a guardian can cancel it.",
  TooSoon: "The same person can't stop the account again so soon.",
  MandateOver: "That is more than this agent may spend.",
  MandatePayee: "This agent may not pay them.",
  MandateCall: "This agent has no business there.",
  MandateEnded: "This agent's mandate has ended.",
};
