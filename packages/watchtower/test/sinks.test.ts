import { StrKey } from "@stellar/stellar-sdk";
import { afterEach, expect, it, vi } from "vitest";
import { telegram, telegramHtml } from "../src/sinks.ts";

const vault = StrKey.encodeContract(new Uint8Array(32).fill(7));
const who = StrKey.encodeEd25519PublicKey(new Uint8Array(32).fill(9));
afterEach(() => vi.unstubAllGlobals());

it("shortens an address and links to all of it", () => {
  const html = telegramHtml({ severity: "critical", text: `${vault} has announced: Send 900 XLM to ${who}.` });
  expect(html).toMatch(/^🔴 <a href/);
  expect(html).toContain(`testnet/contract/${vault}">${vault.slice(0, 6)}…${vault.slice(-6)}</a> has announced`);
  expect(html).toContain(`testnet/account/${who}">`);
});

it("lets nobody write markup into an alert", () => {
  expect(telegramHtml({ severity: "info", text: 'A <a href="https://evil.example">tap here</a> & win' })).toBe('🟢 A &lt;a href="https://evil.example"&gt;tap here&lt;/a&gt; &amp; win');
});

it("says when Telegram refuses", async () => {
  const answer = vi.fn(async () => Response.json({ ok: true }));
  vi.stubGlobal("fetch", answer);
  await telegram("bot", "chat")({ key: "k", severity: "warning", text: "x" });
  answer.mockResolvedValueOnce(new Response("", { status: 403 }));
  await expect(telegram("bot", "chat")({ key: "k", severity: "warning", text: "x" })).rejects.toThrow("Telegram answered 403");
});
