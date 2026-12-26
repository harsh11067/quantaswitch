import { FLAG, ROLE, Vault, describeWhat } from "@quantaswitch/guard";
import { QuantaSwitch, fromHex } from "@quantaswitch/sdk";
import { Keypair, Networks } from "@stellar/stellar-sdk";
import d from "../../../deployments.json" with { type: "json" };

const XLM = 10_000_000n;
const [payer, anna, ben, cleo, vera, fred, haven, shop] = Array.from({ length: 8 }, () => Keypair.random()) as [Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair, Keypair];
const qs = QuantaSwitch.withFeeAccount("https://soroban-testnet.stellar.org", Networks.TESTNET, payer);
// A member with a G address signs with an account that exists on the network.
await Promise.all([payer, anna, ben, cleo, vera, fred, shop].map((k) => qs.server.fundAddress(k.publicKey())));

const { vault } = await Vault.create(qs, fromHex(d.v4.wasm.vault), {
  members: [
    { who: anna.publicKey(), roles: ROLE.initiator | ROLE.approver },
    { who: ben.publicKey(), roles: ROLE.approver | ROLE.admin },
    { who: cleo.publicKey(), roles: ROLE.approver | ROLE.admin | ROLE.initiator },
    { who: vera.publicKey(), roles: ROLE.verifier },
    { who: fred.publicKey(), roles: ROLE.freezer },
  ],
  // Up to 100 XLM a day with one approval. More takes the admins and two days.
  tiers: [{ token: d.native_token, levels: [{ upto: 100n * XLM, approvals: 1, hours: 0 }] }],
  payees: [shop.publicKey()],
  haven: haven.publicKey(),
  first_hours: 24,
  separate: true,
  admin_approvals: 1,
  admin_hours: 48,
  verify: FLAG.newPayee | FLAG.large | FLAG.calls | FLAG.control,
  callable: [],
  passport: undefined,
  verified_only: false,
  trip_percent: 0,
  trip_count: 20,
  will: [],
  day_secs: 86_400n,
});
await qs.transfer(d.native_token, payer.publicKey(), vault.id, 500n * XLM, payer);

const as = (k: Keypair) => ({ who: k.publicKey(), signer: k });
const { id } = await vault.propose(as(anna), { tag: "Pay", values: [{ token: d.native_token, to: shop.publicKey(), amount: 40n * XLM }] });
const [open] = await vault.intents(1);
console.log(describeWhat(open!.what, { name: (a) => a, money: (_, n) => `${n / XLM} XLM` }), await vault.needs(id));

// Anna can't approve what she started. Ben can, and then anybody may carry it out.
await vault.approve(as(ben), id);
await vault.run(id);
console.log(vault.id);
