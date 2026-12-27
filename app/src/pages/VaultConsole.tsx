import { ROLE, rolesOf } from "@quantaswitch/guard";
import { useEffect, useRef, useState } from "react";
import { Id, Status, TxLink } from "../console/ui.tsx";
import { walletAddress } from "../lib/account.ts";
import { parseXlm, xlm } from "../lib/config.ts";
import { friendly } from "../lib/errors.ts";
import { run, useStore } from "../lib/store.ts";
import { type Listed, ROLE_WORDS, Session, type VaultView, pay, roleWords, say } from "../lib/treasury.ts";
import { clockFace } from "./Firewall.tsx";
import { Choice, Copy } from "./Page.tsx";

const AT = "vault";
const days = (secs: number) => (secs >= 172_800 ? `${Math.round(secs / 86_400)} days` : secs >= 5_400 ? `${Math.round(secs / 3_600)} hours` : clockFace(secs * 1_000));

/** A vault that somebody can look at, and act on if they hold a member's key. */
export function VaultConsole({ id, home }: { id: string; home: "treasury" | "family" }) {
  const { busy } = useStore();
  const [session, setSession] = useState<Session>();
  const [v, setV] = useState<VaultView>();
  const [error, setError] = useState<string>();
  const [who, setWho] = useState<string>("");
  const [now, setNow] = useState(Date.now());
  const [done, setDone] = useState<{ text: string; hash: string }>();
  const here = useRef(true);
  const read = async (s: Session) => {
    try {
      const view = await s.view();
      if (here.current) (setV(view), setError(undefined));
    } catch (e) {
      if (here.current) setError(friendly(e));
    }
  };
  useEffect(() => {
    here.current = true;
    setV(undefined);
    setDone(undefined);
    try {
      const s = new Session(id);
      setSession(s);
      setWho(s.mine[0] ?? "");
      void read(s);
    } catch (e) {
      setError(friendly(e));
    }
    return () => void (here.current = false);
  }, [id]);
  useEffect(() => {
    if (!session) return;
    const clock = setInterval(() => setNow(Date.now()), 500);
    const look = setInterval(() => document.hidden || void read(session), 6_000);
    return () => (clearInterval(clock), clearInterval(look));
  }, [session]);

  if (!session || !v)
    return <section className="panel wide" aria-busy={!error}>{error ? <><p className="note bad">{error}</p><a className="link" href={`#/${home}`}>Back</a></> : <p role="status">Reading the vault</p>}</section>;

  const act: Act = (label, text, action) =>
    void run(label, async () => {
      setDone(undefined);
      try {
        const hash = await action(session);
        if (here.current) setDone({ text, hash });
      } finally {
        await read(session);
      }
    }, AT);
  const connect = () => void run("Answer your wallet's window", async () => {
    session.wallet = await walletAddress();
    setWho(session.wallet);
  }, AT);
  const mine = v.policy.members.find((m) => m.who === who)?.roles ?? 0;
  const heir = v.heirs.some((h) => h.who === who);
  const props = { s: session, v, who, mine, heir, now, act, off: !!busy };
  return (
    <>
      <section className="panel wide" data-testid="vault" aria-labelledby="vault-name">
        <div className="versus">
          <div>
            <h2 id="vault-name">In the vault</h2>
            <p className="big-figure" data-testid="held">{xlm(v.held)}</p>
            <p>XLM. Up to {xlm(v.free)} more can leave today. For anything above that, {v.policy.admin_approvals === 1 ? "an admin has" : `${v.policy.admin_approvals} admins have`} to agree and everybody can see it for {v.policy.admin_hours / 24} days first.</p>
          </div>
          <div>
            <Id id={id} />
            {v.frozenUntil !== undefined && <p className="note bad" role="status">Frozen for {clockFace(v.frozenUntil - now)}. {v.policy.haven ? "Money can only go to the haven." : "Nothing leaves."}</p>}
            <div><Copy text={`${location.origin}${location.pathname}#/${home}/${id}`}>Copy the link for the others</Copy></div>
            {v.policy.day_secs !== 86_400n && <p className="small">A day of this vault lasts {`${v.policy.day_secs}`} seconds, for trying it out.</p>}
            <div><button type="button" className="link small" disabled={!!busy} onClick={() => act("Paying in 100 XLM", "100 XLM came in", async (s) => (await pay(s.id, 100), ""))}>Pay in 100 test XLM</button></div>
          </div>
        </div>
        <div className="group">
          <h3>Who are you?</h3>
          {session.mine.length > 0 ? <Choice label="Who are you?" options={session.mine.map((a) => [a, session.name(a)] as const)} value={who} onChange={(a) => (setWho(a), setDone(undefined))} /> : <p>You can look at everything here. To act, connect the wallet of a member.</p>}
          {who && <p className="small" data-testid="role">{mine ? `${session.name(who)} ${roleWords(mine)}.` : heir ? `${session.name(who)} is an heir, and has no other say.` : `${session.name(who)} has no say in this vault. Try anyway: the vault says no.`}</p>}
          <div><button type="button" className="link small" disabled={!!busy} onClick={connect}>{session.wallet ? "Connect another wallet account" : "Use my wallet"}</button></div>
        </div>
        <Status at={AT} />
        {done && !busy && <p className="note good" role="status">{done.text}. {done.hash && <TxLink hash={done.hash} />}</p>}
        {v.policy.will.length > 0 && <Estate {...props} />}
        <Start {...props} />
        <Queue {...props} />
        <Emergency {...props} />
      </section>
      <div className="cols">
        <Rules {...props} />
        <Audit s={session} v={v} />
      </div>
      {home === "treasury" && <Checklist v={v} />}
    </>
  );
}

