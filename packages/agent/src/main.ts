/**
 * Gives an AI agent a wallet with a purpose, over MCP.
 *
 *   QS_ACCOUNT     the guarded account, C…
 *   QS_AGENT_KEY   the agent's own key, S…. Never an owner's: that is refused
 *   QS_RULE        the number of the agent's rule on the account, 1 by default
 *   QS_FEE_KEY     who pays the network's fees, S…. Without it, a new testnet
 *                  account that Friendbot fills
 *
 * `main.ts trip <secret>` pulls the tripwire. It needs no agent key.
 */
import { serveStdio } from "@modelcontextprotocol/server/stdio";
import { QuantaSwitch, fromHex } from "@quantaswitch/sdk";
import { Keypair, Networks, StrKey } from "@stellar/stellar-sdk";
import { readFileSync } from "node:fs";
import { serve } from "./server.ts";
import { AgentWallet } from "./wallet.ts";

const d = JSON.parse(readFileSync(new URL("../../../deployments.json", import.meta.url), "utf8")) as { native_token: string; oz_ed25519_verifier: string; v4: { guard: string } };
const RPC = "https://soroban-testnet.stellar.org";

function stop(why: string): never {
  // stdout belongs to the protocol.
  console.error(why);
  process.exit(1);
}
function secret(name: string): Keypair | undefined {
  const s = process.env[name]?.trim();
  if (!s) return undefined;
  if (!StrKey.isValidEd25519SecretSeed(s)) stop(`${name} isn't a Stellar secret key. It starts with S.`);
  return Keypair.fromSecret(s);
}

const account = process.env.QS_ACCOUNT?.trim() ?? "";
if (!StrKey.isValidContract(account)) stop("QS_ACCOUNT has to name the guarded account, C….");
const rule = Number(process.env.QS_RULE ?? 1);
if (!Number.isInteger(rule) || rule < 0) stop("QS_RULE has to be the number of the agent's rule.");

const [command, word = ""] = process.argv.slice(2);
if (command && command !== "trip") stop(`There is no command "${command.slice(0, 20)}".`);
if (command && !/^[0-9a-f]{64}$/i.test(word)) stop("The tripwire's secret has 64 hexadecimal digits.");
const key = secret("QS_AGENT_KEY") ?? (command ? Keypair.random() : stop("QS_AGENT_KEY is missing."));

let payer = secret("QS_FEE_KEY");
if (!payer) {
  payer = Keypair.random();
  const res = await fetch(`https://friendbot.stellar.org/?addr=${payer.publicKey()}`, { signal: AbortSignal.timeout(30_000) }).catch(() => undefined);
  if (!res?.ok) stop("Friendbot didn't answer. Set QS_FEE_KEY to a testnet account with some XLM.");
}
const wallet = new AgentWallet(QuantaSwitch.withFeeAccount(RPC, Networks.TESTNET, payer), { account, guard: d.v4.guard, rule, key, verifier: d.oz_ed25519_verifier }, d.native_token);

if (command) {
  console.log(`The agent is out and the account is frozen: ${await wallet.trip(fromHex(word))}`);
} else {
  // An owner's key or a wrong rule should show now, not at the first payment.
  await wallet.mandate().catch((e: unknown) => stop(e instanceof Error ? e.message : String(e)));
  serveStdio(() => serve(wallet), { onerror: (e) => console.error(e.message) });
  console.error("Ready. The account decides what this agent may do.");
}
