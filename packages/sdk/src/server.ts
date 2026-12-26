import { rpc } from "@stellar/stellar-sdk";

/** The node's own words for "not now": it never looked at the request. */
const busy = (e: unknown): boolean => {
  const { code, message } = (e ?? {}) as { code?: unknown; message?: unknown };
  return code === -32004 || code === 429 || /queue full|too many requests|status code 429/i.test(String(message));
};

/**
 * Public nodes are shared, and turn requests away when they are full. Asking a
 * question again is harmless, so this waits a moment and does. It never repeats
 * a transaction: only the caller knows whether that is safe.
 */
export class PatientServer extends rpc.Server {
  async #patiently<T>(ask: () => Promise<T>): Promise<T> {
    for (let attempt = 1; ; attempt++) {
      try {
        return await ask();
      } catch (e) {
        if (attempt === 6 || !busy(e)) throw e;
        await new Promise((r) => setTimeout(r, 400 * 2 ** (attempt - 1) * (0.7 + Math.random() * 0.6)));
      }
    }
  }
  override simulateTransaction: rpc.Server["simulateTransaction"] = (...a) => this.#patiently(() => super.simulateTransaction(...a));
  override getLedgerEntries: rpc.Server["getLedgerEntries"] = (...a) => this.#patiently(() => super.getLedgerEntries(...a));
  override getLatestLedger: rpc.Server["getLatestLedger"] = (...a) => this.#patiently(() => super.getLatestLedger(...a));
}