type Act = (label: string, text: string, action: (s: Session) => Promise<string>) => void;
interface Props { s: Session; v: VaultView; who: string; mine: number; heir: boolean; now: number; act: Act; off: boolean }

// ---- starting something -------------------------------------------------------------

function Start({ s, v, who, act, off, now }: Props) {
  const [what, setWhat] = useState<"pay" | "member">("pay");
  const [to, setTo] = useState("");
  const [amount, setAmount] = useState("50");
  const [old, setOld] = useState(v.policy.members[0]!.who);
  const people = Object.fromEntries(s.mine.map((a) => [a, s.name(a)]));
  const sum = parseXlm(amount);
  if (!who) return null;
  return (
    <div className="group">
      <h3>Start something</h3>
      <Choice label="What?" options={[["pay", "A payment"], ["member", "Replace a member"]]} value={what} onChange={setWhat} />
      <form onSubmit={(e) => {
        e.preventDefault();
        if (what === "member") act("Writing down the new rules", "The change is public now", async (x) => x.propose(who, x.replace(v.policy, old, to.trim())));
        else if (sum) act("Writing down the payment", "The payment is public now, and waits for the others", async (x) => x.propose(who, x.payment(to.trim(), sum)));
      }}>
        {what === "member" && (
          <div className="field">
            <label htmlFor="old">Who leaves</label>
            <select id="old" className="in" value={old} onChange={(e) => setOld(e.target.value)}>{v.policy.members.map((m) => <option key={m.who} value={m.who}>{s.name(m.who)}</option>)}</select>
          </div>
        )}
        <div className="field">
          <label htmlFor="to">{what === "pay" ? "To" : "Who comes instead"}</label>
          <input id="to" className="in" list="known" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={to} onChange={(e) => setTo(e.target.value)} />
          <datalist id="known">{Object.entries(people).map(([a, n]) => <option key={a} value={a}>{n}</option>)}</datalist>
        </div>
        {what === "pay" && (
          <div className="field">
            <label htmlFor="amount">XLM</label>
            <input id="amount" className="in" inputMode="decimal" autoComplete="off" value={amount} onChange={(e) => setAmount(e.target.value)} />
          </div>
        )}
        <div className="row">
          <button type="submit" className="btn solid" disabled={off || !to.trim() || (what === "pay" && !sum)}>Start it</button>
          <span className="small">{what === "pay" ? "Nothing moves yet." : `${v.policy.admin_approvals} ${v.policy.admin_approvals === 1 ? "admin has" : "admins have"} to agree, and everybody can read it for ${v.policy.admin_hours / 24} days.`}{v.frozenUntil !== undefined && v.frozenUntil > now ? " The vault is frozen, but a plan can be made." : ""}</span>
        </div>
      </form>
    </div>
  );
}

