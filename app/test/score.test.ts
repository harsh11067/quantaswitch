import { expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
const { foldTicker, tokenOf } = await import("../src/lib/assets.ts");
const { fewestKeys } = await import("../src/lib/score.ts");

test("how many keys does a thief need?", () => {
  expect(fewestKeys([1], 0)).toBe(1);
  expect(fewestKeys([1, 1, 1], 2)).toBe(2);
  // One heavy key is enough, however many others there are.
  expect(fewestKeys([1, 1, 10], 10)).toBe(1);
  expect(fewestKeys([5, 3, 2], 10)).toBe(3);
  expect(fewestKeys([1, 1], 3)).toBe(Infinity);
});

test("an asset is named by its issuer or its contract, and by nothing else", () => {
  const issuer = "GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5";
  const usdc = "CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA";
  for (const t of [`USDC:${issuer}`, `USDC-${issuer}`, ` ${usdc} `]) expect(tokenOf(t)).toBe(usdc);
  expect(tokenOf(`U5DC:${issuer}`)).not.toBe(usdc);
  for (const t of ["USDC", issuer, `USDC:${usdc}`, "", "US DC:G"]) expect(() => tokenOf(t), t).toThrow("CODE:G…");
  expect(foldTicker("U5DC")).toBe(foldTicker("usdc"));
});
