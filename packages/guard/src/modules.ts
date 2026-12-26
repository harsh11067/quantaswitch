/** Client for `module-registry`: who has looked at this program? */
import { type ErrorNames, type ForeignSigner, type QuantaSwitch, type Signer, type TxResult, executableOf, fromHex } from "@quantaswitch/sdk";
import { Address, type Keypair, xdr } from "@stellar/stellar-sdk";
import { MODULE_ERRORS, ask, guardSpecs, maybe } from "./specs.ts";

export interface Attestation { report: string; report_hash: Uint8Array; at: bigint; until: bigint }
const spec = guardSpecs.modules;

export class ModuleRegistry {
  readonly qs: QuantaSwitch;
  readonly id: string;
  readonly names: ErrorNames = (code, at) => (at === undefined || at === this.id ? MODULE_ERRORS.get(code) : undefined);
  constructor(qs: QuantaSwitch, id: string) {
    this.qs = qs;
    this.id = id;
  }
  attestation = async (wasm: Uint8Array, by: string) => maybe(await ask<Attestation | null>(this.qs, spec, this.id, "attestation", { wasm, by }, this.names));
  vouched = (module: string, auditors: string[]) => ask<number>(this.qs, spec, this.id, "vouched", { module, auditors }, this.names);
  attest(by: { who: string; signer?: Signer | ForeignSigner | Keypair }, wasm: Uint8Array, a: Omit<Attestation, "at">): Promise<TxResult> {
    return this.qs.invoke(this.id, "attest", spec.funcArgsToScVals("attest", { by: by.who, wasm, ...a }), { signers: by.signer && { [by.who]: by.signer } }, this.names);
  }
  /** Where the registry keeps an auditor's word about a deployed program. */
  async keyOf(module: string, by: string): Promise<xdr.LedgerKey> {
    const wasm = await executableOf(this.qs.server, module);
    if (wasm === undefined || wasm === "asset") throw new Error(`${module} has no program of its own`);
    return xdr.LedgerKey.contractData(
      new xdr.LedgerKeyContractData({
        contract: Address.fromString(this.id).toScAddress(),
        key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Of"), xdr.ScVal.scvBytes(fromHex(wasm)), Address.fromString(by).toScVal()]),
        durability: xdr.ContractDataDurability.persistent,
      }),
    );
  }
}
