import { Asset, Keypair } from "@stellar/stellar-sdk";
import { expect, test } from "vitest";
import { assetOf } from "../src/firewall.ts";

test("an asset is a code and its issuer, and nothing that only looks like it", () => {
  const g = Keypair.random().publicKey();
  expect(assetOf("xlm").isNative()).toBe(true);
  expect(assetOf(`USDC:${g}`).equals(new Asset("USDC", g))).toBe(true);
  // An asset called XLM is not XLM.
  expect(assetOf(`XLM:${g}`).isNative()).toBe(false);
  for (const bad of ["USDC", `:${g}`, `USDC:${g}:x`, `US DC:${g}`, `USDC:${g.slice(0, -1)}A`, "USDC:circle.com"]) expect(() => assetOf(bad), bad).toThrow("CODE:G");
});
