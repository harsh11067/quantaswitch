import { type GuardPreview, REFUSALS, STAGE_NAMES, type StageReport, dangerWords } from "@quantaswitch/guard";
import { useEffect, useRef, useState } from "react";
import { Id, Status, TxLink } from "../console/ui.tsx";
import { d, parseXlm, xlm } from "../lib/config.ts";
import { friendly, meaning } from "../lib/errors.ts";
import { type Arena, type Board, FAST_DAY, HELD, MOVES, type Move, type Turn, type Waiting, arena, isNever, newArena, reasonName } from "../lib/firewall.ts";
import { type Openness, openness } from "../lib/score.ts";
import { run, useStore } from "../lib/store.ts";
import { Choice, Page, type PageProps } from "./Page.tsx";

const AT = "firewall";
const say = (code: string) => REFUSALS[code] ?? meaning(code);

export default function Firewall({ look, scene, ready, param }: PageProps) {
  return (
    <Page
      title="The account is the firewall" look={look} ready={ready} view={["phases", 0.62]}
      lead="Most stolen money leaves with a valid signature. So this account doesn't only ask who signed. It reads what the signature is about to do, and it answers before any money moves."
    >
      <Robbery onAlarm={() => scene.current?.trip()} onCalm={() => scene.current?.reset()} />
      <Answers />
      <Score address={param} />
      <div className="cols">
        <section className="panel">
          <h2>What it doesn't solve</h2>
          <p>A thief with every key can pay people you already know, up to the day's budget. That number is on this page because it isn't zero.</p>
          <p>A theft that the second reader has agreed to waits in public for a day. It fails only if somebody looks. That is what the guardians and the watchtower are for.</p>
          <p>Nobody outside this project has audited the guard, and it runs on testnet only.</p>
        </section>
        <section className="panel">
          <h2>Not our wallet. Yours.</h2>
          <p>The account in this test is OpenZeppelin's smart account, unchanged. The guard is a policy that you add to it. It holds no money, has no owner, and nobody can upgrade it.</p>
          <dl className="facts">
            <dt>Guard</dt><dd><Id id={d.v4.guard} /></dd>
            <dt>Second reader</dt><dd><Id id={d.v4.witness} /></dd>
          </dl>
          <p className="small">On this page the second reader is one more key in your browser. The real one is <a href="#/shield">qs-verify</a>, a program of its own for another device.</p>
          <div className="row"><a className="btn line" href="#/build/guard">Add it to an account</a><a className="link" href="#/agents">Hire an agent with it</a></div>
        </section>
      </div>
    </Page>
  );
}

// ---- the robbery ----------------------------------------------------------------

/** One guarded account, read again after every move and while something waits. */
export function useArena() {
  const [a, setA] = useState<Arena | undefined>(arena);
  const [board, setBoard] = useState<Board>();
  const [now, setNow] = useState(Date.now());
  const here = useRef(true);
  const read = async (it = a) => {
    const b = await it?.board();
    if (here.current && b) setBoard(b);
  };
  useEffect(() => {
    here.current = true;
    void read().catch(console.warn);
    return () => void (here.current = false);
  }, []);
  // Somebody else may act on it too: an agent with its own key, or whoever finds the tripwire.
  const ticking = board !== undefined && (board.waiting.length > 0 || board.frozenUntil !== undefined || (a?.hired && !board.agent?.ended));
  useEffect(() => {
    if (!ticking) return;
    const clock = setInterval(() => setNow(Date.now()), 500);
    const look = setInterval(() => void read().catch(console.warn), 5_000);
    return () => (clearInterval(clock), clearInterval(look));
  }, [ticking, a]);
  /** Runs one move and reads the account again, whatever came of it. */
  const act = (label: string, at: string, move: (a: Arena) => Promise<unknown>) =>
    run(label, async () => {
      try {
        await move(a!);
      } catch (e) {
        const code = (e as { code?: string }).code;
        throw code && REFUSALS[code] ? new Error(REFUSALS[code]) : e;
      } finally {
        await read().catch(console.warn);
      }
    }, at);
  const begin = (perDay: number, at: string) =>
    run("Getting a throwaway payer", async () => {
      const it = await newArena(perDay);
      if (here.current) setA(it);
      await read(it);
    }, at);
  return { arena: a, board, now, act, begin };
}

