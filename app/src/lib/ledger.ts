/** Things that several throwaway accounts on testnet have in common. */
import { sendAndWait } from "@quantaswitch/sdk";
import type { ChainMoment } from "@quantaswitch/guard";
import { type Keypair, Operation, TransactionBuilder } from "@stellar/stellar-sdk";
import { PASSPHRASE } from "./config.ts";
import { server } from "./net.ts";

/** What every new person starts with, in XLM. Stellar wants one to exist at all. */
export const START = 20;

/** Several people in one transaction, paid by one. */
export async function people(payer: Keypair, who: Keypair[]): Promise<void> {
  const b = new TransactionBuilder(await server.getAccount(payer.publicKey()), { fee: "10000", networkPassphrase: PASSPHRASE });
  for (const k of who) b.addOperation(Operation.createAccount({ destination: k.publicKey(), startingBalance: `${START}` }));
  const tx = b.setTimeout(60).build();
  tx.sign(payer);
  if ((await sendAndWait(server, tx)).status !== "SUCCESS") throw new Error("Testnet didn't create the accounts. Try again in a minute.");
}

/** What time it is on the ledger, and how to turn a moment there into one here. */
export class ChainClock {
  #secs = 0n;
  #ledger = 0;
  #at = 0;
  async read(): Promise<void> {
    const l = await server.getLatestLedger();
    this.#secs = BigInt(l.closeTime);
    this.#ledger = l.sequence;
    this.#at = Date.now();
  }
  /**
   * When a contract will notice, in this browser's time. Contracts wait for a
   * time and for a number of ledgers, about five seconds each, and they only
   * see the time once the next ledger has closed.
   */
  when = (m: ChainMoment): number => this.#at + (Math.max(Number(m.secs - this.#secs), (m.ledger - this.#ledger) * 5) + (this.passed(m) ? 0 : 5)) * 1_000;
  passed = (m: ChainMoment): boolean => this.#secs >= m.secs && this.#ledger >= m.ledger;
  async until(m: ChainMoment): Promise<void> {
    for (;;) {
      await this.read();
      if (this.passed(m)) return;
      await new Promise((r) => setTimeout(r, 1_500));
    }
  }
}
