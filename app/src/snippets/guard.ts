import { FLAG, createGuarded, ozWitness } from "@quantaswitch/guard";
import { PqKey, QuantaSwitch, fromHex, ozEd25519, ozMlDsa } from "@quantaswitch/sdk";
import { Keypair, Networks } from "@stellar/stellar-sdk";
import d from "../../../deployments.json" with { type: "json" };

const XLM = 10_000_000n;
const [payer, landlord, haven, guardian, auditor, stranger] = Array.from({ length: 6 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair, Keypair, Keypair];
const qs = QuantaSwitch.withFeeAccount("https://soroban-testnet.stellar.org", Networks.TESTNET, payer);
await Promise.all([payer, landlord].map((k) => qs.server.fundAddress(k.publicKey())));

// The owner's two keys, and a second device whose only job is to read.
const owner = [ozEd25519(d.oz_ed25519_verifier, Keypair.random()), ozMlDsa(d.mldsa_verifier, PqKey.random())];
const reader = PqKey.random();

// An ordinary OpenZeppelin account. The guard is a policy on its first rule.
const { account } = await createGuarded(qs, fromHex(d.v4.wasm.oz_wallet), d.v4.guard, [...owner, ozWitness(d.v4.witness, reader, 0)], {
  threshold: 2,
  mandate: [],
  perimeter: [{
    budgets: [{ token: d.native_token, per_day: 100n * XLM }],
    known: [landlord.publicKey()],
    known_only: true,
    callable: [],
    haven: haven.publicKey(),
    guardians: [guardian.publicKey()],
    passport: d.v4.passport,
    verified_only: false,
    witness: [{ verifier: d.v4.witness, key: reader.ref.pk_hash, flags: FLAG.all }],
    modules: [{ registry: d.v4.modules, auditors: [auditor.publicKey()], min: 1 }],
    trip_percent: 100,
    trip_count: 10,
    pay_days: 1,
    control_days: 2,
    day_secs: 86_400n,
  }],
});
await qs.transfer(d.native_token, payer.publicKey(), account.id, 500n * XLM, payer);

// Somebody known is paid at once. A stranger isn't, whoever holds the keys.
await account.pay(d.native_token, landlord.publicKey(), 20n * XLM, { keys: owner });
await account.pay(d.native_token, stranger.publicKey(), 20n * XLM, { keys: owner }).then(
  () => { throw new Error("the guard let it through"); },
  (e: { code?: string }) => console.log(`${account.id} refused the stranger: ${e.code}`),
);
