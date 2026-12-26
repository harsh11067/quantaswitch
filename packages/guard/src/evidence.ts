/**
 * What an attester looks at before vouching for an asset. A name proves nothing,
 * and neither does an issuer that points to a famous domain: anybody can set
 * that. What counts is that the domain names this issuer (SEP-1 does it with a
 * file called stellar.toml).
 */
import { sha256 } from "@noble/hashes/sha2.js";
import { toHex, utf8 } from "@quantaswitch/sdk";
import type { Asset } from "@stellar/stellar-sdk";
import { foldTicker } from "./ticker.ts";

export interface Evidence {
  /** `CODE:ISSUER` */
  asset: string;
  network: string;
  domain: string;
  url: string;
  /** The page or file names this exact asset. */
  named: boolean;
  /** The issuer account says that it belongs to this domain. */
  points_back: boolean;
  /** SHA-256 of what was read. */
  sha256: string;
  seen: string;
}
const MAX = 2_000_000;
const HOST = /^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$/i;

/** Hash that goes on chain. The evidence itself is published next to it. */
export const evidenceText = (e: Evidence): string => `${JSON.stringify(e, null, 2)}\n`;
export const evidenceHash = (e: Evidence): Uint8Array => sha256(utf8(evidenceText(e)));

/** All `[[CURRENCIES]]` in a stellar.toml, without needing the rest to be valid. */
export function currencies(toml: string): { code?: string; issuer?: string }[] {
  const out: Record<string, string>[] = [];
  let here: Record<string, string> | undefined;
  for (const raw of toml.split(/\r?\n/)) {
    const line = raw.trim();
    if (/^\[\[\s*CURRENCIES\s*\]\]/.test(line)) out.push((here = {}));
    else if (line.startsWith("[")) here = undefined;
    else {
      const m = /^(code|issuer)\s*=\s*(?:"([^"]*)"|'([^']*)')/.exec(line);
      if (m && here && !(m[1]! in here)) here[m[1]!] = m[2] ?? m[3]!;
    }
  }
  return out;
}
const networkOf = (toml: string) => /^\s*NETWORK_PASSPHRASE\s*=\s*"([^"]*)"/m.exec(toml)?.[1];

async function read(url: string): Promise<Uint8Array> {
  const res = await fetch(url, { signal: AbortSignal.timeout(20_000) });
  if (!res.ok) throw new Error(`${url} answered ${res.status}`);
  const body = new Uint8Array(await res.arrayBuffer());
  if (body.length > MAX) throw new Error(`${url} is too large`);
  return body;
}

/** `where` is a domain with a stellar.toml, or the address of any page of the issuer's. */
export async function gather(asset: Asset, where: string, o: { horizon: string; passphrase: string }): Promise<Evidence> {
  const page = where.startsWith("https://");
  const domain = page ? new URL(where).hostname : where;
  if (!HOST.test(domain)) throw new Error(`${domain} is no domain`);
  const url = page ? where : `https://${domain}/.well-known/stellar.toml`;
  const [body, account] = await Promise.all([read(url), fetch(`${o.horizon}/accounts/${asset.getIssuer()}`)]);
  const home = account.ok ? ((await account.json()) as { home_domain?: string }).home_domain : undefined;
  const text = new TextDecoder().decode(body);
  // A list that says nothing about its network is about the public one.
  const net = networkOf(text) ?? "Public Global Stellar Network ; September 2015";
  const named = page
    ? text.includes(`${asset.getCode()}-${asset.getIssuer()}`) || text.includes(`${asset.getCode()}:${asset.getIssuer()}`)
    : net === o.passphrase && currencies(text).some((c) => c.code === asset.getCode() && c.issuer === asset.getIssuer());
  return {
    asset: `${asset.getCode()}:${asset.getIssuer()}`,
    network: o.passphrase,
    domain,
    url,
    named,
    points_back: home === domain,
    sha256: toHex(sha256(body)),
    seen: new Date().toISOString().slice(0, 10),
  };
}

/** Every spelling of a ticker that folds to the same, for asking Horizon. */
export function spellings(code: string): string[] {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
  const key = foldTicker(code);
  return [...key].reduce<string[]>((all, want) => all.flatMap((s) => [...alphabet].filter((c) => foldTicker(c) === want).map((c) => s + c)), [""]);
}
