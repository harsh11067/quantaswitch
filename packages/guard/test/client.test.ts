import { sha256 } from "@noble/hashes/sha2.js";
import { PqKey, toHex } from "@quantaswitch/sdk";
import { Address, Asset, Keypair, Networks, StrKey, nativeToScVal, scValToNative } from "@stellar/stellar-sdk";
import { describe, expect, it } from "vitest";
import {
  FLAG, type Perimeter, type StageInput, type VaultPolicy, type VaultState, callHash, callScVal, describeCall, describeWhat, exposure, foldTicker, guardSpecs,
  installScVal, looksLike, ozWitness, ozWitnessMessage, paymentCall, policyChanges, stageOf, standards, vaultArgs,
} from "../src/index.ts";

const contract = (n: number) => StrKey.encodeContract(new Uint8Array(32).fill(n));
const [ACCOUNT, TOKEN, GUARD, HAVEN, BOB, DAPP] = [1, 2, 3, 4, 5, 6].map(contract) as [string, string, string, string, string, string];
const names: Record<string, string> = { [TOKEN]: "USDC", [BOB]: "Bob", [HAVEN]: "the haven", [DAPP]: "a market" };
const words = { name: (a: string) => names[a] ?? a, money: (t: string, n: bigint) => `${n} ${names[t] ?? t}` };

const perimeter: Perimeter = {
  budgets: [{ token: TOKEN, per_day: 100n }], haven: HAVEN, known: [], callable: [], known_only: true, passport: DAPP, verified_only: false, trip_percent: 80, trip_count: 5,
  witness: [{ verifier: DAPP, key: new Uint8Array(32), flags: FLAG.all }], modules: [{ registry: DAPP, auditors: [BOB], min: 1 }], guardians: [BOB, HAVEN], pay_days: 1, control_days: 3, day_secs: 86_400n,
};
const best: StageInput = { perimeter, openRules: [], owners: { count: 2, threshold: 2, quantumSafe: 1 }, balances: { [TOKEN]: 1_000n }, atRisk: [{ token: TOKEN, per_day: 100n }] };

describe("the guard's client", () => {
  it("hashes a call as the contract does: over a map with sorted keys", () => {
    const call = paymentCall(TOKEN, ACCOUNT, BOB, 5n);
    const type = guardSpecs.guard.getFunc("preview").inputs[1]!.type;
    // The contract's own interface builds the same value, field by field.
    expect(toHex(callScVal(call).toXdr())).toBe(toHex(guardSpecs.guard.nativeToScVal(call, type).toXdr()));
    expect(callHash(call)).toEqual(sha256(callScVal(call).toXdr()));
  });

  it("passes a perimeter through the contract's interface and back", () => {
    const type = guardSpecs.guard.getFunc("install").inputs[0]!.type;
    const back = guardSpecs.guard.scValToNative<{ perimeter: Perimeter[] }>(installScVal({ threshold: 2, perimeter: [perimeter], mandate: [] }), type);
    expect(back.perimeter[0]).toEqual({ ...perimeter, witness: [expect.objectContaining({ flags: FLAG.all })] });
  });

  it("signs as a witness for exactly these dangers", () => {
    const key = PqKey.random();
    const digest = new Uint8Array(32).fill(7);
    const sig = ozWitness(DAPP, key, FLAG.large).sign(digest);
    expect([...sig.slice(0, 4)]).toEqual([0, 0, 0, 2]);
    expect(sig.length).toBe(4 + 1952 + 3309);
    expect(ozWitnessMessage(digest, 2)).not.toEqual(ozWitnessMessage(digest, 3));
  });

  it("says what a call does, and hides nothing it doesn't know", () => {
    expect(describeCall(paymentCall(TOKEN, ACCOUNT, BOB, 5n), words, ACCOUNT)).toBe("Send 5 USDC to Bob");
    const args = [Address.fromString(ACCOUNT).toScVal(), Address.fromString(BOB).toScVal(), nativeToScVal(9n, { type: "i128" }), nativeToScVal(77, { type: "u32" })];
    expect(describeCall({ contract: TOKEN, func: "approve", args }, words, ACCOUNT)).toBe("Let Bob take 9 USDC whenever they want, until ledger 77");
    expect(describeCall({ contract: DAPP, func: "swap", args: [nativeToScVal(new Uint8Array(3))] }, words, ACCOUNT)).toBe("Call swap(3 bytes) on a market");
    expect(describeCall({ contract: ACCOUNT, func: "remove_signer", args: [] }, words, ACCOUNT)).toMatch(/^Change this account/);
    // Somebody else's money is no payment by this account.
    expect(describeCall(paymentCall(TOKEN, BOB, HAVEN, 5n), words, ACCOUNT)).toMatch(/^Call transfer/);
  });

  it("knows tickers that look alike", () => {
    for (const t of ["usdc", "U5DC", "USDc"]) expect(looksLike(t, "USDC")).toBe(true);
    expect(looksLike("USDC", "USDT")).toBe(false);
    expect(foldTicker("PAYPAL1")).toBe("PAYPAII");
    expect(Asset.native().contractId(Networks.TESTNET)).toMatch(/^C/);
  });
});

