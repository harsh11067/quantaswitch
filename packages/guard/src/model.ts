/**
 * The policy kernel a second time, following `docs/v4/KERNEL.md`. The contract
 * decides. This one lets a wallet say beforehand what the contract will say, and
 * holds the Rust implementation to the same page.
 */

export const FLAG = { newPayee: 1, large: 2, allowance: 4, calls: 8, control: 16, code: 32, asset: 64, all: 127 } as const;
export const MAX_ALLOWANCE_LEDGERS = 120_960;

/** Numbers as in the contracts, so an error code can be explained by name. */
export const REASON = {
  signers: 1, frozen: 2, amount: 3, newPayee: 4, noBudget: 5, overBudget: 6, allowance: 7, allowanceTooLong: 8, unknownContract: 9,
  unknownAsset: 10, fakeAsset: 11, settings: 12, unattested: 13, opaque: 14, witnessMissing: 15, witnessBlind: 16,
} as const;
export type Reason = (typeof REASON)[keyof typeof REASON];

export interface Moment { secs: bigint; ledger: number }
export type Clock = Moment;
export interface Window { limit: bigint; spent: bigint; resets: Moment }
export interface Breaker { payments: number; resets: Moment; until: Moment }
export interface Rules { knownOnly: boolean; verifiedOnly: boolean; tripPercent: number; tripCount: number; witness: number; day: bigint }

export type Act =
  | { is: "pay"; amount: bigint; payee: "haven" | "known" | "new" }
  | { is: "allow"; amount: bigint; ledgers: number }
  | { is: "call"; listed: boolean; stranger: boolean; asset: "fine" | "unknown" | "fake" }
  | { is: "settings"; stricter: boolean; code: boolean; attested: boolean }
  | { is: "protect" }
  | { is: "opaque" };

export interface Input {
  now: Clock;
  rules: Rules;
  owners: number;
  needed: number;
  /** The dangers the witness has signed for. */
  witness: number | undefined;
  act: Act;
  window: Window | undefined;
  /** What is used of the day's other budgets, added up, in hundredths of a percent. */
  others: number;
  breaker: Breaker;
  announced: boolean;
}

export type Answer =
  | { is: "yes"; flags: number; window: Window | undefined; breaker: Breaker; usesNotice: boolean; learns: boolean; trips: boolean }
  | { is: "wait"; reason: Reason; notice: "payment" | "control" }
  | { is: "no"; reason: Reason };

export const reached = (m: Moment, now: Clock) => now.secs >= m.secs && now.ledger >= m.ledger;
export const after = (now: Clock, secs: bigint): Moment => ({ secs: now.secs + secs, ledger: Math.min(now.ledger + Number((secs + 9n) / 10n), 0xffffffff) });
export const current = (w: Window, now: Clock, day: bigint): Window => (reached(w.resets, now) ? { limit: w.limit, spent: 0n, resets: after(now, day) } : w);
export const left = (w: Window) => (w.limit > w.spent ? w.limit - w.spent : 0n);
export const frozen = (b: Breaker, now: Clock) => !reached(b.until, now);

const FULL = 10_000;
const lower = (a: number, b: number) => Math.max(0, Math.min(FULL, a - b));

/** Hundredths of a percent of a budget, rounded up. */
export function used(spent: bigint, limit: bigint): number {
  if (spent <= 0n) return 0;
  if (spent >= limit || spent * 10_000n >= 1n << 127n) return FULL;
  return Number((spent * 10_000n + limit - 1n) / limit);
}
/** How far one token may go today, and where everything stops. */
export const line = (limit: bigint, percent: number, others: number) => ({
  most: percent ? (limit * BigInt(lower(100 * percent, others))) / 10_000n : limit,
  trips: percent ? (limit * BigInt(lower(90 * percent, others))) / 10_000n : undefined,
});

function fits(i: Input, amount: bigint): boolean {
  if (i.window === undefined) return false;
  const w = current(i.window, i.now, i.rules.day);
  return amount <= left(w) && w.spent + amount <= line(w.limit, i.rules.tripPercent, i.others).most;
}

export function dangers(i: Input): number {
  const a = i.act;
  switch (a.is) {
    case "protect":
      return 0;
    case "opaque":
      return FLAG.all;
    case "allow":
      return a.amount === 0n ? 0 : FLAG.allowance;
    case "settings":
      return FLAG.control + (a.code ? FLAG.code : 0);
    case "call":
      return (a.stranger ? FLAG.newPayee : 0) + (a.listed ? 0 : FLAG.calls) + (a.asset === "fine" ? 0 : FLAG.asset);
    case "pay":
      if (a.payee === "haven" || a.amount === 0n) return 0;
      return (a.payee === "new" ? FLAG.newPayee : 0) + (a.amount >= 0n && fits(i, a.amount) ? 0 : FLAG.large);
  }
}

