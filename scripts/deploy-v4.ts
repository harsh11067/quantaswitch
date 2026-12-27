/**
 * Uploads the guard, the vault and what they rely on, creates the ones that
 * everyone shares, and gives the passport its first verified asset. Adds a `v4`
 * section to deployments.json and leaves everything older alone. With
 * `--passport` it replaces only the passport. Accounts name theirs, so those
 * that exist keep the old one until their owners choose another.
 *
 * The passport's three attesters are ours. Each one looks at different evidence,
 * two have to agree, and what they saw is in docs/v4/evidence. Their keys stay
 * in .attesters.json on this computer: without them nobody can renew a vote.
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { Asset, Keypair, Operation, scValToNative, xdr } from "@stellar/stellar-sdk";
import { type TxResult, createContract, fromHex, toHex } from "../packages/sdk/src/index.ts";
import { type Evidence, Passport, evidenceHash, evidenceText, gather, guardSpecs } from "../packages/guard/src/index.ts";
import { PASSPHRASE, WASM_V4, type WasmV4, explorer, freshClient, loadDeployments, saveDeployments, server } from "./lib.ts";

const HORIZON = process.env.HORIZON_URL ?? "https://horizon-testnet.stellar.org";
const KEYS = new URL("../.attesters.json", import.meta.url);
const EVIDENCE = new URL("../docs/v4/evidence/", import.meta.url);
/** Circle's USDC on testnet, and two domains that name its issuer. */
const USDC = new Asset("USDC", "GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5");
const SOURCES = ["testanchor.stellar.org", "https://developers.circle.com/stablecoins/usdc-contract-addresses"];

const only = process.argv.includes("--passport") ? loadDeployments().v4 : undefined;
const { qs, payer } = await freshClient();
const report = (what: string, r: TxResult) => {
  console.log(`${what.padEnd(28)} ${explorer(r.hash)}`);
  return r;
};
const wasm = {} as Record<WasmV4, Uint8Array>;
for (const [name, path] of Object.entries(WASM_V4) as [WasmV4, string][]) {
  const code = readFileSync(new URL(`../${path}`, import.meta.url));
  const known = only?.wasm[name];
  if (known && name !== "passport") {
    if (known !== createHash("sha256").update(code).digest("hex")) throw new Error(`${name} has changed too. Deploy everything`);
    wasm[name] = fromHex(known);
    continue;
  }
  const { body } = Operation.uploadContractWasm({ wasm: code });
  if (body.type !== "invokeHostFunction") throw new Error("unreachable");
  const r = report(`upload ${name}`, await qs.submitter.submit({ func: body.invokeHostFunctionOp.hostFunction, auth: [] }));
  wasm[name] = new Uint8Array(scValToNative(r.value!));
  if (toHex(wasm[name]) !== createHash("sha256").update(code).digest("hex")) throw new Error(`${name}: the network stored other code`);
}

const saved = existsSync(KEYS) ? (JSON.parse(readFileSync(KEYS, "utf8")) as string[]) : undefined;
const attesters = saved ? saved.map((s) => Keypair.fromSecret(s)) : Array.from({ length: 3 }, () => Keypair.random());
if (!saved) writeFileSync(KEYS, JSON.stringify(attesters.map((k) => k.secret())), { mode: 0o600 });
await Promise.all(attesters.map(async (k) => (await server.getAccount(k.publicKey()).catch(() => undefined)) ?? server.fundAddress(k.publicKey())));

const make = async (name: WasmV4, args: Parameters<typeof createContract>[2] = []) => scValToNative(report(`create ${name}`, await createContract(qs, wasm[name], args)).value!) as string;
const guard = only?.guard ?? (await make("guard"));
const witness = only?.witness ?? (await make("witness"));
const modules = only?.modules ?? (await make("modules"));
const outcome = only?.outcome ?? (await make("outcome"));
const passport = await make("passport", guardSpecs.passport.funcArgsToScVals("__constructor", { attesters: attesters.map((k) => k.publicKey()), min: 2, notice_secs: 7n * 86_400n }));

mkdirSync(EVIDENCE, { recursive: true });
const p = new Passport(qs, passport);
for (const [i, where] of SOURCES.entries()) {
  const e: Evidence = await gather(USDC, where, { horizon: HORIZON, passphrase: PASSPHRASE });
  if (!e.named) throw new Error(`${where} doesn't name this asset`);
  writeFileSync(new URL(`usdc-testnet-${i + 1}.json`, EVIDENCE), evidenceText(e));
  report(`vouched, on ${e.domain}`, await p.attest({ who: attesters[i]!.publicKey(), signer: attesters[i] }, USDC, "circle.com", true, evidenceHash(e)));
}
const usdc = USDC.contractId(PASSPHRASE);
// The asset's contract has to exist before anybody can hold it in a contract account.
if ((await server.getContractData(usdc, xdr.ScVal.scvLedgerKeyContractInstance()).catch(() => undefined)) === undefined) throw new Error("USDC has no contract on testnet yet");
const seen = await p.look(usdc);
if (seen !== "verified") throw new Error(`the passport calls USDC ${seen}`);

saveDeployments({
  ...loadDeployments(),
  v4: { deployed_at: new Date().toISOString(), guard, passport, modules, witness, outcome, assets: { USDC: usdc }, wasm: Object.fromEntries(Object.entries(wasm).map(([k, v]) => [k, toHex(v)])) as Record<WasmV4, string> },
});
console.log(`\nAdded v4 to deployments.json. Fees paid by ${payer.publicKey()}.`);
