/** Reads everything that the stage of an account depends on, from the chain alone. */
import type { QuantaSwitch } from "@quantaswitch/sdk";
import { GuardedAccount, type Perimeter } from "./guard.ts";
import { balanceOf } from "./outcome.ts";
import { ask, guardSpecs, namesOf } from "./specs.ts";
import { type StageReport, stageOf } from "./stage.ts";

/** How OpenZeppelin's account answers when it is asked about one of its rules. */
interface WalletRule {
  name: string;
  signers: ({ tag: "External"; values: [string, Uint8Array] } | { tag: "Delegated"; values: [string] })[];
  policies: string[];
}
export interface Scored {
  report: StageReport;
  perimeter: Perimeter | undefined;
  balances: Record<string, bigint>;
  owners: { count: number; threshold: number; quantumSafe: number };
}
export interface ScoreOptions {
  guard: string;
  /** Programs that check signatures no quantum computer can forge. */
  quantumSafe: string[];
  /** Tokens to look at besides those with a budget. */
  tokens: string[];
}

/** Throws if there is no OpenZeppelin account at this address. */
export async function score(qs: QuantaSwitch, id: string, o: ScoreOptions): Promise<Scored> {
  const a = new GuardedAccount(qs, id, o.guard);
  const [first, perimeter] = await Promise.all([ask<WalletRule>(qs, guardSpecs.wallet, id, "get_context_rule", { context_rule_id: 0 }, namesOf(new Map())), a.perimeter()]);
  const [rule, openRules, atRisk] = perimeter ? await Promise.all([a.rule(0), a.openRules(), a.atRisk()]) : [undefined, [], []];
  // A witness only reads. It is no key that could spend.
  const readers = perimeter?.witness.map((w) => w.verifier) ?? [];
  const keys = first.signers.filter((s) => s.tag !== "External" || !readers.includes(s.values[0]));
  const owners = {
    count: keys.length,
    // Without any policy, OpenZeppelin asks every signer of a rule. Other policies than ours could mean anything, so they count as one key.
    threshold: rule?.threshold ?? (first.policies.length === 0 ? keys.length : 1),
    quantumSafe: keys.filter((s) => s.tag === "External" && o.quantumSafe.includes(s.values[0])).length,
  };
  const tokens = [...new Set([...o.tokens, ...(perimeter?.budgets.map((b) => b.token) ?? [])])];
  const balances = Object.fromEntries(await Promise.all(tokens.map(async (t) => [t, await balanceOf(qs, t, id)] as const)));
  return { report: stageOf({ perimeter, openRules, owners, balances, atRisk }), perimeter, balances, owners };
}
