# The guard: a firewall inside somebody else's account

`quanta-guard` is a policy for [OpenZeppelin's smart accounts](https://github.com/OpenZeppelin/stellar-contracts), version 0.8. The account's code stays as OpenZeppelin wrote it. Each time one of its keys signs something, the account asks the guard, and the guard says yes or stops the transaction.

A signature proves which key was used. It doesn't prove that the owner meant it, understood it, or was there. So a signature isn't enough here:

| Somebody signs | What happens |
|---|---|
| a payment to somebody known, within the day's budget | it goes through |
| a first payment to somebody, or more than the budget | it has to be announced, and stays public for `pay_days` |
| new keys, new rules, new code | public for `control_days`, and only programs that the owner's auditors know |
| a deal with an asset that pretends to be another | never |
| anything through a rule that the guard isn't on | such a rule can't be added |

The decision itself is on [its own page](./KERNEL.md). This page says how a request becomes the question that is asked there. The contract follows it, and so does [`qs-verify`](../v3/VERIFIER.md), which shares no code with the contract.

## Announcements

1. The owner calls `announce` through the account's own `execute`. The whole call is in the event, and the guard keeps its hash.
2. Until it is ready, the owner or any guardian can cancel it.
3. A **guardian can stand behind it**. From then on only a guardian can cancel it. This is how an owner throws out a stolen key: the thief has the same key, and could otherwise cancel that forever.
4. Once ready, the exact same call goes through, within seven days.

An account takes 12 announcements at a time. If a thief fills the list, one that a guardian stands behind pushes out one that nobody does.

## Guardians

They can stop everything for a day, cancel, and stand behind an announcement. They can never spend. The same guardian can't stop an account twice in three days, so nobody can lock an owner out for good.

A guardian can be a program. [The watchtower](../../packages/watchtower/src/warden.ts) calls off a theft that nobody stood behind, and tells the owner about everything that is waiting.

## Agents

An agent gets a rule of its own with a **mandate**: one token, a limit for each payment and each day, whom it may pay, which functions it may call, and until when. A prompt injection can make an agent want something else. It can't make the account do it.

Every mandate has a tag, the hash of a secret. Whoever shows the secret ends the mandate and freezes the account. So a key that nobody should use can lie around as a trap, and looks like any other.

## How a call is read

*Me* is the account. Everything that doesn't match exactly, with the right number and types of arguments, isn't matched.

**First,** if the call is `execute(contract, function, arguments)` on me, it is replaced by the call inside. Only once.

**On the guard:**

| Call | Act |
|---|---|
| `cancel`, `stop`, `thaw`, `back` | Protect |
| anything else whose first argument isn't me | Opaque |
| `revoke` | Protect |
| `set` with readable rules | Settings, stricter if [nothing in it is looser](../../contracts/quanta-guard/src/perimeter.rs) |
| `announce(me, call, guardian or nothing)` | the act of that call, which is *not* unwrapped. The dangers are those of that call |
| anything else | Opaque |

**On me:** a second `execute` is Opaque. Everything else is Settings, and `upgrade` changes code.

**On any other contract:**

| Call | Act |
|---|---|
| `transfer(me, payee, amount)` | Pay |
| `transfer_from(anybody, me, payee, amount)` | Pay |
| `burn(me, amount)` | Pay, to somebody new |
| `approve(me, anybody, amount, ledger)` | Allow |
| anything else | Call. The contract counts as listed if it is on the owner's list, and the function isn't called `transfer`, `transfer_from`, `burn`, `burn_from`, `approve`, `increase_allowance` or `set_admin` |

**The payee** is the haven if it is the haven or me, and known if it is on the owner's list or has been paid after an announcement. The account remembers a payee by the hash of the exact argument. A number behind an address (`M…`) makes it another payee, because behind one number is another customer of the same exchange.

**The worst asset** of a Call, if the owner has chosen a passport: take every address in the arguments except me, three lists or maps deep. More than eight addresses, or anything deeper, is unknown. The passport calls each of them

1. fine, if it is XLM, or enough attesters vouch for it, all of them for the same issuer's domain, and none warns
2. fake, if enough attesters warn
3. unknown, if attesters have said something about it, that isn't enough, and it was verified once or isn't a classic asset
4. fake, if it is a classic asset whose ticker looks like that of a verified one. A single attester can't change that
5. unknown, if it is any other classic asset
6. fine otherwise. It isn't a classic asset and nobody has said anything, so the owner's list decides

**Deploying** a contract is Opaque.

## The witness

The owner can name a second reader, a program on another device, for some of the [dangers](./KERNEL.md#dangers). Without its signature the account does nothing dangerous, and its signature has to name every danger that the guard finds. So a wallet that lies has to fool two programs on two devices.

The witness is a signer of the account, but it doesn't count as an owner: it can't spend, however many others are gone. It isn't asked about agents, or about what a guardian stands behind.

```bash
qs-verify keygen                 # prints what to register as the witness's key
qs-verify sign request.txt       # reads it, asks you, and adds its signature
```

## What it can't do

- **A thief with every owner key can still pay people you already pay,** up to the day's budget.
- **The day in public is worth nothing if nobody looks.** Name a guardian, better two, and one of them can be a watchtower.
- The payment that trips the breaker goes through. The next one doesn't.
- The guard sees what a call asks this account for. It doesn't see what a listed contract does with the money afterwards. For that there is [`outcome`](../../contracts/outcome/src/lib.rs), which checks the balances at the end.
- Owners administer it through the account's `execute`, so an account without one can't use it.
- It isn't audited, and it runs on testnet.