const BUDGETS = [["50", "50 XLM"], ["100", "100 XLM"], ["200", "200 XLM"]] as const;

function Robbery({ onAlarm, onCalm }: { onAlarm(): void; onCalm(): void }) {
  const { busy } = useStore();
  const [budget, setBudget] = useState<"50" | "100" | "200">("100");
  const { arena: a, board, now, act, begin } = useArena();
  useEffect(() => onCalm, []);
  const danger = board?.waiting.some((w) => !w.mine) ?? false;
  useEffect(() => (danger ? onAlarm() : onCalm()), [danger]);
  return (
    <section className="panel wide" data-testid="robbery" aria-labelledby="robbery-name">
      <h2 id="robbery-name">Give a thief all your keys</h2>
      <p>This builds an account on testnet with {xlm(HELD)} test XLM, and two owners' keys that both have to sign. One of them is safe from quantum computers. Then a thief gets both, and you play both sides. Every move is a real transaction, and so is every refusal.</p>
      {!a && (
        <>
          <Choice label="What may leave in a day, all keys together" options={BUDGETS} value={budget} onChange={setBudget} />
          <div className="row">
            <button type="button" className="btn gold" disabled={!!busy} onClick={() => void begin(Number(budget), AT)}>Build it, and lose the keys</button>
            <span className="small">About half a minute. {budget} XLM may leave in a day.</span>
          </div>
        </>
      )}
      <Status at={AT} />
      {a && board && (
        <>
          <Totals board={board} />
          <Hands a={a} board={board} act={act} />
          <Announced board={board} now={now} act={act} />
          <Log turns={a.log} />
          <div className="row">
            <Id id={a.account.id} />
            <a className="link small" href={`#/firewall/${a.account.id}`} onClick={() => document.getElementById("score")?.scrollIntoView()}>Score this account</a>
            <button type="button" className="link small" disabled={!!busy} onClick={() => void begin(Number(budget), AT)}>Start over with a new one</button>
          </div>
        </>
      )}
    </section>
  );
}

type Act = ReturnType<typeof useArena>["act"];

function Totals({ board }: { board: Board }) {
  const share = (n: bigint) => `${Math.max(0.6, Number((n * 1000n) / HELD) / 10)}%`;
  return (
    <div className="versus">
      <div>
        <p className={board.stolen > 0n ? "big-figure bad" : "big-figure"} data-testid="stolen">{xlm(board.stolen)}</p>
        <div className="track" aria-hidden="true"><i className="bad" style={{ width: share(board.stolen) }} /></div>
        <p><strong>XLM stolen</strong></p>
      </div>
      <div>
        <p className="big-figure" data-testid="at-risk">{xlm(board.atRisk)}</p>
        <div className="track" aria-hidden="true"><i style={{ width: share(board.atRisk) }} /></div>
        <p><strong>may still leave today</strong>, of {xlm(board.held)} in the account</p>
      </div>
    </div>
  );
}

