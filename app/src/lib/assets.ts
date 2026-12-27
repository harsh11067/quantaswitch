/** Which asset is the real one? Asks the passport on testnet, and Mainnet's own list. */
import { type AssetClass, CLASS_WORDS, Passport, type PassportRecord, foldTicker, spellings } from "@quantaswitch/guard";
import { toHex } from "@quantaswitch/sdk";
import { Asset, Keypair, StrKey, xdr } from "@stellar/stellar-sdk";
import { MAINNET_HORIZON_URL, PASSPHRASE, d } from "./config.ts";
import { people } from "./ledger.ts";
import { reader, visitorClient } from "./net.ts";
import { step } from "./store.ts";

const passport = new Passport(reader, d.v4.passport);
/** Circle's USDC on testnet, as its own documentation names it. */
export const REAL = d.v4.assets.USDC;
export const words = CLASS_WORDS;

export interface Verdict {
  token: string;
  /** What the token calls itself. */
  symbol: string;
  look: AssetClass;
  record?: PassportRecord;
  votes: { by: string; warns: boolean; domain: string; evidence: string }[];
}

/** `C…`, or `CODE:G…`. */
export function tokenOf(text: string): string {
  const t = text.trim();
  if (StrKey.isValidContract(t)) return t;
  if (/^(xlm|native)$/i.test(t)) return d.native_token;
  const [code = "", issuer = ""] = t.split(/[:-]/);
  if (/^[A-Za-z0-9]{1,12}$/.test(code) && StrKey.isValidEd25519PublicKey(issuer)) return new Asset(code, issuer).contractId(PASSPHRASE);
  throw new Error("Write it as CODE:G…, or paste the token's contract, C….");
}

export async function check(text: string): Promise<Verdict> {
  const token = tokenOf(text);
  const [look, record, symbol] = await Promise.all([
    passport.look(token), passport.record(token),
    reader.read(token, "symbol", [], new Map()).then((v) => (v.type === "scvString" ? v.str.toString() : undefined), () => undefined),
  ]);
  if (symbol === undefined && !StrKey.isValidContract(text.trim())) {
    // No contract has met this asset yet. Its name says enough.
    const code = text.trim().split(/[:-]/)[0]!;
    return { token, symbol: code, look: (await passport.taken(code)) ? "lookalike" : "unknown", votes: [] };
  }
  if (symbol === undefined) throw new Error("There is no token at this address on testnet.");
  return { token, symbol, look, record, votes: (record?.votes ?? []).map((v) => ({ by: v.by, warns: v.opinion === 1, domain: v.domain, evidence: toHex(v.evidence) })) };
}

/** Anybody can issue an asset with any name. This one is yours. */
export async function counterfeit(code: string): Promise<string> {
  if (!/^[A-Za-z0-9]{1,12}$/.test(code)) throw new Error("A name has up to 12 letters and digits.");
  const { key, qs } = await visitorClient();
  const issuer = Keypair.random();
  step("Creating an issuer");
  await people(key, [issuer]);
  step(`Issuing ${code}`);
  const asset = new Asset(code, issuer.publicKey());
  await qs.submitter.submit({
    func: xdr.HostFunction.hostFunctionTypeCreateContract(new xdr.CreateContractArgs({ contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAsset(asset.toXDRObject()), executable: xdr.ContractExecutable.contractExecutableStellarAsset() })),
    auth: [],
  });
  return asset.contractId(PASSPHRASE);
}

export interface Namesake { issuer: string; code: string; accounts: number; domain?: string }
export interface Count { code: string; assets: number; trusted: number; top: Namesake[]; complete: boolean }
interface HorizonAsset { asset_code: string; asset_issuer: string; accounts: { authorized: number }; _links?: { toml?: { href?: string } } }

async function called(code: string): Promise<{ found: HorizonAsset[]; complete: boolean }> {
  const found: HorizonAsset[] = [];
  let url = `${MAINNET_HORIZON_URL}/assets?asset_code=${encodeURIComponent(code)}&limit=200`;
  for (let page = 0; page < 10; page++) {
    const res = await fetch(url, { signal: AbortSignal.timeout(20_000) });
    if (!res.ok) throw new Error("Stellar's Horizon server is busy. Try again in a minute.");
    const p = (await res.json()) as { _embedded: { records: HorizonAsset[] }; _links: { next: { href: string } } };
    found.push(...p._embedded.records);
    if (p._embedded.records.length < 200) return { found, complete: true };
    // Only ever back to the same server.
    url = `${MAINNET_HORIZON_URL}/assets${new URL(p._links.next.href).search}`;
  }
  return { found, complete: false };
}
/** Everything on Mainnet with exactly this name, right now. */
export async function countOnMainnet(code: string): Promise<Count> {
  if (!/^[A-Za-z0-9]{1,12}$/.test(code)) throw new Error("A name has up to 12 letters and digits.");
  const { found, complete } = await called(code);
  const all = found.map((a): Namesake => {
    const href = a._links?.toml?.href;
    return { issuer: a.asset_issuer, code: a.asset_code, accounts: a.accounts.authorized, domain: href && URL.canParse(href) ? new URL(href).hostname : undefined };
  });
  all.sort((a, b) => b.accounts - a.accounts);
  return { code, assets: all.length, trusted: all.reduce((n, a) => n + a.accounts, 0), top: all.slice(0, 6), complete };
}
export { foldTicker, spellings };
