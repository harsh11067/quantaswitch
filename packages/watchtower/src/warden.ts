/**
 * The Warden watches accounts behind the guard, and vaults that several people
 * share. There, whatever is dangerous has to be public for a day or more. That
 * day is worth nothing if nobody looks, so this looks.
 *
 * It tells people about everything that is waiting, and does two things that
 * can't hurt them:
 *
 *   trap     opens a planted key after somebody has used it, which freezes the
 *            account. Needs the secret that the owner left here, and that can
 *            do nothing else
 *   cancel   only as a guardian the owner appointed. Calls off an announcement
 *            that would change who controls the account or take over half of
 *            its money, shortly before it falls due, if no guardian stands
 *            behind it. Only where another guardian could have, so silence
 *            never counts as a yes and the owner is never locked out
 *
 * In a shared vault it only speaks. What several people have agreed on is not
 * for a program to overrule.
 */
import {
  type ChainMoment, FLAG, type GuardCall, type GuardRule, type GuardState, type Intent, type Needs, type Perimeter, ROLE, type VaultPolicy, type VaultState as SharedVaultState,
  type Words, dangerWords, describeCall, describeWhat, policyChanges,
} from "@quantaswitch/guard";
import { reached, toHex } from "@quantaswitch/sdk";
import { sha256 } from "@noble/hashes/sha2.js";
import { scValToNative } from "@stellar/stellar-sdk";
import { type Retry, act } from "./act.ts";
import type { Alert, Deed, Store } from "./types.ts";

type Now = { secs: bigint; ledger: number };

/** An announcement, and what it is about. */
export interface Announced {
  id: bigint;
  ready: ChainMoment;
  backed: boolean;
  /** Missing if the network has forgotten the event that said so. */
  call?: GuardCall;
  /** The dangers the guard itself sees in it. */
  flags: number;
}
export interface Guarded {
  id: string;
  /** `undefined` once the guard has been taken off. */
  rules?: { perimeter: Perimeter; state: GuardState };
  /** Rules of the account that the guard isn't on. */
  openRules: number[];
  notices: Announced[];
  agents: { rule: number; is: GuardRule }[];
  balances: Record<string, bigint>;
  atRisk: Record<string, bigint>;
  liveUntil: number;
}
export interface Shared {
  id: string;
  policy: VaultPolicy;
  state: SharedVaultState;
  lastSeen: bigint;
  open: { id: bigint; intent: Intent; needs: Needs }[];
  liveUntil: number;
}
export interface WardenChain {
  now(): Promise<Now>;
  /** This Warden's address, as owners list it among their guardians or freezers. */
  readonly helper: string;
  guarded(id: string, history: Deed[]): Promise<Guarded>;
  /** `undefined` if other code runs there than ours. */
  shared(id: string): Promise<Shared | undefined>;
  /** Each returns the transaction hash. */
  cancel(account: string, ids: bigint[]): Promise<string>;
  trap(account: string, rule: number, secret: Uint8Array): Promise<string>;
  extendTtl(account: string): Promise<string>;
}

export interface Warning {
  /** Stable, so each is reported once. */
  key: string;
  severity: Alert["severity"];
  text: string;
  cancel?: bigint;
  trap?: { rule: number; secret: Uint8Array };
}

const at = (secs: bigint) => `${new Date(Number(secs) * 1_000).toISOString().slice(0, 16).replace("T", " ")} UTC`;
const units = (n: bigint) => {
  const abs = n < 0n ? -n : n;
  return `${n < 0n ? "-" : ""}${abs / 10_000_000n}${`.${(abs % 10_000_000n).toString().padStart(7, "0")}`.replace(/\.?0+$/, "")}`;
};
/** Addresses stay whole. A shortened one can be imitated. */
export const words = (lumens?: string, names: Record<string, string> = {}): Words => ({
  name: (a) => names[a] ?? (a === lumens ? "XLM" : a),
  // Other tokens may count in other decimals.
  money: (token, n) => (token === lumens ? `${units(n)} XLM` : `${n} units of ${token}`),
});

