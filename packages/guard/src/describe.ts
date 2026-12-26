/** Calls and intents in words, for a screen that somebody reads before signing. */
import { StrKey, scValToNative } from "@stellar/stellar-sdk";
import type { GuardCall } from "./guard.ts";
import type { VaultPolicy, What } from "./vault.ts";

export interface Words {
  name(address: string): string;
  money(token: string, amount: bigint): string;
}
const text = (v: unknown): string => {
  if (v instanceof Uint8Array) return `${v.length} bytes`;
  if (typeof v === "bigint" || typeof v === "number" || typeof v === "string" || typeof v === "boolean") return String(v);
  if (v === null || v === undefined) return "nothing";
  return JSON.stringify(v, (_, x) => (typeof x === "bigint" ? `${x}` : x instanceof Uint8Array ? `${x.length} bytes` : x));
};

export const isAddress = (v: unknown): v is string => typeof v === "string" && (StrKey.isValidContract(v) || StrKey.isValidEd25519PublicKey(v));

export const describeCall = (c: GuardCall, w: Words, self?: string): string => describe(c.contract, c.func, c.args.map((v) => scValToNative(v)), w, self);

/** Never guesses: what isn't known is shown as it is. */
function describe(contract: string, func: string, a: unknown[], w: Words, self?: string): string {
  const party = (v: unknown) => (isAddress(v) ? w.name(v) : text(v));
  if (func === "transfer" && a.length === 3 && typeof a[2] === "bigint" && (self === undefined || a[0] === self)) return `Send ${w.money(contract, a[2])} to ${party(a[1])}`;
  if (func === "approve" && a.length === 4 && typeof a[2] === "bigint") return a[2] === 0n ? `Take back what ${party(a[1])} may spend` : `Let ${party(a[1])} take ${w.money(contract, a[2])} whenever they want, until ledger ${text(a[3])}`;
  if (func === "burn" && a.length === 2 && typeof a[1] === "bigint") return `Destroy ${w.money(contract, a[1])}`;
  if (contract === self) return `Change this account: ${func}(${a.map(text).join(", ")})`;
  return `Call ${func}(${a.map((x) => (isAddress(x) ? w.name(x) : text(x))).join(", ")}) on ${w.name(contract)}`;
}

export function describeWhat(what: What, w: Words): string {
  switch (what.tag) {
    case "Pay":
      return `Pay ${w.money(what.values[0].token, what.values[0].amount)} to ${w.name(what.values[0].to)}`;
    case "Run": {
      const [plan] = what.values;
      const ends = plan.bounds.map((b) => (b.min_change < 0n ? `at most ${w.money(b.asset, -b.min_change)} leaves` : b.min_change === 0n ? `no ${w.name(b.asset)} leaves` : `at least ${w.money(b.asset, b.min_change)} arrives`));
      return `${plan.calls.map((c) => describe(c.contract, c.func, c.args, w)).join(", then ")}. ${ends.length ? `Only if ${ends.join(" and ")}` : "No balance is promised"}`;
    }
    case "Policy":
      return "Change who decides about this vault, and how";
    case "Thaw":
      return "End the freeze early";
  }
}

/** What a new policy changes, line by line, so that nobody approves it blind. */
export function policyChanges(old: VaultPolicy, next: VaultPolicy, w: Words): string[] {
  const out: string[] = [];
  const roles = (p: VaultPolicy) => new Map(p.members.map((m) => [m.who, m.roles]));
  const [a, b] = [roles(old), roles(next)];
  for (const [who, r] of b) if (!a.has(who)) out.push(`${w.name(who)} joins`); else if (a.get(who) !== r) out.push(`${w.name(who)} gets other roles`);
  for (const who of a.keys()) if (!b.has(who)) out.push(`${w.name(who)} leaves`);
  const show = (v: unknown) => text(v);
  const list: [keyof VaultPolicy, string][] = [
    ["haven", "The haven"], ["first_hours", "Hours before the first payment to somebody"], ["separate", "Nobody approves their own"], ["admin_approvals", "Admins needed"], ["admin_hours", "Hours before a change of the policy"],
    ["verify", "Dangers a second reader must see"], ["trip_percent", "Breaker, percent"], ["trip_count", "Breaker, payments"], ["passport", "The passport"], ["verified_only", "Only verified assets"],
  ];
  for (const [k, label] of list) if (show(old[k]) !== show(next[k])) out.push(`${label}: ${show(old[k])} → ${show(next[k])}`);
  for (const [k, label] of [["tiers", "Levels and budgets"], ["payees", "Known payees"], ["callable", "Listed contracts"], ["will", "The will"]] as const) if (show(old[k]) !== show(next[k])) out.push(`${label} change`);
  return out;
}
