<div align="center">

<a href="#see-it"><img src="./docs/assets/banner.jpg" alt="QuantaSwitch: the account is the firewall. A ruined arch under a violet moon, and a marble head cracked by golden light." width="100%"></a>

**The account is the firewall. A stolen key, a lying web page or a talked-round agent isn't enough to empty it, and neither is the quantum computer that breaks Ed25519.**

[![ci](https://github.com/harsh11067/quantaswitch/actions/workflows/ci.yml/badge.svg)](https://github.com/harsh11067/quantaswitch/actions/workflows/ci.yml)
[![watchtower](https://github.com/harsh11067/quantaswitch/actions/workflows/watchtower.yml/badge.svg)](https://github.com/harsh11067/quantaswitch/actions/workflows/watchtower.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-b9a5ff)](./LICENSE)
![Stellar Protocol 30, testnet](https://img.shields.io/badge/Stellar-Protocol%2030%20testnet-b9a5ff)

**[Open the app](https://quantaswitch.vercel.app)** · **[▶ Watch the demo video (4:22, with voice)](https://github.com/harsh11067/quantaswitch/releases/download/v4.1.0/demo.mp4)**

[Proof](./docs/PROOF.md) · [Architecture](./docs/ARCHITECTURE.md) · [The firewall](./docs/v4/README.md) · [The shield](./docs/v3/README.md) · [Rescue](./docs/v2/README.md) · [Lifeboat](./docs/LIFEBOAT.md) · [Claims](./docs/CLAIMS.md) · [Tests](./docs/TESTING.md) · [Limits](./docs/LIMITS.md)

</div>

## Why

On most accounts, whoever has the key has the money. A signature proves which key was used. It doesn't prove that the owner meant it, understood it, or was there. Most of the money stolen in recent years left with a **valid** signature. And a large quantum computer could make any Ed25519 signature it likes.

So the account itself has to judge what a signature may do. That is what we built, on chain:

- **Somebody new, or too much?** It is announced first and stays public for a day. A guardian can say no.
- **A contract that would pay somebody new?** The same. The account reads whom a call names, and the first use of every function is public.
- **New keys, new code, a rule without the firewall?** Public for longer, or not at all.
- **An asset that only calls itself USDC?** Never.
- **A page that lies about what you sign?** A second program on another device has to agree.
- **Ed25519 breaks?** The account already knows its post-quantum key, and an alarm that nobody controls tells it to switch.

It works for [OpenZeppelin's smart accounts](./docs/v4/GUARD.md) without a change to their code, for [a team's or a family's shared vault](./docs/v4/VAULT.md), for [AI agents](./docs/v4/ASSETS-AND-AGENTS.md), and partly for the ordinary `G…` accounts that people have today.

<!-- numbers:start -->
| | |
|---|---|
| **0 XLM** | is what the thief of our demo got from an account with 1,000 XLM behind the guard, although they had every owner key. [Where that ends](./docs/CLAIMS.md) |
| **12** | kinds of theft replayed against two accounts each. Stolen: 5,340 of 12,000 XLM without the shield, 42 with it |
| **163** | steps of three demos on testnet. 161 have a transaction you can open, the others are refused before they become one |
| **70** | of them are attacks and mistakes, each refused with exactly the expected error |
| **49.1 billion XLM** | guarded by Ed25519 alone on Mainnet, counted from one complete ledger |
<!-- numbers:end -->

## See it

<a href="https://github.com/harsh11067/quantaswitch/releases/download/v4.1.0/demo.mp4"><img src="./docs/assets/demo.webp" alt="Recording of the web app on testnet: a thief with every key can't rob the account, an agent is talked into a theft and refused, and a vault survives stolen keys" width="100%"></a>

[The whole video](https://github.com/harsh11067/quantaswitch/releases/download/v4.1.0/demo.mp4) is slower than this, with a voice and captions. Waiting for the network is cut out, and each cut says so. Or try it yourself: **[quantaswitch.vercel.app](https://quantaswitch.vercel.app)**, no wallet needed.

<table>
<tr>
<td width="50%"><img src="./docs/assets/firewall.jpg" alt="The Firewall page: a thief with both owner keys is refused by the account"><br><b>Firewall.</b> You are the thief, and you have every key. Rob this account.</td>
<td width="50%"><img src="./docs/assets/agents.jpg" alt="The Agents page: an agent was talked into paying a thief, and the account refused"><br><b>Agents.</b> Put any words into an agent's mouth. Or give the key to your own agent, over MCP.</td>
</tr>
<tr>
<td><img src="./docs/assets/treasury.jpg" alt="The Treasury page: a shared vault with its members, a payment and what it still needs"><br><b>Treasury.</b> A vault for a team. The more leaves in a day, the more people and time it takes.</td>
<td><img src="./docs/assets/assets.jpg" alt="The Assets page: a self-made USDC is called a lookalike"><br><b>Assets.</b> Issue your own fake USDC, and see what the account makes of it.</td>
</tr>
<tr>
<td><img src="./docs/assets/lab.jpg" alt="The Lab page: 5,340 of 12,000 XLM stolen without the shield, 42 with it"><br><b>Lab.</b> Pick a famous theft and run it again, against both accounts.</td>
<td><img src="./docs/assets/lifeboat.jpg" alt="The Lifeboat page after a rescue: 9,900 XLM are in a post-quantum account and the owner is still asleep"><br><b>Lifeboat.</b> Break Ed25519 in a simulation and carry a sleeping stranger's money to safety.</td>
</tr>
</table>

## Twelve thefts, run again

We replayed twelve attacks on testnet, each against two accounts with 1,000 XLM: one without the shield and one with it.

<!-- lab:start -->
| What happened | Reported loss | Without the shield | With it |
|---|---|---|---|
| [Coincheck](./docs/v3/REPLAY-LAB.md#coincheck), 2018-01 | $530 million | 1,000 | **0** |
| [Binance](./docs/v3/REPLAY-LAB.md#binance), 2026-10 | $6.3 billion | 100 | **40** |
| [Bybit](./docs/v3/REPLAY-LAB.md#bybit), 2025-02 | $1.46 billion | 900 | **0** |
| [Bitget](./docs/v3/REPLAY-LAB.md#bitget), 2026-09 | $388 million | 100 | **0** |
| [Drift](./docs/v3/REPLAY-LAB.md#drift), 2026-04 | $285 million | 900 | **0** |
| [Ronin](./docs/v3/REPLAY-LAB.md#ronin), 2022-03 | $540 million | 900 | **0** |
| [Address poisoning](./docs/v3/REPLAY-LAB.md#poison), 2022–2024 | $84 million, 6,633 victims | 90 | **0** |
| [Wallet drainers](./docs/v3/REPLAY-LAB.md#drainer), 2025 | $84 million in a year | 100 | **0** |
| [Spoofed simulations](./docs/v3/REPLAY-LAB.md#redpill), 2025-01 | 143 ETH in one case | 50 | **0** |
| [Talked-round agents](./docs/v3/REPLAY-LAB.md#agent), 2026 | $150,000 to $200,000 in one case | 100 | **2** |
| [Wrench attacks](./docs/v3/REPLAY-LAB.md#wrench), 2026, first half | $124 million at stake, 52 attacks | 100 | **0** |
| [Q-Day](./docs/v3/REPLAY-LAB.md#quantum) | Hasn't happened | 1,000 | **0** |
| **All 12**, of 12,000 XLM on each side | | **5,340** | **42** |
<!-- lab:end -->

This shows the mechanics and not the scale, on accounts whose day lasts seconds. We chose the attacks and wrote both sides. "Without" is an ordinary Stellar account or our own with the shield off. [Every step, what stops it and what doesn't](./docs/v3/REPLAY-LAB.md). Run it yourself: `npm run lab`, or the **Lab** page.

## What it does

| | |
|---|---|
| **Guard** | The firewall as a policy for [OpenZeppelin smart accounts](./docs/v4/GUARD.md). A daily budget, announcements for everything else, guardians who can stop but never spend, a haven, a breaker. One contract for everybody, without an owner |
| **Vault** | [Money that no single key can take](./docs/v4/VAULT.md), for a team, a protocol's admin rights or a family. One person can stop it and bring it home. If the owners fall silent for good, their heirs get it in stages, and one sign of life ends that |
| **Agents** | A key with a mandate: whom it may pay, how much, until when. An MCP server gives it to any agent. A tripwire lies next to it for intruders |
| **Asset Passport** | [Several attesters](./docs/v4/ASSETS-AND-AGENTS.md) say which USDC is the real one. We counted 610 others on Mainnet with that name or one that looks like it |
| **Second pair of eyes** | [`qs-verify`](./docs/v3/VERIFIER.md), a separate Rust program for another device, reads the request itself. The account refuses dangerous ones without its signature |
| **Signed outcomes** | "At most 40 XLM leave, at least 39 USDC arrive." The contract compares real balances. Works for ordinary accounts, too |
| **Armed account** | A smart account stores the hash of an ML-DSA key today. Ed25519 keeps working for small payments. Changing the account already needs the post-quantum key |
| **Quantum Canary** | A bounty behind an Ed25519 key that **nobody knows**, made from a published string (RFC 9380). A valid signature means that Ed25519 is broken. Every subscribed account then refuses Ed25519, with no oracle and no admin. A second canary covers P-256, the curve in passkeys |
| **The switch** | Classical → Armed → Hybrid → PostQuantum. The last step deletes the Ed25519 key on chain |
| **Rescue** | For when a thief already holds a key. Small amounts leave at once, everything else waits in public for hours or days. A colder key can call it off, and in an emergency the money can go to one place only: your haven |
| **Two-key mode** | Money for strangers needs two different keys. A stolen Ed25519 key alone takes **nothing**, even if nobody is watching |
| **Lifeboat** | For ordinary `G…` accounts, today. When a canary trips, anyone can carry the money to the owner's post-quantum account, and nowhere else |
| **Shield** | The first payment to an address waits in public. The owner signs *outcomes*, "at most 40 XLM leave, at least 39 USDC arrive", and the account compares its real balances. It freezes itself when too much leaves at once. [Version 3](./docs/v3/README.md) |
| **Release Guard** | An account checks every upgrade against its own rules and stays on its old code if they are broken. A replay of 21,336 requests lists every "no" that became a "yes" |
| **Break-glass** | A one-time key made only of SHA-256, written down as 24 words. It still works if lattice cryptography falls too |
| **Watchtower** | Freezes, rescues and warns, by fixed rules. It can send money nowhere but to the haven. A backup runs [on GitHub](./.github/workflows/watchtower.yml), so it doesn't depend on one computer |
| **Post-quantum add-ons** | An ML-DSA signer and canary protection for OpenZeppelin accounts |

## Try it

**[Open the app](https://quantaswitch.vercel.app)** in your browser. It needs no wallet, and every account in it is a real one on testnet.

Or run it all yourself, with Node 22.13 or newer. No secrets, no local network.

```bash
git clone https://github.com/harsh11067/quantaswitch quantaswitch && cd quantaswitch
npm ci
npm run verify     # checks every claim against testnet, read-only
npm run app        # the web app, on http://localhost:5173
```

Good first steps in the app: **Firewall**, rob an account whose keys you all have. **Agents**, talk one into a theft. **Lab**, replay a famous one. **Rescue**, hand over the key. **Lifeboat**, put someone to sleep. Or **My account**, create a test account and attack it yourself. It also works with [your own Freighter wallet](./docs/WALLET.md), now called Varial.

<details>
<summary><b>More commands</b></summary>

```bash
npm run demo              # about 2 minutes: the whole ceremony and every attack, with fresh keys
npm run demo:v2           # about 8 minutes: thefts, a bad release, a dispute, two sleeping owners
npm run lab               # about 4 minutes: twelve thefts, with and without the shield
npm run demo:v4           # about 6 minutes: the guard, a team's vault, an estate, 33 attacks on them
npm run drill:backup      # about 80 seconds: a tower that was never told about an account saves it
npm run drill:sentinel    # about a minute: the watchtower against a real theft
npm run drill:warden      # about 3 minutes: the watchtower calls off a theft from a guarded account

npm run quanta -- init                      # an account from the command line, armed with ML-DSA-65
npm run quanta -- scan <any address>        # how exposed is it?
npm run quanta -- migrate begin             # and then: migrate finalize
npm run quanta -- guard <C…>                # what does this account allow, and what does it lack?
npm run quanta -- asset <CODE:G…>           # is this the real one?
npm run agent                               # a wallet with a purpose, for an AI agent

npm run setup             # Rust 1.93.0 and Stellar CLI 30.1.0, for contract work
npm run contracts:build && npm run contracts:test
npm test
```

The services `npm run sponsor`, `npm run watchtower` and `npm run radar` work without configuration. Options are in [`.env.example`](./.env.example). For alerts on Telegram, put a bot token in `.env` and run `npm run telegram:link`.

</details>

## How it fits together

```mermaid
flowchart LR
  user([Owner]) --> app[Web app and CLI]
  bot([AI agent]) --> mcp[MCP server]
  app --> sdk[TypeScript SDK]
  mcp --> guarded
  sdk --> guarded[OpenZeppelin account<br/>with the guard]
  sdk --> vault[Shared vault]
  sdk --> own[Our own account<br/>queue, haven, shield]
  sdk --> boat[Lifeboat for G accounts]
  kernel[[Policy kernel<br/>one place for decisions]] --- guarded
  kernel --- vault
  passport[(Asset passport)] --> guarded
  eyes[qs-verify<br/>on another device] -->|co-signs what it has read| guarded
  eyes --> own
  canary{{Quantum Canary<br/>Ed25519 and P-256}} --> own
  canary --> boat
  tower[Watchtower<br/>and its backup on GitHub] --> guarded
  tower --> own
  tower --> boat
  guarded --> haven[(Haven<br/>post-quantum key, offline)]
  vault --> haven
  own --> haven
  boat --> haven
```

| Folder | What is in it |
|---|---|
| [`contracts/`](./contracts) | Sixteen Soroban contracts in Rust, the policy kernel, and their test suite |
| [`packages/`](./packages) | SDK, client for the guard and the vault, MCP server for agents, watchtower, radar, fee sponsor, command line, the Replay Lab |
| [`app/`](./app) | The web app |
| [`tools/`](./tools), [`releases/`](./releases) | The verifier `qs-verify`, the replay of old code against new code, and the count of every Mainnet account |
| [`fuzz/`](./fuzz), [`vectors/`](./vectors) | Fuzz targets, and test vectors shared by TypeScript, Rust and the Soroban host |
| [`docs/`](./docs) | Everything written, with [an index](./docs/README.md) |

## How exposed is Stellar?

We counted all 11,351,113 classic accounts on Mainnet, from the complete state of ledger 66,159,231 (closed 2026-12-24 04:46 UTC).

| | Accounts | XLM |
|---|---|---|
| **Ed25519 alone can move it** | 11,196,551 | 49,143,984,181 |
| … of which nothing sent since Protocol 19 (June 2022) | 8,393,886 | 15,718,971,663 |
| … of which the 100 largest accounts | 100 | 35,807,770,425 |
| No signature can move it any more, mostly the 2019 burn | 153,451 | 55,443,619,132 |

So Ed25519 alone guards more than 99.99% of the XLM that classic accounts can still move. The second row matters most for Stellar's open question about dormant accounts: their owners may never come back to migrate.

Not counted: XLM inside contracts, claimable balances, offers and pools, and all other assets. "Nothing sent" means the account's sequence number hasn't changed since; it may have received payments. To repeat the count, run `npm run exposure:index` (needs Rust, downloads about 5 GB). The numbers are in [`exposure-index.json`](./exposure-index.json).

## Add it to an OpenZeppelin account

```ts
const pq = ozMlDsa(d.mldsa_verifier, PqKey.random());
const policy = canaryPolicyParams({
  canaries: [d.canary_ed25519, d.canary_p256],
  pq_verifiers: [d.mldsa_verifier],
  threshold: 1,       // while the canaries live, any one signer is enough
  pq_threshold: 1,    // after a trip, only an ML-DSA signer counts
});
```

The full example is [`app/src/snippets/openzeppelin.ts`](./app/src/snippets/openzeppelin.ts). It runs with `npx tsx`. Install the policy on **every** rule that a classical key can satisfy, because an attacker picks the weakest rule.

## Security

Report a weakness [in private](https://github.com/harsh11067/quantaswitch/security/advisories/new). [SECURITY.md](./SECURITY.md) says what counts, and [AUDIT.md](./docs/AUDIT.md) is the package for whoever audits this: scope, invariants, trust assumptions, known issues, and how to run every check.

The most important limits, and [all of them here](./docs/LIMITS.md):

- No independent audit, and no Mainnet deployment.
- Only the account's own authorization is post-quantum. Stellar's fee payers and consensus still use Ed25519.
- A canary notices an attacker who claims the bounty. A silent one never trips it. Two-key mode and the finished switch protect without it, the Lifeboat doesn't.
- A thief with every key of a guarded account can still pay people you already pay, up to the day's budget. A payment to anybody else leaves after a public day unless someone calls it off, so somebody has to look.
- The attesters, auditors and guardians in our demos are all ours. The contracts take anybody.
- An ordinary `G…` account can't be made safe from the inside until the protocol allows other signers. The Lifeboat gets the money out, if it leaves before the attacker comes.

## Prior art and credits

- Stellar's ML-DSA account example (CAP-87 host functions, sizes, context, re-simulation).
- Strongroom and mldsa-smart-account-demo: ML-DSA vaults/accounts in this hackathon. QuantaSwitch adds the canary, pre-commitment phases, guardians with veto, hash-based break-glass, capped sessions and a migration planner.
- Nebula (SCF): XMSS hash-based wallet on Stellar.
- Sattath & Wyborski, *Protecting Quantum Procrastinators with Signature Lifting* (quantum canaries concept).
- `@noble/post-quantum`, `@noble/curves` by Paul Miller. OpenZeppelin Stellar Contracts.
- The web app's 3D scene uses three.js and GSAP. See [`app/readme.md`](./app/readme.md).

## License

[Apache-2.0](./LICENSE). Contributions are welcome: [CONTRIBUTING.md](./CONTRIBUTING.md). All code here was written during the submission period of Stellar Hacks: Full Orbit, which the commit history shows.