function Hands({ a, board, act }: { a: Arena; board: Board; act: Act }) {
  const { busy } = useStore();
  const off = !!busy;
  const frozen = board.frozenUntil !== undefined;
  return (
    <div className="sides hands">
      <div data-testid="thief">
        <h3>The thief, with both owners' keys</h3>
        <PayForm a={a} act={act} />
        <div className="moves" role="group" aria-label="Other tricks">
          {MOVES.map(([id, label]) => (
            <button key={id} type="button" className="btn line small" disabled={off} onClick={() => void act(`${label}. The thief signs`, AT, (x) => x.rob(id))}>{label}</button>
          ))}
          <Fooled off={off || frozen} act={act} />
        </div>
      </div>
      <div data-testid="owner">
        <h3>You, with the same keys, and the people you chose</h3>
        <div className="moves" role="group" aria-label="What you can do">
          <button type="button" className="btn solid small" disabled={off} onClick={() => void act("Paying the landlord", AT, (x) => x.pay("owner", x.known, 100_000_000n))}>Pay the landlord 10 XLM</button>
          <button type="button" className="btn solid small" disabled={off || frozen} onClick={() => void act("Announcing it, with a guardian", AT, (x) => x.announce(x.friend, 1_500_000_000n))}>Announce 150 XLM to a friend</button>
          <button type="button" className="btn gold small" disabled={off} onClick={() => void act("A guardian presses stop", AT, (x) => x.stop())}>Let a guardian press stop</button>
          <button type="button" className="btn line small" disabled={off || board.held === 0n} onClick={() => void act("Bringing everything to the haven", AT, (x) => x.toHaven())}>Bring it all to the haven</button>
        </div>
        <dl className="facts">
          <dt>The landlord</dt><dd>You have paid them before, so they get paid at once.</dd>
          <dt>The haven</dt><dd>Your own account, with a key kept elsewhere. It can always be reached, also in a freeze.</dd>
          <dt>A guardian</dt><dd>Can stop everything and can never spend.</dd>
        </dl>
        {frozen && <p className="note" role="status">Frozen. Until the day is over, only the haven can be paid.</p>}
      </div>
    </div>
  );
}

/** The one trick that works, for a day. */
function Fooled({ off, act }: { off: boolean; act: Act }) {
  return <button type="button" className="btn line small danger" disabled={off} onClick={() => void act("The second reader is fooled as well. The thief announces", AT, (x) => x.rob("fooled" satisfies Move))}>Fool the second reader, too</button>;
}

function PayForm({ a, act }: { a: Arena; act: Act }) {
  const { busy } = useStore();
  const [to, setTo] = useState<"thief" | "landlord" | "other">("thief");
  const [other, setOther] = useState("");
  const [amount, setAmount] = useState("400");
  const address = to === "thief" ? a.thief : to === "landlord" ? a.known : other.trim();
  const sum = parseXlm(amount);
  const answer = usePreview(a, address, sum, busy);
  return (
    <form onSubmit={(e) => { e.preventDefault(); if (sum) void act("The thief signs with both keys", AT, (x) => x.pay("thief", address, sum)); }}>
      <Choice label="Pay whom?" options={[["thief", "Themself"], ["landlord", "The landlord"], ["other", "Anybody"]]} value={to} onChange={setTo} />
      {to === "other" && (
        <div className="field">
          <label htmlFor="rob-to">Address</label>
          <input id="rob-to" className="in" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={other} onChange={(e) => setOther(e.target.value)} />
        </div>
      )}
      <div className="field">
        <label htmlFor="rob-amount">XLM</label>
        <input id="rob-amount" className="in" inputMode="decimal" autoComplete="off" value={amount} onChange={(e) => setAmount(e.target.value)} />
      </div>
      <p className="small verdict" aria-live="polite" data-testid="verdict">{answer ?? "\u00a0"}</p>
      <div><button type="submit" className="btn thief" disabled={!!busy || !sum || !address}>Sign and send</button></div>
    </form>
  );
}

