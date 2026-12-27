/** Client for `asset-passport`: is this really the asset it says it is? */
import { type ErrorNames, type ForeignSigner, type QuantaSwitch, type Signer, type TxResult } from "@quantaswitch/sdk";
import { type Asset, type Keypair, xdr } from "@stellar/stellar-sdk";
import { foldTicker } from "./ticker.ts";
import { PASSPORT_ERRORS, ask, guardSpecs, maybe } from "./specs.ts";

export const CLASS = ["other", "verified", "unknown", "lookalike", "flagged"] as const;
export type AssetClass = (typeof CLASS)[number];
export interface PassportVote { by: string; opinion: 0 | 1; domain: string; evidence: Uint8Array; at: bigint }
export interface PassportRecord { code: string; verified_once: boolean; votes: PassportVote[] }

const spec = guardSpecs.passport;

export class Passport {
  readonly qs: QuantaSwitch;
  readonly id: string;
  readonly names: ErrorNames = (code, at) => (at === undefined || at === this.id ? PASSPORT_ERRORS.get(code) : undefined);
  constructor(qs: QuantaSwitch, id: string) {
    this.qs = qs;
    this.id = id;
  }
  async look(token: string): Promise<AssetClass> {
    return CLASS[await ask<number>(this.qs, spec, this.id, "look", { token }, this.names)]!;
  }
  /** Is this name, or one that looks like it, that of a verified asset? Works for assets that no contract has met yet. */
  async taken(code: string): Promise<boolean> {
    const key = new Uint8Array(12);
    key.set(new TextEncoder().encode(foldTicker(code)).slice(0, 12));
    const at = xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Ticker"), xdr.ScVal.scvBytes(key)]);
    return (await this.qs.server.getContractData(this.id, at).catch((e: { code?: number }) => {
      if (e.code === 404) return undefined;
      throw e;
    })) !== undefined;
  }
  record = async (token: string) => maybe(await ask<PassportRecord | null>(this.qs, spec, this.id, "record", { token }, this.names));
  async attesters(): Promise<{ who: string[]; min: number }> {
    const [who, min] = await ask<[string[], number]>(this.qs, spec, this.id, "attesters", {}, this.names);
    return { who, min };
  }
  /** `domain` is whose asset it is. Attesters who name different ones don't agree. `evidence` is the hash of what was looked at, such as the issuer's stellar.toml. */
  attest(by: { who: string; signer?: Signer | ForeignSigner | Keypair }, asset: Asset, domain: string, vouch: boolean, evidence: Uint8Array): Promise<TxResult> {
    const args = spec.funcArgsToScVals("attest", { by: by.who, asset: asset.toXDRObject().toXdr(), domain, opinion: vouch ? 0 : 1, evidence });
    return this.qs.invoke(this.id, "attest", args, { signers: by.signer && { [by.who]: by.signer } }, this.names);
  }
}
export const CLASS_WORDS: Record<AssetClass, string> = {
  other: "Not known to be an asset.",
  verified: "Attesters vouch for it.",
  unknown: "Nobody vouches for it.",
  lookalike: "Its name looks like a verified asset, and it isn't that one.",
  flagged: "Attesters warn of it.",
};
