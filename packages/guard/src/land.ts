/** Putting a refusal on chain, so that anybody can look it up later. */
import { type AuthorizedCall, type QuantaSwitch, buildTx, landRefusal } from "@quantaswitch/sdk";
import { Account, type Keypair, SorobanDataBuilder, rpc, type xdr } from "@stellar/stellar-sdk";

export interface Footprint { reads: xdr.LedgerKey[]; writes: xdr.LedgerKey[] }
/**
 * Everything that checking a signature reads and writes, learned from a call
 * that works. Recording a call doesn't run that check, so without this a
 * refused transaction would fail for a boring reason.
 */
export async function footprintOf(qs: QuantaSwitch, works: AuthorizedCall): Promise<Footprint> {
  const sim = await qs.server.simulateTransaction(buildTx(new Account(qs.submitter.address, "0"), qs.passphrase, works), undefined, "enforce");
  if (rpc.Api.isSimulationError(sim)) throw new Error(`the sample call is refused itself: ${sim.error}`);
  const data = new SorobanDataBuilder(sim.transactionData.build().toXdr("base64"));
  const nonce = (k: xdr.LedgerKey) => k.type === "contractData" && k.contractData.key.type === "scvLedgerKeyNonce";
  return { reads: data.getReadOnly(), writes: data.getReadWrite().filter((k) => !nonce(k)) };
}

/** Sends a call that must fail with `error`. Throws without sending if it wouldn't. */
export function landGuardRefusal(qs: QuantaSwitch, payer: Keypair, call: AuthorizedCall, error: string, seen: Footprint, extra: { touches?: string[]; reads?: xdr.LedgerKey[] } = {}) {
  return landRefusal(qs.server, qs.passphrase, payer, call, { expect: error, writes: seen.writes, keys: [...seen.reads, ...(extra.reads ?? [])], touches: extra.touches });
}
