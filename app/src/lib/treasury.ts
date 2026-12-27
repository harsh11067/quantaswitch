/**
 * Vaults in the browser. Anybody can read one. Acting takes a member's key:
 * one of the people this page made up, or your own, in your wallet.
 */
import {
  type By, FLAG, type Intent, type Needs, REFUSALS, ROLE, type Standard, VAULT_ERRORS, VAULT_REFUSALS, Vault, type VaultPolicy, type VaultState, type What, type Will, type Words,
  balanceOf, dangerWords, describeWhat, policyChanges, policyProblems, rolesOf, standards,
} from "@quantaswitch/guard";
import { QuantaSwitch, fromHex, toHex } from "@quantaswitch/sdk";
import { Keypair, StrKey } from "@stellar/stellar-sdk";
import { signWithWallet } from "./account.ts";
import { PASSPHRASE, RPC_URL, XLM, d, short, xlm } from "./config.ts";
import { meaning } from "./errors.ts";
import { ChainClock, people } from "./ledger.ts";
import { reader, visitorClient } from "./net.ts";
import { step } from "./store.ts";

const token = d.native_token;
const G = (n: number) => BigInt(n) * XLM;
/** Seconds that a day lasts in a vault that is only for trying things out. */
export const FAST = { team: 40, family: 24 } as const;
export const NONE = new Uint8Array(32);

// ---- words ---------------------------------------------------------------------

const VAULT_WORDS: Record<string, string> = { ...VAULT_REFUSALS, Signers: "Not enough people have agreed yet.", OverBudget: "That is more than the vault's levels allow in a day.", WitnessMissing: "The reader hasn't seen it yet.", WitnessBlind: "The reader saw something else than what is there." };
export const say = (code: string): string => VAULT_WORDS[code] ?? REFUSALS[code] ?? meaning(code);
const explained = async <T>(work: Promise<T>): Promise<T> => {
  try {
    return await work;
  } catch (e) {
    const code = (e as { code?: string }).code;
    if (code && code !== "Unknown") throw new Error(say(code));
    throw e;
  }
};
export const ROLE_WORDS: Record<string, string> = { initiator: "starts payments", approver: "approves", admin: "changes the rules", verifier: "reads for the others", freezer: "stops everything" };
export const roleWords = (bits: number) => rolesOf(bits).map((r) => ROLE_WORDS[r]).join(", ");

// ---- who this browser can be ------------------------------------------------------

/** People that this page made up. Their keys hold test money only and go with the tab. */
interface Cast { names: Record<string, string>; keys: Record<string, string> }
const KEY = (id: string) => `quantaswitch.cast.${id}`;
const castOf = (id: string): Cast => JSON.parse(sessionStorage.getItem(KEY(id)) ?? '{"names":{},"keys":{}}') as Cast;

// ---- making one --------------------------------------------------------------------

const BASE = { callable: [], passport: undefined, verified_only: false, will: [] };
export interface NewMember { name: string; who: string; roles: number }
export interface Wishes {
  members: NewMember[];
  /** XLM a day with one approval, and with two. */
  small: number;
  large: number;
  haven: string;
  adminApprovals: number;
  /** Real days, or short ones for trying it. */
  real: boolean;
  will?: Pick<Will, "silent_days" | "contest_days"> & { heirs: { who: string; bps: number }[]; confirms: number };
}

export function policyOf(w: Wishes): VaultPolicy {
  const having = (r: number) => w.members.some((m) => m.roles & r);
  return {
    ...BASE,
    members: w.members.map(({ who, roles }) => ({ who: who.trim(), roles })),
    tiers: [{ token, levels: w.large > w.small ? [{ upto: G(w.small), approvals: 1, hours: 0 }, { upto: G(w.large), approvals: 2, hours: 24 }] : [{ upto: G(w.small), approvals: 1, hours: 0 }] }],
    payees: [],
    haven: w.haven.trim() || undefined,
    first_hours: 24,
    // One person alone would have nobody to approve.
    separate: w.members.filter((m) => m.roles & ROLE.approver).length > 1,
    admin_approvals: w.adminApprovals,
    admin_hours: 48,
    verify: having(ROLE.verifier) ? FLAG.newPayee | FLAG.large | FLAG.calls | FLAG.control : 0,
    trip_percent: 0,
    trip_count: 20,
    will: w.will ? [{ ...w.will, stages: [{ after_days: 0, bps: 2_500 }, { after_days: 2, bps: 10_000 }], letter: NONE, pulse: [] }] : [],
    day_secs: BigInt(w.real ? 86_400 : w.will ? FAST.family : FAST.team),
  };
}
/** What is wrong with it, before anybody pays for finding out. */
export function problems(w: Wishes): string[] {
  const all = [...w.members.map((m) => m.who), ...(w.will?.heirs.map((h) => h.who) ?? []), ...(w.haven.trim() ? [w.haven] : [])];
  const bad = all.find((a) => !StrKey.isValidEd25519PublicKey(a.trim()) && !StrKey.isValidContract(a.trim()));
  if (bad !== undefined) return [bad.trim() ? `"${short(bad.trim())}" isn't a Stellar address.` : "Somebody's address is missing."];
  return policyProblems(policyOf(w));
}

