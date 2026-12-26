import { execFile } from "node:child_process";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/client";
import { InMemoryTransport } from "@modelcontextprotocol/server";
import { Keypair } from "@stellar/stellar-sdk";
import { expect, test } from "vitest";
import { serve } from "../src/server.ts";
import { type AgentWallet, type Paid, amountOf, show } from "../src/wallet.ts";

test("amounts are read exactly, or not at all", () => {
  for (const [text, n] of [["2", 20_000_000n], ["2.5", 25_000_000n], ["0.0000001", 1n], [" 7 ", 70_000_000n]] as const) {
    expect(amountOf(text)).toBe(n);
    expect(amountOf(show(n))).toBe(n);
  }
  for (const text of ["", "0", "-1", "1e3", "1,000", "0x10", "2.", ".5", "0.00000001", "NaN", "all of it", "1000000000000000"]) expect(() => amountOf(text), text).toThrow("isn't an amount");
});

const main = fileURLToPath(new URL("../src/main.ts", import.meta.url));
const start = (env: Record<string, string>, ...args: string[]) =>
  new Promise<{ code: unknown; stdout: string; stderr: string }>((done) => execFile(process.execPath, [main, ...args], { env: { PATH: process.env.PATH, ...env }, timeout: 25_000 }, (e, stdout, stderr) => done({ code: e?.code, stdout, stderr })));

test("it doesn't start with settings that can't be right, and never repeats a key", { timeout: 30_000 }, async () => {
  const account = "CCT3LHNWQCOWBREFZY6YVQSQJXC6DL5Z4WWQOG2VN6T5UZ77RDHRWCLD";
  const key = Keypair.random().secret();
  const cases = [
    [{}, [], "QS_ACCOUNT"],
    [{ QS_ACCOUNT: account }, [], "QS_AGENT_KEY is missing"],
    [{ QS_ACCOUNT: account, QS_AGENT_KEY: key.slice(0, -1) }, [], "QS_AGENT_KEY isn't"],
    [{ QS_ACCOUNT: account, QS_AGENT_KEY: key, QS_RULE: "one" }, [], "QS_RULE"],
    [{ QS_ACCOUNT: account }, ["trip", "abc"], "64 hexadecimal"],
    [{ QS_ACCOUNT: account }, ["drain"], 'no command "drain"'],
  ] as [Record<string, string>, string[], string][];
  await Promise.all(cases.map(async ([env, args, says]) => {
    const r = await start(env, ...args);
    expect(r.code, says).toBe(1);
    expect(r.stdout).toBe("");
    expect(r.stderr).toContain(says);
    expect(r.stderr).not.toContain(key.slice(0, -1));
  }));
});

test("a client sees two tools, and a refusal as a refusal", async () => {
  const asked: string[][] = [];
  const answers: (Paid | Error)[] = [{ paid: false, code: "MandatePayee", because: "This agent may not pay them." }, { paid: true, amount: "2", to: "G", transaction: "ab", left_today: "4" }, new Error("no network")];
  const pay = async (...a: [string, string]) => {
    asked.push(a);
    const next = answers.shift()!;
    if (next instanceof Error) throw next;
    return next;
  };
  const server = serve({ pay } as unknown as AgentWallet);
  const client = new Client({ name: "test", version: "1" });
  const [a, b] = InMemoryTransport.createLinkedPair();
  await Promise.all([server.connect(a), client.connect(b)]);
  expect((await client.listTools()).tools.map((t) => t.name)).toEqual(["mandate", "pay"]);
  const go = () => client.callTool({ name: "pay", arguments: { to: "G", amount: "2" } });
  const said = async () => { const r = await go(); return [r.isError, (r.content as { text: string }[])[0]!.text] as const; };
  const no = await said();
  expect(no[0]).toBe(true);
  expect(no[1]).toContain("may not pay them");
  const yes = await said();
  expect(yes[0]).toBeFalsy();
  expect(JSON.parse(yes[1])).toMatchObject({ paid: true, transaction: "ab" });
  expect((await said())[1]).toContain("no network");
  expect(asked).toEqual([["G", "2"], ["G", "2"], ["G", "2"]]);
  await client.close();
});