/** How much of what a call takes away, where that can be told. */
function taken(c: GuardCall | undefined): { token: string; amount: bigint } | undefined {
  const amount = c && ["transfer", "approve"].includes(c.func) && c.args[2] ? (scValToNative(c.args[2]) as unknown) : undefined;
  return typeof amount === "bigint" ? { token: c!.contract, amount } : undefined;
}

/** Would it hurt if this went through and nobody had meant it? */
export function grave(n: Announced, balances: Record<string, bigint>): boolean {
  if (!n.call || n.flags & (FLAG.control | FLAG.code)) return true;
  const t = taken(n.call);
  return t !== undefined && (n.flags & (FLAG.newPayee | FLAG.allowance)) !== 0 && t.amount * 2n > (balances[t.token] ?? 0n);
}

/** Everything worth saying about a guarded account. Pure. */
export function judgeGuarded(g: Guarded, now: Now, me: string, lumens?: string, secrets: Uint8Array[] = []): Warning[] {
  const out: Warning[] = [];
  if (!g.rules)
    return [{ key: `bare:${g.id}`, severity: "critical", text: `The guard is off ${g.id}. From now on whoever has its keys can take everything at once. If that wasn't you, move the money away.` }];
  const { perimeter: p, state: s } = g.rules;
  const w = words(lumens, { [g.id]: "itself", ...(p.haven ? { [p.haven]: "its haven" } : {}) });

  for (const { rule, is } of g.agents) {
    const [m] = is.mandate;
    if (!m || !is.used.some((u) => u.last > 0n)) continue;
    const secret = secrets.find((x) => toHex(sha256(x)) === toHex(m.tag));
    if (secret && m.until > 0n)
      out.push({ key: `trap:${g.id}:${rule}`, severity: "critical", text: `Somebody used key ${rule} of ${g.id}, which was planted as a trap. Whatever place it was in has been broken into.`, trap: { rule, secret } });
    else if (!secret) out.push({ key: `agent:${g.id}:${rule}`, severity: "warning", text: `The agent under rule ${rule} of ${g.id} has made its first payment. Revoke it if you never hired one.` });
  }
  if (g.openRules.length > 0)
    out.push({ key: `door:${g.id}:${g.openRules.join()}`, severity: "critical", text: `${g.id} has rules that the guard isn't on: ${g.openRules.join(", ")}. Each is a door around it. Remove them.` });
  if (!reached(s.frozen_until, now))
    out.push({ key: `frozen:${g.id}:${s.frozen_until.secs}`, severity: "critical", text: `${g.id} is frozen until ${at(s.frozen_until.secs)}. Until then only its haven can be paid. Look at its last payments. If all of them were yours, you and a guardian can end this early.` });

  const guardian = p.guardians.includes(me);
  const others = p.guardians.some((x) => x !== me);
  /** Early enough for a tower that looks every quarter of an hour, late enough for an owner who sleeps. */
  const margin = p.day_secs / 4n > 60n ? p.day_secs / 4n : 60n;
  for (const n of g.notices) {
    const what = n.call ? describeCall(n.call, w, g.id) : "Something that this tower didn't hear when it was said";
    const danger = dangerWords(n.flags);
    const serious = grave(n, g.balances);
    const base = `${g.id} has announced: ${what}. It can happen from ${at(n.ready.secs)}.${n.call && danger.length > 0 ? ` It ${danger.join(", and ")}.` : ""}`;
    if (n.backed) {
      out.push({ key: `backed:${g.id}:${n.id}`, severity: "warning", text: `${base} A guardian stands behind it. Only a guardian can call it off.` });
      continue;
    }
    const mine = serious && guardian && others;
    out.push({
      key: `notice:${g.id}:${n.id}`,
      severity: serious ? "critical" : "warning",
      text: `${base} ${mine ? `If this was you, let a guardian stand behind it before ${at(n.ready.secs - margin)}, or this tower calls it off.` : `Cancel number ${n.id} if this wasn't you.`}`,
    });
    if (mine && now.secs + margin >= n.ready.secs)
      out.push({ key: `silence:${g.id}:${n.id}`, severity: "critical", text: `${g.id} was about to do this, and no guardian stood behind it: ${what}.`, cancel: n.id });
  }
  return out;
}

