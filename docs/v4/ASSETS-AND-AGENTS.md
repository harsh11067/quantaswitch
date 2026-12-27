# Fake assets, agents, and deals by their outcome

## Is this the real USDC?

Anybody can issue an asset called USDC on Stellar. We asked Mainnet's Horizon on 2026-12-27 for every asset whose name looks like one of these:

| Name | Other assets with that name, or one that looks like it | Accounts that hold a trustline to them |
|---|---|---|
| USDC | 610 | 119,299 |
| EURC | 112 | 15,492 |
| XLM | 947 | 189,158 |

Another asset with the same name isn't always a fraud. It is always another asset. The **Assets** page repeats this count for any name.

`asset-passport` keeps what several attesters say about an asset. It derives the asset's address from its code and issuer, so nobody can vouch for one and mean another.

- **Verified:** enough attesters vouch for it, all of them say whose it is and mean the same domain, and none warns. The ticker is then protected.
- **Lookalike:** any other token whose ticker looks the same to a hurried eye, like `U5DC`, or has a letter outside ASCII in it. Nobody has to find and report it first, and a single attester can't cover for it.
- **Flagged:** enough attesters warn of it.
- **Unknown:** too few vouch for it, or one of them has a doubt about an asset that was verified.

A vote counts for half a year unless it is renewed. The attesters change only by their own majority and after a public notice. An account behind [the guard](./GUARD.md) that has chosen a passport refuses to deal with a fake, whatever its owner has signed.

**What an attester looks at.** A name proves nothing, and neither does an issuer who points at a famous domain: anybody can set that. What counts is that the *domain* names the issuer.

```bash
npm run quanta -- asset USDC:G…                      # what the attesters say. Fails for a fake
npm run quanta -- attest USDC:G… issuer.example      # does that site name it?
ATTESTER_SECRET=S… npm run quanta -- attest USDC:G… issuer.example --out evidence.json
```

The three attesters of the deployed passport are ours. Two of them vouch for Circle's testnet USDC, one on evidence from Circle's documentation, the other from the list of Stellar's own test anchor. Both are in [`evidence/`](./evidence). A real passport needs attesters who don't know each other.

## An agent gets a purpose, not a key

Software that reads web pages can be talked into anything. So its key gets a mandate on chain: one token, a limit for each payment and each day, whom it may pay, which functions it may call, and an end.

`npm run agent` is an MCP server for any agent that speaks it. It has two tools, `mandate` and `pay`, and refuses to start with an owner's key. The program is no safeguard, on purpose: an agent that goes around it with the same key gets the same answers, because the account gives them.

```json
{ "mcpServers": { "quantaswitch": {
  "command": "node", "args": ["/path/to/quantaswitch/packages/agent/src/main.ts"],
  "env": { "QS_ACCOUNT": "C…", "QS_AGENT_KEY": "S…", "QS_RULE": "1" }
} } }
```

This needs Node 22.18 or newer. The **Agents** page in the app builds an account and an agent key, and fills this in for you. We tested the server with the official MCP clients, versions 1 and 2.

**A tripwire** is a secret that lies next to the agent's key, where only an intruder would look. Whoever shows it to the guard ends the agent and freezes the account. A key that nobody should ever use works as a trap in the same way, and looks like any other on chain.

**An agent's calls** follow the same rules as its payments: only functions that its mandate names, with the code that they had on that day, and only with people and tokens that the mandate names. Whom the owner knows is none of its business.

## Signed for the outcome

`outcome` works for every Stellar account, also an ordinary `G…` one, and needs no setup. You sign the calls together with bounds: "at most 40 XLM leave, at least 39 USDC arrive". The contract makes the calls and compares your balances. If a bound is broken, nothing has happened, whatever a simulation had shown. It holds nothing, stores nothing and has no owner.

Rows G9 to G9e in [PROOF.md](../PROOF.md) show it with a market that turns crooked between signing and landing.

## What this can't do

- **An agent can still waste its mandate.** Inside the limits it spends your money on whatever it was talked into.
- **A planted key is noticed only when a payment with it succeeds.** What it may pay is bait.
- **The passport is as honest as its attesters.** An issuer whose website was taken over can fool them.
- **A first payment in a fake asset to you** can't be refused by anybody. The guard stops you from giving something for it.
- **`outcome` weighs only the assets you name.** Name everything you hold that the calls could touch.
- It isn't audited, and it runs on testnet.