/** Asks the guard on chain what it would say, while somebody is still typing. */
function usePreview(a: Arena, to: string, amount: bigint | undefined, busy: string | undefined): string | undefined {
  const [text, setText] = useState<string>();
  useEffect(() => {
    if (busy) return;
    let on = true;
    setText(undefined);
    if (!amount || to.length !== 56) return;
    const t = setTimeout(() => {
      a.preview(to, amount).then((p) => on && setText(inWords(p)), () => on && setText(undefined));
    }, 350);
    return () => { on = false; clearTimeout(t); };
  }, [a, to, amount, busy]);
  return text;
}
export function inWords(p: GuardPreview): string {
  if (p.now) return "The guard will say yes. This is the part a thief can take.";
  const why = say(reasonName(p.reason) ?? "");
  if (isNever(p.reason)) return `The guard will say no. ${why}`;
  const flags = dangerWords(p.flags);
  return `The guard will say no. ${why}${flags.length ? ` It ${flags.join(", and it ")}.` : ""}`;
}

export const clockFace = (ms: number) => {
  const s = Math.max(0, Math.ceil(ms / 1_000));
  return `${Math.floor(s / 60)}:${`${s % 60}`.padStart(2, "0")}`;
};

function Announced({ board, now, act }: { board: Board; now: number; act: Act }) {
  const { busy } = useStore();
  if (board.waiting.length === 0) return null;
  const line = (w: Waiting) => (
    <li key={`${w.id}`} className={w.mine ? "" : "theft"}>
      <span><b>{w.open ? "Ready" : clockFace(w.ready - now)}</b> {w.what}{w.backed && <small className="small"> A guardian stands behind it.</small>}</span>
      <span className="row">
        <button type="button" className="btn line small" disabled={!!busy} onClick={() => void act(w.mine ? "Carrying it out" : "The thief comes to collect", AT, (x) => x.collect(w))}>{w.mine ? "Carry it out" : "Collect, as the thief"}</button>
        <button type="button" className="btn line small" disabled={!!busy} onClick={() => void act("A guardian calls it off", AT, (x) => x.cancel(w))}>Call it off</button>
      </span>
    </li>
  );
  return (
    <div className="group" data-testid="announced">
      <h3>Announced in public</h3>
      <p className="small">A day of this account lasts {FAST_DAY} seconds. On a real one it is a day.</p>
      <ul className="steps waiting">{board.waiting.map(line)}</ul>
    </div>
  );
}

const NAMES: Record<Turn["who"], string> = { thief: "Thief", owner: "Owner", guardian: "Guardian", agent: "Agent", anyone: "Anyone" };
/** What happened, the newest first. */
export function Log({ turns }: { turns: Turn[] }) {
  return (
    <ol className="steps log turns" aria-label="What happened" reversed>
      {turns.toReversed().map((t) => (
        <li key={t.tx} className={t.who}>
          <span><b>{NAMES[t.who]}</b> {t.what}</span>
          <TxLink hash={t.tx} />
          {t.error && <small className="goldtext">Refused on chain. {say(t.error)}</small>}
        </li>
      ))}
    </ol>
  );
}

// ---- how it answers ---------------------------------------------------------------

function Answers() {
  return (
    <section className="panel wide" aria-labelledby="answers-name">
      <h2 id="answers-name">Three answers, and no signature changes them</h2>
      <div className="answers">
        <div>
          <h3>Yes, now</h3>
          <ul>
            <li>People you have paid before, within the day's budget</li>
            <li>The haven, always</li>
            <li>Contracts on your list, used as before, with people you know and real assets</li>
            <li>Anything that makes the account stricter</li>
          </ul>
        </div>
        <div>
          <h3>Say it in public first</h3>
          <ul>
            <li>Somebody new, or more than the budget: one day</li>
            <li>An allowance, a new contract, or a new use of one you know: one day</li>
            <li>Keys, limits, guardians: two days</li>
            <li>The second reader has to agree, on another device</li>
          </ul>
        </div>
        <div>
          <h3>Never</h3>
          <ul>
            <li>An asset that pretends to be another one</li>
            <li>An allowance that lasts longer than a week</li>
            <li>A new rule that the guard isn't on</li>
            <li>A program that none of your auditors has read</li>
          </ul>
        </div>
      </div>
      <p className="small">The times are settings. All keys together share one budget, so stealing three keys isn't worth more than stealing one.</p>
    </section>
  );
}