// ---- what waits ---------------------------------------------------------------------

function Queue(p: Props) {
  const open = p.v.intents.filter((i) => i.status === 0 && i.reason !== "Expired");
  return (
    <div className="group" data-testid="queue">
      <h3>Waiting for the others</h3>
      {open.length === 0 ? <p className="small">Nothing. When somebody starts a payment, everybody sees it here.</p> : <ul className="intents">{open.map((i) => <Waits key={`${i.id}`} i={i} {...p} />)}</ul>}
    </div>
  );
}

function Waits({ i, s, v, who, mine, now, act, off }: Props & { i: Listed }) {
  const [reading, setReading] = useState(false);
  const n = i.needs!;
  const read = i.readings.length > 0;
  const wants = (v.policy.verify & n.flags) !== 0;
  const left = i.ready - now;
  const yes = (mine & (n.admins ? ROLE.admin : ROLE.approver)) !== 0;
  const steps: [boolean, string][] = [
    [n.have >= n.approvals, `${n.have} of ${n.approvals} ${n.admins ? (n.approvals === 1 ? "admin" : "admins") : n.approvals === 1 ? "approval" : "approvals"}${i.approvals.length ? `: ${i.approvals.map(s.name).join(", ")}` : ""}`],
    ...(wants ? [[read, read ? `Read by ${i.readings.map((r) => s.name(r.by)).join(", ")}` : "Needs a reader"] as [boolean, string]] : []),
    // The chain's clock only moves with a ledger, so it can be a few seconds behind this one.
    [left <= 0 && i.reason !== "TooEarly", left > 0 ? `Public for another ${days(left / 1_000)}` : i.reason === "TooEarly" ? "Public in a moment" : "Public long enough"],
  ];
  return (
    <li>
      <p className="quote">{i.words}</p>
      {i.changes.length > 0 && <ul className="changes">{i.changes.map((c) => <li key={c}>{c}</li>)}</ul>}
      <p className="small">Started by {s.name(i.by)}.{i.dangers.length > 0 && ` It ${i.dangers.join(", and it ")}.`}</p>
      <ul className="gates">{steps.map(([ok, t]) => <li key={t} className={ok ? "ok" : ""}>{t}</li>)}</ul>
      <div className="row">
        {yes && !i.approvals.includes(who) && <button type="button" className="btn solid small" disabled={off} onClick={() => act(`${s.name(who)} approves`, `${s.name(who)} has approved`, (x) => x.approve(who, i.id))}>Approve</button>}
        {(mine & ROLE.verifier) !== 0 && !read && !reading && <button type="button" className="btn solid small" onClick={() => setReading(true)}>Read it</button>}
        {(mine & (ROLE.freezer | ROLE.approver | ROLE.admin)) !== 0 && <button type="button" className="btn line small danger" disabled={off} onClick={() => act(`${s.name(who)} says no`, "Rejected. It's gone for good", (x) => x.reject(who, i.id))}>Reject</button>}
        <button type="button" className="btn line small" disabled={off} onClick={() => act("Asking the vault to do it", "Done, exactly as written", (x) => x.run(i.id))}>Carry it out</button>
      </div>
      {reading && !read && (
        <div className="screen">
          <p>{i.words}. {i.dangers.length > 0 ? `I have seen that it ${i.dangers.join(", and that it ")}.` : "I have seen nothing dangerous in it."}</p>
          <div className="row">
            <button type="button" className="btn solid small" disabled={off} onClick={() => act(`${s.name(who)} signs what they have read`, `${s.name(who)} has read it`, (x) => x.attest(who, i))}>Sign that</button>
            <span className="small">A real reader does this with other software, on another device. This only says what is in it, not that it's a good idea.</span>
          </div>
        </div>
      )}
      {i.reason && <p className="small goldtext">The vault says: {say(i.reason)}</p>}
    </li>
  );
}

// ---- emergencies -----------------------------------------------------------------------

