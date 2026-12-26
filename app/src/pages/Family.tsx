import { ROLE } from "@quantaswitch/guard";
import { useState } from "react";
import { Status } from "../console/ui.tsx";
import { walletAddress } from "../lib/account.ts";
import { run, useStore } from "../lib/store.ts";
import { type Wishes, create, problems, rehearseFamily } from "../lib/treasury.ts";
import { Legacy } from "./Legacy.tsx";
import { Choice, Page, type PageProps } from "./Page.tsx";
import { VaultConsole } from "./VaultConsole.tsx";

const AT = "family";
const go = (id: string) => void (location.hash = `#/family/${id}`);

export default function Family({ look, ready, param }: PageProps) {
  return (
    <Page
      title="For the day you don't come back" look={look} ready={ready} view={["stellar", 0.5]}
      lead="A key that dies with its owner takes the money with it. A key that a family keeps in a drawer can be stolen from it. This vault needs neither: it listens for you, and it asks out loud before it hands anything on."
    >
      {param ? <VaultConsole key={param} id={param} home="family" /> : <Begin />}
      <div className="cols">
        <section className="panel">
          <h2>Four steps, and one tap undoes them</h2>
          <dl className="stages">
            <dt>Silence</dt><dd>Months without a sign of life. Every payment and every tap counts as one.</dd>
            <dt>A call</dt><dd>An heir says that it is time. From then on everybody can see it, and any owner can end it.</dd>
            <dt>Agreement</dt><dd>One heir isn't enough. A second heir or a friend has to agree.</dd>
            <dt>In parts</dt><dd>A quarter first. The rest later, in case you were only far away.</dd>
          </dl>
        </section>
        <section className="panel">
          <h2>What the heirs hold today</h2>
          <p>Nothing. They have no key to your money, so nobody can steal one from them or threaten them for it. They can see what they are promised, because the chain is public. If that is a problem, don't use this.</p>
          <p className="small">This isn't a testament. A court may see things differently from a contract, so talk to a notary as well.</p>
        </section>
      </div>
      <Legacy />
    </Page>
  );
}

function Begin() {
  const { busy } = useStore();
  const [way, setWay] = useState<"play" | "own">("play");
  const [address, setAddress] = useState("");
  return (
    <section className="panel wide" data-testid="begin">
      <Choice label="How do you want to begin?" options={[["play", "Live through it in three minutes"], ["own", "Make your own"]]} value={way} onChange={setWay} />
      {way === "play" ? (
        <>
          <h2>You, two children and a friend</h2>
          <p>This opens a vault with 400 test XLM. Mia gets 60 percent and Tom 40. You fall silent, the children speak up, and you decide whether you come back in time. A day lasts 24 seconds.</p>
          <div className="row">
            <button type="button" className="btn gold" disabled={!!busy} onClick={() => void run("Getting a throwaway payer", async () => go(await rehearseFamily()), AT)}>Open the vault</button>
            <span className="small">About half a minute.</span>
          </div>
        </>
      ) : <Own />}
      <Status at={AT} />
      <form className="group" onSubmit={(e) => { e.preventDefault(); go(address.trim()); }}>
        <div className="field">
          <label htmlFor="open">Or open one that exists</label>
          <input id="open" className="in" placeholder="C…" autoComplete="off" spellCheck={false} value={address} onChange={(e) => setAddress(e.target.value)} />
        </div>
        <div><button type="submit" className="btn line" disabled={address.trim().length !== 56}>Open it</button></div>
      </form>
    </section>
  );
}

const SILENCE = [["180", "6 months"], ["365", "1 year"], ["730", "2 years"]] as const;

function Own() {
  const { busy } = useStore();
  const [me, setMe] = useState("");
  const [friend, setFriend] = useState("");
  const [heirs, setHeirs] = useState([{ who: "", share: "50" }, { who: "", share: "50" }]);
  const [silent, setSilent] = useState<"180" | "365" | "730">("365");
  const [real, setReal] = useState<"real" | "fast">("real");
  const wishes: Wishes = {
    members: [{ name: "", who: me, roles: ROLE.initiator | ROLE.approver | ROLE.admin }, ...(friend.trim() ? [{ name: "", who: friend, roles: ROLE.freezer }] : [])],
    small: 1_000, large: 1_000, haven: "", adminApprovals: 1, real: real === "real",
    will: { heirs: heirs.map((h) => ({ who: h.who.trim(), bps: Math.round(Number(h.share) * 100) || 0 })), silent_days: real === "real" ? Number(silent) : 2, contest_days: real === "real" ? 30 : 1, confirms: Math.min(2, heirs.length + (friend.trim() ? 1 : 0)) },
  };
  const wrong = problems(wishes);
  const change = (i: number, h: Partial<(typeof heirs)[number]>) => setHeirs(heirs.map((x, k) => (k === i ? { ...x, ...h } : x)));
  return (
    <form onSubmit={(e) => { e.preventDefault(); void run("Getting a throwaway payer", async () => go(await create(wishes)), AT); }}>
      <h2>Your own</h2>
      <div className="field">
        <label htmlFor="me">Your account</label>
        <input id="me" className="in" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={me} onChange={(e) => setMe(e.target.value)} />
        <div><button type="button" className="link small" disabled={!!busy} onClick={() => void run("Answer your wallet's window", async () => setMe(await walletAddress()), AT)}>Take it from my wallet</button></div>
      </div>
      {heirs.map((h, i) => (
        <div className="cols two" key={i}>
          <div className="field"><label htmlFor={`heir-${i}`}>Heir {i + 1}</label><input id={`heir-${i}`} className="in" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={h.who} onChange={(e) => change(i, { who: e.target.value })} /></div>
          <div className="field"><label htmlFor={`share-${i}`}>Share in percent</label><input id={`share-${i}`} className="in" inputMode="decimal" value={h.share} onChange={(e) => change(i, { share: e.target.value })} /></div>
        </div>
      ))}
      <div className="row">
        {heirs.length < 8 && <button type="button" className="btn line small" onClick={() => setHeirs([...heirs, { who: "", share: "" }])}>Add an heir</button>}
        {heirs.length > 1 && <button type="button" className="link small" onClick={() => setHeirs(heirs.slice(0, -1))}>Remove the last one</button>}
      </div>
      <div className="field">
        <label htmlFor="friend">A friend who can agree or stop, and gets nothing</label>
        <input id="friend" className="in" placeholder="G… or C…, if you want one" autoComplete="off" spellCheck={false} value={friend} onChange={(e) => setFriend(e.target.value)} />
      </div>
      {real === "real" && <Choice label="How much silence?" options={SILENCE} value={silent} onChange={setSilent} />}
      <Choice label="How long is a day?" options={[["real", "A real day"], ["fast", "24 seconds, to try it out"]]} value={real} onChange={setReal} />
      {real === "real" && <p className="small">After the silence you are called for 30 days before anything moves.</p>}
      {wrong.length > 0 && <ul className="small wrong" aria-label="What is still missing">{wrong.map((w) => <li key={w}>{w}</li>)}</ul>}
      <div><button type="submit" className="btn solid" disabled={!!busy || wrong.length > 0}>Create the vault</button></div>
    </form>
  );
}
