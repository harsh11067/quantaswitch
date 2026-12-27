/** `quanta guard`, `quanta asset`: questions to the guard and the passport. */
import { writeFileSync } from "node:fs";
import { CLASS_WORDS, GuardedAccount, Passport, STAGE_NAMES, evidenceHash, evidenceText, gather, score } from "@quantaswitch/guard";
import { fromStroops } from "@quantaswitch/radar";
import { type QuantaSwitch, toHex } from "@quantaswitch/sdk";
import { Asset, type Keypair, StrKey } from "@stellar/stellar-sdk";

export interface V4 { guard: string; passport: string }
export interface Net { passphrase: string; horizon: string; native: string; verifiers: string[] }

/** `XLM` or `CODE:G…`. */
export function assetOf(text: string): Asset {
  if (/^(xlm|native)$/i.test(text)) return Asset.native();
  const [code = "", issuer = "", ...more] = text.split(":");
  if (more.length || !/^[A-Za-z0-9]{1,12}$/.test(code) || !StrKey.isValidEd25519PublicKey(issuer)) throw new Error("write the asset as CODE:G…");
  return new Asset(code, issuer);
}
const tokenOf = (text: string, n: Net) => (StrKey.isValidContract(text) ? text : assetOf(text).contractId(n.passphrase));
const day = (secs: bigint) => new Date(Number(secs) * 1000).toISOString().slice(0, 16).replace("T", " ");

/** Prints the verdict. `false` for an asset nobody should take, so that a script can stop there. */
export async function asset(qs: QuantaSwitch, v4: V4, n: Net, text: string, print = console.log): Promise<boolean> {
  const token = tokenOf(text, n);
  const p = new Passport(qs, v4.passport);
  const [seen, record, { who, min }] = await Promise.all([p.look(token), p.record(token), p.attesters()]);
  // An asset that no contract has met yet has no contract of its own. Its name says enough.
  const classic = StrKey.isValidContract(text) ? undefined : assetOf(text);
  const look = seen === "other" && classic ? ((await p.taken(classic.getCode())) ? "lookalike" : "unknown") : seen;
  print(`${look.toUpperCase()}  ${CLASS_WORDS[look]}\n  token ${token}`);
  for (const v of record?.votes ?? []) print(`  ${v.opinion === 1 ? "warned" : "vouched"} ${day(v.at)} UTC${v.opinion === 0 ? ` for ${v.domain}` : ""} by ${v.by}${who.includes(v.by) ? "" : " (no attester any more)"}, evidence ${toHex(v.evidence)}`);
  print(`  It takes ${min} of ${who.length} attesters.`);
  return look !== "lookalike" && look !== "flagged";
}

/** Looks whether a site names exactly this asset. With an attester's key, it says so on chain. */
export async function attest(qs: QuantaSwitch, v4: V4, n: Net, text: string, where: string, o: { by?: Keypair; file?: string; issuer?: string } = {}): Promise<string | undefined> {
  const it = assetOf(text);
  if (it.isNative()) throw new Error("XLM needs no attester");
  const e = await gather(it, where, { horizon: n.horizon, passphrase: n.passphrase });
  process.stdout.write(evidenceText(e));
  console.log(`hash ${toHex(evidenceHash(e))}`);
  if (!e.named) throw new Error(`${e.url} doesn't name this asset, so there is nothing to vouch for`);
  if (!o.by) return;
  if (!o.file) throw new Error("say where to keep the evidence with --out <file>. The chain has only its hash");
  const issuer = o.issuer ?? e.domain;
  const others = (await new Passport(qs, v4.passport).record(it.contractId(n.passphrase)))?.votes.filter((v) => v.by !== o.by!.publicKey() && v.opinion === 0 && v.domain !== issuer) ?? [];
  if (others.length) throw new Error(`others say it belongs to ${others[0]!.domain}. If you agree, add --issuer ${others[0]!.domain}. If you don't, talk to them first: your vote would suspend the asset`);
  writeFileSync(o.file, evidenceText(e), { flag: "wx" });
  return (await new Passport(qs, v4.passport).attest({ who: o.by.publicKey(), signer: o.by }, it, issuer, true, evidenceHash(e))).hash;
}

/** What a guarded account allows, what is missing, and what is waiting. */
export async function guard(qs: QuantaSwitch, v4: V4, n: Net, id: string, print = console.log): Promise<void> {
  if (!StrKey.isValidContract(id)) throw new Error("a guarded account starts with C");
  const a = new GuardedAccount(qs, id, v4.guard);
  const [s, risk, state] = await Promise.all([score(qs, id, { guard: v4.guard, quantumSafe: n.verifiers, tokens: [n.native] }), a.perimeter().then((p) => (p ? a.atRisk() : [])), a.state()]);
  const money = (t: string, v: bigint) => (t === n.native ? `${fromStroops(v)} XLM` : `${v} units of ${t}`);
  print(`${STAGE_NAMES[s.report.stage]}, ${s.owners.threshold} of ${s.owners.count} keys to spend${s.report.rehearsal ? ". Its days are short: only for trying out" : ""}`);
  for (const [t, held] of Object.entries(s.balances)) print(`  holds ${money(t, held)}`);
  for (const c of risk) print(`  a thief with every key gets ${money(c.token, c.per_day)} today`);
  for (const c of s.report.checks) print(`  ${c.ok ? "✔" : "✘"} ${c.what}${c.ok ? "" : `. ${c.why}`}`);
  const now = BigInt(Math.floor(Date.now() / 1000));
  if (state && state.frozen_until.secs > now) print(`  FROZEN until ${day(state.frozen_until.secs)} UTC`);
  for (const w of (state?.notices ?? []).filter((w) => w.expires.secs > now)) print(`  waiting: number ${w.id}, possible from ${day(w.ready.secs)} UTC${w.backed ? ", a guardian stands behind it" : ""}. Is it yours?`);
}
