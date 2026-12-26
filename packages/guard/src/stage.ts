/** How well is this account protected? Read from the chain, never from what a wallet claims. */
import type { Cap, Perimeter } from "./guard.ts";
import { FLAG } from "./model.ts";

export type Stage = 0 | 1 | 2;
export const STAGE_NAMES = ["Open", "Guarded", "Firewalled"] as const;

export interface StageInput {
  perimeter: Perimeter | undefined;
  /** Rules of the account that don't carry the guard. */
  openRules: number[];
  /** Keys on the owners' rule, and how many of them have to sign. */
  owners: { count: number; threshold: number; quantumSafe: number };
  /** What the account holds, by token. */
  balances: Record<string, bigint>;
  /** What could leave today, from the guard. */
  atRisk: Cap[];
}
export interface StageCheck { id: string; stage: 1 | 2; ok: boolean; what: string; why: string }
export interface StageReport {
  stage: Stage;
  checks: StageCheck[];
  /** The first thing still missing. */
  next: StageCheck | undefined;
  /** Hundredths of a percent of the balance that a thief with every key could take today. The worst token counts. */
  exposure: number;
  /** A day of this account is shorter than a day. Good for trying things out only. */
  rehearsal: boolean;
}

/** The dangers a second reader should have to see. */
export const WITNESSED = FLAG.large | FLAG.allowance | FLAG.calls | FLAG.control | FLAG.code;

export function exposure(balances: Record<string, bigint>, atRisk: Cap[], guarded: boolean): number {
  const shares = Object.entries(balances).filter(([, held]) => held > 0n).map(([token, held]) => {
    if (!guarded) return 10_000;
    const cap = atRisk.find((c) => c.token === token)?.per_day ?? 0n;
    return Number(((cap < held ? cap : held) * 10_000n) / held);
  });
  return Math.max(0, ...shares);
}

export function stageOf(i: StageInput): StageReport {
  const p = i.perimeter;
  const guarded = p !== undefined && i.openRules.length === 0;
  const risk = exposure(i.balances, i.atRisk, guarded);
  const check = (stage: 1 | 2, id: string, ok: boolean | undefined, what: string, why: string): StageCheck => ({ id, stage, ok: ok === true, what, why });
  const checks = [
    check(1, "everywhere", guarded, "Every key is behind the guard", "One rule without it would be a door around all the others."),
    check(1, "budget", p && p.budgets.length > 0 && risk <= 2_500, "At most a quarter can leave in a day", "This is what a thief with all your keys gets before you notice."),
    check(1, "strangers", p?.known_only, "New payees are announced first", "Thieves always pay somebody you have never paid."),
    check(1, "haven", p?.haven !== undefined, "A haven", "The one address that you can always reach, also when the account is frozen."),
    check(1, "guardian", p && p.guardians.length > 0, "A guardian", "Somebody who can stop everything, and can never spend."),
    check(2, "guardians", p && p.guardians.length > 1, "A second guardian", "One can lose a phone, or be the thief."),
    check(2, "keys", i.owners.threshold > 1 && i.owners.count > 1, "Two keys to spend", "One stolen key is then worth nothing at all."),
    check(2, "quantum", i.owners.quantumSafe > 0 && i.owners.threshold > i.owners.count - i.owners.quantumSafe, "A key that quantum computers can't forge", "No set of the older keys may be enough on its own."),
    check(2, "witness", p?.witness.some((w) => (w.flags & WITNESSED) === WITNESSED), "A second reader for dangerous requests", "A wallet that lies to you can't also lie to another device."),
    check(2, "passport", p?.passport !== undefined, "Fake assets are refused", "Anybody can issue something called USDC."),
    check(2, "breaker", p && p.trip_percent > 0 && p.trip_count > 0, "A circuit breaker", "Many payments in a hurry stop the account by themselves."),
    check(2, "programs", p && p.modules.length > 0, "Only programs that auditors know", "An update is the quietest way to take an account over."),
  ];
  const all = (s: number) => checks.every((c) => c.stage !== s || c.ok);
  return {
    stage: !all(1) ? 0 : !all(2) ? 1 : 2,
    checks,
    next: checks.find((c) => !c.ok),
    exposure: risk,
    rehearsal: p !== undefined && p.day_secs !== 86_400n,
  };
}