// ---- the score --------------------------------------------------------------------

function Score({ address }: { address?: string }) {
  const [text, setText] = useState(address ?? "");
  const [it, setIt] = useState<Openness>();
  const [error, setError] = useState<string>();
  const [asking, setAsking] = useState(false);
  const read = async (a: string) => {
    setAsking(true);
    setError(undefined);
    setIt(undefined);
    try {
      setIt(await openness(a));
    } catch (e) {
      setError(friendly(e));
    } finally {
      setAsking(false);
    }
  };
  useEffect(() => {
    if (!address) return;
    setText(address);
    void read(address);
  }, [address]);
  return (
    <section className="panel wide" id="score" data-testid="score" aria-labelledby="score-name">
      <h2 id="score-name">How open is your account?</h2>
      <p>Paste any address on testnet. What you get is read from the chain, and never from what a wallet claims.</p>
      <form onSubmit={(e) => { e.preventDefault(); void read(text); }}>
        <div className="field">
          <label htmlFor="score-address">Address</label>
          <input id="score-address" className="in" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <div><button type="submit" className="btn line" disabled={asking || !text.trim()}>{asking ? "Reading the chain" : "Score it"}</button></div>
      </form>
      <div aria-live="polite">
        {error && <p className="note bad">{error}</p>}
        {it && <Result it={it} />}
      </div>
    </section>
  );
}

function Result({ it }: { it: Openness }) {
  if (it.kind === "other") return <p className="note">This contract isn't an OpenZeppelin account, so this score says nothing about it. Accounts made by QuantaSwitch are read on the <a href="#/rescue">Rescue page</a>.</p>;
  if (it.kind === "classic")
    return (
      <div className="group">
        <Stages stage={0} />
        <p>An ordinary account. {it.needed === 1 ? "One stolen key takes everything, at once." : `${it.needed} of its ${it.keys} keys take everything, at once.`} Right now that is {it.xlm.replace(/\.?0+$/, "")} XLM{it.keys > 1 && it.needed === 1 ? `, and any of ${it.keys} keys is enough` : ""}.</p>
        <p className="small">Stellar checks who signed such an account, and nothing else. To get further it has to move into a smart account. The <a href="#/lifeboat">Lifeboat</a> is what you can add today without moving.</p>
      </div>
    );
  return <Report r={it.report} owners={it.owners} />;
}

const Stages = ({ stage }: { stage: number }) => (
  <ol className="stagebar" aria-label={`Stage ${stage}, ${STAGE_NAMES[stage]}`}>
    {STAGE_NAMES.map((n, i) => <li key={n} className={i <= stage ? "lit" : ""} aria-current={i === stage ? "step" : undefined}><b>{n}</b>Stage {i}</li>)}
  </ol>
);

function Report({ r, owners }: { r: StageReport; owners: { count: number; threshold: number } }) {
  return (
    <div className="group">
      <Stages stage={r.stage} />
      {r.rehearsal && <p className="note">On this account a day is shorter than a day, for trying things out. It would need real days to count.</p>}
      <p>{owners.threshold} of {owners.count} {owners.count === 1 ? "key" : "keys"} sign. A thief who has all of them could take <strong className="goldtext">{(r.exposure / 100).toLocaleString("en-US")}%</strong> today.</p>
      {([1, 2] as const).map((s) => (
        <div key={s}>
          <h3>{STAGE_NAMES[s]}</h3>
          <ul className="steps checks">
            {r.checks.filter((c) => c.stage === s).map((c) => (
              <li key={c.id} className={c.ok ? "ok" : ""}><span>{c.what}</span><b>{c.ok ? "Yes" : "Not yet"}</b>{!c.ok && <small>{c.why}</small>}</li>
            ))}
          </ul>
        </div>
      ))}
    </div>
  );
}
