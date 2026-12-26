/**
 * What an agent holds: a key that is good for one purpose. The guard on the
 * account decides about every payment. Nothing in this file is a safeguard, and
 * an agent that goes around it with the same key gets the same answers.
 */
import { GuardedAccount, type GuardMandate, REFUSALS, balanceOf } from "@quantaswitch/guard";
import { type QuantaSwitch, ozEd25519, toHex } from "@quantaswitch/sdk";
import { type Keypair, StrKey } from "@stellar/stellar-sdk";

const UNIT = 10_000_000n;
export const show = (n: bigint): string => {
  const rest = `${n % UNIT}`.padStart(7, "0").replace(/0+$/, "");
  return `${n / UNIT}${rest && `.${rest}`}`;
};
/** "2.5" as the chain counts it. Nothing else is taken for a number. */
export function amountOf(text: string): bigint {
  const m = /^(\d{1,12})(?:\.(\d{1,7}))?$/.exec(text.trim());
  const n = m ? BigInt(m[1]!) * UNIT + BigInt((m[2] ?? "").padEnd(7, "0")) : 0n;
  if (n <= 0n) throw new Error(`"${text.slice(0, 40)}" isn't an amount. Write it like 2 or 2.5.`);
  return n;
}

export interface Mandate {
  account: string;
  currency: string;
  per_payment: string;
  per_day: string;
  left_today: string;
  /** Everything this agent has ever spent. */
  spent: string;
  may_pay: string[];
  ends: string;
  purpose_sha256: string;
  account_balance: string;
  /** Why nothing can be paid at the moment. */
  stopped?: string;
}
export type Paid = { paid: true; amount: string; to: string; transaction: string; left_today: string } | { paid: false; code: string; because: string };

export interface AgentKey { account: string; guard: string; rule: number; key: Keypair; verifier: string }

export class AgentWallet {
  readonly #account: GuardedAccount;
  readonly #k: AgentKey;
  readonly #native: string;
  /** One payment at a time, or two could count the same coin of the budget. */
  #last: Promise<unknown> = Promise.resolve();

  constructor(qs: QuantaSwitch, k: AgentKey, native: string) {
    this.#account = new GuardedAccount(qs, k.account, k.guard);
    this.#k = k;
    this.#native = native;
  }

  async #terms(): Promise<{ mandate: GuardMandate; used?: { amount: bigint; total: bigint } }> {
    const rule = await this.#account.rule(this.#k.rule);
    if (!rule) throw new Error(`The account has no rule ${this.#k.rule} with the guard on it.`);
    const [mandate] = rule.mandate;
    if (!mandate) throw new Error("This key is an owner's key, not an agent's. Never give such a key to an agent.");
    const now = BigInt((await this.#account.qs.server.getLatestLedger()).closeTime);
    const [used] = rule.used;
    return { mandate, used: used && { amount: used.spent.resets.secs > now ? used.spent.amount : 0n, total: used.total } };
  }

  async mandate(): Promise<Mandate> {
    const { qs, id } = this.#account;
    const [{ mandate: m, used }, state, ledger] = await Promise.all([this.#terms(), this.#account.state(), qs.server.getLatestLedger()]);
    const now = BigInt(ledger.closeTime);
    const [balance, symbol] = await Promise.all([balanceOf(qs, m.token, id), m.token === this.#native ? "XLM" : this.#symbol(m.token)]);
    const left = m.per_day - (used?.amount ?? 0n);
    const frozen = state && state.frozen_until.secs > now;
    return {
      account: id, currency: symbol, per_payment: show(m.per_call), per_day: show(m.per_day), left_today: show(left > 0n ? left : 0n), spent: show(used?.total ?? 0n),
      may_pay: m.payees, ends: m.until > 0n ? new Date(Number(m.until) * 1_000).toISOString() : "ended", purpose_sha256: toHex(m.purpose), account_balance: show(balance),
      ...(m.until <= now ? { stopped: REFUSALS.MandateEnded } : frozen ? { stopped: REFUSALS.Frozen } : {}),
    };
  }
  /** The issuer chose this text, and a language model is going to read it. */
  async #symbol(token: string): Promise<string> {
    const v = await this.#account.qs.read(token, "symbol", [], new Map()).catch(() => undefined);
    const s = v?.type === "scvString" ? v.str.toString() : "";
    return /^[A-Za-z0-9]{1,12}$/.test(s) ? s : "tokens";
  }

  pay(to: string, amount: string): Promise<Paid> {
    const next = this.#last.then(() => this.#pay(to.trim(), amountOf(amount)));
    this.#last = next.catch(() => undefined);
    return next;
  }
  async #pay(to: string, amount: bigint): Promise<Paid> {
    if (!StrKey.isValidEd25519PublicKey(to) && !StrKey.isValidContract(to)) throw new Error("That isn't a Stellar address. It has 56 characters and starts with G or C.");
    const { mandate } = await this.#terms();
    try {
      const tx = await this.#account.pay(mandate.token, to, amount, { rule: this.#k.rule, keys: [ozEd25519(this.#k.verifier, this.#k.key)] });
      return { paid: true, amount: show(amount), to, transaction: tx.hash, left_today: (await this.mandate()).left_today };
    } catch (e) {
      const { code } = e as { code?: string };
      const because = code && REFUSALS[code];
      if (!because) throw e;
      return { paid: false, code, because };
    }
  }

  /** Anybody can do this. It ends the agent for good and freezes the account. */
  trip = async (secret: Uint8Array): Promise<string> => (await this.#account.tripWire(this.#k.rule, secret)).hash;
}
