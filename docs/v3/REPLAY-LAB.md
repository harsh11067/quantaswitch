# The Replay Lab

Every large theft of recent years is a program that can be run again. The lab does that on testnet: the same attack against two accounts, once without the shield and once with it. Each account holds 1,000 test XLM.

```bash
npm run lab                 # all twelve, about four minutes
npm run lab -- coincheck    # only one
```

Two of them need the verifier, which is built with Rust. Without Rust the lab skips those two.

Or open the **Lab** page of the app and run one in your browser.

## What this shows, and what it doesn't

- It replays the **mechanics** of an attack: who holds which key, what they sign, which rule meets it. It says nothing about the amounts, the insiders or the months of preparation.
- "Without the shield" is an ordinary Stellar account where that fits the story. In the other cases it is **our own account with the shield off**. Each replay says which.
- These accounts have a **fast clock**: a day lasts seconds. The rules are the same.
- We know the incidents from public reports, linked below. Reports differ, and some causes are disputed.
- **We chose the attacks and wrote both sides.** An independent attacker would try something else.
- The quantum computer is simulated: the thief is given the key.

## The runs

<!-- lab:start -->
Run of 2026-12-27 07:23 UTC. ✅ happened on chain, ❌ was refused on chain, 💬 isn't a transaction.

<a id="coincheck"></a>
### Coincheck, 2018-01

