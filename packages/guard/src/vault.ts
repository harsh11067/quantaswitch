/** Client for `quanta-vault`: an account of several people. */
import { type AuthorizedCall, type ErrorNames, type ForeignSigner, type QuantaSwitch, type Signer, type TxResult, createContract, functionMark, nameMark } from "@quantaswitch/sdk";
import { Address, type Keypair, scValToNative, xdr } from "@stellar/stellar-sdk";
import type { ChainMoment } from "./guard.ts";
import { VAULT_ERRORS, ask, guardSpecs, maybe } from "./specs.ts";

export const ROLE = { initiator: 1, approver: 2, admin: 4, verifier: 8, freezer: 16 } as const;
export type Role = keyof typeof ROLE;
export const rolesOf = (bits: number) => (Object.keys(ROLE) as Role[]).filter((r) => bits & ROLE[r]);

export interface Member { who: string; roles: number }
export interface Level { upto: bigint; approvals: number; hours: number }
export interface Tier { token: string; levels: Level[] }
export interface Will {
  heirs: { who: string; bps: number }[];
  silent_days: number;
  contest_days: number;
  confirms: number;
  stages: { after_days: number; bps: number }[];
  letter: Uint8Array;
  pulse: { guard: string; account: string }[];
}
export interface VaultPolicy {
  members: Member[];
  tiers: Tier[];
  payees: string[];
  callable: string[];
  haven: string | undefined;
  first_hours: number;
  separate: boolean;
  admin_approvals: number;
  admin_hours: number;
  verify: number;
  trip_percent: number;
  trip_count: number;
  passport: string | undefined;
  verified_only: boolean;
  will: Will[];
  day_secs: bigint;
}
/** Arguments go to the chain as `ScVal`s and come back as plain values. */
export interface Grant { contract: string; func: string; args: unknown[]; grants: Grant[] }
export interface Bound { asset: string; min_change: bigint }
export interface Payment { token: string; to: string; amount: bigint }
export interface Plan { calls: Grant[]; bounds: Bound[] }
export type What = { tag: "Pay"; values: [Payment] } | { tag: "Run"; values: [Plan] } | { tag: "Policy"; values: [VaultPolicy] } | { tag: "Thaw" };
export const STATUS = ["open", "done", "rejected"] as const;
export interface Intent {
  by: string;
  what: What;
  note: Uint8Array;
  at: ChainMoment;
  approvals: string[];
  readings: { by: string; flags: number }[];
  status: 0 | 1 | 2;
  closed: bigint;
}
export interface Needs { approvals: number; have: number; admins: boolean; ready: ChainMoment; flags: number; reason: number }
export interface Estate { number: number; opened: bigint; ready: ChainMoment; confirmed: string[] }
export interface VaultState {
  spent: { amount: bigint; resets: ChainMoment }[];
  payments: number;
  resets: ChainMoment;
  frozen_until: ChainMoment;
  seen: bigint;
  next_id: bigint;
  stops: { by: string; at: bigint }[];
  estates: number;
  estate: Estate[];
}
export interface Released { total: bigint; owed: { who: string; amount: bigint }[] }

/** Ledger entries a vault looks at before it refuses, for showing the refusal on chain. */
export function vaultKeys(vault: string, o: { intents?: bigint[]; paid?: string[]; accounts?: string[]; released?: [number, string][]; tokens?: string[]; uses?: [contract: string, func: string][] } = {}): xdr.LedgerKey[] {
  const { ScVal, LedgerKey } = xdr;
  const addr = (a: string) => Address.fromString(a).toScVal();
  const data = (contract: string, key: xdr.ScVal) => LedgerKey.contractData(new xdr.LedgerKeyContractData({ contract: Address.fromString(contract).toScAddress(), key, durability: xdr.ContractDataDurability.persistent }));
  const own = (name: string, ...rest: xdr.ScVal[]) => data(vault, ScVal.scvVec([ScVal.scvSymbol(name), ...rest]));
  return [
    ...(o.intents ?? []).map((id) => own("Intent", ScVal.scvU64(id))),
    ...(o.paid ?? []).flatMap((a) => [own("Paid", addr(a)), own("Named", ScVal.scvBytes(nameMark(a)))]),
    ...(o.uses ?? []).map(([contract, func]) => own("Used", ScVal.scvBytes(functionMark(contract, func)))),
    ...(o.released ?? []).map(([n, token]) => own("Released", ScVal.scvU32(n), addr(token))),
    ...(o.tokens ?? []).map((t) => data(t, ScVal.scvVec([ScVal.scvSymbol("Balance"), addr(vault)]))),
    ...(o.accounts ?? []).map((a) => {
      const sc = Address.fromString(a).toScAddress();
      if (sc.type !== "scAddressTypeAccount") throw new Error(`${a} is no account`);
      return LedgerKey.account(new xdr.LedgerKeyAccount({ accountId: sc.accountId }));
    }),
  ];
}

/** `signer` is left out if the member's own account pays the fee. */
export interface By { who: string; signer?: Signer | ForeignSigner | Keypair }

const spec = guardSpecs.vault;
export const vaultArgs = (policy: VaultPolicy) => spec.funcArgsToScVals("__constructor", { policy });
export const NO_NOTE = new Uint8Array(32);

/** When an intent runs out, as the contract counts it. */
export const openUntil = (p: Pick<VaultPolicy, "admin_hours" | "day_secs">, i: Pick<Intent, "at">): bigint =>
  i.at.secs + BigInt(Math.max(14, Math.floor(p.admin_hours / 24) + 7)) * p.day_secs;

export class Vault {
  readonly qs: QuantaSwitch;
  readonly id: string;
  readonly names: ErrorNames = (code, at) => (at === undefined || at === this.id ? VAULT_ERRORS.get(code) : undefined);

