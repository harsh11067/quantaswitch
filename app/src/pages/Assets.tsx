import { useState } from "react";
import lookalikes from "../../../vectors/lookalikes.json";
import { Id, Status, TxLink } from "../console/ui.tsx";
import { type Count, REAL, type Verdict, check, countOnMainnet, counterfeit, foldTicker, spellings, words } from "../lib/assets.ts";
import { short } from "../lib/config.ts";
import { arena, newArena } from "../lib/firewall.ts";
import { meaning } from "../lib/errors.ts";
import { run, useStore } from "../lib/store.ts";
import { Page, type PageProps } from "./Page.tsx";
import { REFUSALS } from "@quantaswitch/guard";

const n = (x: number) => x.toLocaleString("en-US");
const day = new Date(lookalikes.counted_at).toLocaleDateString("en-GB", { day: "numeric", month: "long", timeZone: "UTC" });

export default function Assets({ look, ready }: PageProps) {
  return (
    <Page
      title="Anybody can issue a USDC" look={look} ready={ready} view={["address", 0.6]}
      lead={`On Stellar's Mainnet, ${n(lookalikes.assets.USDC.others)} other assets use the name of USDC or one that looks like it. The name is all that many screens show. The asset passport tells your account which one it is about to touch.`}
    >
      <Forge />
      <Lookup />
      <Mainnet />
      <div className="cols">
        <section className="panel">
          <h2>How one gets a passport</h2>
          <p>Attesters look at the issuer's own website and check that it names exactly this issuer. The hash of what they saw goes on the chain, so that anybody can check it later. It takes several of them, and one can warn everybody else.</p>
          <p>Whatever then has the same name, or one that reads the same in a hurry, is a lookalike. A guarded account never touches it, not even if you sign.</p>
        </section>
        <section className="panel">
          <h2>What you still have to believe</h2>
          <p>The attesters. On testnet both of them are ours, so this passport shows how it works and proves nothing about anybody. The contract lets you name your own.</p>
          <p>A passport says who issued an asset. It doesn't say that the issuer is honest, or that the asset is worth anything.</p>
        </section>
      </div>
    </Page>
  );
}

const Stamp = ({ v }: { v: Verdict }) => (
  <div className="stamp" data-look={v.look} data-testid="verdict">
    <b>{v.symbol.split(":")[0]}</b>
    <div>
      <p className="goldtext">{v.look === "verified" ? "Verified" : v.look === "lookalike" ? "A lookalike" : v.look === "flagged" ? "Warned about" : "Unknown"}</p>
      <p>{words[v.look]}</p>
      <Id id={v.token} />
      {v.record?.domain && <p className="small">Named by {v.record.domain}. {v.votes.length} {v.votes.length === 1 ? "attester has" : "attesters have"} looked: {v.votes.map((x) => `${short(x.by)} ${x.warns ? "warns" : "vouches"}`).join(", ")}.</p>}
    </div>
  </div>
);

function Forge() {
  const { busy } = useStore();
  const [code, setCode] = useState("USDC");
  const [mine, setMine] = useState<Verdict>();
  const [real, setReal] = useState<Verdict>();
  const [bought, setBought] = useState<{ tx: string; error: string }>();
  const folded = foldTicker(code.trim());
  const go = () => {
    setBought(undefined);
    setMine(undefined);
    void run("Getting a throwaway payer", async () => {
      const token = await counterfeit(code.trim());
      const [a, b] = await Promise.all([check(token), check(REAL)]);
      setMine(a);
      setReal(b);
    }, "forge");
  };
  const buy = () => void run("Building a guarded account that wants to buy it", async () => {
    const a = arena() ?? (await newArena(100));
    setBought(await a.buy(mine!.token));
  }, "forge");
  return (
    <section className="panel wide" data-testid="forge">
      <h2>Make a fake one</h2>
      <p>It takes ten seconds and nobody's permission. Choose any name. If it reads like USDC, the passport notices.</p>
      <form onSubmit={(e) => { e.preventDefault(); go(); }}>
        <div className="field">
          <label htmlFor="code">Its name</label>
          <input id="code" className="in ticker" maxLength={12} autoComplete="off" spellCheck={false} value={code} onChange={(e) => setCode(e.target.value)} />
        </div>
        <p className="small" aria-live="polite">{code.trim() ? (folded === foldTicker("USDC") ? `In a hurry, this reads as USDC. There are ${n(spellings("USDC").length)} such spellings.` : "This doesn't read as USDC. Try USDC, or U5DC, or usdc.") : "\u00a0"}</p>
        <div><button type="submit" className="btn gold" disabled={!!busy || !code.trim()}>Issue it on testnet</button></div>
      </form>
      <Status at="forge" />
      {mine && real && (
        <>
          <div className="cols two"><Stamp v={mine} /><Stamp v={real} /></div>
          {mine.look === "lookalike" && (
            <div className="group">
              <p>Now let an account with the guard buy it at a good price. Both of its owners sign.</p>
              <div><button type="button" className="btn solid" disabled={!!busy} onClick={buy}>Buy it with both keys</button></div>
              {bought && <p className="note good" role="status">Refused on chain. {REFUSALS[bought.error] ?? meaning(bought.error)} <TxLink hash={bought.tx} /></p>}
            </div>
          )}
        </>
      )}
    </section>
  );
}