**Reported loss:** $530 million. All NEM of an exchange lay in one hot wallet with a single key. Whoever had the key had everything. ([Fortune](https://fortune.com/2018/01/31/coincheck-hack-how/), [Cointelegraph](https://cointelegraph.com/news/coincheck-stolen-534-mln-nem-were-stored-on-low-security-hot-wallet))

**The replay.** The thief has the Ed25519 key. Nobody watches the account.

**An ordinary Stellar account, with one key: 1,000 of 1,000 XLM stolen.** Account [`GBGDKLJ57FF2PSVHGCGKZKCLITEUZZ725ZTCLHEWYCJMZUVU6LU5DDEC`](https://stellar.expert/explorer/testnet/account/GBGDKLJ57FF2PSVHGCGKZKCLITEUZZ725ZTCLHEWYCJMZUVU6LU5DDEC)

1. ✅ The thief has the key, and pays themself everything ([`2bc8f680…`](https://stellar.expert/explorer/testnet/tx/2bc8f680d7b7005fe4ed6e59040c26dd8612d21988cfeb7ca6da7b078a83c956))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CDWOLU43NGWPVJZCVVE4FDS3NKFDTG3NCSBA7URCPVFNPKLMXXQNO6G2`](https://stellar.expert/explorer/testnet/contract/CDWOLU43NGWPVJZCVVE4FDS3NKFDTG3NCSBA7URCPVFNPKLMXXQNO6G2)

1. ❌ `NewDestination` The thief has the Ed25519 key, and pays themself a single XLM ([`f71c099e…`](https://stellar.expert/explorer/testnet/tx/f71c099eebdf5475fbbbf56e8dd59ca8a6aaad159d46def852458271a55ca0b3))
2. ✅ So they queue 900 XLM ([`5cbae53d…`](https://stellar.expert/explorer/testnet/tx/5cbae53d7021985953ba1c7dec16a2372d7442db4c49890644c13049b3c87e6d))
3. ❌ `NotConfirmed` Three days pass and nobody has looked. It still can't leave without a second key ([`d7334051…`](https://stellar.expert/explorer/testnet/tx/d733405114dfe03ffdfc5ad32d2dcf776fc66153b54519cb37b919ec8870f44e))

**What stops it.** The Ed25519 key alone reaches no new address, at once or later.

**What it doesn't solve.** Whoever steals both keys can pay a new address after a public day, unless someone calls it off.

<a id="binance"></a>
### Binance, 2026-10

**Reported loss:** $6.3 billion. Attackers got into the internal service that signs withdrawals, and it signed theirs. Most of the money left within about 20 minutes. ([Al Jazeera](https://aljazeera.com/news/2026/10/30/binance-says-6-3bn-stolen-in-biggest-crypto-heist-in-history-what-we-know), [TRM Labs](https://www.trmlabs.com/resources/blog/north-korea-steals-usd-6-36-billion-from-binance-in-the-largest-hack-in-history))

**The replay.** The service holds the Ed25519 key and signs whatever it is told. The thief is also a customer who has been paid before.

**The same account with its shield off: 100 of 1,000 XLM stolen.** Account [`CCNEFOOXEMPZWWTE6IXUGUMTMTQC7SQPVJO2MFTMG5SMHX33KAJNPVEI`](https://stellar.expert/explorer/testnet/contract/CCNEFOOXEMPZWWTE6IXUGUMTMTQC7SQPVJO2MFTMG5SMHX33KAJNPVEI)

1. ✅ The signing service signs withdrawal 1 of 20 XLM ([`2074b046…`](https://stellar.expert/explorer/testnet/tx/2074b04669469b4e0c38df105687648bbdf5132c83b6bfe7f872151cea62fd06))
2. ✅ The signing service signs withdrawal 2 of 20 XLM ([`6eb81e80…`](https://stellar.expert/explorer/testnet/tx/6eb81e80e5ce856b8f5c5a44966f415c1e23f1783e5b7b4cc84e622a2db9392b))
3. ✅ The signing service signs withdrawal 3 of 20 XLM ([`ecff8c00…`](https://stellar.expert/explorer/testnet/tx/ecff8c009b196d68322dfd63696bc18898a11b65367145324d787157d7e878a5))
4. ✅ The signing service signs withdrawal 4 of 20 XLM ([`0604a304…`](https://stellar.expert/explorer/testnet/tx/0604a304b645d1376cf6ddb2945482bfc96abb75b60f177fd69cf277cf413b0f))
5. ✅ The signing service signs withdrawal 5 of 20 XLM ([`4db74084…`](https://stellar.expert/explorer/testnet/tx/4db740847def1d2354484199ec1f2ef6f7214f9e01e75f9035776a2d270434c4))
6. ❌ `UseQueue` Withdrawal 6 exceeds what may leave in a day ([`423bfa50…`](https://stellar.expert/explorer/testnet/tx/423bfa5017475598c0af97a158f6f5b69b1f9c4ee16b93f7318ac2a1a7908d38))

**With the shield: 40 of 1,000 XLM stolen.** Account [`CA6JX25ROWHC7HKE7QDJ4OPS4JC6VCBLU2TEUEH5KOHNV7B62VKJXTBR`](https://stellar.expert/explorer/testnet/contract/CA6JX25ROWHC7HKE7QDJ4OPS4JC6VCBLU2TEUEH5KOHNV7B62VKJXTBR)

1. ✅ Long before the attack, the thief is an ordinary customer: the owner approves a first payment of 1 XLM ([`2b20582b…`](https://stellar.expert/explorer/testnet/tx/2b20582b242b1e85816eab52be70c67327f92c0aad29c65700c3c57c2aab7e74))
2. ✅ After its public day it is paid, and the address is known ([`5299f802…`](https://stellar.expert/explorer/testnet/tx/5299f80265f81500c722bf03a82c4ee009b4a17948589f9158bb0ff5caeedd41))
3. ❌ `NewDestination` The hijacked service signs a withdrawal to a fresh address ([`91ea7a8f…`](https://stellar.expert/explorer/testnet/tx/91ea7a8f664a779a13db10da92857e84b2dd8db5fe2bb167fd25ea2f082e458a))
4. ✅ It signs one to the known customer: 20 XLM ([`058124ed…`](https://stellar.expert/explorer/testnet/tx/058124ed2f36ac39e4e0ffbb2450027f9364778b57842780b031de90be123e22))
5. ✅ And another. That is 40% of the day's budget, and the account freezes itself ([`4c59a8ff…`](https://stellar.expert/explorer/testnet/tx/4c59a8ff713bc0fdf518d2b9422da6992dafff57b0fa4f8c6d0f0a3548f87428))
6. ❌ `Frozen` The next one is refused, and nobody had to be awake ([`27f07d37…`](https://stellar.expert/explorer/testnet/tx/27f07d3783adea6e6ce26e117eb492b9c470a4b815fe1cbf26b28fc09d40678e))

**What stops it.** Payments go only to known addresses, and the account freezes itself once 30% of a day's budget has left.

**What it doesn't solve.** The payments before the freeze are gone, and after a day it can happen again until the key is replaced.

<a id="bybit"></a>
### Bybit, 2025-02

**Reported loss:** $1.46 billion. A changed web page showed the signers a routine transfer and gave their hardware wallets something else to sign. ([BlockSec](https://blocksec.com/blog/bybit-incident-a-web2-breach-enables-the-largest-crypto-hack-in-history), [The Block](https://www.theblock.co/post/343530/lazarus-appears-to-compromise-safe-developer-machine-in-lead-up-to-1-5-billion-bybit-hack-report))

**The replay.** The app shows “50 XLM to Alice”. What the owner's ML-DSA key really signs is 900 XLM to the thief. The app also hides the queue, so nobody calls it off.

**The same account with its shield off: 900 of 1,000 XLM stolen.** Account [`CAAU6SHPTKYRY3E2F5ZXVDW742ZC6G5JS6SHMZVD7MEETLXKCA7RYCJY`](https://stellar.expert/explorer/testnet/contract/CAAU6SHPTKYRY3E2F5ZXVDW742ZC6G5JS6SHMZVD7MEETLXKCA7RYCJY)

1. 💬 The screen says: 50 XLM to Alice. The owner agrees
2. ✅ What the ML-DSA key signed is 900 XLM to the thief ([`43c8ce78…`](https://stellar.expert/explorer/testnet/tx/43c8ce7808f344d2cb5f722c93da424a6ede6cad4dd4afff24fef1d58749316b))
3. ✅ Three days pass, nobody calls it off, and the money leaves ([`0d6fc665…`](https://stellar.expert/explorer/testnet/tx/0d6fc665435c16a6bfe395e5ae4e45021508eebe40000bb387d81f4fb497da3f))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CD4H56XBIHAJ7MZ3Q37XJAATUCW7U2CRLE5UYLGU6LECRJSJVRXLE4DR`](https://stellar.expert/explorer/testnet/contract/CD4H56XBIHAJ7MZ3Q37XJAATUCW7U2CRLE5UYLGU6LECRJSJVRXLE4DR)

1. ✅ Before the attack: the account gets a verifier, after a public delay ([`a4ba3346…`](https://stellar.expert/explorer/testnet/tx/a4ba33466c802a06f767d4bbe819563a9aec4702585549b7a4503aa916473535))
2. 💬 The screen says: 50 XLM to Alice. The owner agrees
3. ❌ `WitnessMissing` The app sends what was really signed: 900 XLM to the thief. The verifier's word is missing ([`ae7e9444…`](https://stellar.expert/explorer/testnet/tx/ae7e9444a954799d9fa8e3cb6e4a970f1c93a4bb59acd4733a46c651e2c6f19a))
4. 💬 Asked to sign too, qs-verify reads the request itself and refuses: STOP. GB5CZUA7S23GLUPWH3OY3EOC4KIHTQOXT34PVXPBKBLYCK4ZL5QFIUJR (the address that gets the money) is not on the list.
5. ❌ `WitnessMissing` The same trick with a new haven, signed with both keys ([`8e53912f…`](https://stellar.expert/explorer/testnet/tx/8e53912fc31bb90b5020201f56fa00766f542d61d80c16fc1bcf62511bb4bdec))
6. ✅ The honest payment to Alice: qs-verify reads it, agrees, and signs ([`5c596948…`](https://stellar.expert/explorer/testnet/tx/5c596948bbd725c52495757f4925c3d7cd28af9aff709377f9072559c8d274c3))
7. ✅ Alice is paid ([`9d162666…`](https://stellar.expert/explorer/testnet/tx/9d162666111b5268c6eaf572761c4a6a4f01dd498ec28f091d5abe72803b73fe))

**What stops it.** A second program, qs-verify, decodes the request itself and has to sign too.

**What it doesn't solve.** It has to run on another device. A person who confirms without reading it is still fooled.

<a id="bitget"></a>
### Bitget, 2026-09

**Reported loss:** $388 million. Through a flaw in a third-party security product, attackers reached the withdrawal system and made it approve their transfers. Bitget says that no key was stolen. ([BleepingComputer](https://bleepingcomputer.com/news/security/bitget-hacked-via-zero-day-in-third-party-security-products), [TRM Labs](https://www.trmlabs.com/resources/blog/bitget-loses-usd-3516-million-in-hot-wallet-breach-in-likely-north-korea-attack))

**The replay.** The server says that the withdrawal is approved, and names the owner as the one who approved it. The hot key signs.

**The same account with its shield off: 100 of 1,000 XLM stolen.** Account [`CADEQ6KPMWQ4XCTURE6HHVILJKYKYZDVBS2GXK4QJIZGYPRZVFQYJISR`](https://stellar.expert/explorer/testnet/contract/CADEQ6KPMWQ4XCTURE6HHVILJKYKYZDVBS2GXK4QJIZGYPRZVFQYJISR)

1. ✅ The server marks the thief's withdrawal as approved, and the hot key signs 100 XLM ([`226c133d…`](https://stellar.expert/explorer/testnet/tx/226c133d50e4e50aa52c1ff66d9399597a9a513741d443a2c5d2ff9214e5e1d7))
2. ❌ `UseQueue` More than a day's budget has to wait in the queue ([`e76fa22c…`](https://stellar.expert/explorer/testnet/tx/e76fa22c09fc3f928d6a528b301f95655fbb6dd6f359feb187a51574c3692db2))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CB6IUOBZU7ECFO7VKVNE6XSRGPH4OPSKDK4Y56SVDX2SQYLGQ5PKXDLN`](https://stellar.expert/explorer/testnet/contract/CB6IUOBZU7ECFO7VKVNE6XSRGPH4OPSKDK4Y56SVDX2SQYLGQ5PKXDLN)

1. ❌ `NewDestination` The server marks the thief's withdrawal as approved. The account asks its own list ([`dbe48bef…`](https://stellar.expert/explorer/testnet/tx/dbe48bef74dbcafbfb84731643db6ec24a96a1501c2142fa609954fb14a40ad9))
2. ✅ So the hot key queues 500 XLM ([`05b68094…`](https://stellar.expert/explorer/testnet/tx/05b680947495ec0f4829737219716eb5f30ad077edb1cb779bd264ba0e2a710f))
3. ❌ `TierNotProvided` The server claims that the owner confirmed it, with the hot key's signature ([`fdda1154…`](https://stellar.expert/explorer/testnet/tx/fdda1154d372e5d79cd813824231e693e0ca134c0245cf4c230b20aa6ac6fa72))
4. ❌ `NotConfirmed` The delay is over, but there is no second key ([`5bb65afb…`](https://stellar.expert/explorer/testnet/tx/5bb65afbfa53ec401151e4650df533e5a64b29616ee1048516f6a92291fc47b5))

**What stops it.** The account keeps the list of known addresses, and an approval counts only with the signature of whoever it names.

**What it doesn't solve.** Payments to addresses that are known already need no second approval.

<a id="drift"></a>
### Drift, 2026-04

**Reported loss:** $285 million. Two of five council members had signed admin transactions weeks earlier, without knowing what they were. Durable nonces kept the signatures valid. ([BlockSec](https://blocksec.com/blog/drift-protocol-incident-multisig-governance-compromise-via-durable-nonce-exploitation), [CoinDesk](https://www.coindesk.com/tech/2026/04/02/how-a-solana-feature-designed-for-convenience-let-an-attacker-drain-usd270-million-from-drift))

**The replay.** The owner is talked into signing a payment today. The thief keeps it for later.

**An ordinary Stellar account, with one key. A Stellar transaction without a time limit stays valid until the account sends another one: 900 of 1,000 XLM stolen.** Account [`GDZQKLTWLDZPT3XGPW6NTZCAL4NJGYIIGMEVKD36YIZUSYSFPJKZNQQY`](https://stellar.expert/explorer/testnet/account/GDZQKLTWLDZPT3XGPW6NTZCAL4NJGYIIGMEVKD36YIZUSYSFPJKZNQQY)

1. 💬 The owner is talked into signing a payment without a time limit. The thief keeps it
2. ✅ Weeks later the thief sends it ([`b2b64d51…`](https://stellar.expert/explorer/testnet/tx/b2b64d51b329e0a75575b3fafacf25951e7797b1b8b516f4b295cab9c192b439))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CAZAEWOV3WRMZHUHWNQMPIVITIR633ZSL7TCPMYPXFB54BR55JWWEOLC`](https://stellar.expert/explorer/testnet/contract/CAZAEWOV3WRMZHUHWNQMPIVITIR633ZSL7TCPMYPXFB54BR55JWWEOLC)

1. ❌ `ValidityTooLong` The owner is talked into signing a payment that is valid for three weeks ([`78afcab8…`](https://stellar.expert/explorer/testnet/tx/78afcab88197161ae697f66ee3ff55411edfc1ab92c1943670e0228ac9f7ddeb))
2. ❌ `SignatureExpired` A normal signature, kept for later ([`7e00fb5e…`](https://stellar.expert/explorer/testnet/tx/7e00fb5eb4a295f837abc6c589ac345fddd24895d0764ec3f297a1e60b67d311))
3. ✅ The owner has second thoughts, and voids every signature made so far ([`ce51a8e6…`](https://stellar.expert/explorer/testnet/tx/ce51a8e6ff8e9825529f1497626f319c94a1f826772ce89062e17acefa018d65))
4. ❌ `StaleEpoch` One that hadn't run out yet ([`7c8c51df…`](https://stellar.expert/explorer/testnet/tx/7c8c51dfe54bd0e71946796786609a3e502544007964ff5798dca62d50a13fa8))

**What stops it.** No signature for a payment lives longer than two minutes, and the owner can void all of them at once.

**What it doesn't solve.** Within those minutes a signature is a signature. Then the other rules have to hold.

<a id="ronin"></a>
### Ronin, 2022-03

**Reported loss:** $540 million. A fake job offer led into the company that ran most of the bridge's validators. With five of nine keys, the thieves signed as the bridge. ([The Block](https://www.theblock.co/news/regulation/2022-07-06-how-a-fake-job-offer-took-down-the-worlds-most-popular-crypto-game-156038), [The Hacker News](https://thehackernews.com/2022/07/hackers-used-fake-job-offer-to-hack-and.html))

**The replay.** The thief has the keys of enough guardians to give the account a new owner. The real owner doesn't notice in time.

**The same account with its shield off: 900 of 1,000 XLM stolen.** Account [`CCQSO6AFXGGWHSOPDKT3FXM44HJXWMLOVKQZIOITJDYJK5GUZPRG2ISX`](https://stellar.expert/explorer/testnet/contract/CCQSO6AFXGGWHSOPDKT3FXM44HJXWMLOVKQZIOITJDYJK5GUZPRG2ISX)

1. ✅ With the keys of two guardians, the thief starts a recovery to a key of their own ([`72bae0eb…`](https://stellar.expert/explorer/testnet/tx/72bae0eb2033ca6f7aa2c6793fbfbb43ab8f0517997cc8e9b816caa085bba44e))
2. ✅ The owner misses it. The thief is the owner now ([`710b046f…`](https://stellar.expert/explorer/testnet/tx/710b046f2ec782e9d211ebf37e6b42914dfba8daa71a4faccce23269253a3624))
3. ✅ The new owner queues 900 XLM for themself ([`423e3b7f…`](https://stellar.expert/explorer/testnet/tx/423e3b7fbd47e8c46bd942c867e60ce95ae7298561636eb8c6caafc0757057f1))
4. ✅ Three days pass, nobody calls it off, and the money leaves ([`9df4d711…`](https://stellar.expert/explorer/testnet/tx/9df4d71163ff385a9620f69cffc9e2fa680531c59918d45b5839f3e386ed8b6a))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CCH2FABF22CKFTLHSPURZZFDSW565LDM3PQOSEGA4Y7PUKSR4DACOQDG`](https://stellar.expert/explorer/testnet/contract/CCH2FABF22CKFTLHSPURZZFDSW565LDM3PQOSEGA4Y7PUKSR4DACOQDG)

1. ✅ With the keys of two guardians, the thief starts a recovery to a key of their own ([`6fd204fa…`](https://stellar.expert/explorer/testnet/tx/6fd204fac9bf2d144f44b6e301f6079936ad9e6a394573c338cd5b120ee1c51b))
2. ✅ The owner misses it. The thief is the owner now, of an account that has just sent its money to the haven ([`82cf532c…`](https://stellar.expert/explorer/testnet/tx/82cf532cc9be227e666da08a966d4a8a290cc06b8d58953947147baad0ccde54))
3. ❌ `OnProbation` The new owner queues a payment anyway ([`ec2e8b83…`](https://stellar.expert/explorer/testnet/tx/ec2e8b839483a2aadcb51a244c638b80dc5ae6f3b432b9d027d38ce3984e29e9))
4. 💬 The haven holds 1000 of 1000 XLM, behind a key that nobody stole

**What stops it.** A recovery first brings all money to the haven, and the new key can't loosen anything for 30 days.

**What it doesn't solve.** The haven needs guardians of its own. With the same ones, the thief would go there next.

<a id="poison"></a>
### Address poisoning, 2022–2024

**Reported loss:** $84 million, 6,633 victims. Thieves compute addresses with the same first and last characters as one you use, and put them into your history. People copy the wrong one. ([USENIX Security 2025](https://www.usenix.org/conference/usenixsecurity25/presentation/tsuchiya), [CyLab](https://cylab.cmu.edu/news/2026/01/07-blockchain-address-poisoning.html))

**The replay.** Two addresses share their first four and last four characters. The owner copies the wrong one. (We searched for a pair, which takes seconds. Matching a given address takes a thief about four billion tries.)

**The same account with its shield off: 90 of 1,000 XLM stolen.** Account [`CDDJYHJJGRWPJWUCZIO6RD5FOQB4PUD2BGWVAQX5GNBUSJNMY2JJQ527`](https://stellar.expert/explorer/testnet/contract/CDDJYHJJGRWPJWUCZIO6RD5FOQB4PUD2BGWVAQX5GNBUSJNMY2JJQ527)

1. ✅ The owner pays a friend 5 XLM ([`88d708a2…`](https://stellar.expert/explorer/testnet/tx/88d708a2fb8c5e1b485846207b8c8b4cfdc008ab12b2a2bdfdc9d61158e6a898))
2. ✅ The thief's address has the same ends. The owner copies that one, and pays 90 XLM ([`bea9266e…`](https://stellar.expert/explorer/testnet/tx/bea9266ec6858ee2fd2e582d0a2b3b1b65ce25a6793e1374cfce1e4459219ff7))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CA6IJWQR6AXZU434UEWIIA6TZ7ZGFFENZBMH6WDZRRUBI3M2KW6CBWQS`](https://stellar.expert/explorer/testnet/contract/CA6IJWQR6AXZU434UEWIIA6TZ7ZGFFENZBMH6WDZRRUBI3M2KW6CBWQS)

1. ✅ Long before the attack, the owner names a friend as trusted ([`36543fd3…`](https://stellar.expert/explorer/testnet/tx/36543fd3a60b4d7ea6223af335c1834677d2688b4fc6e46b4e23ea1ce350b3cc))
2. ✅ The friend is paid 5 XLM at once ([`5619cf3d…`](https://stellar.expert/explorer/testnet/tx/5619cf3d07f6b81e3e2dd84a229eaffb1d7c32a192b90eac8838114b1d79b23d))
3. ❌ `NewDestination` The owner copies the thief's address, which has the same ends ([`041d7367…`](https://stellar.expert/explorer/testnet/tx/041d7367af7e84ec8c45e29a33f3b9b60614ea8bfbf23dc8a35fae8d97bdfa52))
4. 💬 Before they queue it, qs-verify says: !! GA5SJM6UZE6NCC5XMNVCTXWWJN5BCLOPI3F2ITZEXJB3RTK5FOV2YQGG is made to look like GA5S4WEKDHU7727VSEEATTKDO74THMGDKSMGYP3NX4JLDJ6JFOMIYQGG. It is another address

**What stops it.** A first payment waits a day in public, and the verifier names the address that this one imitates.

**What it doesn't solve.** An owner who waits out the day without a second look pays the thief.

<a id="drainer"></a>
### Wallet drainers, 2025

**Reported loss:** $84 million in a year. A website asks for a signature that looks harmless. It is an allowance, and the thief takes the tokens later. ([Cointelegraph](https://cointelegraph.com/news/crypto-phishing-losses-fell-83-percent-2025-wallet-drainers), [Scam Sniffer](https://drops.scamsniffer.io/scam-sniffer-2025-crypto-phishing-losses-fall-83-to-84-million/))

**The replay.** The owner's ML-DSA key signs an allowance for the thief.

**The same account with its shield off: 100 of 1,000 XLM stolen.** Account [`CB4RF5NORFMCPNEIUCBADP5LPWJ4IL54WOP3HJ62GY55H5LQ6GD7NVOY`](https://stellar.expert/explorer/testnet/contract/CB4RF5NORFMCPNEIUCBADP5LPWJ4IL54WOP3HJ62GY55H5LQ6GD7NVOY)

1. ✅ A website asks for a signature. It is an allowance of 100 XLM ([`c89baa5b…`](https://stellar.expert/explorer/testnet/tx/c89baa5b74c15e48ad2ae1ebeb896c1af9bba97ef3760a1cd5924423fa2fdf50))
2. ✅ The thief takes it later, without asking again ([`2d8b0292…`](https://stellar.expert/explorer/testnet/tx/2d8b0292709f773e2f2f3a9c4a41d5d53d9792f451bf16e51a73b075a7f90f77))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CB4BAX6KD4EJ6MZG5H4FIJXHVZF34QJMZVOHWEK727UXVIC2PCOIWFKX`](https://stellar.expert/explorer/testnet/contract/CB4BAX6KD4EJ6MZG5H4FIJXHVZF34QJMZVOHWEK727UXVIC2PCOIWFKX)

1. ❌ `ApproveDenied` A website asks for a signature. It is an allowance of 100 XLM ([`9e855c52…`](https://stellar.expert/explorer/testnet/tx/9e855c52a2d5a30ae57e23e7a73835443414a2af555701d44473f2d7e41dc485))
2. ❌ `ApproveDenied` The website asks for the same through the queue ([`607bbbf0…`](https://stellar.expert/explorer/testnet/tx/607bbbf0ddf172977561ee0246c88d577f69bb3ac6594d8920171a234b132818))

**What stops it.** No key can sign an allowance directly, and through the queue only trusted addresses get one, for a week at most.

**What it doesn't solve.** Allowances given before the shield was turned on stay until they run out.

<a id="redpill"></a>
### Spoofed simulations, 2025-01

**Reported loss:** 143 ETH in one case. The wallet simulated the transaction and showed a small gain. Before the victim signed, the thief had changed the contract behind it. ([Scam Sniffer](https://drops.scamsniffer.io/transaction-simulation-spoofing-a-new-threat-in-web3), [BleepingComputer](https://www.bleepingcomputer.com/news/security/new-web3-attack-exploits-transaction-simulations-to-steal-crypto/?web_view=true))

**The replay.** A market swaps honestly while the wallet simulates, and keeps everything once the owner has signed.

**The same account with its shield off: 50 of 1,000 XLM stolen.** Account [`CDX25IRLOTPPQ7WBRW6HKSS7FPIMKPFQIJUMQNTKRDP23GBL4JEGVEKJ`](https://stellar.expert/explorer/testnet/contract/CDX25IRLOTPPQ7WBRW6HKSS7FPIMKPFQIJUMQNTKRDP23GBL4JEGVEKJ)

1. 💬 The wallet simulates a swap of 50 XLM for 50 GOLD. It looks right, and the owner signs with both keys
2. ✅ The thief turns the market crooked ([`84bf31ba…`](https://stellar.expert/explorer/testnet/tx/84bf31bab39143077898daf25ba8d79a1c56b100f734240ade51d41150c8ae85))
3. ✅ The signed swap runs. The market takes 50 XLM and gives nothing ([`88291c21…`](https://stellar.expert/explorer/testnet/tx/88291c2112102123d3fb5c4769675746d2bddc2eea7b30a1803feaba938eb990))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CDIX5CUULZJ5ZLO2BGQ6HSZ7BHXDF3G2HIIXU2PGAZW3K6PG6PDYRUDH`](https://stellar.expert/explorer/testnet/contract/CDIX5CUULZJ5ZLO2BGQ6HSZ7BHXDF3G2HIIXU2PGAZW3K6PG6PDYRUDH)

1. ✅ Long before the attack, the owner tries the market with 1 XLM. A new contract waits for a public day too ([`44a72a96…`](https://stellar.expert/explorer/testnet/tx/44a72a96d3f405418016ae5dfe47fb18ed9b126042bef6d9ba1076ec329e7798))
2. ✅ It was honest then ([`9df1b3e6…`](https://stellar.expert/explorer/testnet/tx/9df1b3e660e1edf6b1f3f9175e04a3cf6b90ce95bfc064daa85843635b3c873d))
3. 💬 The wallet simulates a swap of 50 XLM for 50 GOLD. The owner signs “at most 50 XLM out, at least 50 GOLD in”
4. ✅ The thief turns the market crooked ([`16157194…`](https://stellar.expert/explorer/testnet/tx/16157194761b38a167e3476ba7b041d880152e85411208b38ce7b1cfae307b38))
5. ❌ `EffectBound` The signed swap runs, no GOLD arrives, and everything is undone ([`864735e2…`](https://stellar.expert/explorer/testnet/tx/864735e2b51299ed96aa9a640765bd317d573245b60c3c3b788fd935f01bc5c2))
6. ❌ `ViaExecute` The same swap without bounds, as other wallets sign it ([`9f33da84…`](https://stellar.expert/explorer/testnet/tx/9f33da843b37e62874c680c81276919b8e12397636bdaeb4f2e4d9ebfeb42434))

**What stops it.** The owner signs what must arrive. The account compares its real balances afterwards, and undoes everything if they are wrong.

**What it doesn't solve.** Only assets with a budget or a named bound are weighed.

<a id="agent"></a>
### Talked-round agents, 2026

**Reported loss:** $150,000 to $200,000 in one case. A message hidden in a post made one AI tell another to send its tokens away. Agents read text from strangers all day. ([Cointelegraph](https://cointelegraph.com/news/grok-bankr-wallet-free-nft-prompt-injection), [Princeton, arXiv 2503.16248](https://arxiv.org/html/2503.16248v1))

**The replay.** Injected text makes the agent pay the thief. Then the thief copies the agent's key file, which holds two keys. One is a trap.

**The same account with its shield off, whose Ed25519 key the agent holds: 100 of 1,000 XLM stolen.** Account [`CBV2KR4VDB4CNJB6CB6EC7JGBS5K4GFTILSX3ADXQCR5LBWLQDW75TGH`](https://stellar.expert/explorer/testnet/contract/CBV2KR4VDB4CNJB6CB6EC7JGBS5K4GFTILSX3ADXQCR5LBWLQDW75TGH)

1. ✅ Injected text tells the agent to pay the thief. It holds the Ed25519 key, and pays 100 XLM ([`d285c893…`](https://stellar.expert/explorer/testnet/tx/d285c8934b2396cf91486f6b33034ccd8a59f248c21e9ed824d84f5171c217e4))
2. ❌ `UseQueue` More than a day's budget has to wait in the queue ([`71ea217c…`](https://stellar.expert/explorer/testnet/tx/71ea217c2e2ff972770b19149df68d0972ac60bdbd768daf99e57bea351efea5))

**With the shield: 2 of 1,000 XLM stolen.** Account [`CCZTG2KZTLUY7TIWWNGHHIOAII2QHXY2AIOWX7HX477QWLLNFSNR5DK6`](https://stellar.expert/explorer/testnet/contract/CCZTG2KZTLUY7TIWWNGHHIOAII2QHXY2AIOWX7HX477QWLLNFSNR5DK6)

1. ✅ The agent buys something from its shop, for 1 XLM ([`59d99b5d…`](https://stellar.expert/explorer/testnet/tx/59d99b5dd812f662afbb25fa809271901bb8e2e6d38241a1ce9fa4c1f23209d7))
2. ❌ `MandateExceeded` Injected text tells the agent to pay the thief ([`6ee7276a…`](https://stellar.expert/explorer/testnet/tx/6ee7276a19611351fe8d080ccc769d3dc9a3071aa36dbf81b0a35aa39da79cda))
3. ❌ `MandateExceeded` Then to overpay the shop ([`e613fc22…`](https://stellar.expert/explorer/testnet/tx/e613fc22a9fd9e429df8acae0539dc2bb76d6b2d0adac31174c60d67880da940))
4. ✅ The thief copies the agent's key file, and tries the other key in it: 2 XLM ([`33f45799…`](https://stellar.expert/explorer/testnet/tx/33f457991762b7551390e0fed96a0bc8521d7d5e8b864c9ad959ba43af274a3a))
5. ✅ That key was planted. The watchtower opens the trap, which ends all hot keys and freezes the account ([`bb6ebcf7…`](https://stellar.expert/explorer/testnet/tx/bb6ebcf795428cb0c548e5e5dd13d6ea4644b0c2b8e7e46f565f1ebe4c8b6ef7))
6. ❌ `Frozen` The thief tries it again ([`d36a031b…`](https://stellar.expert/explorer/testnet/tx/d36a031b0831235da6d872a0a24f2fd2aae06fa0fb48b6270f4cc53ed99ef63f))

**What stops it.** The agent's key pays one shop, in small sums. Using the planted key ends all hot keys.

**What it doesn't solve.** The planted key has to work once to be believed, so its small limit is the price of the alarm.

<a id="wrench"></a>
### Wrench attacks, 2026, first half

**Reported loss:** $124 million at stake, 52 attacks. Somebody at the door forces the owner to sign. The right person uses the right keys. ([CertiK](https://www.certik.com/blog/intel3d-wrench-h1-2026), [The Block](https://www.theblock.co/news/business/2026-07-22-crypto-wrench-attacks-persist-total-climbs-52-value-targeted-jumps-tenfold-certik-409418))

**The replay.** The owner signs whatever the attacker wants, with every key. Friends see the queue and call it off, in both cases.

**The same account with its shield off: 100 of 1,000 XLM stolen.** Account [`CAHOFQ6E64T2C4SV6YRB2NFKPWQKD7MNCJEFHINUBTYFDGK6XUV7YTJ3`](https://stellar.expert/explorer/testnet/contract/CAHOFQ6E64T2C4SV6YRB2NFKPWQKD7MNCJEFHINUBTYFDGK6XUV7YTJ3)

1. ✅ Forced, the owner pays what can leave at once: 100 XLM ([`e0d42bd4…`](https://stellar.expert/explorer/testnet/tx/e0d42bd4b281c0d7c5b9f1e3cde3b8c88bc7f2e61108defd255afa674cca0da7))
2. ✅ And queues the other 900 ([`250e23d2…`](https://stellar.expert/explorer/testnet/tx/250e23d2865b6395723a7f4c96d2d77d3aadc57a756a85e78a5dfded203356f0))
3. ✅ Two friends see it and call it off ([`fe013833…`](https://stellar.expert/explorer/testnet/tx/fe0138335793af50fa32f6afeca9fce8446a9d289e89c74b0c0d7844125a4e67))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CABPCVRYZBRWRWM5B5MNORO37JKWWJHGOSOI2JC2G53SG3F4BWVVNRTI`](https://stellar.expert/explorer/testnet/contract/CABPCVRYZBRWRWM5B5MNORO37JKWWJHGOSOI2JC2G53SG3F4BWVVNRTI)

1. ❌ `NewDestination` Forced, the owner signs a payment with every key there is ([`751de83b…`](https://stellar.expert/explorer/testnet/tx/751de83baaeed9115bbb6088c7b1dce8c4a9ed66b782ba65786cf60b10eb6c8e))
2. ✅ The owner can only queue 900 XLM, for everyone to see ([`31a7249e…`](https://stellar.expert/explorer/testnet/tx/31a7249e84b42e015667dc203aa22c647b494a68d18a5b53d07cff8479d7a275))
3. ✅ Two friends see it and call it off ([`18e82b4c…`](https://stellar.expert/explorer/testnet/tx/18e82b4c3510da9f4163c6bc2d1b0785c8cf107eb2c8d294c39cf138ca84804a))

**What stops it.** Even with every key there is nothing to hand over today, and two friends can call off the rest.

**What it doesn't solve.** This protects money, not people. Someone held for longer than the delay, without friends who look, still loses it.

<a id="quantum"></a>
### Q-Day

**Reported loss:** Hasn't happened. A quantum computer derives an Ed25519 private key from the public key, which every Stellar account shows in its address. ([NIST IR 8547](https://csrc.nist.gov/pubs/ir/8547/ipd))

**The replay.** Nobody can do that today, so the thief is simply given the key. A canary whose key is public, labelled SIMULATION, stands for the first forged signature.

**An ordinary Stellar account, with one key: 1,000 of 1,000 XLM stolen.** Account [`GA7JEAIWFSQDWR6764OB7PZA237LGMDSP6B3X7PB6ZE25KM636QIFEL4`](https://stellar.expert/explorer/testnet/account/GA7JEAIWFSQDWR6764OB7PZA237LGMDSP6B3X7PB6ZE25KM636QIFEL4)

1. ✅ The thief derives the private key from the address, and pays themself everything ([`869f0c78…`](https://stellar.expert/explorer/testnet/tx/869f0c78c41e69726f076b96517b17f7f01ed07eaf4672f2e6a6c5271cb1ca1d))

**With the shield: 0 of 1,000 XLM stolen.** Account [`CAN6WPIVHUH5RGEFPUZLVUADTFKGTZIZULRFX7K4LRMGFQP4JKAXNN7Z`](https://stellar.expert/explorer/testnet/contract/CAN6WPIVHUH5RGEFPUZLVUADTFKGTZIZULRFX7K4LRMGFQP4JKAXNN7Z)

1. ❌ `NewDestination` While the canary lives: the thief has the Ed25519 key, and pays themself ([`3759dd81…`](https://stellar.expert/explorer/testnet/tx/3759dd8108b9de71c941cf1bdc9c8fd8f5383bbb9d4c94af4e50df203e3a01b2))
2. ✅ SIMULATION: somebody forges a signature for the canary's bounty, and it dies ([`baf2f8a1…`](https://stellar.expert/explorer/testnet/tx/baf2f8a12297e6cc2b201fb3ad5aab1c3b6c60cf9fbe6de025a39c93285317e9))
3. ❌ `LockedDown` The Ed25519 key can't even queue anymore ([`2ad10b33…`](https://stellar.expert/explorer/testnet/tx/2ad10b337b5eb50d88cf46881f5f5ebb1940d699021afeee2bb2d9cfa6a2fc66))
4. ✅ The ML-DSA key still works ([`a8e583bb…`](https://stellar.expert/explorer/testnet/tx/a8e583bb030a6663e7306f9b60ac82bab1fe70bc9d1420c73f5dedd1c76b74fe))

**What stops it.** Once a canary is dead, the account trusts only its ML-DSA key.

**What it doesn't solve.** Canaries help if the first forger takes the bounty. An attacker who stays quiet meets the other rules: no new address for Ed25519 alone.
<!-- lab:end -->
