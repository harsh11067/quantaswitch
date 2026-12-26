import { rpc } from "@stellar/stellar-sdk";
import { afterEach, expect, it, vi } from "vitest";
import { PatientServer } from "../src/index.ts";

afterEach(() => void vi.restoreAllMocks());

it("asks a full node again, and gives up on a real error at once", async () => {
  const ledger = vi.spyOn(rpc.Server.prototype, "getLatestLedger");
  ledger.mockRejectedValueOnce({ code: -32004, message: "preflight queue full; retry later" }).mockResolvedValueOnce({ sequence: 7 } as never);
  const server = new PatientServer("http://localhost:1", { allowHttp: true });
  expect((await server.getLatestLedger()).sequence).toBe(7);
  expect(ledger).toHaveBeenCalledTimes(2);

  ledger.mockReset().mockRejectedValue({ code: -32600, message: "invalid request" });
  await expect(server.getLatestLedger()).rejects.toMatchObject({ code: -32600 });
  expect(ledger).toHaveBeenCalledTimes(1);
});