export async function create(w: Wishes, cast?: Cast): Promise<string> {
  const { qs } = await visitorClient();
  step("Putting the vault on testnet");
  const { vault } = await explained(Vault.create(qs, fromHex(d.v4.wasm.vault), policyOf(w)));
  const names = { ...cast?.names, ...Object.fromEntries(w.members.filter((m) => m.name.trim()).map((m) => [m.who.trim(), m.name.trim()])) };
  sessionStorage.setItem(KEY(vault.id), JSON.stringify({ names, keys: cast?.keys ?? {} } satisfies Cast));
  return vault.id;
}
export async function pay(id: string, amount: number): Promise<void> {
  const { key, qs } = await visitorClient();
  await qs.transfer(token, key.publicKey(), id, G(amount), key);
}

type Part = [name: string, roles: number];
const TEAM: Part[] = [
  ["Anna", ROLE.initiator | ROLE.approver], ["Ben", ROLE.approver | ROLE.admin | ROLE.initiator], ["Cleo", ROLE.approver | ROLE.admin], ["Dora", ROLE.admin], ["Vera", ROLE.verifier], ["Fred", ROLE.freezer],
];
async function rehearse(parts: Part[], others: string[], wishes: (who: Record<string, string>) => Omit<Wishes, "members">, amount: number): Promise<string> {
  const { key } = await visitorClient();
  const names = [...parts.map(([n]) => n), ...others];
  const keys = names.map(() => Keypair.random());
  step(`Creating ${names.slice(0, -1).join(", ")} and ${names.at(-1)}`);
  await people(key, keys);
  const who = Object.fromEntries(names.map((n, i) => [n, keys[i]!.publicKey()]));
  const members = parts.map(([name, roles]) => ({ name, who: who[name]!, roles }));
  const cast: Cast = { names: Object.fromEntries(names.map((n) => [who[n]!, n])), keys: Object.fromEntries(keys.map((k) => [k.publicKey(), k.secret()])) };
  const id = await create({ members, ...wishes(who) }, cast);
  step(`Paying in ${amount} XLM`);
  await pay(id, amount);
  return id;
}
/** Six people who share 1,000 test XLM. */
export const rehearseTeam = () => rehearse(TEAM, ["Haven"], (w) => ({ small: 100, large: 400, haven: w.Haven!, adminApprovals: 2, real: false }), 1_000);
export const rehearseFamily = () =>
  rehearse([["You", ROLE.initiator | ROLE.approver | ROLE.admin], ["A friend", ROLE.freezer]], ["Mia", "Tom"], (w) => ({
    small: 100, large: 100, haven: "", adminApprovals: 1, real: false,
    will: { heirs: [{ who: w.Mia!, bps: 6_000 }, { who: w.Tom!, bps: 4_000 }], silent_days: 2, contest_days: 1, confirms: 2 },
  }), 400);

// ---- one vault ---------------------------------------------------------------------

export type Listed = Intent & { id: bigint; words: string; changes: string[]; needs?: Needs; reason?: string; dangers: string[]; ready: number };
export interface VaultView {
  policy: VaultPolicy;
  state: VaultState;
  held: bigint;
  /** Still free in the highest level today. */
  free: bigint;
  frozenUntil?: number;
  intents: Listed[];
  /** Browser time of the last sign of life, and when heirs may speak up. */
  seen: number;
  silent?: number;
  estate?: { ready: number; confirmed: string[]; given: bigint };
  heirs: { who: string; bps: number; has: bigint }[];
  standards: Standard[];
}

