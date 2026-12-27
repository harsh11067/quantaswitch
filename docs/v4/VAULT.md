# The vault: money that no single key can take

`quanta-vault` holds money, and rights such as the admin role of a protocol. Nothing leaves it without an **intent** that is public first: somebody starts it, others approve it, and the more leaves on a day, the more people and time it takes. The contract has no owner, can't be upgraded, and makes no exception.

## Who may do what

| Role | Can |
|---|---|
| Initiator | start payments and calls |
| Approver | approve them |
| Admin | approve what is beyond every step, and changes of the policy. Only admins can start such a change |
| Verifier | say which dangers they see in an intent. Can have no other role |
| Freezer | say no, stop everything for a day, and bring everything to the haven |

A member can be any address: an ordinary account, a smart account with a passkey or an ML-DSA key, or another vault.

## A payment

1. An initiator starts it, with a hash of whatever explains it, such as the invoice.
2. Others approve. With `separate` on, nobody approves what they have started.
3. If it has dangers that the policy names, a verifier has to have read it, and to have named every one of them.
4. After the wait, anybody can carry it out. It then needs everything that *today's* policy and *today's* spending ask for.

**Steps.** For each token the policy says: up to this total per day, so many approvals and so many hours. The day's total counts, so cutting a payment into pieces changes nothing. Beyond the last step it takes admins. More money never needs fewer people or less time, or the policy isn't accepted.

**First payments** to somebody wait at least `first_hours`, however small.

**One no is enough.** Any member but a verifier can reject. The one exception is a new policy that leaves them out: a thief with one key mustn't be able to stop the others from locking them out.

## Calls to other contracts

A plan has up to 8 calls and 8 bounds: "at most 100 XLM leave, at least 39 USDC arrive". The vault makes the calls, compares its balances and undoes everything if a bound is broken. A token that has a step and isn't mentioned may not shrink at all, and neither may what the vault has at a contract that is called, such as a share in a pool.

**A listed contract isn't trusted blindly.** A plan needs admins and their wait if it calls a function that this vault has never used, if the contract has got other code since, or if it [names](./GUARD.md#how-a-call-is-read) anybody the vault doesn't know. A contract can pay what it holds for the vault to whoever is named there. What one such plan has used and named is known afterwards.

**The breaker** has one line for all tokens together. What would cross it needs admins, too.

This is also how a protocol gives its admin rights to a vault: an upgrade or a new price feed becomes an intent that is public for days.

## When a key is stolen

- **A single stolen key** can't move anything.
- **One freezer** stops all payments for a day. The same one can do it again only after three days, so nobody can block the others for good.
- **In a freeze, one freezer** can bring everything to the haven. It is the only way out for a single person, and it leads home.
- **Changing the policy** works in a freeze, too. That is how the others throw a stolen key out. Its open intents and approvals stop counting at once.

## Heirs

A vault can have a will: up to 8 heirs with their shares, how long the silence has to last, how long the owners are called, who has to agree, and in which stages the money goes out.

1. The owners have been silent for `silent_days`. Anything they do counts as a sign of life, a tap on **I'm here** too, and so does using an everyday account behind [the guard](./GUARD.md), if they name one.
2. An heir says so, in public.
3. For `contest_days` the owners are called. Heirs or freezers agree that it is time.
4. The first stage goes to the heirs, in the shares the owners chose, then the next.

**One sign of life ends it, at any time.** What has been handed out by then is gone, and so the first stage should be small.

An heir who can't hold a token yet doesn't block the others: that share waits. A letter to the heirs is encrypted on your device, and only its hash is in the contract.

It is no will in the eyes of the law. Talk to a lawyer about that part.

## Records

The console in the app exports every intent, approval, reading and refusal that the network still remembers, as a table or as JSON.

## What it can't do

- **Enough stolen keys are enough,** if nobody says no in time. The wait and the freezer are for that.
- **A freezer can be a nuisance.** They can stop payments for one day in three and send the money to the haven, and the haven's keys then decide.
- **What was done once can be done again** by those who may start and approve it: the same function, the same names, other amounts. The bounds say what may leave.
- **Money that nobody has a step for** needs admins. That is on purpose, and easy to forget.
- **Silence isn't death.** A long illness looks the same. Choose the days with that in mind, and somebody to agree who would know.
- A token can have rules of its own, such as an issuer who can freeze it. The vault can't change that.
- The network keeps old events for days only. Export the record while it is there.
- It isn't audited, and it runs on testnet.