const no = (reason: Reason): Answer => ({ is: "no", reason });
const wait = (reason: Reason, notice: "payment" | "control" = "payment"): Answer => ({ is: "wait", reason, notice });

/** Yes, with what follows from it. `charged` is the window after a payment. */
function yes(i: Input, how: { paid?: true; charged?: Window; usesNotice?: true; learns?: boolean } = {}): Answer {
  const { tripPercent, tripCount, day } = i.rules;
  let breaker = i.breaker;
  let trips = false;
  if (how.paid && (tripPercent > 0 || tripCount > 0)) {
    if (reached(breaker.resets, i.now)) breaker = { ...breaker, payments: 0, resets: after(i.now, day) };
    breaker = { ...breaker, payments: breaker.payments + 1 };
    const w = how.charged;
    const stop = w && line(w.limit, tripPercent, i.others).trips;
    trips = (stop !== undefined && w!.spent >= stop) || (tripCount > 0 && breaker.payments >= tripCount);
    if (trips) breaker = { ...breaker, payments: 0, until: after(i.now, day) };
  }
  return { is: "yes", flags: dangers(i), window: how.charged, breaker, usesNotice: how.usesNotice ?? false, learns: how.learns ?? false, trips };
}

function act(i: Input): Answer {
  const { act: a, announced } = i;
  const ice = frozen(i.breaker, i.now);
  if (a.is === "protect") return yes(i);
  if (a.is === "opaque") return no(REASON.opaque);
  if (a.is === "settings") {
    if (!a.attested) return no(REASON.unattested);
    if (a.stricter) return yes(i);
    return announced ? yes(i, { usesNotice: true }) : wait(REASON.settings, "control");
  }
  if (a.is === "call") {
    if (ice) return no(REASON.frozen);
    if (a.asset === "fake") return no(REASON.fakeAsset);
    if (announced) return yes(i, { usesNotice: true, learns: a.stranger || !a.listed });
    if (a.asset === "unknown" && i.rules.verifiedOnly) return wait(REASON.unknownAsset);
    if (a.stranger) return wait(REASON.newPayee);
    return a.listed ? yes(i) : wait(REASON.unknownContract);
  }
  if (a.amount < 0n) return no(REASON.amount);
  if (a.is === "allow") {
    if (a.amount === 0n) return yes(i);
    if (ice) return no(REASON.frozen);
    if (a.ledgers > MAX_ALLOWANCE_LEDGERS) return no(REASON.allowanceTooLong);
    return announced ? yes(i, { usesNotice: true }) : wait(REASON.allowance);
  }
  if (a.payee === "haven") return yes(i);
  if (ice) return no(REASON.frozen);
  if (a.amount === 0n) return yes(i);
  if (announced) return yes(i, { paid: true, usesNotice: true, learns: a.payee === "new" });
  if (a.payee === "new" && i.rules.knownOnly) return wait(REASON.newPayee);
  if (i.window === undefined) return wait(REASON.noBudget);
  if (!fits(i, a.amount)) return wait(REASON.overBudget);
  const w = current(i.window, i.now, i.rules.day);
  return yes(i, { paid: true, charged: { ...w, spent: w.spent + a.amount } });
}

function witnessSays(i: Input): Reason | undefined {
  const found = dangers(i);
  if ((found & i.rules.witness) === 0) return undefined;
  if (i.witness === undefined) return REASON.witnessMissing;
  return (found & i.witness) === found ? undefined : REASON.witnessBlind;
}

const enough = (i: Input) => i.needed > 0 && i.owners >= i.needed;

export function decide(i: Input): Answer {
  if (!enough(i)) return no(REASON.signers);
  const answer = act(i);
  const objection = answer.is === "yes" ? witnessSays(i) : undefined;
  return objection ? no(objection) : answer;
}

export function announce(i: Input): Answer {
  if (!enough(i)) return no(REASON.signers);
  const settings = i.act.is === "settings";
  if (frozen(i.breaker, i.now) && !settings) return no(REASON.frozen);
  let answer = act({ ...i, announced: false });
  if (answer.is === "yes") answer = wait(REASON.settings, settings ? "control" : "payment");
  const objection = answer.is === "wait" ? witnessSays(i) : undefined;
  return objection ? no(objection) : answer;
}

export interface Step { upto: bigint; approvals: number; hours: number }

/** The step for a payment on a day on which `spent` has left already. */
export const step = (steps: Step[], spent: bigint, amount: bigint) => steps.find((s) => spent + amount <= s.upto);

export const stepsOk = (steps: Step[]) =>
  steps.length > 0 &&
  steps.every((s, n) => {
    const before = steps[n - 1] ?? { upto: 0n, approvals: 1, hours: 0 };
    return s.upto > before.upto && s.approvals >= before.approvals && s.hours >= before.hours;
  });

export const share = (total: bigint, bps: number, given: bigint, last: boolean) => {
  if (last) return total > given ? total - given : 0n;
  return (total * BigInt(bps)) / 10_000n;
};