function Lookup() {
  const { busy } = useStore();
  const [text, setText] = useState("");
  const [v, setV] = useState<Verdict>();
  const look = (t: string) => {
    setText(t);
    setV(undefined);
    void run("Asking the passport", async () => setV(await check(t)), "lookup");
  };
  return (
    <section className="panel wide" data-testid="lookup">
      <h2>Look one up</h2>
      <form onSubmit={(e) => { e.preventDefault(); look(text); }}>
        <div className="field">
          <label htmlFor="asset">An asset on testnet</label>
          <input id="asset" className="in" placeholder="USDC:G…, or the token's contract, C…" autoComplete="off" spellCheck={false} value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <div className="row">
          <button type="submit" className="btn line" disabled={!!busy || !text.trim()}>Ask</button>
          <button type="button" className="link small" disabled={!!busy} onClick={() => look(REAL)}>Try Circle's USDC</button>
        </div>
      </form>
      <Status at="lookup" />
      {v && <Stamp v={v} />}
    </section>
  );
}

const RECORDED = Object.entries(lookalikes.assets).map(([code, a]) => ({ code, others: a.others, trusted: a.accounts_that_trust_another_one }));

function Mainnet() {
  const { busy } = useStore();
  const [code, setCode] = useState("USDC");
  const [c, setC] = useState<Count>();
  return (
    <section className="panel wide" data-testid="mainnet">
      <h2>How many are out there?</h2>
      <p>Counted on Mainnet on {day}, with every spelling that reads the same.</p>
      <div className="figures">
        {RECORDED.map((r) => <div key={r.code}><p className="big-figure">{n(r.others)}</p><p>others called {r.code}, with {n(r.trusted)} trustlines</p></div>)}
      </div>
      <p className="small">{lookalikes.note}</p>
      <form className="group" onSubmit={(e) => { e.preventDefault(); setC(undefined); void run("Asking Stellar's Horizon server", async () => setC(await countOnMainnet(code.trim())), "mainnet"); }}>
        <div className="field">
          <label htmlFor="count">Count any name now, spelled exactly like this</label>
          <input id="count" className="in" maxLength={12} autoComplete="off" spellCheck={false} value={code} onChange={(e) => setCode(e.target.value)} />
        </div>
        <div><button type="submit" className="btn line" disabled={!!busy || !code.trim()}>Count</button></div>
      </form>
      <Status at="mainnet" />
      {c && (
        <div className="group" role="status">
          <p><strong className="goldtext">{c.complete ? "" : "More than "}{n(c.assets)} {c.assets === 1 ? "asset is" : "assets are"}</strong> called {c.code} on Mainnet right now{c.assets ? `, with ${n(c.trusted)} trustlines together. The most used:` : "."}</p>
          <ul className="steps">{c.top.map((a) => <li key={a.issuer}><span><span className="mono">{short(a.issuer)}</span>{a.domain && ` says it belongs to ${a.domain}`}</span><span className="num">{n(a.accounts)}</span></li>)}</ul>
          {c.top.some((a) => a.domain) && <p className="small">An issuer can claim any domain. It counts only if the domain names the issuer, too.</p>}
        </div>
      )}
    </section>
  );
}