/** Everything worth saying about a shared vault. Pure. */
export function judgeShared(v: Shared, now: Now, lumens?: string): Warning[] {
  const out: Warning[] = [];
  const { policy: p, state: s } = v;
  const w = words(lumens, { [v.id]: "itself", ...(p.haven ? { [p.haven]: "its haven" } : {}) });
  for (const { id, intent, needs } of v.open) {
    const { what } = intent;
    const detail = what.tag === "Policy" ? `: ${policyChanges(p, what.values[0], w).join("; ") || "nothing changes"}` : "";
    const said = `${describeWhat(what, w)}${detail}`;
    const missing = needs.approvals - needs.have;
    const danger = dangerWords(needs.flags);
    const serious = what.tag !== "Pay" || needs.flags !== 0;
    out.push({
      key: `intent:${v.id}:${id}`,
      severity: serious ? "critical" : "warning",
      text: `${intent.by} asks ${v.id} for number ${id}. ${said}.${danger.length > 0 ? ` It ${danger.join(", and ")}.` : ""} It needs ${needs.approvals} ${needs.admins ? "admins" : "approvals"}. Any approver can stop it.`,
    });
    if (missing <= 0)
      out.push({ key: `agreed:${v.id}:${id}`, severity: serious ? "critical" : "warning", text: `Enough members of ${v.id} have approved number ${id}. ${said}. It can happen from ${at(needs.ready.secs)}. This is the last chance to say no.` });
  }
  if (!reached(s.frozen_until, now))
    out.push({ key: `frozen:${v.id}:${s.frozen_until.secs}`, severity: "critical", text: `${v.id} is frozen until ${at(s.frozen_until.secs)}. Nothing leaves, except to its haven${p.haven ? ", where a freezer can send all of it" : ""}.` });

  const [will] = p.will;
  if (!will) return out;
  const [e] = s.estate;
  if (e && v.lastSeen < e.opened) {
    const ready = reached(e.ready, now) && e.confirmed.length >= will.confirms;
    out.push(
      ready
        ? { key: `estate:${v.id}:${e.number}:due`, severity: "critical", text: `The heirs of ${v.id} can take their first part now. If you own it and are alive, check in: one tap ends this.` }
        : { key: `estate:${v.id}:${e.number}:${e.confirmed.length}`, severity: "critical", text: `An heir of ${v.id} says that its owners are gone. ${e.confirmed.length} of ${will.confirms} agree, and nothing is handed out before ${at(e.ready.secs)}. If you own it, check in: one tap ends this.` },
    );
    return out;
  }
  // Nobody should lose a vault because of a long holiday.
  const silent = BigInt(will.silent_days) * p.day_secs;
  const left = v.lastSeen + silent - now.secs;
  const stage = left <= 0n ? "over" : left * 10n <= silent ? "tenth" : left * 4n <= silent ? "quarter" : undefined;
  if (stage)
    out.push({
      key: `silent:${v.id}:${v.lastSeen}:${stage}`,
      severity: stage === "quarter" ? "warning" : "critical",
      text: stage === "over" ? `Nobody who owns ${v.id} has been seen since ${at(v.lastSeen)}. Its heirs may speak up now. Check in if you are there.` : `Nobody who owns ${v.id} has been seen since ${at(v.lastSeen)}. From ${at(v.lastSeen + silent)} its heirs may speak up. Check in before.`,
    });
  return out;
}

const WEEK = 604_800n;
/** Ledgers close about every five seconds. */
const WEEK_LEDGERS = 120_960;
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/**
 * What a week looked like. A thief who takes a little every day trips no alarm.
 * But they can't keep it out of this list.
 */
