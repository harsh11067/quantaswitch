# Version 4: the account is the firewall

A signature proves which key was used. It doesn't prove that the owner meant it, understood it, or was there. Yet on most accounts one valid signature is all it takes, and that is how most of the money was stolen in recent years.

So the account itself has to judge. Versions 1 to 3 did that inside an account of our own. Version 4 does it for accounts that others have built, for teams, for agents and for heirs.

| Read | For |
|---|---|
| [GUARD](./GUARD.md) | The firewall for OpenZeppelin smart accounts, and exactly how it reads a call |
| [VAULT](./VAULT.md) | Money that no single key can take: for a team, a protocol's admin rights, a family, or your heirs |
| [ASSETS-AND-AGENTS](./ASSETS-AND-AGENTS.md) | Fake assets, agents with a mandate, and deals signed for their outcome |
| [KERNEL](./KERNEL.md) | The rules behind all of it, as a specification |
| [VERIFIER](../v3/VERIFIER.md) | The second reader on another device |

## What runs on testnet

| Contract | What it is |
|---|---|
| `quanta-guard` | A policy for OpenZeppelin accounts, whose code stays untouched. One deployment serves everybody. It has no owner |
| `quanta-vault` | The shared vault, with an estate for heirs. Everyone deploys their own |
| `asset-passport` | What several attesters say about an asset. Protects the names of verified ones |
| `module-registry` | Which auditor has read which program, by the hash of its code |
| `witness-verifier` | Lets an OpenZeppelin account ask for a second reader |
| `outcome` | Checks your balances after the calls. Works for ordinary `G…` accounts, too |
| `policy-kernel` | A library, not a contract. The one place where decisions are made |

The addresses are in [PROOF.md](../PROOF.md#deployed-contracts). `npm run demo:v4` repeats the whole story in 66 steps with fresh keys. 36 of them are attacks and mistakes, refused by the contracts on chain:

- **A thief with every owner key** of a guarded account got 0 of 1,000 XLM. They tried a payment, an allowance, a new rule, a new signer, taking the guard off, lying to the second reader, and a market that the owner knows. They could have paid the people the owner already pays, up to the daily budget.
- **A team's vault with up to five stolen keys** lost nothing. One person, whose only right is to say no, brought the money to the haven.
- **An estate** paid the heirs only after silence, a public call and two people's consent. The first time the owner was merely travelling, and one tap ended it.

These accounts run on a fast clock, where a day lasts seconds. Such an account says so itself, and no wallet should take it for a protected one.

## Try it

| In the app | |
|---|---|
| **Firewall** | You are the thief, with every key. Try to rob the account |
| **Agents** | Put any words into an agent's mouth. Then give your own agent the same key, over MCP |
| **Treasury**, **Family** | Set up a vault, start payments, approve, freeze. Or see how an estate runs |
| **Assets** | Make your own fake USDC, and let the account look at it |

```bash
npm run demo:v4                      # about 8 minutes, 66 steps
npm run drill:warden                 # about 3 minutes: the watchtower calls off a theft
npm run drill:reader                 # about a minute: a lying page against qs-verify (build it first)
npm run quanta -- guard <C…>         # what an account allows, and what it lacks
npm run quanta -- asset <CODE:G…>    # is this the real one?
npm run agent                        # an MCP server with two tools
```

## How well is an account protected?

Read from the chain, never from what a wallet claims:

| Stage | Means |
|---|---|
| **Open** | A stolen key takes everything |
| **Guarded** | Every key is behind the guard, at most a quarter can leave in a day, new payees are announced, and there are a haven and a guardian |
| **Firewalled** | Also two keys, one of which a quantum computer can't forge, a second guardian, a second reader, fake assets refused, a breaker, and only programs that auditors have read |

It says that the settings are strong. It doesn't say that the code has no bugs.

## The watchtower

A public day is worth nothing if nobody looks. The tower looks after guarded accounts and shared vaults that name it, and tells people about everything that is waiting. Beyond that it does two things:

- **Cancel** an announcement that would take over the account or at least half of its money, shortly before it falls due. Only where the owner has appointed it as a guardian, only if no guardian stands behind it, and only if there is another guardian who could have. So silence never counts as a yes, and nobody is locked out of their own account by a program.
- **Open a tripwire** after somebody has used it, if the owner left the secret here.

In a shared vault it only speaks. What several people have agreed on is not for a program to overrule.

## What is not built

| Part of the plan | State |
|---|---|
| Hosted services: a watchtower and a verifier that we run for others | Not started. Both are programs that you run yourself |
| Channels other than Telegram and webhooks | Not started |
| Keys in an HSM or KMS | Not started |
| A mandate that asks the owner in doubt | Not started. It answers yes or no |
| x402 and MPP templates for agents | Not started. The agent pays with a plain transfer |
| One rule for a group of assets, or a limit in dollars | Not started. Limits are per token, and there is no price feed on purpose: whoever moves the price would move the limit |
| Independent attesters and auditors | Everyone in our demos is us. The contracts take anybody |
| Paperwork for executors | Not started |
| Audit, Mainnet, customers | None |

Business figures in our planning documents are guesses, and none of them is repeated here.
