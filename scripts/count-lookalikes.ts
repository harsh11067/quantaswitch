/**
 * How many assets on Stellar's Mainnet use the name of a well-known one? Asks
 * Horizon for every spelling that a hurried eye takes for the same, and writes
 * vectors/lookalikes.json. About a minute.
 *
 *   npm run lookalikes
 */
import { writeFileSync } from "node:fs";
import { spellings } from "../packages/guard/src/index.ts";

const HORIZON = "https://horizon.stellar.org";
/** The real ones, as their own domains list them (SEP-1). */
const REAL = {
  USDC: { issuer: "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN", domain: "circle.com" },
  EURC: { issuer: "GDHU6WRG4IEQXM5NZ4BMPKOXHW76MZM4Y2IEMFDVXBSDP6SJY4ITNPP2", domain: "circle.com" },
  XLM: undefined,
} as const;

interface Asset { asset_code: string; asset_issuer: string; accounts: { authorized: number }; balances: { authorized: string } }
interface Page { _embedded: { records: Asset[] }; _links: { next: { href: string } } }

async function page(url: string): Promise<Page> {
  for (let attempt = 1; ; attempt++) {
    const res = await fetch(url).catch(() => undefined);
    if (res?.ok) return (await res.json()) as Page;
    if (attempt === 6) throw new Error(`Horizon answered ${res?.status}`);
    await new Promise((r) => setTimeout(r, 1_500 * attempt));
  }
}
async function all(code: string): Promise<Asset[]> {
  const out: Asset[] = [];
  let url = `${HORIZON}/assets?asset_code=${code}&limit=200`;
  for (;;) {
    const p = await page(url);
    out.push(...p._embedded.records);
    if (p._embedded.records.length < 200) return out;
    url = p._links.next.href;
  }
}

const result: Record<string, unknown> = {};
for (const [code, real] of Object.entries(REAL)) {
  const names = spellings(code);
  const found: Asset[] = [];
  for (let i = 0; i < names.length; i += 4) found.push(...(await Promise.all(names.slice(i, i + 4).map(all))).flat());
  if (real && !found.some((a) => a.asset_issuer === real.issuer && a.asset_code === code)) throw new Error(`the real ${code} is missing, so something is wrong`);
  const fakes = found.filter((a) => a.asset_issuer !== real?.issuer);
  const held = fakes.filter((a) => a.accounts.authorized > 0);
  result[code] = {
    real: real ?? "the network's own",
    others: fakes.length,
    others_spelled_the_same: fakes.filter((a) => a.asset_code === code).length,
    others_held_by_somebody: held.length,
    accounts_that_trust_another_one: held.reduce((n, a) => n + a.accounts.authorized, 0),
  };
  console.log(code, result[code]);
}
writeFileSync(new URL("../vectors/lookalikes.json", import.meta.url), `${JSON.stringify({ network: "public", source: `${HORIZON}/assets`, counted_at: new Date().toISOString(), note: "Another asset with the same name isn't always a fraud. It is always another asset.", assets: result }, null, 2)}\n`);