export function digestGuarded(g: Guarded, week: Deed[], now: Now, lumens?: string): string | undefined {
  if (!g.rules) return undefined;
  const w = words(lumens);
  const sums = new Map<string, { n: number; amount: bigint }>();
  for (const d of week.filter((x) => x.kind === "guard.spent")) {
    const [token, amount, , rule] = d.data as [string, bigint, bigint, number];
    const agent = g.agents.some((a) => a.rule === rule && a.is.mandate.length > 0);
    const key = `${agent ? `agent ${rule}` : "owners"}|${token}`;
    const at = sums.get(key) ?? { n: 0, amount: 0n };
    sums.set(key, { n: at.n + 1, amount: at.amount + amount });
  }
  const count = (kind: string) => week.filter((x) => x.kind === `guard.${kind}`).length;
  const lines = [...sums].map(([k, { n, amount }]) => {
    const [who, token] = k.split("|") as [string, string];
    return `By ${who === "owners" ? "your own keys" : `your ${who}`}: ${plural(n, "payment")}, ${w.money(token, amount)}.`;
  });
  if (lines.length === 0) lines.push("No payments.");
  for (const [kind, one, many] of [["announced", "announcement", "announcements"], ["cancelled", "time something was called off", "times something was called off"], ["frozen", "freeze", "freezes"]] as const)
    if (count(kind) > 0) lines.push(`${plural(count(kind), one, many)}.`);
  if (g.notices.length > 0) lines.push(`${plural(g.notices.length, "announcement")} waiting now.`);
  const risk = Object.entries(g.atRisk).map(([t, n]) => w.money(t, n));
  lines.push(`Somebody with all your keys could take ${risk.join(" and ") || "nothing"} today.`);
  return `The week of ${g.id}, to ${at(now.secs)}. ${lines.join(" ")} If you don't recognise something, freeze the account.`;
}

export function digestShared(v: Shared, week: Deed[], now: Now, lumens?: string): string {
  const w = words(lumens);
  const sums = new Map<string, bigint>();
  const done = week.filter((x) => x.kind === "vault.done");
  for (const d of done) for (const b of d.data as { asset: string; min_change: bigint }[]) sums.set(b.asset, (sums.get(b.asset) ?? 0n) + b.min_change);
  const count = (kind: string) => week.filter((x) => x.kind === `vault.${kind}`).length;
  const moved = [...sums].filter(([, n]) => n !== 0n).map(([t, n]) => (n < 0n ? `${w.money(t, -n)} left` : `${w.money(t, n)} arrived`));
  const lines = [done.length > 0 ? `${plural(done.length, "request")} carried out${moved.length > 0 ? `: ${moved.join(", ")}` : ""}.` : "Nothing was carried out."];
  if (count("rejected") > 0) lines.push(`${count("rejected")} turned down.`);
  if (count("policy") > 0) lines.push("Its rules changed.");
  if (count("frozen") > 0) lines.push(`${plural(count("frozen"), "freeze", "freezes")}.`);
  if (v.open.length > 0) lines.push(`${plural(v.open.length, "request")} open now.`);
  lines.push(`An owner was last seen ${at(v.lastSeen)}.`);
  return `The week of the vault ${v.id}, to ${at(now.secs)}. ${lines.join(" ")}`;
}

export interface WardenOptions extends Retry {
  ttlThreshold: number;
  lumens?: string;
  /** Secrets of planted keys, by account. */
  traps?: Record<string, Uint8Array[]>;
  /** Accounts to watch though they don't name this Warden. */
  listed: string[];
  /** Watch every account there is, asked or not. */
  everyone: boolean;
  digest: boolean;
}

/** An account that hasn't asked for a watchman is looked at again after this long. */
const STRANGER_MS = 10 * 60_000;

export class Warden {
  readonly #chain: WardenChain;
  readonly #store: Store;
  readonly #o: WardenOptions;
  readonly #strangers = new Map<string, number>();
  /** Actions that failed are left alone for a while. */
  readonly #resting = new Map<string, number>();
  constructor(chain: WardenChain, store: Store, options: Partial<WardenOptions> = {}) {
    this.#chain = chain;
    this.#store = store;
    this.#o = { retries: 3, retryDelayMs: 2_000, ttlThreshold: 20 * 17_280, listed: [], everyone: false, digest: true, ...options };
  }

