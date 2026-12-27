# Changelog

Every version runs on testnet only. None has been audited independently.

## 4.1.0 · 2026-12-27

**A contract can pay a stranger, too.** A [second review](./docs/AUDIT.md#a-second-review) brought seven attacks that worked against 4.0.0. All are fixed, and all are tests now.

- The guard, the vault and our own account read whom a call *names*, wherever it stands in the arguments. A stranger there waits in public like a first payment
- The first use of every function waits in public. So does everything after an upgrade of the contract behind it
- One breaker line for all tokens together, and nothing passes beyond it
- In an Armed account of version 2, calls to other contracts take both keys. This is release 3.1.0 of that account. Our replay of 21,336 requests finds none that it allows and the old one refused
- During the probation after a guardian recovery, plans reach only trusted addresses
- A mandate for an agent vouches for nothing but itself, and its functions are bound to the code of today
- The passport compares the ticker of every token, and calls letters outside ASCII a lookalike
- `execute` and the vault also weigh shares and whatever earlier plans have brought in
- `qs-verify` follows the same rules, written from the page: 60,000 random requests, no difference
- [CLAIMS.md](./docs/CLAIMS.md): every claim beside the test that attacks it
- The watchtower sees every open proposal of a vault. One that had run out used to blind it, and twenty newer ones used to hide it
- Alerts on Telegram are readable now: short addresses with a link, and what to do
- App: a new attack on the Firewall page, through a market that the owner uses. And the app is online: [quantaswitch.vercel.app](https://quantaswitch.vercel.app)
- New deployments of version 2 and version 4 on testnet. Accounts behind the guard of 4.0.0 stay as they are

## 4.0.0 · 2026-12-27

**The account is the firewall.**

- **The guard**, a policy for OpenZeppelin smart accounts, whose code stays untouched: a daily budget, announcements that are public for a day or more, guardians, a haven, a breaker, and only programs that auditors know
- **The shared vault**: the more leaves in a day, the more people and time it takes. With an estate for heirs that one sign of life ends
- **Mandates for agents** on such accounts, and an MCP server with two tools
- **The asset passport**: several attesters say which USDC is the real one, and lookalikes are refused
- **A module registry** for auditors, a **second reader** for OpenZeppelin accounts, and **`outcome`**, which compares the balances of any account after its calls
- **One policy kernel** for all of it, written twice and compared on 400,000 requests
- `qs-verify` reads guarded OpenZeppelin accounts, too
- Watchtower: watches guarded accounts and shared vaults, and calls off a theft as an appointed guardian
- App: Firewall, Agents, Treasury, Family and Assets pages
- Command line: `quanta guard`, `quanta asset`, `quanta attest`
- Fixed: when you slept through a theft on the Rescue page, the money was safe, but the page waited forever for the thief's last attempt
- Fixed before release, found in our own review: a single attester could cover for a fake asset, or put another domain on a verified one

## 3.0.0 · 2026-12-26

**The right key, the wrong meaning.**

- **The shield** for v2 accounts: known destinations, no standing allowances, a breaker inside the account, and a second program whose signature the account demands for dangerous requests
- **`execute`**: the owner signs what may leave and what must arrive, and the account compares its real balances
- **`qs-verify`**: a separate Rust program with two decoders that reads a request before you sign
- **Mandates** for agents, and **tripwires** that look the same on chain
- After a guardian recovery, the money can go to the haven, and nothing can be loosened for 30 days
- Payments signed today are worthless in two minutes, everything else in 15
- **The Replay Lab**: twelve thefts on testnet, each with and without the shield
- App: Lab and Shield pages
- Watchtower: opens tripwires, asks several RPC operators and compares them, keeps canaries alive
- Fixed: the command line signed a break-glass rescue again on each retry, although the sheet is a one-time key. It now signs once and sends the same call again
- Fixed: the sponsor paid for transactions that failed on chain without charging anyone, and parallel requests shared one budget

## 2.1.0 · 2026-12-26

**For people who sleep, and for accounts that can't be upgraded.**

- **Two-key mode** for v2 accounts: an unknown address gets money only if two different kinds of key agree. A stolen or forged Ed25519 key alone takes nothing, watched or not
- **Lifeboat**, a new contract for ordinary `G…` accounts: after a canary trip or a distress call, anyone can carry the money to the owner's post-quantum account, and nowhere else
- **A backup watchtower** on GitHub's schedule. It needs no secret and finds accounts by itself
- App: a Lifeboat page, and a choice of two keys on the Rescue page
- Fixed, found in our own review before anyone used it: one ML-DSA key could count as two in two-key mode, and an Ed25519 session still paid at once
- Tests: random fights about payments that know which keys really signed
- New: security policy, audit package, list of limits, proof page

## 2.0.0 · 2026-12-26

**Assume that the key is already stolen.**

- An account with an instant budget, a public queue, a haven, a ladder of keys, freezes and disputes
- Release Guard: accounts that refuse an upgrade by their own rules, and a replay of 19,696 requests against old and new code
- Incident registry, Sentinel, dormancy plans
- App: Rescue and Releases pages

## 1.0.0 · 2026-12-25

**Commit today, switch at Q-Day.**

- Accounts that hold the hash of an ML-DSA key, and switch from Ed25519 in steps
- Quantum Canaries for Ed25519 and P-256
- Guardians with veto, and a break-glass key made of SHA-256 only
- ML-DSA verifier and canary policy for OpenZeppelin accounts
- SDK, command line, sponsor, watchtower, radar, web app
- A count of every classic account on Mainnet