function Emergency({ s, v, who, mine, act, off }: Props) {
  if (v.policy.members.every((m) => !(m.roles & ROLE.freezer))) return null;
  const may = (mine & ROLE.freezer) !== 0;
  const stoppers = v.policy.members.filter((m) => m.roles & ROLE.freezer).map((m) => s.name(m.who)).join(", ");
  return (
    <div className="group">
      <h3>If something is wrong</h3>
      <p className="small">{stoppers} can stop everything alone, at any time, and can never spend.{v.policy.haven && ` In a freeze they can also bring all of it to the haven${s.name(v.policy.haven) === "Haven" ? "" : `, ${s.name(v.policy.haven)}`}, and nowhere else.`}</p>
      {may && (
        <div className="row">
          <button type="button" className="btn gold" disabled={off || v.frozenUntil !== undefined} onClick={() => act("Freezing the vault", "Frozen for a day", (x) => x.freeze(who))}>Freeze it</button>
          {v.policy.haven && <button type="button" className="btn line" disabled={off || v.frozenUntil === undefined || v.held === 0n} onClick={() => act("Bringing everything home", "All of it is in the haven", (x) => x.sweep(who))}>Bring it all to the haven</button>}
        </div>
      )}
    </div>
  );
}

// ---- if nobody comes back ----------------------------------------------------------------

