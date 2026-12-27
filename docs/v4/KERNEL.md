# The policy kernel

One function answers every request: `decide(input) → yes, wait or no`. It has no storage, no addresses and no network. The guard, the vault and the wallet's preview all ask it, so they can't disagree.

It exists twice. `contracts/policy-kernel` is what runs on chain. `packages/guard/src/model.ts` is a second implementation that follows this page, in another language and another style. Both have the same author, so they protect against slips, not against a wrong idea on this page. `vectors/kernel.json` holds the hashes of the answers of both to 400,000 generated requests, and `npm test` and `npm run contracts:test` each check their own side. If you change one, change this page first.

## Time

A **clock** has seconds and a ledger number. A **moment** has both too, and is reached when both are reached. `after(now, n)` is `n` seconds and `ceil(n / 10)` ledgers later.

A **window** has a limit, an amount spent and a moment at which it resets. If that moment is reached, the window starts again: nothing spent, reset one day from now. `left` is the limit minus what is spent, and never below zero. An amount *fits* if it isn't negative and isn't more than what is left after that.

How much of a budget is **used** is `spent × 10,000 ÷ limit`, rounded up: hundredths of a percent. It is 10,000 if nothing is left, or if the product doesn't fit into 128 bits. What is used of the day's *other* budgets is added up and handed to the kernel as one number, **others**.

The **line** is where the rules' percentage stands today, for all tokens together. With percentage *p* and others *o*, a token may reach at most `limit × min(10,000, 100p − o) ÷ 10,000`, rounded down, and the breaker trips at `limit × min(10,000, 90p − o) ÷ 10,000`, rounded down. Neither factor goes below zero. Without a percentage there is no line. An amount *fits* only if it also stays within the line.

The **breaker** has a number of payments, a moment at which that number resets, and a moment until which the account is frozen. The account is frozen as long as that last moment isn't reached.

## Acts

| Act | Has |
|---|---|
| Pay | an amount, and a payee who is the *haven*, *known* or *new* |
| Allow | an amount, and for how many ledgers |
| Call | whether it is *listed* (the owner has listed the contract, and it has done this before with the code it has now), whether it names a *stranger*, and the worst asset in it: *fine*, *unknown* or *fake* |
| Settings | whether it only makes things stricter, whether it changes code, whether every program it brings in is attested |
| Protect | nothing. Cancelling and freezing |
| Opaque | nothing. Not readable, or never allowed |

## Dangers

A set of flags. A witness signs for exactly these.

| Flag | Value | When |
|---|---|---|
| new payee | 1 | Pay, amount not 0, payee new. Call that names a stranger |
| large | 2 | Pay, amount not 0, payee not the haven, and the token has no window or the amount doesn't fit |
| allowance | 4 | Allow, amount not 0 |
| calls | 8 | Call that isn't listed |
| control | 16 | Settings |
| code | 32 | Settings that change code |
| asset | 64 | Call with an asset that isn't fine |

Paying the haven and Protect have none. Opaque has all of them (127).

## Decide

In this order. The first line that applies is the answer.

1. No signature needed, or fewer owners than needed: **no**, signers (1).
2. The act itself, see the table below. If the answer is wait or no, that is the answer.
3. The rules name a witness for one of the dangers found. It hasn't signed: **no**, witness missing (15). It has signed, but not for every danger found: **no**, witness blind (16).
4. **Yes**.

| Act | In this order |
|---|---|
| Protect | yes |
| Opaque | no, opaque (14) |
| Settings | not attested: no (13). Stricter: yes. Announced: yes, uses the announcement. Otherwise wait, settings (12), with *control* notice |
| Pay | negative: no, amount (3). Haven: yes. Frozen: no (2). Zero: yes. Announced: yes, uses the announcement; a new payee is known from now on. New payee and the rules allow known payees only: wait (4). No window: wait (5). Doesn't fit: wait (6). Otherwise yes, and the window is charged |
| Allow | negative: no, amount (3). Zero: yes. Frozen: no (2). More than 120,960 ledgers: no (8). Announced: yes, uses the announcement. Otherwise wait (7) |
| Call | frozen: no (2). Fake asset: no (11). Announced: yes, uses the announcement; if it names a stranger or isn't listed, everybody it names and what it does are known from now on. Unknown asset and the rules allow verified ones only: wait (10). Names a stranger: wait (4), whether or not the rules ask for known payees, because no budget limits what a contract pays out of its own books. Listed: yes. Otherwise wait (9) |

Every wait but that of Settings has *payment* notice. An announced payment isn't charged to the window: it has been public for days, and nobody objected.

Settings aren't stopped by a freeze. They have a longer wait of their own, and the owner may need the time of a freeze to throw a stolen key out.

## The breaker

Only a Pay that got a yes in one of the last two ways (announced, or charged) is counted, and only if the rules set a percentage or a count.

1. If the moment at which the number resets is reached, the number is 0 and resets one day from now.
2. Add one.
3. It trips if the payment was charged, the rules set a percentage, and what is spent has reached the line's trip point. It also trips if the rules set a count and the number has reached it.
4. If it trips, the account is frozen for one day from now, and the number is 0.

The payment that trips it goes through, because refusing it would undo the whole transaction, and the freeze with it. It is still within the line. A payment that would cross the line doesn't fit, so it has to be announced.

## Announce

May this be announced?

1. Signers, as above.
2. Frozen, and the act isn't Settings: **no** (2).
3. The answer for the act as if it weren't announced. If that is *no*, the same. If it is *yes*, say *wait* anyway, with reason settings (12) and the notice of the act: announcing something harmless does no harm.
4. If it is *wait*, the witness is asked now, as in step 3 of Decide. When the money moves is too late to warn anybody.

## Several people

A vault has **steps**: up to this total per day, this many approvals and this many hours. `step(steps, spent, amount)` is the first step whose limit is at least `spent + amount`, so cutting a payment into pieces changes nothing. Steps are sound if there is at least one, limits rise and are above zero, every step has an approval, and more money never needs fewer approvals or less time.

An heir's **share** is `total × bps / 10,000`, rounded down. The last heir gets what is left.
