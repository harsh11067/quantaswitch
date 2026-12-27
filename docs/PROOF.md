# Proof

Every row is a testnet transaction you can open. The attacks are really submitted, with valid fees and enough resources, and the script only accepts them if they fail on chain with exactly this error. `npm run verify` checks all of it again.

[Version 1](#version-1) · [Version 2](#version-2) · [Version 4](#version-4-the-account-is-the-firewall) · [Deployed contracts](#deployed-contracts)

## Version 1

`npm run demo`, about 2 minutes. The delays are shortened so that it finishes: the guardian delay is 10 ledgers and the hybrid phase 1 ledger. Rows 15 to 17 and 19 to 20 use **simulation** canaries whose keys are public. Nobody has broken Ed25519 or P-256.

<!-- proof:start -->
Run of 2026-12-26 09:22 UTC.

| # | Step | Outcome on chain | Tx |
|---|---|---|---|
| 1 | deploy via factory at the predicted address | ✅ | [`ba0e2b9f…`](https://stellar.expert/explorer/testnet/tx/ba0e2b9fcab120312c976e0a59e51f25115d6285670e795320fb1e71e04ce21f) |
| 2 | Classical: Ed25519 spends 10 XLM | ✅ | [`8f74332a…`](https://stellar.expert/explorer/testnet/tx/8f74332a82ee1829785c88f0c0ccd63c487e0995fe63f49296e1a76b4f8e0090) |
| 3 | ARM: commit ML-DSA-65 key with proof of possession, both canaries, sunset 2030 | ✅ | [`924bd9d4…`](https://stellar.expert/explorer/testnet/tx/924bd9d4544d1659c7a70c8b9faab706427d2a98bd36337d104c58e1d28b6009) |
| 4 | Armed: forged Ed25519 tries to replace the PQ key | ❌ `InsufficientSignature` | [`5837640d…`](https://stellar.expert/explorer/testnet/tx/5837640d9f8e1bbb7a5ef15c069f4ab4ad18ce30931a47b3a83a9261ae1ac368) |
| 5 | Armed: Ed25519 spends above its allowance | ❌ `AllowanceExceeded` | [`b689ef62…`](https://stellar.expert/explorer/testnet/tx/b689ef627d49c85d724165bd5d9dd5cf73d3af32a9c6039c24432e90c46438cc) |
| 6 | session key spends 5 XLM within its cap | ✅ | [`affeacdb…`](https://stellar.expert/explorer/testnet/tx/affeacdb340d52d1e732536c16c6e0c23ef8568144c7dbce23ded53baf7a3c89) |
| 6a | add a session key capped at 5 XLM per hour | ✅ | [`5607b497…`](https://stellar.expert/explorer/testnet/tx/5607b49723a9f048eb14d7402be4354cd4a5242d2c917f255810c5945168c723) |
| 7 | session key exceeds its cap | ❌ `SessionCapExceeded` | [`cff74b9d…`](https://stellar.expert/explorer/testnet/tx/cff74b9d16e96f8962054ec90252b084ab80377e01cbf1079c4e486e232aff99) |
| 8 | begin migration with Ed25519 + ML-DSA → Hybrid | ✅ | [`0c3b708e…`](https://stellar.expert/explorer/testnet/tx/0c3b708e003da96b6952dbb3c67d9c5cc69cec34802bb1c57348b5686a498558) |
| 9 | Hybrid: Ed25519 alone tries to spend | ❌ `InsufficientSignature` | [`7094f6d0…`](https://stellar.expert/explorer/testnet/tx/7094f6d02d6ce6dbe7964ab9cd308fb31685664173ed40f8739a5617841cd28d) |
| 9b | Hybrid: Ed25519 + ML-DSA spend | ✅ | [`54c61e8b…`](https://stellar.expert/explorer/testnet/tx/54c61e8b3d4ce42c53c660806092094e3f126fa47993a7172e64c1fa8e95479e) |
| 10 | finalize → PostQuantum, Ed25519 key deleted on chain | ✅ | [`5308a260…`](https://stellar.expert/explorer/testnet/tx/5308a260df4ae7d9dc12be73a792416ddb98157e553356f9d403d26f1f662ec9) |
| 11 | the old Ed25519 key signs a fresh transfer | ❌ `NoClassicalKey` | [`461efd3b…`](https://stellar.expert/explorer/testnet/tx/461efd3b882aa9ab73205cfb6654fb62e1d39525905df0cf4c36fb90dfe6d828) |
| 12 | replay of that exact signed authorization | ❌ `NonceUsed` | [`f9d6ac0d…`](https://stellar.expert/explorer/testnet/tx/f9d6ac0dce59a47924b3bc440170475fba6681960a8d6d1cf73ec8c2c5e40500) |
| 12a | PostQuantum: ML-DSA-65 spends 1 XLM | ✅ | [`41d464b6…`](https://stellar.expert/explorer/testnet/tx/41d464b6a6aa51d6e5a0d7fa58c7aa661721ab0c983fe40283146dc8d752b370) |
| 12b | a genuine signature that was never used, after it expired | ❌ `AuthorizationExpired` | [`dff3d788…`](https://stellar.expert/explorer/testnet/tx/dff3d788d8ed66ff49cf08f9feb39f7532b75c1f6fd941e7ee9eadff9cad313b) |
| 13a | 2 of 2 post-quantum guardians start a recovery | ✅ | [`5f4a0109…`](https://stellar.expert/explorer/testnet/tx/5f4a010914f33a987775b3891bad28bd566d9aa04425d421768509c40237c663) |
| 13b | the owner vetoes it | ✅ | [`7507fb7f…`](https://stellar.expert/explorer/testnet/tx/7507fb7f67451907f0024e47d82423bcbb04d1a395b8d889f32d9209f5dffd9c) |
| 14 | anyone executes it after the delay | ✅ | [`f52dd7a1…`](https://stellar.expert/explorer/testnet/tx/f52dd7a163b035d12a38f908ff5945d7bdfd04ab07bf323ea57c778594134be9) |
| 14a | guardians start a second recovery | ✅ | [`e0e62bd2…`](https://stellar.expert/explorer/testnet/tx/e0e62bd27ce0336fb4f64ae16ffd37b404574fec4f7554002dbd28b49a85e989) |
| 14b | executing before the delay has passed | ❌ `RecoveryNotReady` | [`668a30d1…`](https://stellar.expert/explorer/testnet/tx/668a30d1a92fe901e21c87bcae6fb5375a0cb05a4221700ddf4953c3d4be2e64) |
| 14c | the recovered key spends | ✅ | [`16cdbc9d…`](https://stellar.expert/explorer/testnet/tx/16cdbc9d33c1d989b918061bf1ed8156698df9ae038cfd9b03165bef4b5b0a68) |
| 15 | sync_canaries (permissionless) → LOCKDOWN | ✅ | [`3a964c9e…`](https://stellar.expert/explorer/testnet/tx/3a964c9ec10e438659c4e06db3607dd5ab499cbbf4e4d58df0bfd5fe4a9ee646) |
| 15a | Armed: Ed25519 works while the canary is alive | ✅ | [`25e8dcb9…`](https://stellar.expert/explorer/testnet/tx/25e8dcb97b35327ffec554bf953063b982e5df7edd9f6594619d7c06691fa709) |
| 15b | SIMULATION canary trips and pays its bounty | ✅ | [`30706b84…`](https://stellar.expert/explorer/testnet/tx/30706b84242a5f60e73658013df297b8fe97384d940feb58363237bcdfb8ed3d) |
| 16 | Ed25519 spend after lockdown | ❌ `LockedDown` | [`1c1d0e61…`](https://stellar.expert/explorer/testnet/tx/1c1d0e61e2ccc1d84024eae507538c8cd80205b7e53650b7323093b8fd81344b) |
| 16b | ML-DSA still controls the account | ✅ | [`709b67d7…`](https://stellar.expert/explorer/testnet/tx/709b67d79308aeab4d32f12dcc67aa616f65f6bb8548ac694e72884d2e3d708c) |
| 17 | front-runner submits a copied canary signature | ❌ `InvalidSignature` | [`790aeb84…`](https://stellar.expert/explorer/testnet/tx/790aeb845970f2fc6e6f080bd46fbdae141aea0504a99952372a396247ddb2a7) |
| 18 | the same sheet is used a second time | ❌ `BreakGlassInvalid` | [`c33d37c2…`](https://stellar.expert/explorer/testnet/tx/c33d37c2724b3476e31db384854c922c8a4bb9eb9bfb51458d2c87bb8e5b303e) |
| 18a | break-glass: WOTS signature installs a new PQ key and sheet | ✅ | [`f56f829b…`](https://stellar.expert/explorer/testnet/tx/f56f829b993a793e55c966dba17ab74d617f03604ea427eb404a482d2511c92e) |
| 19 | OpenZeppelin account: Ed25519 spends after the trip | ❌ `PostQuantumRequired` | [`fde5f35b…`](https://stellar.expert/explorer/testnet/tx/fde5f35bc51e6e2c61ee1f0cc94c1974fce9346a45e462fdf0ff687677e445f4) |
| 19a | deploy a stock OpenZeppelin account with Ed25519, ML-DSA and the canary policy | ✅ | [`93d49c93…`](https://stellar.expert/explorer/testnet/tx/93d49c93069b11b748aacafed2b08cf1717d7d60b0513ffd02168d5dc15fdf2b) |
| 19b | OpenZeppelin account: Ed25519 spends while the canaries are alive | ✅ | [`d74b0bf0…`](https://stellar.expert/explorer/testnet/tx/d74b0bf0742e3495b87f70352581fb5b267f801f0ca05c7b11c90d96ab1ddf23) |
| 19c | SIMULATION canary on P-256 trips | ✅ | [`c858f505…`](https://stellar.expert/explorer/testnet/tx/c858f505ca2ac86ecc7133dea702646e115185b94e6aaa22be39956e803480d1) |
| 20 | OpenZeppelin account: ML-DSA still spends | ✅ | [`67b4899b…`](https://stellar.expert/explorer/testnet/tx/67b4899b02535a6bec8d02111ec88814e2c17904a315ded26f2177fec93ff233) |
<!-- proof:end -->

## Version 2

`npm run demo:v2`, about 8 minutes. A "day" of these accounts lasts 10 or 20 seconds. That setting is part of the account, it is visible on chain, and an account that uses it can never reach the last security stage. The council, the auditor and the bad release are made up for the drill. Row 63 trips a **simulation** canary.

<!-- proof-v2:start -->
Run of 2026-12-26 09:15 UTC.

| # | Step | Outcome on chain | Tx |
|---|---|---|---|
| 35 | a hot account and its cold haven are born in one transaction | ✅ | [`9021f624…`](https://stellar.expert/explorer/testnet/tx/9021f62449be05222d76a47c896e44208a4252f0ce49f4ea1df0ad274f67afec) |
| 35a | the Ed25519 key pays 10 XLM at once, from the instant budget of 100 a day | ✅ | [`4235c0e0…`](https://stellar.expert/explorer/testnet/tx/4235c0e022b82e7d5ba8a7094cae6fcad8ccef5d95e5ba2b366efa9fbad247c2) |
| 36 | the thief pays out 101 XLM | ❌ `UseQueue` | [`9b35abdf…`](https://stellar.expert/explorer/testnet/tx/9b35abdfb503be65298dc4ff42ee263fae85535889f323663c01db7a7246b3c1) |
| 37 | the thief queues 600 XLM instead, for everyone to see | ✅ | [`a17f1d27…`](https://stellar.expert/explorer/testnet/tx/a17f1d2781981658e926e5e152c7f6782e6ec3184c291f3e3d3494b4f0db552e) |
| 38 | the thief executes it before the delay is over | ❌ `QueueNotReady` | [`1f8e73c2…`](https://stellar.expert/explorer/testnet/tx/1f8e73c204bdc815a1cbc9dc74733c46f007465ace9a3524a9b493b858480b49) |
| 39 | the owner calls it off with ML-DSA | ✅ | [`a6e1b437…`](https://stellar.expert/explorer/testnet/tx/a6e1b437761f3505a2648208dfce4139f1093a9cae068c3ebfa777d49630b0ab) |
| 39a | the thief executes it all the same | ❌ `NotFound` | [`b9765bb1…`](https://stellar.expert/explorer/testnet/tx/b9765bb131db139865d861e5a73384ef5050914260b3dd1a428d43e510d4e3fb) |
| 40 | the thief calls off the owner's payment | ❌ `TierTooLow` | [`6b7385c4…`](https://stellar.expert/explorer/testnet/tx/6b7385c4046af439fc962590683799a4bd674687f627132e7924a2a710dc2a4f) |
| 40a | the owner queues 200 XLM | ✅ | [`792fdc07…`](https://stellar.expert/explorer/testnet/tx/792fdc07d5672dbf5a18d08de47c638b114027999e9dd06e7ded51a91ab022ba) |
| 40b | after the delay anyone can execute the owner's payment | ✅ | [`b189fe59…`](https://stellar.expert/explorer/testnet/tx/b189fe59111656fef153f27948751727114f96489abb1ca98d4ed0eccf040007) |
| 41 | the thief makes themself the haven | ❌ `InsufficientSignature` | [`24923015…`](https://stellar.expert/explorer/testnet/tx/24923015b06d2033a3bcff15e65ea5ff1aa07cba0a8fc1b1473b0bb138e64f34) |
| 42 | two guardians call it off | ✅ | [`4ca08dec…`](https://stellar.expert/explorer/testnet/tx/4ca08decdb298c4f23c78c2f2796e9f9ce13afb1312452ea7dd66ea43d10ebde) |
| 42a | a thief with BOTH keys proposes it: it has to wait 14 days | ✅ | [`7235ed42…`](https://stellar.expert/explorer/testnet/tx/7235ed42ac52dfe13db8d0b20ca1029cd1682e5ea7bc744fbe1931257d74feb5) |
| 43 | the helper moves everything to the haven, the only place it can | ✅ | [`ada39a15…`](https://stellar.expert/explorer/testnet/tx/ada39a151c1e14c72b29fad8c88d329544df9370d39edc7f9287fa2ddfea0ea1) |
| 44 | a phished ML-DSA signature that was still valid | ❌ `StaleEpoch` | [`8f59f205…`](https://stellar.expert/explorer/testnet/tx/8f59f2051292d9435c72cba88fc07072710bfc606a8ce9dc9f61bef0799d36f6) |
| 44a | the owner voids every signature made so far | ✅ | [`5699eb2f…`](https://stellar.expert/explorer/testnet/tx/5699eb2f22ca462202fbd14a250b0b0b0dc87ff30eb83abc6d437d1c26efb3cf) |
| 45 | a wallet is tricked into signing for a whole day | ❌ `ValidityTooLong` | [`20ec5395…`](https://stellar.expert/explorer/testnet/tx/20ec539556cd65ef5af0fb8c9227063d027a879a86afca4ea8d46169e4509581) |
| 45a | a genuine ML-DSA signature, seconds after it expired | ❌ `SignatureExpired` | [`f0e3091f…`](https://stellar.expert/explorer/testnet/tx/f0e3091f9e83f77345b4d6042fd0efde805f442f7c4ff39fe9a7900c8bb43444) |
| 46 | the helper tries to pay itself | ❌ `InvalidSignature` | [`ea06c7ae…`](https://stellar.expert/explorer/testnet/tx/ea06c7ae10cc3d33bc3ab3fab74bbe073eacf97679c0cf730df13c25f773287d) |
| 47 | the thief pays from a frozen account | ❌ `Frozen` | [`82f8cf87…`](https://stellar.expert/explorer/testnet/tx/82f8cf870342d51b060d6024269874034b6f4264f055d31f2af47508afbb2a19) |
| 47a | one guardian freezes the account | ✅ | [`16facfe5…`](https://stellar.expert/explorer/testnet/tx/16facfe50318f666f4ed21177f64277c369ad03d02e7f3a3c49792b9e49fbdc7) |
| 48 | the freeze ends by itself, and the owner pays | ✅ | [`8333013b…`](https://stellar.expert/explorer/testnet/tx/8333013b8a126495fc381b374ef30bc1386eaa31d7d081ea1a2f64d09d935f57) |
| 49 | 3.0.0 goes live: the followers A and B switch in one ledger, pinned C doesn't | ✅ | [`e73d48ac…`](https://stellar.expert/explorer/testnet/tx/e73d48ac61b495c49af71c11dee09dfbcfc70b0febbf1e43113740cdf2deccaa) |
| 49a | a release registry whose council is three post-quantum accounts | ✅ | [`04a3800a…`](https://stellar.expert/explorer/testnet/tx/04a3800a8422f91ce3d9c08ee16620582ae61aa3897c9d89024e3b26dfd4d974) |
| 49b | release 3.0.0 is audited, soaked on the canary ring, and scheduled with 14 days' notice | ✅ | [`c5b1693d…`](https://stellar.expert/explorer/testnet/tx/c5b1693d04c4cddac74cd54550c1f31c5dc27525ca6c68b0a59c5c4518658144) |
| 50 | anyone has the strict account B pin itself in time | ✅ | [`9450c133…`](https://stellar.expert/explorer/testnet/tx/9450c133d4a166c94a7812e84dd89722250b0b5c0221945ee589ca3527d787d6) |
| 50a | a hacked council schedules 3.1.0, which drops the instant budget. No auditor approved it | ✅ | [`f4d3e465…`](https://stellar.expert/explorer/testnet/tx/f4d3e465587620e63e52670fea41ef0bda15eacf050b34430d34891e528cd7c2) |
| 50b | 3.1.0 goes live: only A runs it | ✅ | [`ea8ece8a…`](https://stellar.expert/explorer/testnet/tx/ea8ece8a8e8749681d41e55e31be929a845cb5a79a777b1d9771db74c35475c9) |
| 51 | the same on A, whose owner accepts any release | ❌ `PolicyNotViolated` | [`d1b521e3…`](https://stellar.expert/explorer/testnet/tx/d1b521e382ae1d8cda5769c3c7aa369d6576f93266efb92cb750ceeb105236d5) |
| 52 | two council members roll back: A is on 3.0.0 again, at once | ✅ | [`2d589d17…`](https://stellar.expert/explorer/testnet/tx/2d589d17e738dca5d89bd64d8c731c4e6b976a3b6f746aa7e29e50a5898daf6f) |
| 53 | B's owner is tricked into moving to it | ❌ `ReleaseNotApproved` | [`76be3a6e…`](https://stellar.expert/explorer/testnet/tx/76be3a6e45976e5eafb7ba6313f94cb4b4b5efe39e8a1086035e98e0e7c31401) |
| 53a | the full council revokes the evil code for good | ✅ | [`04e7a246…`](https://stellar.expert/explorer/testnet/tx/04e7a24664a6a563c301cb4126b1266d27e2e3d6f4e466337748ba2a91de36b9) |
| 54 | an heir uses a dormancy plan before the owner was silent for 60 seconds | ❌ `txBadMinSeqAgeOrGap` | never entered a ledger |
| 54a | after 60 seconds of silence the plan pays 9997.9983057 XLM to the heir | ✅ | [`8be092dd…`](https://stellar.expert/explorer/testnet/tx/8be092dd106a8144f6411ba3251dbe6fd8c9494b7b1b0b4c16f8c48c10f2b461) |
| 54b | a plan is void once its owner has done anything at all | ❌ `txBadSeq` | never entered a ledger |
| 55 | while contested, the thief queues another payment | ❌ `Contested` | [`dcb3f7b9…`](https://stellar.expert/explorer/testnet/tx/dcb3f7b99eed1a0be51ad3b96aaa8320a15c89c4e1bd7a7cfcdf084c99e1b354) |
| 55a | a thief has the ML-DSA key and queues 900 XLM: two guardians call it off | ✅ | [`e30c8f54…`](https://stellar.expert/explorer/testnet/tx/e30c8f545feaa32df526651e3256adf1e7c53636a3352a5a13d599aac43c0a6f) |
| 55b | the guardians start replacing the stolen key | ✅ | [`468c5580…`](https://stellar.expert/explorer/testnet/tx/468c558094cb3da07ded8f67cd80f94a62187fb8ead1881036a7f10d944cdb24) |
| 55c | the thief, who has both keys, vetoes that. The account is now contested | ✅ | [`a61f58bc…`](https://stellar.expert/explorer/testnet/tx/a61f58bcb67dfcaf31154e6aff134eaf0185d7a0d895c1aede458055a76b4927) |
| 55d | but a stranger may send the money to the haven | ✅ | [`be1017a5…`](https://stellar.expert/explorer/testnet/tx/be1017a525da5feaf4e82295c8c4441b2a4405a24982102bbea084169db2cffd) |
| 56 | the printed break-glass sheet ends the dispute with a new key | ✅ | [`7161b320…`](https://stellar.expert/explorer/testnet/tx/7161b3207b119a6b879f1dbdcd1297029217191e6db5a867a451dbf8e6d98384) |
| 56a | new money arrives, and the thief signs with the stolen ML-DSA key | ❌ `PqKeyMismatch` | [`15be99bd…`](https://stellar.expert/explorer/testnet/tx/15be99bdd8ae13f3283bfd98c20ba150554a8b11fe17bb4f2d42ebde88deab6b) |
| 57 | the owner puts the incident on record | ✅ | [`62e85e72…`](https://stellar.expert/explorer/testnet/tx/62e85e72344693de96667f1810de0e4536aa0dc22d8c06fc88731d20b0e001b5) |
| 57a | the Ed25519 key files a false incident report | ❌ `InsufficientSignature` | [`6edd5455…`](https://stellar.expert/explorer/testnet/tx/6edd5455009fecff90b1475ee463f387d255ec174187025355b998552b2e7e00) |
| 58 | the owner turns on two-key mode. It makes the account safer, so it counts at once | ✅ | [`fe532fc1…`](https://stellar.expert/explorer/testnet/tx/fe532fc18c73026255cf57a7f6f41796f0eb7916ec595caf71586bd415b4f7a8) |
| 58a | the thief, who has the Ed25519 key, quietly takes 1 XLM of the daily budget | ❌ `UseQueue` | [`80c4ca03…`](https://stellar.expert/explorer/testnet/tx/80c4ca035d9818b51aa7906b997ada4f68552f70b6b88de4b7be90964f42161b) |
| 58b | the thief queues 600 XLM. Nobody is watching, and nobody answers | ✅ | [`a778dee5…`](https://stellar.expert/explorer/testnet/tx/a778dee5717abb4e0f4110928b289900edeb38c27de7cc975bf375b5e4d6e698) |
| 58c | the thief confirms their own payment | ❌ `NotAllowedForTier` | [`ecb17037…`](https://stellar.expert/explorer/testnet/tx/ecb170378bd966f1041cd6934e2924875ce2243aa935290785fecdfbbee6345b) |
| 58d | the delay is over and still nobody has stopped the theft, but it can't leave | ❌ `NotConfirmed` | [`289efffb…`](https://stellar.expert/explorer/testnet/tx/289efffbad67a040632bb9ed32e948e5bb5c0b79d984bb3a9eae6f038d7daa0d) |
| 59 | the owner queues 200 XLM | ✅ | [`94a02bef…`](https://stellar.expert/explorer/testnet/tx/94a02befa5b614ab115896b5cf0683bc95ffdb25e92bba3de862a090dc321a86) |
| 59a | a thief who has only the ML-DSA key claims to be the Ed25519 key, and confirms it | ❌ `InsufficientSignature` | [`0e0ed9d2…`](https://stellar.expert/explorer/testnet/tx/0e0ed9d2b34d47f22e3fee9f3fdeb0b0256bb5af493023846d1f08f6e910ce5b) |
| 59b | two guardians confirm the owner's payment | ✅ | [`c7caff04…`](https://stellar.expert/explorer/testnet/tx/c7caff040558b38b5f1b094394ddeae67248bfcd2d80faf60d2c261855379bc1) |
| 59c | the confirmed payment leaves | ✅ | [`76702525…`](https://stellar.expert/explorer/testnet/tx/767025255b987b673a8e954aeaadf6d24c280b53981a87c9b0c6409c3120d5ef) |
| 60 | a thief with BOTH keys turns two-key mode off: it has to wait 14 days | ✅ | [`192ae01d…`](https://stellar.expert/explorer/testnet/tx/192ae01d6aff9a13295cfccd3d32924549167ce630868b0dd01de25e33d87f06) |
| 60a | which leaves the guardians two weeks to call it off | ✅ | [`5989a336…`](https://stellar.expert/explorer/testnet/tx/5989a3369aafb43ab50b0c90778a9abdb4feda657a8df02ac812b97af4d41aff) |
| 61 | an ordinary G… account boards the Lifeboat: one signature, and its money stays where it is | ✅ | [`12b5bb45…`](https://stellar.expert/explorer/testnet/tx/12b5bb4562a1cd7df6385be5b60a174ba1797c0e757a6fc04b6845ad2890ebee) |
| 62 | a stranger tries to move it while nothing is wrong | ❌ `Calm` | [`b9cb24f7…`](https://stellar.expert/explorer/testnet/tx/b9cb24f7fb126f95861cb9ccd90c94c222981ffb40730599dca110085a6c30a6) |
| 63 | SIMULATION: somebody forges an Ed25519 signature, and a canary trips | ✅ | [`51eecf3a…`](https://stellar.expert/explorer/testnet/tx/51eecf3ac1753d7ed3f73250fad4121937bac73fcf023ef91c2b08b6c2c7c6d2) |
| 64 | the owner is asleep. A stranger carries everything to the owner's haven, and earns 0.5% | ✅ | [`a6630324…`](https://stellar.expert/explorer/testnet/tx/a6630324504c2433f537d17f33379ca5347d67d6a4f774f951124b9d309b2b6a) |
| 65 | another ordinary account boards, with a crew of two friends | ✅ | [`113f36e4…`](https://stellar.expert/explorer/testnet/tx/113f36e44cfabc776d4427df7e645833396b847a9c460f07ea61b265a9cca5d7) |
| 65a | it loses its key, and both friends call distress | ✅ | [`531bee7e…`](https://stellar.expert/explorer/testnet/tx/531bee7e9d3346ce5a87edd8956810a784c9d371af0a40218b4fb64d07946b3c) |
| 65b | its money moves to its haven. For a distress call nobody earns anything | ✅ | [`8631f903…`](https://stellar.expert/explorer/testnet/tx/8631f90346c3b3463dc0dae824bff0b05b9a8b4b0c11f580716a25468009a976) |
<!-- proof-v2:end -->

## Version 4: the account is the firewall

Rows G: an unchanged OpenZeppelin account with our guard, and a thief who has every owner key. Rows T: a team's vault, with up to five stolen keys. Rows L: one person's vault, and their heirs. The accounts run on a fast clock, where a day lasts seconds, so that weeks fit into a demo. Repeat it with `npm run demo:v4`.

<!-- proof-v4:start -->
Run of 2026-12-27 00:23 UTC.

| # | Step | Outcome on chain | Tx |
|---|---|---|---|
| G1 | an unchanged OpenZeppelin account is born with the guard on its first rule | ✅ | [`7ea35db5…`](https://stellar.expert/explorer/testnet/tx/7ea35db59da5342ec6ee6a3169628c8bed86c2fc9c119bf2eb7e66d103b7e8b7) |
| G2 | the owner pays 10 XLM to somebody known, at once | ✅ | [`bb6142dc…`](https://stellar.expert/explorer/testnet/tx/bb6142dcfff14027d36f6ce76b4fc9014d0193623f17c242350e070cfc6a827e) |
| G3 | a thief with BOTH owner keys pays themself | ❌ `NewPayee` | [`98c50219…`](https://stellar.expert/explorer/testnet/tx/98c50219be50ef6b56d701bf5ea934126bb713dcf05ce2662f572babf2a957dd) |
| G3a | the thief sends more than the daily budget to somebody known | ❌ `OverBudget` | [`b9ef6a27…`](https://stellar.expert/explorer/testnet/tx/b9ef6a27d57c1ebb492749b255a7a94c5d252f9a5892d233f1e48267ad6662f4) |
| G3b | the thief asks for an allowance instead of a payment | ❌ `Allowance` | [`ec2ccf0c…`](https://stellar.expert/explorer/testnet/tx/ec2ccf0c42bf53b536ed016dd1dc8ce017634a33942e54d4c81799332b68b114) |
| G3c | the thief adds a rule that the guard isn't on | ❌ `OpenRule` | [`f2ea2723…`](https://stellar.expert/explorer/testnet/tx/f2ea27232578683f6ba980c8ed2b9d9df2923ddf9530cd651587ed3f6217e9f9) |
| G3d | a signer whose verifier no auditor of this account has read | ❌ `Unattested` | [`42b1020f…`](https://stellar.expert/explorer/testnet/tx/42b1020fcdc56eee1d6f0da06de137140b46fca7e64593f411768467c95f8a00) |
| G3e | the thief takes the guard off | ❌ `Settings` | [`6c923166…`](https://stellar.expert/explorer/testnet/tx/6c92316681f53e93e2ec2e1fa486f30e15b0dd0c0c48df84e15d2f66421de55c) |
| G3f | the thief announces a payment, without the witness | ❌ `WitnessMissing` | [`bd793398…`](https://stellar.expert/explorer/testnet/tx/bd793398c85f28d743f770bc267fd64a17e915a94759e1cf7080cdd83ee8ec4b) |
| G3g | the thief lies to the witness about what is signed | ❌ `WitnessBlind` | [`85a999e0…`](https://stellar.expert/explorer/testnet/tx/85a999e0acb86b56c44734b71673d1b45b0ee4b2659da0e430277ebbd462e4c5) |
| G4 | a good price for something that only calls itself USDC | ❌ `FakeAsset` | [`9cf606af…`](https://stellar.expert/explorer/testnet/tx/9cf606af50bfea220cc366153b4bee1bbf3dfb548c8895af5f950ac2bc9c8c3c) |
| G5 | the owner announces 300 XLM to a new payee. A guardian stands behind it | ✅ | [`635360fb…`](https://stellar.expert/explorer/testnet/tx/635360fbfa32462a8209d034a2f6a8942f0886dc6ac46779e0fe0bc3cc7ab560) |
| G5a | the thief, with both keys, calls it off | ❌ `Backed` | [`2312c86c…`](https://stellar.expert/explorer/testnet/tx/2312c86c8c18cfc2e43d3bf506c49cdd1b696d67b2025ef190fd14a16cfb9683) |
| G5b | after a public day the payment goes through, exactly as announced | ✅ | [`e103badd…`](https://stellar.expert/explorer/testnet/tx/e103baddf49f0cc9a200f3b85f3d885e92e695427c09204f4ed050db829abfdb) |
| G6 | a thief who has fooled the witness, too, announces 600 XLM to themself | ✅ | [`d3f7626f…`](https://stellar.expert/explorer/testnet/tx/d3f7626fb0b92ec2281b2318cc79b74df64dd0c6324b6c62b7cd2b5cc44bac72) |
| G6a | a guardian presses stop: a day's freeze, and the announcement is gone | ✅ | [`581ec8b4…`](https://stellar.expert/explorer/testnet/tx/581ec8b4e8fc03835bf9ac4563ee43641290f8c02fb5ba2d262a053414d5658a) |
| G6b | the thief pays somebody known from the frozen account | ❌ `Frozen` | [`02ba0c57…`](https://stellar.expert/explorer/testnet/tx/02ba0c573167eb1aaa74df65200737148361018ed333ff4b6c605d7dcb5eec19) |
| G6c | the owner still reaches the haven | ✅ | [`6f772628…`](https://stellar.expert/explorer/testnet/tx/6f772628a4561fff9607d496192a5e224d906ae12641305765d36f7a9803a131) |
| G6d | the day passes, but the theft was cancelled | ❌ `NewPayee` | [`3c52c320…`](https://stellar.expert/explorer/testnet/tx/3c52c3201813192834a46539e3711cff424ef50ee41066a1ba269766931eb2e4) |
| G7 | the owner announces a rule for an agent: 2 XLM a call, 5 a day, one shop | ✅ | [`694a66f5…`](https://stellar.expert/explorer/testnet/tx/694a66f54318270d6ff83899fdf468094fff8f1901e3132000d0db72b902adaf) |
| G7a | two public days later the agent is hired | ✅ | [`45939c28…`](https://stellar.expert/explorer/testnet/tx/45939c2877e27406c68c817813b451102ed1b679189406340e9d4b09db5539c8) |
| G7b | the agent buys something for 2 XLM, with a key of its own | ✅ | [`87423ce6…`](https://stellar.expert/explorer/testnet/tx/87423ce6603bb716917288cef3caadca3b33a436498c9a18726b27824f8f3103) |
| G7c | a prompt injection makes the agent pay the thief | ❌ `MandatePayee` | [`d074faac…`](https://stellar.expert/explorer/testnet/tx/d074faac94dca718137b221063a11a88b65a3e16a62163322da21fe30f2b66fc) |
| G7d | the agent pays the shop too much at once | ❌ `MandateOver` | [`fa5c0a79…`](https://stellar.expert/explorer/testnet/tx/fa5c0a7928c35725c7ff9c07e0d4e6cac47557527e504124ef4c365fb55bd3bc) |
| G7e | the agent calls a contract it has no business with | ❌ `MandateCall` | [`87dd1ad7…`](https://stellar.expert/explorer/testnet/tx/87dd1ad765d6f137f42fdbcb59aae927c50beddec7f8a1bdb922ae76554a09ad) |
| G8 | somebody reveals the tripwire's secret: the agent is out, and the account freezes | ✅ | [`df8d5c5a…`](https://stellar.expert/explorer/testnet/tx/df8d5c5a5a61828bb4cb42e50741b99a08cfcc8ba3c4f08b6eff5dee57596bd8) |
| G8a | the freeze is over, but the agent's mandate isn't coming back | ❌ `MandateEnded` | [`a5aee7c8…`](https://stellar.expert/explorer/testnet/tx/a5aee7c8e3e5b997ad0b5f7e1a8aae490fc50417e9de59619fb130820a6d644f) |
| G9 | a deal, signed for its outcome: nothing may be missing afterwards | ✅ | [`74eb1748…`](https://stellar.expert/explorer/testnet/tx/74eb1748bdc68e0f4a3c82ed18f6f6a18e60c035e46eda4f9a4e3b51dc8aa251) |
| G9a | the market turns crooked between signing and landing | ❌ `Broken` | [`5ba357b1…`](https://stellar.expert/explorer/testnet/tx/5ba357b1083a4173d3176bffe4367d784182bb879911a0e5217a4bedbd4f8392) |
| T1 | a vault for six people: no key alone can move anything | ✅ | [`59b2eb7a…`](https://stellar.expert/explorer/testnet/tx/59b2eb7af349d26e2c6827e2864c9d18c6f369c0a0b901b646a299ee88c4fb3a) |
| T2 | one person starts a payment, and tries to make it alone | ❌ `Signers` | [`15a601ce…`](https://stellar.expert/explorer/testnet/tx/15a601ce72f2be5162e76ce1f66192dc1dabd27a85da632e13179307e9fdcdcb) |
| T2a | they approve their own payment | ❌ `OwnIntent` | [`0bc56d6a…`](https://stellar.expert/explorer/testnet/tx/0bc56d6ad6c87cce786c78d77856a21852807a2c505af09b472b53e977d1010c) |
| T2b | a second person approves | ✅ | [`b2183e95…`](https://stellar.expert/explorer/testnet/tx/b2183e9519b65963e722c90d4ec001ab2eb994b17385d0ec27c9d37c8f62912d) |
| T2c | a stranger carries it out: 50 XLM to a known payee | ✅ | [`da509fca…`](https://stellar.expert/explorer/testnet/tx/da509fca37943fc4c2b9349d6d3f2d2a3c9c1998af84f2d8cfb6a93e9c66db89) |
| T3 | 51 more on the same day is 101 in total, so it needs a third person | ❌ `Signers` | [`a9db0aa1…`](https://stellar.expert/explorer/testnet/tx/a9db0aa1ad46a1963bb23fd9bb5b7b28af7a3da5a248db7dc07034f92933d635) |
| T4 | a thief with TWO keys pays a new address: nobody else has read it | ❌ `WitnessMissing` | [`4f40940d…`](https://stellar.expert/explorer/testnet/tx/4f40940d8d5a60d3f275f0c3d15b46b3d7f2643cfad6a334d0ea5b99e9a4b22c) |
| T4a | the verifier was shown something harmless | ❌ `WitnessBlind` | [`c71dca53…`](https://stellar.expert/explorer/testnet/tx/c71dca53b47b13c7a7a94811dc5c64a7b70422bccb48e705b9562b262583fc18) |
| T4b | the verifier is fooled as well: the first payment waits a day all the same | ❌ `TooEarly` | [`f459beeb…`](https://stellar.expert/explorer/testnet/tx/f459beebb81ff433597c8942ce8e8384cecc8dd6a3f1710a49249ae906b2199b) |
| T4c | one person whose only job is to say no rejects it | ✅ | [`f29c4083…`](https://stellar.expert/explorer/testnet/tx/f29c40838b10497efca9b7d07ea6c912abdb675d6df2f93a502124e63347f75b) |
| T4d | the thief tries again | ❌ `NoSuchIntent` | [`7717fd84…`](https://stellar.expert/explorer/testnet/tx/7717fd848bd55a9ddf69ace36be745ffc059108ef59aa54bb6cbbbfa8a480f26) |
| T5 | the vault trades with a contract, only if nothing is missing afterwards | ✅ | [`eef9ddda…`](https://stellar.expert/explorer/testnet/tx/eef9ddda473dba3d1e78c82bad431f5090fc56d0c39d9aa4b134f48069d03bf6) |
| T5a | the market turns crooked after everybody has approved | ❌ `Broken` | [`4a708571…`](https://stellar.expert/explorer/testnet/tx/4a708571c7868247b44615dfcea9981c5107066f6d03da7318ba7f67580e2d44) |
| T6 | three admins' keys are stolen: the vault still says for two days what they are up to | ❌ `TooEarly` | [`a89a06ee…`](https://stellar.expert/explorer/testnet/tx/a89a06eeffee6b4b1560fe69c5c742f447077cffa04074d6167b1f6b02b85b1e) |
| T6a | one freezer stops everything | ✅ | [`73e6af72…`](https://stellar.expert/explorer/testnet/tx/73e6af7243c7145f01502c65bca34120d8e7d293b7cbd9049c18c8e1b1d9a62b) |
| T6b | a payment from the frozen vault | ❌ `Frozen` | [`3ff1be43…`](https://stellar.expert/explorer/testnet/tx/3ff1be431bf2411d763c3f217968dff6435cf23f2a0fe60cf9c06c178d3f8d63) |
| T6c | and brings all of it to the haven, the only place a freezer can send it | ✅ | [`2bed7607…`](https://stellar.expert/explorer/testnet/tx/2bed7607ef438fffc8efb617e89c438beedff1c08fe5db891fca2181055d1ef7) |
| T7 | two public days later, a member whose key was stolen is replaced | ✅ | [`d4024c61…`](https://stellar.expert/explorer/testnet/tx/d4024c610e3f6f49e35f52212ee88debd6ad1d987b7c48fb52d8a9f6fad6f934) |
| T8 | the old key starts a payment | ❌ `WrongRole` | [`9a30e9db…`](https://stellar.expert/explorer/testnet/tx/9a30e9db09141c7193cb1c87e682ed604d0c7bb2e94a9c5055d7c0ec43fa1d00) |
| L1 | one person's vault, with two heirs and a friend | ✅ | [`9c9b82a5…`](https://stellar.expert/explorer/testnet/tx/9c9b82a5573cf398ef07ce2ff55c44d11e0dc57c01e972015e3fb0daec8d23aa) |
| L2 | an heir can't wait | ❌ `StillAlive` | [`0b8f241f…`](https://stellar.expert/explorer/testnet/tx/0b8f241f5cc245917e1205e092bddf4af743ce896e516cb9e9056539097a99e9) |
| L3 | after two silent days an heir says so, in public | ✅ | [`59b111a9…`](https://stellar.expert/explorer/testnet/tx/59b111a9155256249f2e083197721cc64caef66805c1de8a9e2b9310aac5c645) |
| L4 | the owner was only travelling. One tap ends it | ✅ | [`d2dd8cb6…`](https://stellar.expert/explorer/testnet/tx/d2dd8cb6d5485634f27d768157b52e7a3669e6e05a5b54c0ca214f423861bc9c) |
| L4a | the heirs try to go on | ❌ `NoEstate` | [`5d856072…`](https://stellar.expert/explorer/testnet/tx/5d85607217b83f50d38277ae306e118d8c8f3a6619a6ac9f9cdd045297e94933) |
| L5 | silence again, and this time nobody answers | ✅ | [`8291d15b…`](https://stellar.expert/explorer/testnet/tx/8291d15b9b3545494ac3eddfc6a10446c8fc8072de219e81e78feb8890c07675) |
| L5a | one heir alone isn't enough | ❌ `Signers` | [`d0e36555…`](https://stellar.expert/explorer/testnet/tx/d0e365552fac13cb12bd53288d1479d549011284d7ccfa3da660430f5d9bec71) |
| L5b | the friend agrees that it is time | ✅ | [`683cea14…`](https://stellar.expert/explorer/testnet/tx/683cea141622041611641d2349bd5b7ee1c2dfadf10f3c84cf664ffd76308389) |
| L5c | the owner is called for one more day | ❌ `TooEarly` | [`b47b4de6…`](https://stellar.expert/explorer/testnet/tx/b47b4de65dc1e3603d27c575a529ad58b9250cd0553573dee476a6226fc2219a) |
| L6 | a quarter goes to the heirs, 60 to 40 | ✅ | [`ac49ff25…`](https://stellar.expert/explorer/testnet/tx/ac49ff2584dffeba4d11affebbceeeb38cb84ebe19222d8afc4b8c49b2301faa) |
| L6a | the rest has to wait: the owner could still come back | ❌ `NothingDue` | [`9dccd611…`](https://stellar.expert/explorer/testnet/tx/9dccd6116518d77c471e4fd18f8f73fe33e2bb309fb8894987858adccb1d85c0) |
| L7 | two days later the rest follows | ✅ | [`f4691b04…`](https://stellar.expert/explorer/testnet/tx/f4691b04b817e688c7ac6687d19e311ca83b0dd23a7917069c7fac69de9d4310) |
<!-- proof-v4:end -->

## Deployed contracts

### Version 1

<!-- contracts:start -->
| Contract | ID |
|---|---|
| `quanta-factory` | [`CAYOG47XRDUNGHNQYTPRRCSESUKC4MEUD45QYJDLPBQ7ZCIYLW2G3ACH`](https://stellar.expert/explorer/testnet/contract/CAYOG47XRDUNGHNQYTPRRCSESUKC4MEUD45QYJDLPBQ7ZCIYLW2G3ACH) |
| `quantum-canary` on Ed25519, **real**: nobody knows its key | [`CC45MX6FIAD55IMHJ77YY5U2TPN3FS5V5ZCRHVGCICZMPS4EDKJ7BFEC`](https://stellar.expert/explorer/testnet/contract/CC45MX6FIAD55IMHJ77YY5U2TPN3FS5V5ZCRHVGCICZMPS4EDKJ7BFEC) |
| `quantum-canary` on P-256, **real**: nobody knows its key | [`CD7DC2NEZTWQVLTZFU66HJ5LOFC2SDWJCPZB3QU6VYZYLGFSD4CX2XUA`](https://stellar.expert/explorer/testnet/contract/CD7DC2NEZTWQVLTZFU66HJ5LOFC2SDWJCPZB3QU6VYZYLGFSD4CX2XUA) |
| `mldsa-verifier`, for OpenZeppelin accounts | [`CD7I2TVHL5G6IUUAEZ7GG56ZMB4ESA6VIZNS4G3GEDJAFBRPZBA7UVLG`](https://stellar.expert/explorer/testnet/contract/CD7I2TVHL5G6IUUAEZ7GG56ZMB4ESA6VIZNS4G3GEDJAFBRPZBA7UVLG) |
| `canary-policy`, for OpenZeppelin accounts | [`CANN6JJH7VPPOJTBXYKQQM72IF7XDG3WBIJ535WR3VFTY7HK3T7QNYHK`](https://stellar.expert/explorer/testnet/contract/CANN6JJH7VPPOJTBXYKQQM72IF7XDG3WBIJ535WR3VFTY7HK3T7QNYHK) |
| Example `quanta-account`, now PostQuantum | [`CDJPDDWFDIJ3SUB3RMURU72TD4KIBNIDO3H4TM7Q2GJLLNVM2GXSJXIC`](https://stellar.expert/explorer/testnet/contract/CDJPDDWFDIJ3SUB3RMURU72TD4KIBNIDO3H4TM7Q2GJLLNVM2GXSJXIC) |
| Example OpenZeppelin account that uses both | [`CCG6MQ7WDPX776UD3JENEV2D2AY23FTPK4JLV5IB5NLHOWFWE427BDQ5`](https://stellar.expert/explorer/testnet/contract/CCG6MQ7WDPX776UD3JENEV2D2AY23FTPK4JLV5IB5NLHOWFWE427BDQ5) |
| Demo canary, **SIMULATION**: its key is public | [`CCIT3FUZL2VDHO72YZQRK56AKULAHYD5SLOV5KANAIO2YRFZAY2WPQBX`](https://stellar.expert/explorer/testnet/contract/CCIT3FUZL2VDHO72YZQRK56AKULAHYD5SLOV5KANAIO2YRFZAY2WPQBX) |
| Demo canary on P-256, **SIMULATION**: its key is public | [`CBXAL4VBMHX4FY23NAI3BLSF3ECNBRTKA5BEJZT2GOYCAGKQZI27I4TC`](https://stellar.expert/explorer/testnet/contract/CBXAL4VBMHX4FY23NAI3BLSF3ECNBRTKA5BEJZT2GOYCAGKQZI27I4TC) |
<!-- contracts:end -->

`npm run verify` recomputes both canary keys from their published strings with RFC 9380 (`edwards25519_XMD:SHA-512_ELL2_RO_` and `P256_XMD:SHA-256_SSWU_RO_`) and compares them to the values on chain. The **Canary** page does the same in your browser.

### Version 2

<!-- contracts-v2:start -->
| Contract | ID |
|---|---|
| `quanta-factory-v2` | [`CC4PA4J6PX6C6LDCN4G4DTVP2UNCQFXCUVPUISKPBS5CNGNCQ5PFSASZ`](https://stellar.expert/explorer/testnet/contract/CC4PA4J6PX6C6LDCN4G4DTVP2UNCQFXCUVPUISKPBS5CNGNCQ5PFSASZ) |
| `incident-registry` | [`CATICKOE5HXT2YSEVYU4Z74QGQLKMKK5FNXY4CPQGEEBUSH3UIPFSCMR`](https://stellar.expert/explorer/testnet/contract/CATICKOE5HXT2YSEVYU4Z74QGQLKMKK5FNXY4CPQGEEBUSH3UIPFSCMR) |
| `lifeboat`, for ordinary accounts | [`CC7DYSU5RDR4TXQ6EC6NZZPXLB5KGT6QVPPV6QHQD45UP5VFMCERVPQS`](https://stellar.expert/explorer/testnet/contract/CC7DYSU5RDR4TXQ6EC6NZZPXLB5KGT6QVPPV6QHQD45UP5VFMCERVPQS) |
| Example vault, robbed and rescued | [`CCIYN7TV53DO3FMVI2DUKFSWDKZ327K2VBDR7TKN3AS2CX4PMC46RU74`](https://stellar.expert/explorer/testnet/contract/CCIYN7TV53DO3FMVI2DUKFSWDKZ327K2VBDR7TKN3AS2CX4PMC46RU74) |
| Its haven | [`CCGPPYOFRLA6UUREZ6LCO5QNPFMD3JYOQEBXY6X3MIA3OGKYM5GCZRLU`](https://stellar.expert/explorer/testnet/contract/CCGPPYOFRLA6UUREZ6LCO5QNPFMD3JYOQEBXY6X3MIA3OGKYM5GCZRLU) |
| Example vault in two-key mode | [`CCADN7FWLEVY6OZMFHPE6VLDST3NCYMOBB4ERIFXXOLSEUSW5LJSOMPZ`](https://stellar.expert/explorer/testnet/contract/CCADN7FWLEVY6OZMFHPE6VLDST3NCYMOBB4ERIFXXOLSEUSW5LJSOMPZ) |
| `release-registry` of the **DRILL**, with a council we made up | [`CCYM5WK5IVAG473ATAKK5A32VQVUNIRDFWSZREWX5NECZL6356BQKEKK`](https://stellar.expert/explorer/testnet/contract/CCYM5WK5IVAG473ATAKK5A32VQVUNIRDFWSZREWX5NECZL6356BQKEKK) |
| Account A, follows every release | [`CDDEI477KIRNHLJRSJIL7O6PGXTEWN6TT2X757XGURFWMHBMJB4TEU5U`](https://stellar.expert/explorer/testnet/contract/CDDEI477KIRNHLJRSJIL7O6PGXTEWN6TT2X757XGURFWMHBMJB4TEU5U) |
| Account B, follows with rules | [`CCU2UAPYST22CY2MOOQUKF25JYCYU2CCP2LOU32H63QZXWH2E3OSDEEU`](https://stellar.expert/explorer/testnet/contract/CCU2UAPYST22CY2MOOQUKF25JYCYU2CCP2LOU32H63QZXWH2E3OSDEEU) |
| Account C, pinned | [`CAUVU4RS4D4NSDFV3GW5GH3QJJITN5WPJVPVEGRYLN6M4RYKXA7NCVNQ`](https://stellar.expert/explorer/testnet/contract/CAUVU4RS4D4NSDFV3GW5GH3QJJITN5WPJVPVEGRYLN6M4RYKXA7NCVNQ) |
<!-- contracts-v2:end -->

### Version 4

<!-- contracts-v4:start -->
| Contract | ID |
|---|---|
| `quanta-guard`, the policy for OpenZeppelin accounts. One for everybody | [`CCT3LHNWQCOWBREFZY6YVQSQJXC6DL5Z4WWQOG2VN6T5UZ77RDHRWCLD`](https://stellar.expert/explorer/testnet/contract/CCT3LHNWQCOWBREFZY6YVQSQJXC6DL5Z4WWQOG2VN6T5UZ77RDHRWCLD) |
| `witness-verifier` | [`CB7T7R4VI4V7JBGNQURIT4ZWX3M7NHZ4A6K5O7IAY573SJPTPGZXLKDO`](https://stellar.expert/explorer/testnet/contract/CB7T7R4VI4V7JBGNQURIT4ZWX3M7NHZ4A6K5O7IAY573SJPTPGZXLKDO) |
| `asset-passport`. Its three attesters are ours | [`CCL6PDOW5VO7M6BINHDFVPNOXMDTOT53YSFSS76TCAMJJPL6KEUTWXJW`](https://stellar.expert/explorer/testnet/contract/CCL6PDOW5VO7M6BINHDFVPNOXMDTOT53YSFSS76TCAMJJPL6KEUTWXJW) |
| `module-registry`, open to every auditor | [`CC2NPAML4BW4PWPMJXGBF65ZCV4F25I32NMC7YTC6TAIQ5QI24VM6RYZ`](https://stellar.expert/explorer/testnet/contract/CC2NPAML4BW4PWPMJXGBF65ZCV4F25I32NMC7YTC6TAIQ5QI24VM6RYZ) |
| `outcome` | [`CDURDRG4QQE6ZNCL6PTIOTJLWUR2WSDK7K53PDS2UU3QM5VM53KJKXYI`](https://stellar.expert/explorer/testnet/contract/CDURDRG4QQE6ZNCL6PTIOTJLWUR2WSDK7K53PDS2UU3QM5VM53KJKXYI) |
| USDC on testnet, verified by the passport | [`CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA`](https://stellar.expert/explorer/testnet/contract/CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA) |
| Example OpenZeppelin account with the guard | [`CBVP7MIAHGIQMNLZ4Y5WZYYALF3A2ESR4K6EG7B5GHPZX6M37ZPT6VPB`](https://stellar.expert/explorer/testnet/contract/CBVP7MIAHGIQMNLZ4Y5WZYYALF3A2ESR4K6EG7B5GHPZX6M37ZPT6VPB) |
| Example `quanta-vault` of six people, robbed and rescued | [`CAURODYMXOIZHZG5RC7SJPUHECHRO4TEFAXWC5NNPEIAXUQNOE53Z7OX`](https://stellar.expert/explorer/testnet/contract/CAURODYMXOIZHZG5RC7SJPUHECHRO4TEFAXWC5NNPEIAXUQNOE53Z7OX) |
| Example `quanta-vault` of one person, handed to the heirs | [`CAKC3ZXJXW6R6IJAXYVWCFD5LP277TTRT53MHBRVT5FLTFI66U4WEOCH`](https://stellar.expert/explorer/testnet/contract/CAKC3ZXJXW6R6IJAXYVWCFD5LP277TTRT53MHBRVT5FLTFI66U4WEOCH) |
| An asset of our own that calls itself USDC, **FAKE on purpose** | [`CCJJIM6TR557T4OQBZAWLC3CEYCYN35PSKLUHLML3LOGIPGKLAER4JPM`](https://stellar.expert/explorer/testnet/contract/CCJJIM6TR557T4OQBZAWLC3CEYCYN35PSKLUHLML3LOGIPGKLAER4JPM) |
<!-- contracts-v4:end -->
