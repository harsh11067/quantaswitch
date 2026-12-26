import { ROLE } from "@quantaswitch/guard";
import { useState } from "react";
import { Status } from "../console/ui.tsx";
import { walletAddress } from "../lib/account.ts";
import { run, useStore } from "../lib/store.ts";
import { type NewMember, ROLE_WORDS, type Wishes, create, problems, rehearseTeam } from "../lib/treasury.ts";
import { Choice, Page, type PageProps } from "./Page.tsx";
import { VaultConsole } from "./VaultConsole.tsx";

const AT = "treasury";

export default function Treasury({ look, ready, param }: PageProps) {
  return (
    <Page
      title="Nobody empties it alone" look={look} ready={ready} view={["ceremony", 0.55]}
      lead="A vault for people who look after money together. Every request is public before it happens, somebody else has to agree, and one person whose only job is to say no can stop all of it."
    >
      {param ? <VaultConsole key={param} id={param} home="treasury" /> : <Begin />}
      <div className="cols">
        <section className="panel">
          <h2>What a thief needs</h2>
          <dl className="stages">
            <dt>One key</dt><dd>Gets nothing. Nobody approves what they started.</dd>
            <dt>Two</dt><dd>Can pay people the vault has paid before, up to the first level. Anybody new needs a reader and a day in public.</dd>
            <dt>All admins</dt><dd>Can rewrite the rules, after two days in which any freezer can stop it and bring everything to the haven.</dd>
          </dl>
        </section>
        <section className="panel">
          <h2>What it can't do for you</h2>
          <p>If the people who approve don't read, they are one person. If every member is on the same phone chain, so is the thief.</p>
          <p>The vault's code has had no independent audit. It is on testnet, and that is where it belongs until somebody has.</p>
        </section>
      </div>
    </Page>
  );
}

const go = (id: string) => void (location.hash = `#/treasury/${id}`);

function Begin() {
  const { busy } = useStore();
  const [way, setWay] = useState<"play" | "own">("play");
  const [address, setAddress] = useState("");
  return (
    <section className="panel wide" data-testid="begin">
      <Choice label="How do you want to begin?" options={[["play", "Try it with six people"], ["own", "Make one for your team"]]} value={way} onChange={setWay} />
      {way === "play" ? (
        <>
          <h2>Six people, 1,000 test XLM</h2>
          <p>Anna starts payments. Ben and Cleo approve them. Dora looks after the rules, Vera reads what the others sign, and Fred can only say no. You play all six, on a real vault on testnet.</p>
          <div className="row">
            <button type="button" className="btn gold" disabled={!!busy} onClick={() => void run("Getting a throwaway payer", async () => go(await rehearseTeam()), AT)}>Open the vault</button>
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

const ROLES = Object.entries(ROLE).map(([id, bit]) => [bit, ROLE_WORDS[id]!] as const);

function Own() {
  const { busy } = useStore();
  const [members, setMembers] = useState<NewMember[]>([
    { name: "", who: "", roles: ROLE.initiator | ROLE.approver | ROLE.admin }, { name: "", who: "", roles: ROLE.approver | ROLE.admin }, { name: "", who: "", roles: ROLE.freezer },
  ]);
  const [small, setSmall] = useState("100");
  const [large, setLarge] = useState("1000");
  const [haven, setHaven] = useState("");
  const [real, setReal] = useState<"real" | "fast">("fast");
  const change = (i: number, m: Partial<NewMember>) => setMembers(members.map((x, k) => (k === i ? { ...x, ...m } : x)));
  const approvers = members.filter((m) => m.roles & ROLE.approver).length;
  const admins = members.filter((m) => m.roles & ROLE.admin).length;
  const wishes: Wishes = {
    members, small: Number(small) || 0, large: approvers > 2 ? Number(large) || 0 : 0, haven, real: real === "real",
    // As many as can be asked for, up to two: nobody agrees to their own change.
    adminApprovals: Math.max(1, Math.min(2, admins - (approvers > 1 ? 1 : 0))),
  };
  const wrong = problems(wishes);
  return (
    <form onSubmit={(e) => { e.preventDefault(); void run("Getting a throwaway payer", async () => go(await create(wishes)), AT); }}>
      <h2>Your own vault</h2>
      <p>Each member signs with their own wallet later. They need an account on testnet, because they pay their own fees.</p>
      {members.map((m, i) => (
        <fieldset key={i} className="member">
          <legend>Member {i + 1}</legend>
          <div className="cols two">
            <div className="field"><label htmlFor={`name-${i}`}>Name, for your screen only</label><input id={`name-${i}`} className="in" autoComplete="off" value={m.name} onChange={(e) => change(i, { name: e.target.value })} /></div>
            <div className="field"><label htmlFor={`who-${i}`}>Address</label><input id={`who-${i}`} className="in" placeholder="G… or C…" autoComplete="off" spellCheck={false} value={m.who} onChange={(e) => change(i, { who: e.target.value })} /></div>
          </div>
          <div className="row roles">
            {ROLES.map(([bit, name]) => (
              <label key={bit} className="check"><input type="checkbox" checked={(m.roles & bit) !== 0} onChange={(e) => change(i, { roles: e.target.checked ? m.roles | bit : m.roles & ~bit })} /><span>{name}</span></label>
            ))}
          </div>
          <div className="row">
            <button type="button" className="link small" disabled={!!busy} onClick={() => void run("Answer your wallet's window", async () => change(i, { who: await walletAddress() }), AT)}>Take it from my wallet</button>
            {members.length > 1 && <button type="button" className="link small" onClick={() => setMembers(members.filter((_, k) => k !== i))}>Remove</button>}
          </div>
        </fieldset>
      ))}
      {members.length < 16 && <div><button type="button" className="btn line small" onClick={() => setMembers([...members, { name: "", who: "", roles: ROLE.approver }])}>Add a member</button></div>}
      <div className="cols two">
        <div className="field"><label htmlFor="small">XLM a day with one approval</label><input id="small" className="in" inputMode="numeric" value={small} onChange={(e) => setSmall(e.target.value)} /></div>
        {approvers > 2 && <div className="field"><label htmlFor="large">XLM a day with two, after a day</label><input id="large" className="in" inputMode="numeric" value={large} onChange={(e) => setLarge(e.target.value)} /></div>}
      </div>
      <div className="field">
        <label htmlFor="haven">The haven, where a freezer can bring everything</label>
        <input id="haven" className="in" placeholder="G… or C…, kept away from everybody's phone" autoComplete="off" spellCheck={false} value={haven} onChange={(e) => setHaven(e.target.value)} />
      </div>
      <Choice label="How long is a day?" options={[["fast", "40 seconds, to try it out"], ["real", "A real day"]]} value={real} onChange={setReal} />
      {wrong.length > 0 && <ul className="small wrong" aria-label="What is still missing">{wrong.map((w) => <li key={w}>{w}</li>)}</ul>}
      <div><button type="submit" className="btn solid" disabled={!!busy || wrong.length > 0}>Create the vault</button></div>
    </form>
  );
}
