/** How open is an account? Works for every address on testnet and needs no key. */
import { type Scored, score } from "@quantaswitch/guard";
import { decodeAddress } from "@quantaswitch/radar/scan";
import { d } from "./config.ts";
import { radar, reader } from "./net.ts";

export type Openness =
  | ({ kind: "guarded" } & Scored)
  /** An ordinary account: its keys are all there is. */
  | { kind: "classic"; keys: number; needed: number; xlm: string }
  | { kind: "other" };

/** The smallest number of keys whose weights reach the threshold for payments. */
export function fewestKeys(weights: number[], threshold: number): number {
  let sum = 0;
  const sorted = [...weights].sort((a, b) => b - a);
  // A threshold of zero still takes one valid signature.
  for (const [i, w] of sorted.entries()) if ((sum += w) >= Math.max(1, threshold)) return i + 1;
  return Infinity;
}

export async function openness(address: string): Promise<Openness> {
  const a = decodeAddress(address.trim());
  if ("account" in a) {
    const it = await radar.horizon.account(a.account);
    if (!it) throw new Error("There is no such account on testnet.");
    const weights = it.signers.map((s) => s.weight).filter((w) => w > 0);
    return { kind: "classic", keys: weights.length, needed: fewestKeys(weights, it.thresholds.med_threshold), xlm: it.balances.find((b) => b.asset_type === "native")?.balance ?? "0" };
  }
  try {
    const s = await score(reader, address.trim(), { guard: d.v4.guard, quantumSafe: [d.mldsa_verifier], tokens: [d.native_token, d.v4.assets.USDC] });
    return { kind: "guarded", ...s };
  } catch (e) {
    if ((e as { name?: string }).name !== "QuantaError") throw e;
    return { kind: "other" };
  }
}
