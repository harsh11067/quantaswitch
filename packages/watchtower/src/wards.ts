import { type Announced, type Deed, type Guarded, type Shared, type WardenChain } from "./index.ts";
import { type GuardCall, GuardedAccount, Vault, balanceOf, callHash } from "@quantaswitch/guard";
import { type QuantaSwitch, executableOf, toHex } from "@quantaswitch/sdk";
import { Address, Contract, type Keypair, scValToNative, xdr } from "@stellar/stellar-sdk";

/** The call in a `guard.announced` event, exactly as it was said. */
function said(raw: string): { id: bigint; call: GuardCall } | undefined {
  const v = xdr.ScVal.fromXdr(raw, "base64");
  const [id, call] = v.type === "scvVec" ? (v.vec ?? []) : [];
  if (!id || call?.type !== "scvMap") return undefined;
  const field = (name: string) => call.map?.find((e) => e.key.type === "scvSymbol" && scValToNative(e.key) === name)?.val;
  const [args, contract, func] = [field("args"), field("contract"), field("func")];
  if (args?.type !== "scvVec" || !contract || !func) return undefined;
  return { id: scValToNative(id) as bigint, call: { args: args.vec ?? [], contract: scValToNative(contract) as string, func: scValToNative(func) as string } };
}

/** Reads guarded accounts and shared vaults over RPC, and acts as `helper` where the owner allows it. */
export class RpcWards implements WardenChain {
  readonly #qs: QuantaSwitch;
  readonly #key: Keypair;
  readonly #o: { guard: string; vaultWasm: string; tokens: string[] };
  readonly #extend: (account: string) => Promise<string>;
  /** A vault's code never changes, so one look is enough. */
  readonly #ours = new Map<string, boolean>();
  constructor(qs: QuantaSwitch, key: Keypair, o: { guard: string; vaultWasm: string; tokens: string[] }, extend: (account: string) => Promise<string>) {
    this.#qs = qs;
    this.#key = key;
    this.#o = o;
    this.#extend = extend;
  }
  get helper(): string {
    return this.#key.publicKey();
  }
  async now() {
    const l = await this.#qs.server.getLatestLedger();
    return { secs: BigInt(l.closeTime), ledger: l.sequence };
  }
  #account = (id: string) => new GuardedAccount(this.#qs, id, this.#o.guard);
  async #liveUntil(id: string): Promise<number> {
    const { entries } = await this.#qs.server.getLedgerEntries(new Contract(id).getFootprint());
    return entries[0]?.liveUntilLedgerSeq ?? 0;
  }

  async guarded(id: string, history: Deed[]): Promise<Guarded> {
    const a = this.#account(id);
    const [perimeter, state, liveUntil] = await Promise.all([a.perimeter(), a.state(), this.#liveUntil(id)]);
    if (!perimeter || !state) return { id, openRules: [], notices: [], agents: [], balances: {}, atRisk: {}, liveUntil };
    const calls = history.filter((e) => e.kind === "guard.announced").flatMap((e) => said(e.raw) ?? []);
    const hired = [...new Set(history.filter((e) => e.kind === "guard.guarded" && (e.data as [number, boolean])[1]).map((e) => (e.data as [number, boolean])[0]))];
    const notices = state.notices.map(async (n): Promise<Announced> => {
      // Only what hashes to what the guard keeps is what was announced.
      const call = calls.find((c) => c.id === n.id && toHex(callHash(c.call)) === toHex(n.call))?.call;
      return { id: n.id, ready: n.ready, backed: n.backed, call, flags: call ? (await a.preview(call)).flags : 0 };
    });
    const tokens = [...new Set([...this.#o.tokens, ...perimeter.budgets.map((b) => b.token), ...calls.filter((c) => c.call.func === "transfer").map((c) => c.call.contract)])];
    const [waiting, rules, openRules, risk, balances] = await Promise.all([
      Promise.all(notices),
      Promise.all(hired.map(async (rule) => ({ rule, is: await a.rule(rule) }))),
      a.openRules(),
      a.atRisk(),
      // Something announced may not be a token at all.
      Promise.all(tokens.map(async (t) => [t, await balanceOf(this.#qs, t, id).catch(() => 0n)] as const)),
    ]);
    return {
      id,
      rules: { perimeter, state },
      openRules,
      notices: waiting,
      agents: rules.flatMap(({ rule, is }) => (is ? [{ rule, is }] : [])),
      balances: Object.fromEntries(balances),
      atRisk: Object.fromEntries(risk.map((c) => [c.token, c.per_day])),
      liveUntil,
    };
  }

  async shared(id: string): Promise<Shared | undefined> {
    if (!this.#ours.has(id)) this.#ours.set(id, (await executableOf(this.#qs.server, id)) === this.#o.vaultWasm);
    if (!this.#ours.get(id)) return undefined;
    const v = new Vault(this.#qs, id);
    const [policy, state, lastSeen, intents, liveUntil] = await Promise.all([v.policy(), v.state(), v.lastSeen(), v.intents(), this.#liveUntil(id)]);
    const open = await Promise.all(intents.filter((i) => i.status === 0).map(async (i) => ({ id: i.id, intent: i, needs: await v.needs(i.id) })));
    return { id, policy, state, lastSeen, open, liveUntil };
  }

  async cancel(account: string, ids: bigint[]) {
    return (await this.#account(account).asGuardian("cancel", this.helper, { ids }, this.#key)).hash;
  }
  async trap(account: string, rule: number, secret: Uint8Array) {
    return (await this.#account(account).tripWire(rule, secret)).hash;
  }
  extendTtl(account: string) {
    return this.#extend(account);
  }
}

/** The entries that decide what a guarded account allows, to compare two servers. */
export const guardKeys = (guard: string, account: string): xdr.LedgerKey[] =>
  ["Perimeter", "State"].map((name) =>
    xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({ contract: Address.fromString(guard).toScAddress(), key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(name), Address.fromString(account).toScVal()]), durability: xdr.ContractDataDurability.persistent })),
  );
