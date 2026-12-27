# QuantaSwitch: submission

**▶ [Watch the demo video (3:16)](https://github.com/harsh11067/quantaswitch/releases/download/v4.0.0/demo.mp4)**

[![Recording of the web app on testnet](./assets/demo.webp)](https://github.com/harsh11067/quantaswitch/releases/download/v4.0.0/demo.mp4)

Everything a judge needs on one page. Every claim here can be checked, and the last sections say what is not done.

| | |
|---|---|
| **Name** | QuantaSwitch |
| **In one line** | The account is the firewall: a stolen key, a lying page or a talked-round agent isn't enough to empty it, and neither is the quantum computer that breaks Ed25519. |
| **Event** | Stellar Hacks: Full Orbit |
| **Code** | <https://github.com/harsh11067/quantaswitch> (Apache-2.0) |
| **Network** | Stellar testnet, Protocol 30 |
| **Video** | [Three minutes, no sound, with captions](https://github.com/harsh11067/quantaswitch/releases/download/v4.0.0/demo.mp4), recorded from the real app on testnet |
| **Check it in one command** | `npm ci && npm run verify` |

## The problem

On most accounts, whoever has the key has the money. A signature proves which key was used. It doesn't prove that the owner meant it, understood it, or was there. Most of the money stolen in recent years left with a valid signature. And a large quantum computer could make any Ed25519 signature it likes: we counted all 11,351,113 classic accounts on Mainnet, and Ed25519 alone guards 49.1 billion XLM.

So the account itself has to judge what a signature may do.

## The firewall, for everybody's accounts

1. **For OpenZeppelin's smart accounts,** `quanta-guard` is a policy. Their code stays untouched. Known payees within a daily budget are paid at once. Everything else is announced and stays public for a day or more, and a guardian can call it off. [How it works](./v4/GUARD.md).
2. **For teams, protocols and families,** `quanta-vault` holds money that no single key can take. The more leaves in a day, the more people and time it needs. One person can stop everything and bring it home. If the owners fall silent for good, their heirs get it in stages, and one sign of life ends that. [How it works](./v4/VAULT.md).
3. **For agents,** a key gets a mandate: whom it may pay, how much, until when. An MCP server gives it to any agent. A prompt injection can make the agent want something else, and the account refuses. [How it works](./v4/ASSETS-AND-AGENTS.md).
4. **Against fake assets,** several attesters say which USDC is the real one. We counted 610 others on Mainnet with that name or one that looks like it. The account refuses to deal with them.
5. **Against lying pages,** `qs-verify` reads the request on another device, and the account demands its signature.

All of them ask one [policy kernel](./v4/KERNEL.md). It exists twice, in Rust and in TypeScript, and both gave the same answer to 400,000 generated requests. The separate verifier and the guard named the same dangers in all of 60,000 random requests.

**On testnet,** a thief with every owner key of a guarded account got 0 of 1,000 XLM.

## Post-quantum from the first day

1. **Commit early.** A smart account stores the hash of an ML-DSA key today. The owner keeps signing small payments with Ed25519, up to a daily limit. Changing the account already needs the post-quantum key.
2. **Notice the break.** The Quantum Canary holds a bounty behind an Ed25519 key that nobody knows. Its key comes from a published string (RFC 9380), so everybody can check that. A valid signature means Ed25519 is broken. Every subscribed account then refuses Ed25519, without an oracle or an admin. A second canary covers P-256, the curve in passkeys.
3. **Switch.** Classical → Armed → Hybrid → PostQuantum. The last step deletes the Ed25519 key on chain.
4. **Recover.** Guardians can replace a lost key after a delay, and the owner can veto. A one-time key made only of SHA-256, written down as 24 words, still works if ML-DSA itself breaks.

## Our own account: when the key is already stolen

An account of our own goes further than a policy can. It assumes that a thief already holds a key.

1. **Money leaves slowly.** Each key may pay a small daily budget at once. Everything else waits in a public queue for 6 hours to 3 days, and longer the more is waiting.
2. **Colder keys win.** The keys form a ladder: Ed25519, ML-DSA, guardians, a printed sheet. Each can call off what itself or a hotter key started, never the other way round.
3. **There is a safe place.** Every account can name a haven in advance. Helpers, or anyone during a dispute, can move the money there, and only there.
4. **Upgrades can be refused.** Each account has its own rules for new code. When a release breaks them, anyone can have the account pin the code it already runs. A replay of 21,336 requests shows what a release would newly allow.
5. **Silence is safe.** In two-key mode an unknown address gets money only if two different keys agree. A stolen Ed25519 key alone takes nothing, even if no watchtower runs and nobody ever looks.
6. **Ordinary accounts get a dormancy plan.** Signed once and kept offline, it pays an heir only after the owner has been silent for the chosen time. It needs no contract.

## And when the right key signs the wrong thing

Its shield decides what a signature may mean.

1. **Unknown addresses wait.** The first payment to anybody waits in public, however small, and the Ed25519 key alone can't send it at all.
2. **Outcomes are signed, not calls.** "At most 40 XLM leave, at least 39 USDC arrive." The account compares its real balances afterwards, and if they don't fit, nothing has happened.
3. **A second program has to agree.** `qs-verify`, written in Rust without any code from the app, reads the request on another device. Without its signature the account refuses what is dangerous.
4. **The account pulls its own brake.** It freezes itself when too much leaves in a day. No server is involved.
5. **Agents get a mandate, not a key,** and a tripwire looks exactly like one.

**Twelve thefts, run again on testnet,** from Coincheck to Binance, each against two accounts: 5,340 of 12,000 XLM stolen without the shield, 42 with it. [Every step, and what is still lost](./v3/REPLAY-LAB.md).

## Lifeboat: for the accounts people have today

An ordinary `G…` account can't have a post-quantum signer yet. CAP-72 is a draft without a protocol version. So its owner signs once and names a haven, an account with a post-quantum key. When a canary trips, anyone can carry the money there, and nowhere else, while the owner sleeps. It is a race against the attacker, and [LIFEBOAT.md](./LIFEBOAT.md) says so.

## What was built

| Part | What it is |
|---|---|
| `contracts/policy-kernel` | The rules of the guard and the vault as one function, without storage or addresses |
| `contracts/quanta-guard` | The firewall for OpenZeppelin smart accounts |
| `contracts/quanta-vault` | The shared vault, with an estate for heirs |
| `contracts/asset-passport`, `contracts/module-registry` | Who vouches for an asset, and which auditor has read which program |
| `contracts/outcome`, `contracts/witness-verifier` | Balances checked after the calls, and the second reader for OpenZeppelin accounts |
| `packages/guard`, `packages/agent` | Client for the guard and the vault, and the MCP server for agents |
| `contracts/quanta-account` | The account: phases, limits, sessions, guardians, veto, break-glass, lockdown |
| `contracts/quantum-canary` | The canary, for Ed25519 and P-256 |
| `contracts/quanta-factory` | Deploys accounts at an address known in advance |
| `contracts/mldsa-verifier`, `contracts/canary-policy` | The same protection for existing OpenZeppelin smart accounts |
| `contracts/quanta-account-v2`, `contracts/quanta-factory-v2` | The account with the queue, the ladder and the haven, born together with its haven |
| `contracts/release-registry` | Releases with a council of post-quantum accounts, a soak time, notice, rollback and revocation |
| `contracts/incident-registry` | Theft reports that a stolen Ed25519 key can't file |
| `contracts/lifeboat` | The way out for ordinary accounts |
| `tools/qs-verify` | The second program: two decoders, its own flags, its own signature |
| `packages/lab` | The Replay Lab: twelve thefts as programs |
| `tools/dar`, `releases/` | Old code against new code, and the resulting reports |
| `packages/sdk` | TypeScript SDK: keys, signing, deploying, submitting |
| `packages/radar` | Scans an address and plans its migration |
| `packages/watchtower` | Watches canaries and accounts, locks accounts after a trip, freezes v2 accounts during a theft and moves the money to the haven if the owner stays silent, carries Lifeboats, calls off thefts from guarded accounts as an appointed guardian, sends alerts, also to Telegram. A backup of it runs on GitHub every 15 minutes |
| `packages/sponsor` | Pays fees, so a user needs no Ed25519 key |
| `packages/cli` | `npm run quanta` |
| `app` | The web app: Firewall, Agents, Treasury, Family, Assets, the ceremony, an attack range, Radar, Canary, Recovery, Rescue, Lifeboat, Shield, Lab, Releases, Network, Learn, Build and Proof. It connects to the Freighter wallet, now called Varial |
| `tools/exposure-index` | Counts every Mainnet account from the history archive |

## Try it

```bash
git clone https://github.com/harsh11067/quantaswitch quantaswitch && cd quantaswitch
npm ci
npm run verify     # reads testnet and checks every claim
npm run demo       # about 2 minutes: the whole story with fresh keys, attacks included
npm run demo:v4    # about 6 minutes: the guard, a team's vault, an estate, 33 attacks on them
npm run demo:v2    # about 8 minutes: a theft, a bad release and a dispute
npm run lab        # about 4 minutes: twelve thefts, with and without the shield
npm run app        # http://localhost:5173
```

Node ≥ 22.13 is enough. No secrets and no wallet are needed.

**In the web app:** open **Firewall**. You are the thief, and you have every key. Then talk the agent on **Agents** into something, rob a team on **Treasury**, and issue your own USDC on **Assets**. For the post-quantum part: My account → Create a test account → follow the steps, open **Attack** and try to steal from it. In **Switch**, rehearse Q-Day. To use your own wallet, see [WALLET.md](./WALLET.md). **Lab** replays a theft in your browser. **Shield** shows a page that lies, and the program that notices. **Rescue** lets you watch a real theft on testnet and stop it, as the owner or as a guardian, or sleep through it while the Sentinel saves the money. **Lifeboat** lets you break Ed25519 in a simulation and save a sleeping stranger.

## Evidence

| Claim | Where |
|---|---|
| Contracts are live, with IDs | [PROOF.md](./PROOF.md#deployed-contracts), [`deployments.json`](../deployments.json) |
| 157 demo steps on testnet, 67 of them attacks and mistakes that are refused with the expected error (two of these before they even become a transaction) | [PROOF.md](./PROOF.md), [`proof.json`](../proof.json) |
| Nobody knows the canary keys | `npm run verify`, or the Canary page |
| Twelve thefts replayed, with and without the shield | [v3/REPLAY-LAB.md](./v3/REPLAY-LAB.md), `npm run lab` |
| 382 contract tests, 209 TypeScript tests, 9 tests of the verifier and 41 browser tests pass, most of the browser tests against testnet | [TESTING.md](./TESTING.md) |
| Every cell of the authorization table is tested | [ARCHITECTURE.md](./ARCHITECTURE.md) §2.5, `contracts/tests/tests/suite/matrix.rs` |
| Mutation testing: 2,735 planted bugs that compile. The tests catch 2,718, after we added tests for those missed at first. The other 17 change no answer | [TESTING.md](./TESTING.md#mutation-testing) |
| The guard, a second reader that shares no code with it, and the wallet's preview come to the same answer | [TESTING.md](./TESTING.md#two-answers-to-one-question) |
| A lying page is exposed by the second reader, on testnet | `npm run drill:reader` |
| The watchtower calls off a theft from a guarded account | `npm run drill:warden` |
| Somebody else's agent can pay only what the mandate allows | **Agents** in the app, `npm run agent` |
| A release that would newly allow something is noticed | [`releases/`](../releases), [TESTING.md](./TESTING.md#differential-authorization-replay) |
| The watchtower freezes an account during a theft, on testnet | `npm run drill:sentinel`. To see it rescue the money too, open Rescue, get robbed and choose **Sleep through it** |
| A watchtower that starts afterwards and knows nothing still saves a boarded account | `npm run drill:backup` |
| Our own review, with the mistakes it found | [AUDIT.md](./AUDIT.md#our-own-review) |
| Fuzzing: five targets, nothing found | [TESTING.md](./TESTING.md#fuzzing) |
| The wallet connection works with the real extension | [TESTING.md](./TESTING.md#the-real-wallet-extension) |
| 49.1 billion XLM behind Ed25519 alone | [`exposure-index.json`](../exposure-index.json), method in the [readme](../README.md#how-exposed-is-stellar) |
| What it costs | [BENCHMARKS.md](./BENCHMARKS.md) |

## The judging criteria

| Criterion | Our answer |
|---|---|
| **Working product** | Everything above runs on testnet. The attacks are real transactions |
| **Innovation** | A firewall inside accounts that others have built. A public, trustless alarm that accounts obey by themselves. A commitment made before Q-Day. Lattice and hash-based keys in one account. An account that survives the theft of a key, refuses its own upgrade, and judges what a signature means |
| **Market fit** | A wallet that uses OpenZeppelin's accounts can add the guard without changing its contracts. A team can use the vault, an agent builder the MCP server. Nobody has to wait for post-quantum signers in the protocol |
| **Code quality** | The specification table is the test. Vectors agree between TypeScript, Rust and the Soroban host. Fuzzing and mutation testing |

## What is simulated

- The demo's tripped canaries are **simulations**. Their keys are public and their names say so. Nobody has broken Ed25519 or P-256.
- The demo shortens the delays so that it finishes: 10 ledgers for guardians and 1 ledger for Hybrid. In the v2 demo and on the Rescue page, a "day" lasts seconds. Such an account says so itself: it can't reach stage 2.
- The Replay Lab repeats the mechanics of a theft and not its scale. We chose the attacks and wrote both sides. "Without the shield" is an ordinary account or our own with the shield off, and each replay says which.
- The accounts on **Firewall**, **Agents**, **Treasury** and **Family** have days that last seconds, too, and the score calls them a rehearsal.
- The agent on the **Agents** page has no language model. It does whatever it is told, which is the worst case. Your own agent can use the same key.
- The attesters of the Asset Passport, the auditors in the module registry, the council and both releases of the v2 drill are ours. Nobody outside audited anything.

## What is not done

- No independent audit and no Mainnet deployment. Don't use it with real money. [AUDIT.md](./AUDIT.md) is ready for whoever does one.
- Only the account's own authorization is post-quantum. Fee payers and Stellar's consensus still use Ed25519.
- A canary notices only an attacker who claims the bounty. A silent one can take up to the daily Ed25519 allowance, unless the account has the shield, is in two-key mode or has finished the switch.
- Passkeys, on this device or on a phone, are tested with Chrome's virtual authenticators, not with physical devices. Firefox and Safari are untested.
- The watchtower has fixed rules only and must be running. Without the shield or two-key mode, a theft that nobody notices goes through after the delay.
- An ordinary `G…` account can still be emptied before its Lifeboat leaves. Only CAP-72 or something like it can change that.
- Stage 2 says that the settings are strong. It doesn't say that the code is free of bugs.
- With every key, a thief can still pay people the account already pays, up to the day's budget, and start a payment to anybody else that leaves after a public day. Somebody has to look.
- We don't run a watchtower or a verifier for others. Both are programs to run yourself.
- What the plans have and we didn't build is listed for [v2](./v2/README.md#what-is-not-built), [v3](./v3/README.md#what-is-not-built) and [v4](./v4/README.md#what-is-not-built).
- The packages aren't on npm.

The full list is in [LIMITS.md](./LIMITS.md).
