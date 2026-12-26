/** Client for `outcome`: sign for how it ends, not only for how it starts. */
import { type QuantaSwitch, type TxResult } from "@quantaswitch/sdk";
import { Address, type xdr } from "@stellar/stellar-sdk";
import type { GuardCall, GuardedAccount, Keys } from "./guard.ts";
import { guardSpecs } from "./specs.ts";
import type { Bound } from "./vault.ts";

const spec = guardSpecs.outcome;
export const outcomeArgs = (who: string, calls: GuardCall[], bounds: Bound[], deadline: bigint): xdr.ScVal[] => spec.funcArgsToScVals("run", { who, calls, bounds, deadline });

/** Makes the calls, or none of them if a balance would end up below its bound. */
export async function runWithOutcome(account: GuardedAccount, outcome: string, calls: GuardCall[], bounds: Bound[], by: Keys, seconds = 300): Promise<TxResult> {
  const deadline = BigInt(Math.floor(Date.now() / 1000) + seconds);
  return account.call(outcome, "run", outcomeArgs(account.id, calls, bounds, deadline), by);
}
export const balanceOf = async (qs: QuantaSwitch, token: string, who: string): Promise<bigint> => {
  const v = await qs.read(token, "balance", [Address.fromString(who).toScVal()], new Map());
  if (v.type !== "scvI128") throw new Error("not a token");
  return (BigInt(v.i128.hi) << 64n) | BigInt(v.i128.lo);
};
