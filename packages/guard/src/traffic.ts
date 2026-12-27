/**
 * Generated requests for the comparison with the Rust kernel. The generator is
 * so simple that `contracts/tests/tests/suite/kernel.rs` can repeat it exactly.
 */
import { type Act, type Answer, type Input, type Step, announce, decide, share, step, stepsOk } from "./model.ts";

export const BLOCKS = 40;
export const PER_BLOCK = 10_000;

export class Dice {
  private x: number;
  constructor(seed: number) {
    this.x = seed >>> 0;
  }
  roll(n: number) {
    let x = this.x;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.x = x >>> 0;
    return this.x % n;
  }
  pick<T>(list: readonly T[]) {
    return list[this.roll(list.length)]!;
  }
  yes() {
    return this.roll(2) === 1;
  }
}

const NOW = { secs: 1_800_000_000n, ledger: 5_000_000 };
const AMOUNTS = [-1n, 0n, 1n, 9n, 10n, 11n, 50n, 99n, 100n, 101n, 1n << 100n, (1n << 127n) - 1n] as const;
const SPENT = [0n, 1n, 50n, 90n, 99n, 100n, 150n] as const;

export function request(d: Dice): Input {
  const moment = () => ({ secs: NOW.secs + BigInt(d.roll(5)) * 50n - 100n, ledger: NOW.ledger + d.roll(5) * 5 - 10 });
  const acts: (() => Act)[] = [
    () => ({ is: "pay", amount: d.pick(AMOUNTS), payee: d.pick(["haven", "known", "new"] as const) }),
    () => ({ is: "allow", amount: d.pick(AMOUNTS), ledgers: d.pick([0, 1, 120_960, 120_961]) }),
    () => ({ is: "call", listed: d.yes(), stranger: d.yes(), asset: d.pick(["fine", "unknown", "fake"] as const) }),
    () => ({ is: "settings", stricter: d.yes(), code: d.yes(), attested: d.yes() }),
    () => ({ is: "protect" }),
    () => ({ is: "opaque" }),
  ];
  // Payments are the interesting ones.
  const kind = d.pick([0, 0, 0, 0, 1, 2, 2, 3, 4, 5]);
  const it = acts[kind]!();
  return {
    now: NOW,
    act: it,
    rules: { knownOnly: d.yes(), verifiedOnly: d.yes(), tripPercent: d.pick([0, 50, 80, 100]), tripCount: d.pick([0, 3]), witness: d.pick([0, 1, 18, 127]), day: d.pick([10n, 25n, 86_400n]) },
    owners: d.roll(4),
    needed: d.pick([0, 1, 1, 1, 2]),
    witness: d.pick([undefined, 0, 1, 3, 127]),
    window: d.roll(5) === 0 ? undefined : { limit: d.pick([1n, 100n, 100n, 1n << 126n]), spent: d.pick(SPENT), resets: moment() },
    others: d.pick([0, 0, 1, 3_334, 7_300, 9_500, 20_000]),
    breaker: { payments: d.roll(4), resets: moment(), until: d.roll(3) === 0 ? moment() : { secs: 0n, ledger: 0 } },
    announced: d.roll(3) === 0,
  };
}

const m = (x: { secs: bigint; ledger: number }) => `${x.secs}:${x.ledger}`;

export function line(a: Answer): string {
  if (a.is === "no") return `no ${a.reason}`;
  if (a.is === "wait") return `wait ${a.reason} ${a.notice}`;
  const w = a.window ? `${a.window.limit}/${a.window.spent}@${m(a.window.resets)}` : "-";
  const b = a.breaker;
  return `yes ${a.flags} ${w} ${b.payments}@${m(b.resets)}~${m(b.until)} ${+a.usesNotice}${+a.learns}${+a.trips}`;
}

function several(d: Dice): string {
  const steps: Step[] = Array.from({ length: d.roll(4) }, () => ({ upto: BigInt(d.roll(5)) * 50n, approvals: d.roll(3), hours: d.roll(3) }));
  const s = step(steps, d.pick(SPENT), d.pick([1n, 50n, 99n]));
  const parts = share(d.pick([0n, 1n, 9_999n, 10_001n, 1n << 100n]), d.pick([1, 3_333, 9_999, 10_000]), d.pick([0n, 5_000n]), d.yes());
  return `${+stepsOk(steps)} ${s ? `${s.upto},${s.approvals},${s.hours}` : "-"} ${parts}`;
}

/** One line per request, as both sides hash it. */
export function* lines(block: number): Generator<string> {
  const d = new Dice(0x9e3779b9 + block);
  for (let n = 0; n < PER_BLOCK; n++) {
    const i = request(d);
    yield `${line(decide(i))} | ${line(announce(i))} | ${several(d)}\n`;
  }
}