function Estate({ s, v, who, mine, heir, now, act, off }: Props) {
  const [w] = v.policy.will;
  if (!w) return null;
  const quiet = (v.silent ?? 0) - now;
  const owner = (mine & (ROLE.initiator | ROLE.approver | ROLE.admin)) !== 0;
  const voice = heir || (mine & ROLE.freezer) !== 0;
  const e = v.estate;
  const phase = !e ? (quiet > 0 ? 0 : 1) : e.ready > now ? 2 : 3;
  const plan = w.stages.map((x, k) => `${k ? "" : "The heirs get "}${x.bps === 10_000 ? "all of it" : `${x.bps / 100}%`}${x.after_days ? ` after ${x.after_days} ${x.after_days === 1 ? "day" : "days"}` : " now"}`).join(", and ") + ".";
  const text = [
    `Everything is as always. If no owner does anything for another ${days(quiet / 1_000)}, the heirs may speak up.`,
    "It has been quiet for long enough. An heir may say so now, in public. A single tap by an owner still ends it.",
    `The owner is being called, for another ${days(((e?.ready ?? 0) - now) / 1_000)}. Any sign of life ends this.`,
    e && e.confirmed.length < w.confirms ? `Nobody answered. ${w.confirms - e.confirmed.length} more ${w.confirms - e.confirmed.length === 1 ? "person has" : "people have"} to agree before anything moves.` : `Nobody answered. ${plan}`,
  ][phase];
  return (
    <div className="group" data-testid="estate" data-phase={phase}>
      <h3>If nobody comes back</h3>
      <ol className="stagebar four">
        {["Alive", "Silent", "Called", "Handed on"].map((n, i) => <li key={n} className={i <= phase ? "lit" : ""} aria-current={i === phase ? "step" : undefined}><b>{n}</b></li>)}
      </ol>
      <p aria-live="polite">{text}</p>
      <ul className="steps">
        {v.heirs.map((h) => <li key={h.who}><span>{s.name(h.who)}, {h.bps / 100}%{e?.confirmed.includes(h.who) ? ", says it is time" : ""}</span><span className="num">holds {xlm(h.has)} XLM</span></li>)}
      </ul>
      {e && <p className="small">{e.confirmed.length} of {w.confirms} agree that it is time. Handed on so far: {xlm(e.given)} XLM.</p>}
      <div className="row">
        {owner && <button type="button" className="btn gold" disabled={off} onClick={() => act("Saying that you are here", "You are here. The vault knows", (x) => x.checkIn(who))}>I'm here</button>}
        {heir && !e && <button type="button" className="btn solid" disabled={off} onClick={() => act("Asking the vault", "It is public now, and the owner is being called", (x) => x.estateOpen(who))}>It is time</button>}
        {voice && e && !e.confirmed.includes(who) && <button type="button" className="btn solid" disabled={off} onClick={() => act("Agreeing", `${s.name(who)} agrees`, (x) => x.estateConfirm(who))}>I agree</button>}
        {e && <button type="button" className="btn line" disabled={off} onClick={() => act("Handing on what is due", "What was due has gone to the heirs", (x) => x.settle())}>Hand on what is due</button>}
      </div>
    </div>
  );
}

// ---- the rules, and the books --------------------------------------------------------------

function Rules({ s, v }: Props) {
  const levels = v.policy.tiers[0]?.levels ?? [];
  return (
    <section className="panel">
      <h2>Who may do what</h2>
      <dl className="facts">
        {v.policy.members.map((m) => (
          <div key={m.who} style={{ display: "contents" }}><dt>{s.name(m.who)}</dt><dd>{rolesOf(m.roles).map((r) => ROLE_WORDS[r]).join(", ")}</dd></div>
        ))}
      </dl>
      <h3>How much, and how fast</h3>
      <ul className="steps">
        {levels.map((l) => <li key={`${l.upto}`}><span>Up to {xlm(l.upto)} XLM a day</span><span>{l.approvals} {l.approvals === 1 ? "approval" : "approvals"}{l.hours ? `, ${l.hours / 24} day` : ""}</span></li>)}
        <li><span>More, or a new rule</span><span>{v.policy.admin_approvals} {v.policy.admin_approvals === 1 ? "admin" : "admins"}, {v.policy.admin_hours / 24} days</span></li>
        <li><span>The first payment to anybody</span><span>{v.policy.first_hours / 24} {v.policy.first_hours === 24 ? "day" : "days"} in public</span></li>
      </ul>
      {v.policy.separate && <p className="small">Whoever starts something can't approve it.</p>}
    </section>
  );
}

const save = (name: string, text: string, type: string) => {
  const url = URL.createObjectURL(new Blob([text], { type }));
  Object.assign(document.createElement("a"), { href: url, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1_000);
};

function Audit({ s, v }: { s: Session; v: VaultView }) {
  const [said, setSaid] = useState<string>();
  const [asking, setAsking] = useState(false);
  const closed = v.intents.filter((i) => i.status !== 0 || i.reason === "Expired");
  const get = async (kind: "csv" | "json") => {
    setAsking(true);
    try {
      const a = await s.audit();
      save(`vault-${s.id.slice(0, 6)}.${kind}`, a[kind], kind === "csv" ? "text/csv" : "application/json");
      setSaid(`${a.count} ${a.count === 1 ? "entry" : "entries"}, read from the chain just now.`);
    } catch (e) {
      setSaid(friendly(e));
    } finally {
      setAsking(false);
    }
  };
  return (
    <section className="panel" data-testid="audit">
      <h2>The books</h2>
      <p>Every request stays on the chain with who started it, who agreed, who read it and when. Nobody can rewrite that, and you don't need us to read it.</p>
      <div className="row">
        <button type="button" className="btn line small" disabled={asking} onClick={() => void get("csv")}>Download as a table</button>
        <button type="button" className="btn line small" disabled={asking} onClick={() => void get("json")}>As JSON</button>
      </div>
      <p className="small" aria-live="polite">{said ?? "\u00a0"}</p>
      {closed.length > 0 && (
        <ul className="steps">
          {closed.slice(0, 8).map((i) => <li key={`${i.id}`}><span>{i.words}</span><b>{i.status === 1 ? "Done" : i.status === 2 ? "Rejected" : "Ran out"}</b><small>Started by {s.name(i.by)}{i.approvals.length ? `, approved by ${i.approvals.map(s.name).join(", ")}` : ""}</small></li>)}
        </ul>
      )}
    </section>
  );
}

/** SDF's list for teams, against what the chain can prove about this vault. */
function Checklist({ v }: { v: VaultView }) {
  const shown = v.standards.filter((x) => x.ok !== undefined);
  return (
    <section className="panel wide" data-testid="checklist">
      <h2>Against Stellar's own checklist</h2>
      <p>The Stellar Development Foundation has written down <a href="https://stellar.org/blog/ecosystem/stellar-defi-security-standards-and-best-practices" target="_blank" rel="noreferrer">what it expects from teams that hold other people's money</a>. {shown.filter((x) => x.ok).length} of the {shown.length} points that a chain can prove hold for this vault. The rest is work for people.</p>
      <ul className="steps checks">
        {v.standards.map((x) => <li key={x.id} className={x.ok ? "ok" : ""}><span>{x.asks}</span><b>{x.ok === undefined ? "Up to you" : x.ok ? "Yes" : "Not yet"}</b><small>{x.shows}</small></li>)}
      </ul>
    </section>
  );
}