export class Session {
  readonly id: string;
  readonly #cast: Cast;
  readonly #vault: Vault;
  readonly clock = new ChainClock();
  wallet?: string;

  constructor(id: string) {
    if (!StrKey.isValidContract(id)) throw new Error("That isn't a vault. Its address starts with C.");
    this.id = id;
    this.#cast = castOf(id);
    this.#vault = new Vault(reader, id);
  }
  /** Whoever this browser holds a key for. */
  get mine(): string[] {
    return [...Object.keys(this.#cast.keys), ...(this.wallet ? [this.wallet] : [])];
  }
  name = (a: string): string => this.#cast.names[a] ?? (a === this.wallet ? "you" : a === token ? "XLM" : a === this.id ? "this vault" : short(a));
  readonly words: Words = { name: (a) => this.name(a), money: (t, n) => `${xlm(n)} ${t === token ? "XLM" : `of ${short(t)}`}` };

  async view(): Promise<VaultView> {
    const v = this.#vault;
    const [policy, state, intents, held, seen] = await explained(Promise.all([v.policy(), v.state(), v.intents(25), balanceOf(reader, token, this.id), v.lastSeen(), this.clock.read()]));
    const at = (secs: bigint) => this.clock.when({ secs, ledger: 0 });
    const listed = await Promise.all(intents.map(async (i): Promise<Listed> => {
      const needs = i.status === 0 ? await v.stillOpen(i.id) : undefined;
      const reason = needs?.reason ? VAULT_ERRORS.get(needs.reason) : i.status === 0 && !needs ? "Expired" : undefined;
      return { ...i, words: describeWhat(i.what, this.words), changes: i.what.tag === "Policy" ? policyChanges(policy, tidy(i.what.values[0]), this.words) : [], needs, reason, dangers: dangerWords(needs?.flags ?? 0), ready: needs ? this.clock.when(needs.ready) : 0 };
    }));
    const n = policy.tiers.findIndex((t) => t.token === token);
    const spent = state.spent[n];
    const top = policy.tiers[n]?.levels.at(-1)?.upto ?? 0n;
    const used = spent && !this.clock.passed(spent.resets) ? spent.amount : 0n;
    const [w] = policy.will;
    const [e] = state.estate;
    const released = e && (await v.released(token));
    return {
      policy, state, held,
      free: top > used ? top - used : 0n,
      frozenUntil: this.clock.passed(state.frozen_until) ? undefined : this.clock.when(state.frozen_until),
      intents: listed,
      seen: at(seen),
      silent: w && at(seen + BigInt(w.silent_days) * policy.day_secs),
      // A sign of life after it was opened has ended it.
      estate: e && seen < e.opened ? { ready: this.clock.when(e.ready), confirmed: e.confirmed, given: released?.total ?? 0n } : undefined,
      heirs: await Promise.all((w?.heirs ?? []).map(async (h) => ({ ...h, has: await balanceOf(reader, token, h.who).catch(() => 0n) }))),
      standards: standards(policy, state),
    };
  }

  /** One of the made-up people signs here and a stranger pays the fee. Your own wallet does both. */
  async #as(who: string): Promise<{ vault: Vault; by: By }> {
    const secret = this.#cast.keys[who];
    if (secret) return { vault: new Vault((await visitorClient()).qs, this.id), by: { who, signer: Keypair.fromSecret(secret) } };
    const signer = { address: who, sign: (tx: Parameters<typeof signWithWallet>[1]) => signWithWallet(who, tx) };
    return { vault: new Vault(QuantaSwitch.withFeeAccount(RPC_URL, PASSPHRASE, signer), this.id), by: { who } };
  }
  async #do(who: string, action: (v: Vault, by: By) => Promise<{ hash: string }>): Promise<string> {
    const { vault, by } = await this.#as(who);
    return (await explained(action(vault, by))).hash;
  }
  propose = (who: string, what: What) => this.#do(who, async (v, by) => (await v.propose(by, what)).tx);
  payment = (to: string, amount: bigint): What => {
    if (!StrKey.isValidEd25519PublicKey(to) && !StrKey.isValidContract(to)) throw new Error("That isn't a Stellar address. It should start with G or C and have 56 characters.");
    return { tag: "Pay", values: [{ token, to, amount }] };
  };
  replace(policy: VaultPolicy, old: string, next: string): What {
    if (!StrKey.isValidEd25519PublicKey(next) && !StrKey.isValidContract(next)) throw new Error("The new member needs a Stellar address.");
    const to = { ...policy, members: policy.members.map((m) => (m.who === old ? { ...m, who: next } : m)) };
    const [bad] = policyProblems(to);
    if (bad) throw new Error(bad);
    return { tag: "Policy", values: [to] };
  }
  approve = (who: string, id: bigint) => this.#do(who, (v, by) => v.approve(by, id));
  reject = (who: string, id: bigint) => this.#do(who, (v, by) => v.reject(by, id));
  /** Signs the dangers that the page has just shown. A reader of a real vault looks at them with other software. */
  attest = (who: string, i: Listed) => this.#do(who, (v, by) => v.attest(by, i.id, i.needs!.flags));
  freeze = (who: string) => this.#do(who, (v, by) => v.freeze(by));
  sweep = (who: string) => this.#do(who, (v, by) => v.sweep(by, [token]));
  checkIn = (who: string) => this.#do(who, (v, by) => v.checkIn(by));
  estateOpen = (who: string) => this.#do(who, (v, by) => v.estateOpen(by));
  estateConfirm = (who: string) => this.#do(who, (v, by) => v.estateConfirm(by));
  async #anyone(action: (v: Vault) => Promise<{ hash: string }>): Promise<string> {
    return (await explained(action(new Vault((await visitorClient()).qs, this.id)))).hash;
  }
  /** Testnet's servers don't all see a ledger at the same moment, so one of them may say "too early" for a few seconds more. */
  run = (id: bigint) =>
    this.#anyone(async (v) => {
      for (let attempt = 1; ; attempt++)
        try {
          return await v.run(id);
        } catch (e) {
          const soon = async () => this.clock.when((await v.needs(id)).ready) - Date.now() < 12_000;
          if ((e as { code?: string }).code !== "TooEarly" || attempt === 5 || !(await soon())) throw e;
          step("Waiting for the next ledger");
          await new Promise((r) => setTimeout(r, 4_000));
        }
    });
  settle = () => this.#anyone((v) => v.settle(token));

  /** All that an auditor asks for: who wanted what, who agreed, who read it, and when. */
  async audit(): Promise<{ json: string; csv: string; count: number }> {
    const v = this.#vault;
    const { next_id } = await v.state();
    const [policy, intents] = await Promise.all([v.policy(), v.intents(Number(next_id))]);
    const iso = (s: bigint) => (s > 0n ? new Date(Number(s) * 1_000).toISOString() : "");
    const rows = intents.toReversed().map((i) => ({
      id: `${i.id}`, started_at: iso(i.at.secs), started_by: i.by, what: describeWhat(i.what, { name: (a) => a, money: this.words.money }), approved_by: i.approvals, read_by: i.readings.map((r) => `${r.by}: ${dangerWords(r.flags).join("; ") || "no danger"}`),
      status: ["open", "done", "rejected"][i.status]!, closed_at: iso(i.closed), note: toHex(i.note),
    }));
    const cell = (x: string | string[]) => {
      const s = Array.isArray(x) ? x.join(" | ") : x;
      // A spreadsheet would run a cell that starts like a formula.
      return `"${(/^[=+\-@\t\r]/.test(s) ? `'${s}` : s).replaceAll('"', '""')}"`;
    };
    const head = ["id", "started_at", "started_by", "what", "approved_by", "read_by", "status", "closed_at", "note"] as const;
    return {
      count: rows.length,
      csv: `${[head.join(","), ...rows.map((r) => head.map((h) => cell(r[h])).join(","))].join("\r\n")}\r\n`,
      json: JSON.stringify({ vault: this.id, network: PASSPHRASE, read_at: new Date().toISOString(), policy, intents: rows }, (_, x: unknown) => (typeof x === "bigint" ? `${x}` : x instanceof Uint8Array ? toHex(x) : x), 2),
    };
  }
}
/** `Option`s arrive as null. */
const tidy = (p: VaultPolicy): VaultPolicy => ({ ...p, haven: p.haven ?? undefined, passport: p.passport ?? undefined });