describe("the security stage", () => {
  it("gives the best stage only if every check holds", () => {
    expect(stageOf(best)).toMatchObject({ stage: 2, next: undefined, exposure: 1_000, rehearsal: false });
    for (const [change, id] of [
      [{ openRules: [2] }, "everywhere"],
      [{ perimeter: { ...perimeter, budgets: [] } }, "budget"],
      [{ balances: { [TOKEN]: 300n } }, "budget"],
      [{ perimeter: { ...perimeter, known_only: false } }, "strangers"],
      [{ perimeter: { ...perimeter, haven: undefined } }, "haven"],
      [{ perimeter: { ...perimeter, guardians: [] } }, "guardian"],
    ] as [Partial<StageInput>, string][]) expect(stageOf({ ...best, ...change })).toMatchObject({ stage: 0, next: { id } });
    for (const [change, id] of [
      [{ perimeter: { ...perimeter, guardians: [BOB] } }, "guardians"],
      [{ owners: { count: 2, threshold: 1, quantumSafe: 2 } }, "keys"],
      [{ owners: { count: 2, threshold: 2, quantumSafe: 0 } }, "quantum"],
      [{ owners: { count: 3, threshold: 2, quantumSafe: 1 } }, "quantum"],
      [{ perimeter: { ...perimeter, witness: [{ ...perimeter.witness[0]!, flags: FLAG.large }] } }, "witness"],
      [{ perimeter: { ...perimeter, passport: undefined } }, "passport"],
      [{ perimeter: { ...perimeter, trip_count: 0 } }, "breaker"],
      [{ perimeter: { ...perimeter, modules: [] } }, "programs"],
    ] as [Partial<StageInput>, string][]) expect(stageOf({ ...best, ...change })).toMatchObject({ stage: 1, next: { id } });
  });

  it("counts everything as exposed without the guard, and says so on a fast clock", () => {
    expect(stageOf({ ...best, perimeter: undefined, atRisk: [] })).toMatchObject({ stage: 0, exposure: 10_000 });
    expect(exposure({ [TOKEN]: 0n, [DAPP]: 50n }, [{ token: DAPP, per_day: 80n }], true)).toBe(10_000);
    expect(exposure({}, [], false)).toBe(0);
    expect(stageOf({ ...best, perimeter: { ...perimeter, day_secs: 60n } }).rehearsal).toBe(true);
  });
});

const G = (n: number) => Keypair.fromRawEd25519Seed(new Uint8Array(32).fill(n)).publicKey();
const policy: VaultPolicy = {
  members: [{ who: G(1), roles: 1 }, { who: G(2), roles: 2 | 4 }, { who: G(3), roles: 2 | 4 }, { who: G(4), roles: 4 }, { who: G(5), roles: 8 }, { who: G(6), roles: 16 }],
  tiers: [{ token: TOKEN, levels: [{ upto: 100n, approvals: 1, hours: 0 }, { upto: 1_000n, approvals: 2, hours: 24 }] }],
  payees: [], callable: [], haven: HAVEN, first_hours: 24, separate: true, admin_approvals: 2, admin_hours: 72, verify: FLAG.large, trip_percent: 80, trip_count: 10, passport: undefined, verified_only: false, will: [], day_secs: 86_400n,
};
const when = { secs: 0n, ledger: 0 };
const state: VaultState = { spent: [], payments: 0, resets: when, frozen_until: when, seen: 0n, next_id: 0n, stops: [], estates: 0, estate: [] };

describe("the vault's client", () => {
  it("ticks only what the chain proves", () => {
    const by = (p: VaultPolicy, s = state) => Object.fromEntries(standards(p, s).map((x) => [x.id, x.ok]));
    expect(by(policy)).toMatchObject({ multisig: true, timelock: true, emergency: true, breaker: true, tested: false, limits: true, verify: true, audit: undefined, monitoring: undefined });
    expect(by(policy, { ...state, stops: [{ by: G(6), at: 1n }] }).tested).toBe(true);
    expect(by({ ...policy, separate: false }).multisig).toBe(false);
    expect(by({ ...policy, admin_hours: 23 }).timelock).toBe(false);
    expect(by({ ...policy, day_secs: 60n })).toMatchObject({ timelock: false, limits: false });
    expect(by({ ...policy, haven: undefined }).emergency).toBe(false);
    expect(by({ ...policy, verify: 0 }).verify).toBe(false);
  });

  it("passes a policy with a will through the contract's interface", () => {
    const will = { heirs: [{ who: BOB, bps: 10_000 }], silent_days: 180, contest_days: 14, confirms: 1, stages: [{ after_days: 0, bps: 10_000 }], letter: new Uint8Array(32), pulse: [{ guard: GUARD, account: ACCOUNT }] };
    const [arg] = vaultArgs({ ...policy, will: [will] });
    expect(scValToNative(arg!)).toMatchObject({ separate: true, will: [{ silent_days: 180, heirs: [{ who: BOB }] }] });
  });

  it("shows what a new policy changes", () => {
    expect(policyChanges(policy, policy, words)).toEqual([]);
    const next = { ...policy, members: [...policy.members.slice(1), { who: BOB, roles: 1 }], admin_hours: 1, haven: BOB };
    expect(policyChanges(policy, next, words)).toEqual(["Bob joins", `${G(1)} leaves`, `The haven: ${HAVEN} → ${BOB}`, "Hours before a change of the policy: 72 → 1"]);
  });

  it("describes an intent as it comes back from the chain", () => {
    expect(describeWhat({ tag: "Pay", values: [{ token: TOKEN, to: BOB, amount: 3n }] }, words)).toBe("Pay 3 USDC to Bob");
    const plan = { calls: [{ contract: DAPP, func: "swap", args: [ACCOUNT, 5n], grants: [] }], bounds: [{ asset: TOKEN, min_change: -5n }, { asset: BOB, min_change: 4n }] };
    expect(describeWhat({ tag: "Run", values: [plan] }, words)).toBe(`Call swap(${ACCOUNT}, 5) on a market. Only if at most 5 USDC leaves and at least 4 Bob arrives`);
  });
});