  constructor(qs: QuantaSwitch, id: string) {
    this.qs = qs;
    this.id = id;
  }
  static async create(qs: QuantaSwitch, wasm: Uint8Array, policy: VaultPolicy): Promise<{ vault: Vault; tx: TxResult }> {
    const tx = await createContract(qs, wasm, vaultArgs(policy));
    return { vault: new Vault(qs, scValToNative(tx.value!) as string), tx };
  }

  #ask = <T>(fn: string, args: object = {}) => ask<T>(this.qs, spec, this.id, fn, args, this.names);
  async policy(): Promise<VaultPolicy> {
    const p = await this.#ask<VaultPolicy>("policy");
    return { ...p, haven: maybe(p.haven), passport: maybe(p.passport) };
  }
  state = () => this.#ask<VaultState>("state");
  intent = async (id: bigint) => maybe(await this.#ask<Intent | null>("intent", { id }));
  needs = (id: bigint) => this.#ask<Needs>("needs", { id });
  /** What an intent still needs, or nothing if it has run out. The contract keeps it on record, but answers no more questions about it. */
  async stillOpen(id: bigint): Promise<Needs | undefined> {
    return this.needs(id).catch((e: unknown) => {
      if ((e as { code?: string }).code === "Expired") return undefined;
      throw e;
    });
  }
  lastSeen = () => this.#ask<bigint>("last_seen");
  released = async (token: string) => maybe(await this.#ask<Released | null>("released", { token }));
  /** The newest intents first. Old ones stay readable for auditors. */
  async intents(count = 20): Promise<(Intent & { id: bigint })[]> {
    const { next_id } = await this.state();
    const ids = Array.from({ length: Math.min(count, Number(next_id)) }, (_, i) => next_id - 1n - BigInt(i));
    const all = await Promise.all(ids.map(async (id) => ({ id, i: await this.intent(id) })));
    return all.flatMap(({ id, i }) => (i ? [{ ...i, id }] : []));
  }
  /**
   * Every intent that can still go through, however many were started after it.
   * A stolen key could start a hundred small ones to hide the one that matters.
   */
  async open(nowSecs = BigInt(Math.floor(Date.now() / 1000))): Promise<{ id: bigint; intent: Intent; needs: Needs }[]> {
    const [policy, { next_id }] = await Promise.all([this.policy(), this.state()]);
    const found: { id: bigint; intent: Intent; needs: Needs }[] = [];
    for (let next = next_id; next > 0n; ) {
      const ids = Array.from({ length: Number(next < 20n ? next : 20n) }, (_, i) => next - 1n - BigInt(i));
      next -= BigInt(ids.length);
      const part = await Promise.all(ids.map(async (id) => ({ id, intent: await this.intent(id) })));
      const all = await Promise.all(part.map(async ({ id, intent }) => ({ id, intent, needs: intent?.status === 0 ? await this.stillOpen(id) : undefined })));
      for (const { id, intent, needs } of all) if (intent && needs) found.push({ id, intent, needs });
      // Whatever is older than one that ran out has run out as well.
      if (part.some(({ intent }) => intent && openUntil(policy, intent) < nowSecs - 3_600n)) break;
    }
    return found;
  }

  prepare(fn: string, args: object, by?: By): Promise<AuthorizedCall> {
    return this.qs.authorize(this.id, fn, spec.funcArgsToScVals(fn, args), { signers: by?.signer && { [by.who]: by.signer } }, this.names);
  }
  #do = async (fn: string, by: By, args: object = {}) => this.qs.submitter.submit(await this.prepare(fn, { by: by.who, ...args }, by));
  async propose(by: By, what: What, note: Uint8Array = NO_NOTE): Promise<{ id: bigint; tx: TxResult }> {
    const tx = await this.#do("propose", by, { what, note });
    return { id: scValToNative(tx.value!) as bigint, tx };
  }
  approve = (by: By, id: bigint) => this.#do("approve", by, { id });
  attest = (by: By, id: bigint, flags: number) => this.#do("attest", by, { id, flags });
  reject = (by: By, id: bigint) => this.#do("reject", by, { id });
  freeze = (by: By) => this.#do("freeze", by);
  sweep = (by: By, tokens: string[]) => this.#do("sweep", by, { tokens });
  checkIn = (by: By) => this.#do("check_in", by);
  estateOpen = (by: By) => this.#do("estate_open", by);
  estateConfirm = (by: By) => this.#do("estate_confirm", by);
  /** Anybody may do these two, once everything that is needed is there. */
  run = async (id: bigint) => this.qs.submitter.submit(await this.prepare("run", { id }));
  settle = async (token: string) => this.qs.submitter.submit(await this.prepare("settle", { token }));
}

export const VAULT_REFUSALS: Record<string, string> = {
  InvalidPolicy: "This policy could lock the vault, or leave it to one person.",
  WrongRole: "This member doesn't have that role.",
  OwnIntent: "Nobody approves what they started.",
  Twice: "This member has already said yes.",
  NoSuchIntent: "There is no such intent, or it is closed.",
  TooEarly: "It hasn't been public long enough.",
  Expired: "It wasn't carried out in time. Start it again.",
  NoSay: "The new policy leaves this member out, so they have no say about it.",
  InvalidPlan: "This plan can't be carried out.",
  Broken: "A balance didn't end up where the plan said it must. Nothing happened.",
  NoHaven: "The vault has no haven.",
  NotFrozen: "Only a frozen vault can be emptied into its haven.",
  NoEstate: "There is no open estate, or no will.",
  StillAlive: "The owners have shown a sign of life.",
  NotAnHeir: "Only heirs and freezers can say that it is time.",
  NothingDue: "Nothing is due yet.",
};