  async reconcile(): Promise<void> {
    const [guarded, shared] = [this.#mine(this.#store.guarded()), this.#mine(this.#store.shared())];
    if (guarded.length + shared.length === 0) return;
    const now = await this.#chain.now();
    // One that can't be read must not keep the others from being watched.
    for (const id of guarded) await this.#guarded(id, now).catch((e: unknown) => console.error(`could not look after ${id}:`, e));
    for (const id of shared) await this.#shared(id, now).catch((e: unknown) => console.error(`could not look after ${id}:`, e));
  }

  #mine = (ids: string[]) => ids.filter((id) => (this.#strangers.get(id) ?? 0) <= Date.now());
  /** Who didn't ask for this isn't bothered, and costs one look now and then. */
  #asked(id: string, names: string[]): boolean {
    const yes = this.#o.everyone || this.#o.listed.includes(id) || names.includes(this.#chain.helper);
    if (!yes) this.#strangers.set(id, Date.now() + STRANGER_MS);
    return yes;
  }

  async #guarded(id: string, now: Now): Promise<void> {
    const history = this.#store.history(id, 0);
    const g = await this.#chain.guarded(id, history);
    // Without the guard nobody can tell anymore whom the owner had appointed.
    if (g.rules ? !this.#asked(id, g.rules.perimeter.guardians) : !this.#o.everyone && !this.#o.listed.includes(id) && !this.#store.knows(id)) return;
    const found = judgeGuarded(g, now, this.#chain.helper, this.#o.lumens, this.#o.traps?.[id]);
    this.#say(id, found);
    for (const f of found) {
      if (f.trap) await this.#do(id, "trap", f, () => this.#chain.trap(id, f.trap!.rule, f.trap!.secret), 20_000);
      if (f.cancel !== undefined) await this.#do(id, "cancel", f, () => this.#chain.cancel(id, [f.cancel!]), 30_000);
    }
    this.#digest(id, now, (week) => digestGuarded(g, week, now, this.#o.lumens));
    await this.#keep(id, g.liveUntil, now);
  }

  async #shared(id: string, now: Now): Promise<void> {
    const v = await this.#chain.shared(id);
    if (!v || !this.#asked(id, v.policy.members.filter((m) => m.roles & ROLE.freezer).map((m) => m.who))) {
      this.#strangers.set(id, Date.now() + STRANGER_MS);
      return;
    }
    this.#say(id, judgeShared(v, now, this.#o.lumens));
    this.#digest(id, now, (week) => digestShared(v, week, now, this.#o.lumens));
    await this.#keep(id, v.liveUntil, now);
  }

  #say(account: string, found: Warning[]): void {
    for (const { key, severity, text } of found) this.#store.queueAlert({ key, account, severity, text });
  }
  /** Once a week. The week in which the watch begins is left out, since only part of it was seen. */
  #digest(account: string, now: Now, write: (week: Deed[]) => string | undefined): void {
    const first = !this.#store.knows(account);
    this.#store.know(account);
    if (!this.#o.digest) return;
    const text = write(this.#store.history(account, now.ledger - WEEK_LEDGERS));
    const key = `week:${account}:${now.secs / WEEK}`;
    if (text) this.#store.queueAlert({ key, account, severity: "info", text });
    if (first) this.#store.markDelivered(key);
  }
  async #keep(id: string, until: number, now: Now): Promise<void> {
    if (until - now.ledger < this.#o.ttlThreshold) await act(this.#store, this.#o, id, "extend", () => this.#chain.extendTtl(id));
  }

  async #do(account: string, kind: "trap" | "cancel", f: Warning, run: () => Promise<string>, rest: number): Promise<void> {
    if ((this.#resting.get(f.key) ?? 0) > Date.now()) return;
    const done = await act(this.#store, this.#o, account, kind, run, f.key);
    // Also after a success: another server may not have seen it yet.
    this.#resting.set(f.key, Date.now() + rest);
    if (done) this.#store.queueAlert({ key: `did:${f.key}`, account, severity: "critical", text: `Warden: ${kind === "trap" ? `froze ${account} and ended that key` : `called it off for ${account}`}. Reason: ${f.text}` });
  }
}
