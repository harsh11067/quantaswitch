import { FLAG, type GuardCall, type GuardMandate, type GuardNotice, type Intent, type Perimeter, ROLE, type VaultPolicy, paymentCall, trapTag } from "@quantaswitch/guard";
import { Address, Keypair, StrKey, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { type Alert, type Chain, type Deed, type Guarded, type Shared, Warden, type WardenChain, Watchtower, digestGuarded, digestShared, judgeGuarded, judgeShared } from "../src/index.ts";
import { SqliteStore } from "../src/store.ts";

const who = () => Keypair.random().publicKey();
const contract = (n: number) => StrKey.encodeContract(new Uint8Array(32).fill(n));
const [ACCOUNT, XLM, GUARD, VAULT] = [contract(1), contract(2), contract(3), contract(4)];
const [ME, HUMAN, THIEF, SHOP, HAVEN] = [who(), who(), who(), who(), who()];
const DAY = 86_400n;
const now = { secs: 1_800_000_000n, ledger: 1_000_000 };
const past = { secs: 0n, ledger: 0 };
const later = { secs: now.secs + DAY, ledger: now.ledger + 100 };
const soon = { secs: now.secs + DAY / 4n, ledger: now.ledger + 10 };

const perimeter = (o: Partial<Perimeter> = {}): Perimeter => ({
  budgets: [{ token: XLM, per_day: 100n }], haven: HAVEN, known: [SHOP], callable: [], known_only: true, passport: undefined, verified_only: false, trip_percent: 0, trip_count: 0,
  witness: [], modules: [], guardians: [ME, HUMAN], pay_days: 1, control_days: 2, day_secs: DAY, ...o,
});
type Draft = Partial<Omit<Guarded, "rules">> & { p?: Partial<Perimeter>; frozen?: { secs: bigint; ledger: number } };
const guarded = ({ p, frozen = past, ...o }: Draft = {}): Guarded => ({
  id: ACCOUNT,
  rules: { perimeter: perimeter(p), state: { spent: [], payments: 0, resets: past, frozen_until: frozen, seen: now.secs, next_id: 1n, rules: 1, notices: [] as GuardNotice[], stops: [] } },
  openRules: [], notices: [], agents: [], balances: { [XLM]: 1_000n }, atRisk: { [XLM]: 100n }, liveUntil: 99_000_000, ...o,
});
const pay = (to: string, amount: bigint) => paymentCall(XLM, ACCOUNT, to, amount);
const notice = (call: GuardCall | undefined, flags: number, o: { id?: bigint; ready?: typeof later; backed?: boolean } = {}) => ({ id: 0n, ready: later, backed: false, call, flags, ...o });
const keys = (g: Guarded, secrets?: Uint8Array[]) => judgeGuarded(g, now, ME, XLM, secrets).map((w) => w.key.split(":")[0]);
const cancels = (g: Guarded) => judgeGuarded(g, now, ME, XLM).flatMap((w) => (w.cancel === undefined ? [] : [w.cancel]));

describe("a guarded account", () => {
  it("is left in peace while nothing is wrong", () => expect(judgeGuarded(guarded(), now, ME, XLM)).toEqual([]));

  it("hears about every announcement, in words", () => {
    const [w, ...none] = judgeGuarded(guarded({ notices: [notice(pay(THIEF, 9_000_000_000n), FLAG.newPayee | FLAG.large)] }), now, ME, XLM);
    expect(none).toEqual([]);
    expect(w!.severity).toBe("critical");
    expect(w!.text).toContain(`Send 900 XLM to ${THIEF}`);
    expect(w!.text).toContain("pays somebody for the first time, and is more than may leave at once");
    expect(w!.text).toContain("let a guardian stand behind it before 2027-01-16 02:00 UTC, or this tower calls it off");
  });

  it("calls off a theft that nobody stood behind, but only at the end", () => {
    const theft = (o: Parameters<typeof notice>[2]) => guarded({ notices: [notice(pay(THIEF, 501n), FLAG.newPayee, o)] });
    expect(cancels(theft({ id: 7n }))).toEqual([]);
    expect(cancels(theft({ id: 7n, ready: { ...soon, secs: soon.secs + 1n } }))).toEqual([]);
    expect(cancels(theft({ id: 7n, ready: soon }))).toEqual([7n]);
    expect(cancels(theft({ id: 7n, ready: past }))).toEqual([7n]);
    expect(cancels(theft({ id: 7n, ready: soon, backed: true }))).toEqual([]);
  });

  it("calls off only what would really hurt", () => {
    const due = (c: GuardCall | undefined, flags: number) => cancels(guarded({ notices: [notice(c, flags, { ready: soon })] })).length;
    const allow: GuardCall = { contract: XLM, func: "approve", args: [new Address(ACCOUNT).toScVal(), new Address(THIEF).toScVal(), nativeToScVal(501n, { type: "i128" }), xdr.ScVal.scvU32(9)] };
    const settings: GuardCall = { contract: GUARD, func: "set", args: [] };
    expect(due(pay(THIEF, 500n), FLAG.newPayee)).toBe(0);
    expect(due(pay(SHOP, 900n), FLAG.large)).toBe(0);
    expect(due(allow, FLAG.allowance)).toBe(1);
    expect(due(settings, FLAG.control)).toBe(1);
    expect(due(settings, FLAG.code)).toBe(1);
    // Nobody can say what it is, so nobody can say that it's harmless.
    expect(due(undefined, 0)).toBe(1);
  });

  it("never locks an owner out who has no other guardian", () => {
    const due = [notice(pay(THIEF, 900n), FLAG.newPayee, { ready: soon })];
    expect(cancels(guarded({ notices: due, p: { guardians: [ME] } }))).toEqual([]);
    expect(cancels(guarded({ notices: due, p: { guardians: [HUMAN] } }))).toEqual([]);
    expect(judgeGuarded(guarded({ notices: due, p: { guardians: [ME] } }), now, ME, XLM)[0]!.text).toContain("Cancel number 0");
  });

  it("knows a trap from an agent", () => {
    const secret = new Uint8Array(32).fill(9);
    const hired = (last: bigint, tag: Uint8Array, until = later.secs) => guarded({ agents: [{ rule: 3, is: { threshold: 1, mandate: [{ token: XLM, tag, until } as GuardMandate], used: [{ spent: { amount: 1n, resets: later }, payments: 1, total: 1n, last }] } }] });
    expect(keys(hired(0n, trapTag(ACCOUNT, secret)), [secret])).toEqual([]);
    expect(judgeGuarded(hired(5n, trapTag(ACCOUNT, secret)), now, ME, XLM, [secret])).toMatchObject([{ key: `trap:${ACCOUNT}:3`, trap: { rule: 3, secret } }]);
    expect(keys(hired(5n, trapTag(ACCOUNT, secret)), [])).toEqual(["agent"]);
    expect(keys(hired(5n, new Uint8Array(32)), [secret])).toEqual(["agent"]);
    // Opened already.
    expect(keys(hired(5n, trapTag(ACCOUNT, secret), 0n), [secret])).toEqual([]);
  });

  it("hears about doors around the guard, freezes and the end of the guard", () => {
    expect(keys(guarded({ openRules: [2] }))).toEqual(["door"]);
    expect(keys(guarded({ frozen: later }))).toEqual(["frozen"]);
    expect(keys({ ...guarded(), rules: undefined })).toEqual(["bare"]);
  });
});

const policy = (o: Partial<VaultPolicy> = {}): VaultPolicy => ({
  members: [{ who: HUMAN, roles: ROLE.initiator | ROLE.approver | ROLE.admin }, { who: ME, roles: ROLE.freezer }], tiers: [], payees: [], callable: [], haven: HAVEN, first_hours: 24, separate: true, admin_approvals: 2, admin_hours: 48,
  verify: 0, trip_percent: 0, trip_count: 0, passport: undefined, verified_only: false, will: [], day_secs: DAY, ...o,
});
const will = { heirs: [{ who: SHOP, bps: 10_000 }], silent_days: 100, contest_days: 10, confirms: 2, stages: [{ after_days: 0, bps: 10_000 }], letter: new Uint8Array(32), pulse: [] };
const shared = (o: Partial<Shared> = {}, p: Partial<VaultPolicy> = {}, estate: Shared["state"]["estate"] = []): Shared => ({
  id: VAULT, policy: policy(p), lastSeen: now.secs, open: [], liveUntil: 99_000_000,
  state: { spent: [], payments: 0, resets: past, frozen_until: past, seen: now.secs, next_id: 0n, stops: [], estates: estate.length, estate }, ...o,
});
const asks = (what: Intent["what"], have: number, flags = 0) => ({ id: 5n, intent: { by: HUMAN, what, note: new Uint8Array(32), at: past, approvals: [], readings: [], status: 0, closed: 0n } as Intent, needs: { approvals: 2, have, admins: what.tag !== "Pay", ready: later, flags, reason: 0 } });

describe("a shared vault", () => {
  it("says what is asked, and again when enough have agreed", () => {
    const what: Intent["what"] = { tag: "Pay", values: [{ token: XLM, to: SHOP, amount: 20_000_000n }] };
    const [one, ...none] = judgeShared(shared({ open: [asks(what, 1)] }), now, XLM);
    expect(none).toEqual([]);
    expect(one).toMatchObject({ severity: "warning", text: expect.stringContaining(`Pay 2 XLM to ${SHOP}`) });
    expect(judgeShared(shared({ open: [asks(what, 2)] }), now, XLM).map((w) => w.key)).toEqual([`intent:${VAULT}:5`, `agreed:${VAULT}:5`]);
    expect(judgeShared(shared({ open: [asks(what, 1, FLAG.newPayee)] }), now, XLM)[0]!.severity).toBe("critical");
  });

  it("spells out what a new policy changes", () => {
    const [w] = judgeShared(shared({ open: [asks({ tag: "Policy", values: [policy({ haven: THIEF, members: [{ who: THIEF, roles: 7 }] })] }, 0)] }), now, XLM);
    expect(w!.severity).toBe("critical");
    expect(w!.text).toContain(`${THIEF} joins`);
    expect(w!.text).toContain(`${HUMAN} leaves`);
    expect(w!.text).toContain("needs 2 admins");
  });

  it("asks owners for a sign of life before their heirs can speak", () => {
    const quiet = (days: bigint) => judgeShared(shared({ lastSeen: now.secs - days * DAY }, { will: [will] }), now, XLM).map((w) => `${w.severity} ${w.key.split(":").at(-1)}`);
    expect([74n, 75n, 90n, 100n].map(quiet)).toEqual([[], ["warning quarter"], ["critical tenth"], ["critical over"]]);
    expect(judgeShared(shared({ lastSeen: 1n }), now, XLM)).toEqual([]);
  });

  it("tells a living owner how to end what the heirs began", () => {
    const e = { number: 1, opened: now.secs - DAY, ready: later, confirmed: [SHOP] };
    const say = (seen: bigint, estate = e) => judgeShared(shared({ lastSeen: seen }, { will: [will] }, [estate]), now, XLM).map((w) => w.text);
    expect(say(now.secs - 200n * DAY)[0]).toContain("1 of 2 agree");
    expect(say(now.secs - 200n * DAY, { ...e, ready: past, confirmed: [SHOP, HUMAN] })[0]).toContain("can take their first part now");
    expect(say(now.secs - 200n * DAY, { ...e, ready: past })[0]).toContain("1 of 2 agree");
    // The owner has been back since.
    expect(say(e.opened)).toEqual([]);
  });
});

describe("the week", () => {
  const deed = (kind: string, data: unknown): Deed => ({ kind, data, ledger: now.ledger - 5, raw: "" });
  it("adds up what a patient thief hopes nobody adds up", () => {
    const g = guarded({ agents: [{ rule: 1, is: { threshold: 1, mandate: [{} as GuardMandate], used: [] } }] });
    const text = digestGuarded(g, [deed("guard.spent", [XLM, 30_000_000n, 0n, 0]), deed("guard.spent", [XLM, 15_000_000n, 0n, 0]), deed("guard.spent", [XLM, 10_000_000n, 0n, 1]), deed("guard.frozen", [])], now, XLM)!;
    expect(text).toContain("By your own keys: 2 payments, 4.5 XLM. By your agent 1: 1 payment, 1 XLM. 1 freeze.");
    expect(digestGuarded(guarded(), [], now, XLM)).toContain("No payments.");
  });
  it("covers vaults", () => {
    const text = digestShared(shared(), [deed("vault.done", [{ asset: XLM, min_change: -20_000_000n }]), deed("vault.done", [{ asset: XLM, min_change: -5_000_000n }]), deed("vault.rejected", HUMAN)], now, XLM);
    expect(text).toContain("2 requests carried out: 2.5 XLM left. 1 turned down.");
  });
});

describe("the loop", () => {
  let store: SqliteStore;
  let g: Guarded;
  let v: Shared | undefined;
  let chain: { [K in keyof WardenChain]: WardenChain[K] };
  beforeEach(() => {
    store = new SqliteStore(":memory:");
    [g, v] = [guarded(), shared()];
    chain = { helper: ME, now: async () => now, guarded: vi.fn(async () => g), shared: vi.fn(async () => v), cancel: vi.fn(async () => "TX1"), trap: vi.fn(async () => "TX2"), extendTtl: vi.fn(async () => "TX3") };
  });
  const texts = () => store.pendingAlerts().map((a) => a.text);
  const quick = { retries: 1, retryDelayMs: 0, digest: false, lumens: XLM };

  it("acts once, and says what it did and why", async () => {
    store.addGuarded(ACCOUNT);
    g = guarded({ notices: [notice(pay(THIEF, 900n), FLAG.newPayee, { id: 4n, ready: soon })] });
    const w = new Warden(chain, store, quick);
    await w.reconcile();
    await w.reconcile();
    expect(chain.cancel).toHaveBeenCalledExactlyOnceWith(ACCOUNT, [4n]);
    expect(texts().filter((t) => t.startsWith("Warden: called it off"))).toHaveLength(1);
  });

  it("leaves people alone who haven't asked for it, unless told to watch them", async () => {
    store.addGuarded(ACCOUNT);
    store.addShared(VAULT);
    g = guarded({ openRules: [2], p: { guardians: [HUMAN] } });
    v = shared({}, { members: [{ who: ME, roles: ROLE.approver }] });
    v.state.frozen_until = later;
    const w = new Warden(chain, store, quick);
    await w.reconcile();
    await w.reconcile();
    expect(texts()).toEqual([]);
    expect(chain.guarded).toHaveBeenCalledTimes(1);
    await new Warden(chain, store, { ...quick, listed: [ACCOUNT] }).reconcile();
    expect(texts()).toHaveLength(1);
    await new Warden(chain, store, { ...quick, everyone: true }).reconcile();
    expect(texts()).toHaveLength(2);
  });

  it("still tells an owner whose guard, and with it the list of guardians, is gone", async () => {
    store.addGuarded(ACCOUNT);
    const w = new Warden(chain, store, quick);
    await w.reconcile();
    g = { ...guarded(), rules: undefined };
    await w.reconcile();
    expect(texts()[0]).toContain("The guard is off");
  });

  it("ignores a vault with other code, and goes on after one that can't be read", async () => {
    store.addShared(VAULT);
    store.addGuarded(ACCOUNT);
    chain.guarded = async () => Promise.reject(new Error("no answer"));
    vi.spyOn(console, "error").mockImplementation(() => {});
    v!.state.frozen_until = later;
    await new Warden(chain, store, quick).reconcile();
    expect(texts()).toHaveLength(1);
    v = undefined;
    const other = new SqliteStore(":memory:");
    other.addShared(VAULT);
    await new Warden(chain, other, { ...quick, everyone: true }).reconcile();
    expect(other.pendingAlerts()).toEqual([]);
  });

  it("writes one digest a week, and keeps accounts from being archived", async () => {
    store.addGuarded(ACCOUNT);
    g = guarded({ liveUntil: now.ledger + 10 });
    const w = new Warden(chain, store, { ...quick, digest: true });
    const digests = () => store.pendingAlerts().filter((a: Alert) => a.severity === "info").length;
    await w.reconcile();
    await w.reconcile();
    expect(digests()).toBe(0);
    chain.now = async () => ({ ...now, secs: now.secs + 7n * DAY });
    await w.reconcile();
    await w.reconcile();
    expect(digests()).toBe(1);
    expect(chain.extendTtl).toHaveBeenCalledWith(ACCOUNT);
  });

  it("finds accounts in the tower's stream, and remembers what they said", async () => {
    const data = xdr.ScVal.scvVec([xdr.ScVal.scvU32(1), xdr.ScVal.scvBool(true)]).toXdr("base64");
    const stream = { health: async () => ({ oldestLedger: 1, latestLedger: 9 }), accounts: async () => [], tripped: async () => new Set(), lifetimes: async () => ({}), events: async () => ({ events: [{ kind: "guard.guarded", account: ACCOUNT, tx: "A", ledger: 5, data }, { kind: "vault.policy", account: VAULT, tx: "B", ledger: 6, data }], cursor: "x", scannedTo: 9 }) } as unknown as Chain;
    await new Watchtower(stream, store, []).tick();
    expect([store.guarded(), store.shared()]).toEqual([[ACCOUNT], [VAULT]]);
    expect(store.history(ACCOUNT, 5)).toMatchObject([{ kind: "guard.guarded", data: [1, true], ledger: 5 }]);
    expect(store.history(ACCOUNT, 6)).toEqual([]);
  });
});
