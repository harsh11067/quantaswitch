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
Run of 2026-12-27 07:13 UTC.

| # | Step | Outcome on chain | Tx |
|---|---|---|---|
| 35 | a hot account and its cold haven are born in one transaction | ✅ | [`7c1acb59…`](https://stellar.expert/explorer/testnet/tx/7c1acb59658e5996020dad50dbaffc50172aabbeeddbfd21545caf6187204355) |
| 35a | the Ed25519 key pays 10 XLM at once, from the instant budget of 100 a day | ✅ | [`b512b6e0…`](https://stellar.expert/explorer/testnet/tx/b512b6e059e660be147dd242edb4d30adc5b7e0e413a73fab0cf9fd997b9d503) |
| 36 | the thief pays out 101 XLM | ❌ `UseQueue` | [`e4c217a6…`](https://stellar.expert/explorer/testnet/tx/e4c217a628f84bd15e1c5d0e8f89f627539604115e6ea7a53f0bbc8f94bbe9d8) |
| 37 | the thief queues 600 XLM instead, for everyone to see | ✅ | [`652ff776…`](https://stellar.expert/explorer/testnet/tx/652ff776225647094cafc81bfa03c6ee3c1083892350c6cdca04a8d2efef5165) |
| 38 | the thief executes it before the delay is over | ❌ `QueueNotReady` | [`b5799254…`](https://stellar.expert/explorer/testnet/tx/b57992542c2551b2ba42f3d3da1c9cc3c2f72833c7a824cfda9291c1ba5b5ba1) |
| 39 | the owner calls it off with ML-DSA | ✅ | [`aa753a97…`](https://stellar.expert/explorer/testnet/tx/aa753a97c3ebfa22b8bf4922de28dd63716229acd865a8e568c9ad683cca5887) |
| 39a | the thief executes it all the same | ❌ `NotFound` | [`55d75429…`](https://stellar.expert/explorer/testnet/tx/55d75429009f16e25b0173a992aa8906d88ecc4d892849024f24227b800a79e0) |
| 40 | the thief calls off the owner's payment | ❌ `TierTooLow` | [`388fd460…`](https://stellar.expert/explorer/testnet/tx/388fd460f5f77c66bd7bd7c3ec9b59214e05c540b438ab78d5d0bfe7c914ef65) |
| 40a | the owner queues 200 XLM | ✅ | [`194f980e…`](https://stellar.expert/explorer/testnet/tx/194f980e37270359bf38b55ca89f80ebd6f34d3d8e5b661febdeb132ef98e37e) |
| 40b | after the delay anyone can execute the owner's payment | ✅ | [`18a33f8e…`](https://stellar.expert/explorer/testnet/tx/18a33f8e8eed5bb120c7184abd607a774143d56a380568199816bd17416fd0a8) |
| 41 | the thief makes themself the haven | ❌ `InsufficientSignature` | [`bb5b6d16…`](https://stellar.expert/explorer/testnet/tx/bb5b6d16d1a3f28f1604eda5aa357b49f189e0aa30733e1638eee92e697ffefb) |
| 42 | two guardians call it off | ✅ | [`49b52fe6…`](https://stellar.expert/explorer/testnet/tx/49b52fe65712fa003839c6072d4f57825f815ab47c8411f3925d52c006629dc6) |
| 42a | a thief with BOTH keys proposes it: it has to wait 14 days | ✅ | [`fc137c86…`](https://stellar.expert/explorer/testnet/tx/fc137c86fbabe730f4a8e7177b6f9004770f8d827883e3650d695668ec5e7815) |
| 43 | the helper moves everything to the haven, the only place it can | ✅ | [`264f11cd…`](https://stellar.expert/explorer/testnet/tx/264f11cd85588d555803711069b7371116d96caddbf19b6ab9b53978564d83eb) |
| 44 | a phished ML-DSA signature that was still valid | ❌ `StaleEpoch` | [`c39883b6…`](https://stellar.expert/explorer/testnet/tx/c39883b65220ec2593290cad31cd2d5be208cfbf922aab86bf042ca1b04cbe67) |
| 44a | the owner voids every signature made so far | ✅ | [`d6344b09…`](https://stellar.expert/explorer/testnet/tx/d6344b09e7e32e16f0e4c04ca384de8db20c66efd2f18d2db1aa8c1ef152c218) |
| 45 | a wallet is tricked into signing for a whole day | ❌ `ValidityTooLong` | [`6d76fe06…`](https://stellar.expert/explorer/testnet/tx/6d76fe068f2e4e6024df239cf6d930218933c88d6b9024ab07827aecfc1b0060) |
| 45a | a genuine ML-DSA signature, seconds after it expired | ❌ `SignatureExpired` | [`1df9b100…`](https://stellar.expert/explorer/testnet/tx/1df9b1008e27b2d32932986bc0825ca2efe9a90c4afa72719b4bbfd0de6fa488) |
| 46 | the helper tries to pay itself | ❌ `InvalidSignature` | [`677fcf7e…`](https://stellar.expert/explorer/testnet/tx/677fcf7e3117348bd8fa532fe6de0d2d420fa7008d5fab7267acda73b7d2eefb) |
| 47 | the thief pays from a frozen account | ❌ `Frozen` | [`96785bde…`](https://stellar.expert/explorer/testnet/tx/96785bde2a4c6c38a940efbc7bb8a95bb43e37d038b8568cc1fd5e0802a580c8) |
| 47a | one guardian freezes the account | ✅ | [`3c7a9055…`](https://stellar.expert/explorer/testnet/tx/3c7a90554ffc4696429c2ba58fbfd28f699cca9679592c06007145d123dbbc6c) |
| 48 | the freeze ends by itself, and the owner pays | ✅ | [`f1f90aee…`](https://stellar.expert/explorer/testnet/tx/f1f90aeebd33def7456a485104b76cdb86bbdb14c74db5e52071945f3f1ce2c4) |
| 49 | 3.1.0 goes live: the followers A and B switch in one ledger, pinned C doesn't | ✅ | [`34974595…`](https://stellar.expert/explorer/testnet/tx/349745952e218b23c2b3c660b98bf22237fa44118d685be2bacf8abf1db66f7f) |
| 49a | a release registry whose council is three post-quantum accounts | ✅ | [`02cb689a…`](https://stellar.expert/explorer/testnet/tx/02cb689a0cc89dc1752348e84315d5ed99c26aceabf189eb6b68dd6647ba8c34) |
| 49b | release 3.1.0 is audited, soaked on the canary ring, and scheduled with 14 days' notice | ✅ | [`029f4588…`](https://stellar.expert/explorer/testnet/tx/029f4588167cbe370c752fba7903a7298d8cdc9f011364b50c91eabee9651c17) |
| 50 | anyone has the strict account B pin itself in time | ✅ | [`52e40c96…`](https://stellar.expert/explorer/testnet/tx/52e40c967d1abb54b886669b742508e82d58d57ee3f17287a127ea3d7bc83b9d) |
| 50a | a hacked council schedules 3.2.0, which drops the instant budget. No auditor approved it | ✅ | [`ab06bdba…`](https://stellar.expert/explorer/testnet/tx/ab06bdbaff17b240fb7e5b2c3c2e608f20c9caf2fda6d166d62d466f1c55976e) |
| 50b | 3.2.0 goes live: only A runs it | ✅ | [`e0fbbb60…`](https://stellar.expert/explorer/testnet/tx/e0fbbb60c4db14b773462ab89409e9bab8b930922f09f36b989298133110194f) |
| 51 | the same on A, whose owner accepts any release | ❌ `PolicyNotViolated` | [`90342888…`](https://stellar.expert/explorer/testnet/tx/90342888088c00f63970626b629fa8921821accf3d26fed113cbe5dafc61a6fe) |
| 52 | two council members roll back: A is on 3.1.0 again, at once | ✅ | [`4adb0bcb…`](https://stellar.expert/explorer/testnet/tx/4adb0bcb26e392dd0622c26738b4db1a8d63040024fba1937cc50d009aa7b03a) |
| 53 | B's owner is tricked into moving to it | ❌ `ReleaseNotApproved` | [`288d8b75…`](https://stellar.expert/explorer/testnet/tx/288d8b7506536d10d7e65f8f0a5d7e72bf706a1dd8c6a637488b8935a00ed80d) |
| 53a | the full council revokes the evil code for good | ✅ | [`88f1f097…`](https://stellar.expert/explorer/testnet/tx/88f1f097827a485cdac2c0fba8150ee74faca2e48b42af7af6e0c05913f540b5) |
| 54 | an heir uses a dormancy plan before the owner was silent for 60 seconds | ❌ `txBadMinSeqAgeOrGap` | never entered a ledger |
| 54a | after 60 seconds of silence the plan pays 9997.9983057 XLM to the heir | ✅ | [`d05ead55…`](https://stellar.expert/explorer/testnet/tx/d05ead55043e9990ff8741fa0bba51cdc9c3b19e5c3f0ccca79d6beccd324618) |
| 54b | a plan is void once its owner has done anything at all | ❌ `txBadSeq` | never entered a ledger |
| 55 | while contested, the thief queues another payment | ❌ `Contested` | [`c40dc1a2…`](https://stellar.expert/explorer/testnet/tx/c40dc1a2abcee5053f6443ebbaafad90a7ff17ca99b362a6f8ffa9ed2b9589be) |
| 55a | a thief has the ML-DSA key and queues 900 XLM: two guardians call it off | ✅ | [`7782067f…`](https://stellar.expert/explorer/testnet/tx/7782067f0bb9a98e2806062e2896b9c72423b35ce4a9214461c34c768f32c12b) |
| 55b | the guardians start replacing the stolen key | ✅ | [`69caa3dc…`](https://stellar.expert/explorer/testnet/tx/69caa3dc21dae0d896fd1f7ed55047447e811952b76f52a02755bc43fb82b390) |
| 55c | the thief, who has both keys, vetoes that. The account is now contested | ✅ | [`f43d8615…`](https://stellar.expert/explorer/testnet/tx/f43d86150abecb6b54ccf0d643af29f79a0272bfb7a46aca8a279c65d7aebf19) |
| 55d | but a stranger may send the money to the haven | ✅ | [`422da563…`](https://stellar.expert/explorer/testnet/tx/422da56300e1ddc3f0dce44b856908f83a5dea5d273fc0e74445d1b78aeee149) |
| 56 | the printed break-glass sheet ends the dispute with a new key | ✅ | [`96546f6e…`](https://stellar.expert/explorer/testnet/tx/96546f6e31875bb862853479048515c43c7b19f590eccb1aaa07f324899dc6f3) |
| 56a | new money arrives, and the thief signs with the stolen ML-DSA key | ❌ `PqKeyMismatch` | [`e26b11ac…`](https://stellar.expert/explorer/testnet/tx/e26b11ac41f310a2a97fe6f9a1ee846b54ccaf7a0f4a604272b56c9e92a8187d) |
| 57 | the owner puts the incident on record. A call to another contract needs both keys | ✅ | [`0e2d3d5e…`](https://stellar.expert/explorer/testnet/tx/0e2d3d5ed90e323a1f87b4d394c38fc4273b550f923251e6d5491ca4d62537e5) |
| 57a | the Ed25519 key files a false incident report | ❌ `InsufficientSignature` | [`48aca8a6…`](https://stellar.expert/explorer/testnet/tx/48aca8a682c4de4be169fb2effab5d614bd5204a103b569067b344d4b7cac736) |
| 58 | the owner turns on two-key mode. It makes the account safer, so it counts at once | ✅ | [`355aef55…`](https://stellar.expert/explorer/testnet/tx/355aef55f4e4570fbeed7cb6738ecf460301b37d26f38626ab604d390a3b3731) |
| 58a | the thief, who has the Ed25519 key, quietly takes 1 XLM of the daily budget | ❌ `UseQueue` | [`789615de…`](https://stellar.expert/explorer/testnet/tx/789615de59fd1b5a2c8539b045f784be8e0a025b062dd95488ade48163ed6657) |
| 58b | the thief queues 600 XLM. Nobody is watching, and nobody answers | ✅ | [`41153022…`](https://stellar.expert/explorer/testnet/tx/4115302232d57e3764a04454f4435f335f0ddbe5be01ff99808bf3e432d02dce) |
| 58c | the thief confirms their own payment | ❌ `NotAllowedForTier` | [`958d6a1e…`](https://stellar.expert/explorer/testnet/tx/958d6a1e23ace1e530c2dfe34df7d192f6a8fee785e626cb4163783d0d96d2ea) |
| 58d | the delay is over and still nobody has stopped the theft, but it can't leave | ❌ `NotConfirmed` | [`5d292a84…`](https://stellar.expert/explorer/testnet/tx/5d292a840af0d5dc38e74be1ae598a963b8363a6d79924bf18c545c648283b2d) |
| 59 | the owner queues 200 XLM | ✅ | [`1dc6de0c…`](https://stellar.expert/explorer/testnet/tx/1dc6de0c2a5b1630020a4e9a1639a0ed5d726e0c9851ec0c6f5cef7cb3fbac1f) |
| 59a | a thief who has only the ML-DSA key claims to be the Ed25519 key, and confirms it | ❌ `InsufficientSignature` | [`5d3d6686…`](https://stellar.expert/explorer/testnet/tx/5d3d66861f8b8362bcb1bad8af7541ad5e5d0ad2a81338560f0a232c11ddcd6e) |
| 59b | two guardians confirm the owner's payment | ✅ | [`f70279a4…`](https://stellar.expert/explorer/testnet/tx/f70279a4287a91f07fccf8cc6dfb2e7a541ceaae6bfe5c22c52efa5e970ad9a9) |
| 59c | the confirmed payment leaves | ✅ | [`7d590c3c…`](https://stellar.expert/explorer/testnet/tx/7d590c3c29d34192fbf5f4ea66917004f7e4611efbb2efc1aa68c91c8ef6e26d) |
| 60 | a thief with BOTH keys turns two-key mode off: it has to wait 14 days | ✅ | [`9787321d…`](https://stellar.expert/explorer/testnet/tx/9787321da7fb408587f3bfef7e2009aaeca221cbb01fae7f5a859eaf2b67dfc3) |
| 60a | which leaves the guardians two weeks to call it off | ✅ | [`ddd6b780…`](https://stellar.expert/explorer/testnet/tx/ddd6b780ac8ce5568d0e2f3288fe0407579252ee9089e515688961e618567ba6) |
| 61 | an ordinary G… account boards the Lifeboat: one signature, and its money stays where it is | ✅ | [`09d298c4…`](https://stellar.expert/explorer/testnet/tx/09d298c4dddf89e9244fe4a82737335270e33c5750e2ad8a9f7e84d94964c9bc) |
| 62 | a stranger tries to move it while nothing is wrong | ❌ `Calm` | [`31145afd…`](https://stellar.expert/explorer/testnet/tx/31145afd6d595f4ca8f920ab07ef49a51c158ff39e79b985b2fb37c0f6045d87) |
| 63 | SIMULATION: somebody forges an Ed25519 signature, and a canary trips | ✅ | [`5caf3e57…`](https://stellar.expert/explorer/testnet/tx/5caf3e570bcd301f189e5a579a973c8f549a0ac92a3fa3cd27c498599263d91b) |
| 64 | the owner is asleep. A stranger carries everything to the owner's haven, and earns 0.5% | ✅ | [`77871bf0…`](https://stellar.expert/explorer/testnet/tx/77871bf01c04d9b4f0c25f38e5710404474eb1b1e08ca09e076b96df6923b5b8) |
| 65 | another ordinary account boards, with a crew of two friends | ✅ | [`dc90773e…`](https://stellar.expert/explorer/testnet/tx/dc90773e3073bb1a5234c67929ed7bcecd037c03e20970f79ad4931af80284e7) |
| 65a | it loses its key, and both friends call distress | ✅ | [`4be9d01d…`](https://stellar.expert/explorer/testnet/tx/4be9d01db4012a9c40bbdc0bc411a49eb8301460701da1365441985affc55e5a) |
| 65b | its money moves to its haven. For a distress call nobody earns anything | ✅ | [`979dd1af…`](https://stellar.expert/explorer/testnet/tx/979dd1af24388a9960235bddbd59f0c6b91371c0aace09db2691d89fe8b941b6) |
<!-- proof-v2:end -->

## Version 4: the account is the firewall

Rows G: an unchanged OpenZeppelin account with our guard, and a thief who has every owner key. Rows T: a team's vault, with up to five stolen keys. Rows L: one person's vault, and their heirs. The accounts run on a fast clock, where a day lasts seconds, so that weeks fit into a demo. Repeat it with `npm run demo:v4`.

<!-- proof-v4:start -->
Run of 2026-12-27 07:11 UTC.

| # | Step | Outcome on chain | Tx |
|---|---|---|---|
| G1 | an unchanged OpenZeppelin account is born with the guard on its first rule | ✅ | [`d4f449c0…`](https://stellar.expert/explorer/testnet/tx/d4f449c0ee222739426c094d8833030f7b18d4154414e7ee5d698260c7db2096) |
| G2 | the owner pays 10 XLM to somebody known, at once | ✅ | [`b425437a…`](https://stellar.expert/explorer/testnet/tx/b425437afc9adef530ebcac0920da64436467cec24ce3561c7fa4117f06a2a78) |
| G3 | a thief with BOTH owner keys pays themself | ❌ `NewPayee` | [`a1b312b8…`](https://stellar.expert/explorer/testnet/tx/a1b312b8898dbf6e44a5569a5ffe673514a19bbf425791bc2106f2279a900672) |
| G3a | the thief sends more than the daily budget to somebody known | ❌ `OverBudget` | [`71258cf2…`](https://stellar.expert/explorer/testnet/tx/71258cf23e3e5111ce259407e9c2f34dddfa9deeab8e04ff400ddf67bdb026dc) |
| G3b | the thief asks for an allowance instead of a payment | ❌ `Allowance` | [`cd67c666…`](https://stellar.expert/explorer/testnet/tx/cd67c666fa522bc4549b7a022ff7850e314e03c210a0596ca513206e6d290b3d) |
| G3c | the thief adds a rule that the guard isn't on | ❌ `OpenRule` | [`0daf5d58…`](https://stellar.expert/explorer/testnet/tx/0daf5d58d2df8650411898efb534b8f9ca66315aae658d5c4281174a96395fc3) |
| G3d | a signer whose verifier no auditor of this account has read | ❌ `Unattested` | [`3061c395…`](https://stellar.expert/explorer/testnet/tx/3061c395aa4a61f5c931ad0b409ee5a1766f39ad32ace7c0d91d60e4591d048f) |
| G3e | the thief takes the guard off | ❌ `Settings` | [`a7b26923…`](https://stellar.expert/explorer/testnet/tx/a7b2692307e2febfb492e4bccb56ded98cbde408f81518351f9f13ac1e599c99) |
| G3f | the thief announces a payment, without the witness | ❌ `WitnessMissing` | [`7d77863c…`](https://stellar.expert/explorer/testnet/tx/7d77863c55cc8db0c25ba5ac5c3c6397c6ce145db0f5f6e29737a72e53edf76b) |
| G3g | the thief lies to the witness about what is signed | ❌ `WitnessBlind` | [`8a03ad6a…`](https://stellar.expert/explorer/testnet/tx/8a03ad6a91aa4366976f80acdf0c73839e13cbfd60ac8a0b83b6a335388671df) |
| G4 | a good price for something that only calls itself USDC | ❌ `FakeAsset` | [`4fbcde99…`](https://stellar.expert/explorer/testnet/tx/4fbcde9911bc4cc15593a9ee2983772382f58562c78551b80a6574fd147ab6da) |
| G5 | the owner announces 300 XLM to a new payee. A guardian stands behind it | ✅ | [`a2082ebc…`](https://stellar.expert/explorer/testnet/tx/a2082ebc7a671311a8e396b5e248480c2823be7e18214da0c5ec589113613fe7) |
| G5a | the thief, with both keys, calls it off | ❌ `Backed` | [`b2e32fda…`](https://stellar.expert/explorer/testnet/tx/b2e32fda54e1b30658c82af4efed2697a46d99dc57c7c6063177927fab7b4195) |
| G5b | after a public day the payment goes through, exactly as announced | ✅ | [`699ae2fe…`](https://stellar.expert/explorer/testnet/tx/699ae2febd0a5cf4886b21116932e36633c34f29722161a10bcd035da916dea8) |
| G6 | a thief who has fooled the witness, too, announces 600 XLM to themself | ✅ | [`4387826e…`](https://stellar.expert/explorer/testnet/tx/4387826e1be4014936af2bd606d13d28053510eb19a4934587b057714fd328d7) |
| G6a | a guardian presses stop: a day's freeze, and the announcement is gone | ✅ | [`167f4e07…`](https://stellar.expert/explorer/testnet/tx/167f4e07bcdb6b98ef31c1a6e8cd3d7b0cdaf1834a2fd38b8c38279540e0731c) |
| G6b | the thief pays somebody known from the frozen account | ❌ `Frozen` | [`db8d4d9f…`](https://stellar.expert/explorer/testnet/tx/db8d4d9f3d078fca35a1097e85fab3b7ac0fd1483c2b6992448acde889b66096) |
| G6c | the owner still reaches the haven | ✅ | [`861c4ea7…`](https://stellar.expert/explorer/testnet/tx/861c4ea7e8791404fc0ab5ab395a7a4822aa389180066e1c786aeaccef11aa20) |
| G6d | the day passes, but the theft was cancelled | ❌ `NewPayee` | [`d1c4fd7f…`](https://stellar.expert/explorer/testnet/tx/d1c4fd7f38fa4bd5913281d3bf4d13f00693524227282df1c0d767cd419aaacf) |
| G7 | the owner announces a rule for an agent: 2 XLM a call, 5 a day, one shop | ✅ | [`96df09ec…`](https://stellar.expert/explorer/testnet/tx/96df09ec61b8400ba9e2dc3ca12bb6dde9174d9028e47a40c6524828b8b98683) |
| G7a | two public days later the agent is hired | ✅ | [`8dabd59b…`](https://stellar.expert/explorer/testnet/tx/8dabd59bf63c92c67c109ed4e43e0315de45bbf432dc42687eb0cd061e3c8395) |
| G7b | the agent buys something for 2 XLM, with a key of its own | ✅ | [`660a3be1…`](https://stellar.expert/explorer/testnet/tx/660a3be1c13e21e70a7e6e5cfb823cb9533410fce9dc458191aa240b187cab5f) |
| G7c | a prompt injection makes the agent pay the thief | ❌ `MandatePayee` | [`365e54bb…`](https://stellar.expert/explorer/testnet/tx/365e54bb6fad9b348e99b33d9a239458625ba7e7aa7269ea0974090b47e20c81) |
| G7d | the agent pays the shop too much at once | ❌ `MandateOver` | [`18fc76bd…`](https://stellar.expert/explorer/testnet/tx/18fc76bda4dc9be01a46ea1ae5d8d8ce7d1b7f5cb2ee1b962a6248b4ec68ee55) |
| G7e | the agent calls a contract it has no business with | ❌ `MandateCall` | [`64e0d8fc…`](https://stellar.expert/explorer/testnet/tx/64e0d8fc8849bbe4bddddad6df13fb035e5807d671ee87ec58a438f6c61bf109) |
| G8 | somebody reveals the tripwire's secret: the agent is out, and the account freezes | ✅ | [`f8789a37…`](https://stellar.expert/explorer/testnet/tx/f8789a37397dba2c8a285edca0ca0f541a8fd564b808e1b4e460e45c9e07a42b) |
| G8a | the freeze is over, but the agent's mandate isn't coming back | ❌ `MandateEnded` | [`a547caec…`](https://stellar.expert/explorer/testnet/tx/a547caecbf9153db572f1db0a740c85cd5344813c966f0c0804b92261902e847) |
| G9 | the market is on the owner's list, but nobody has seen this account use it | ❌ `UnknownContract` | [`a83e9c10…`](https://stellar.expert/explorer/testnet/tx/a83e9c1001b28c3e70e35b051cc48ed6e63ce5e637d460e529250b21427dd8e9) |
| G9a | so the owner announces the deal, and what it does with the market | ✅ | [`f0bbbf7b…`](https://stellar.expert/explorer/testnet/tx/f0bbbf7b8958b7ee6d939a241e2b653e5c55c1195ee14100944f58d66f524951) |
| G9b | after a public day it goes through. From now on the account knows this market | ✅ | [`cd6e6991…`](https://stellar.expert/explorer/testnet/tx/cd6e699118e01fd92b569c3b71ecac76847345923142351ec38c5a0b5e24ae6b) |
| G9c | the next deal needs no wait. It is signed for its outcome: nothing may be missing afterwards | ✅ | [`d0f2456f…`](https://stellar.expert/explorer/testnet/tx/d0f2456ff2841318a148b0fa36b8ae8ba21ae4bc5ec83f71a6174e95028124c5) |
| G9d | a thief with every key has the known market name the thief | ❌ `NewPayee` | [`20df7bc1…`](https://stellar.expert/explorer/testnet/tx/20df7bc1e2e0b2f6112342f19c94bceaf8a42320e50e2ce77a763f87fabc6010) |
| G9e | the market turns crooked between signing and landing | ❌ `Broken` | [`d9fbe8fe…`](https://stellar.expert/explorer/testnet/tx/d9fbe8fe4a3eebf0ddf463c683cefe87826243be05e47350a65780f4f6720f1b) |
| T1 | a vault for six people: no key alone can move anything | ✅ | [`dca22aa9…`](https://stellar.expert/explorer/testnet/tx/dca22aa95ceec4595c24ce4940d062f5e832d5c9c9bd56fbba733f731462e581) |
| T2 | one person starts a payment, and tries to make it alone | ❌ `Signers` | [`d9be2de6…`](https://stellar.expert/explorer/testnet/tx/d9be2de6350ad51c86967417ad13781fa0d5bc9d68219de60322a8fb90d0cb41) |
| T2a | they approve their own payment | ❌ `OwnIntent` | [`286805f8…`](https://stellar.expert/explorer/testnet/tx/286805f875155ea164fa5e9fcc33fe73394ac225a5840b1830f036d3cd739cba) |
| T2b | a second person approves | ✅ | [`69c6c982…`](https://stellar.expert/explorer/testnet/tx/69c6c9821d2f3f3400c0378de8f5a49a4a308ea842503703964054dfcf8a8636) |
| T2c | a stranger carries it out: 50 XLM to a known payee | ✅ | [`fd0415b6…`](https://stellar.expert/explorer/testnet/tx/fd0415b6b42c983ce2ea5c7bfabeb76a880ed1c06ee4baf64f400a00062aba21) |
| T3 | 51 more on the same day is 101 in total, so it needs a third person | ❌ `Signers` | [`43b4a58c…`](https://stellar.expert/explorer/testnet/tx/43b4a58ca4dacc98655142b5c3c031f743a259ec1a6664311a657364c6b0f1c8) |
| T4 | a thief with TWO keys pays a new address: nobody else has read it | ❌ `WitnessMissing` | [`bdbbb27b…`](https://stellar.expert/explorer/testnet/tx/bdbbb27b51ec58f382a1c8ab3e598a85c4bf05235d6cc7fead179ca747bc97b2) |
| T4a | the verifier was shown something harmless | ❌ `WitnessBlind` | [`c7425a20…`](https://stellar.expert/explorer/testnet/tx/c7425a202106c20e50a8303bf8fc97d3d6960555e44abf4b309ca6367bcdfd61) |
| T4b | the verifier is fooled as well: the first payment waits a day all the same | ❌ `TooEarly` | [`4c9104d6…`](https://stellar.expert/explorer/testnet/tx/4c9104d6045f86136d8d1495391dd7d83ebf18c4e8a1da85116f4ef66c80a776) |
| T4c | one person whose only job is to say no rejects it | ✅ | [`43f06f7c…`](https://stellar.expert/explorer/testnet/tx/43f06f7c4ad4d0a8f7b388056ad375aa271326febb80fc5f45931775d5f851b2) |
| T4d | the thief tries again | ❌ `NoSuchIntent` | [`34d69b7c…`](https://stellar.expert/explorer/testnet/tx/34d69b7cf7045232dcd5e8c85ace4d913611d1b17eb8cadc4786b3c59044a4af) |
| T5 | the market is on the list, and two admins and the verifier agree. The first deal waits all the same | ❌ `TooEarly` | [`95fa8457…`](https://stellar.expert/explorer/testnet/tx/95fa8457e2fbc0db163aa395024f20e9ea39233194d2ae2af0407731df9fef95) |
| T5a | after two public days the vault knows this market | ✅ | [`745587d2…`](https://stellar.expert/explorer/testnet/tx/745587d259790af0e9262c5b445165933e63f7f98813a2104a4fe535d84b76b5) |
| T5b | the next deal needs no wait. It counts only if nothing is missing afterwards | ✅ | [`edf89bc7…`](https://stellar.expert/explorer/testnet/tx/edf89bc73fbb05131e20eec66c419303e8bf7ecdee6cadfe0e3bacbb6fe8c15d) |
| T5c | the market turns crooked after everybody has approved | ❌ `Broken` | [`c5b9a740…`](https://stellar.expert/explorer/testnet/tx/c5b9a74000cf192d3deba76af52dcc22f9839f1375ec244788c611077b4bec99) |
| T6 | three admins' keys are stolen: the vault still says for two days what they are up to | ❌ `TooEarly` | [`9a1244d4…`](https://stellar.expert/explorer/testnet/tx/9a1244d40f18d3f246ff98aafc48eafc8dc97dd461869731cf346dd9467efc77) |
| T6a | one freezer stops everything | ✅ | [`6ce656a6…`](https://stellar.expert/explorer/testnet/tx/6ce656a614925ad3b11c81cee71ed2162493ee91a161cfd048ba25450b8cfe43) |
| T6b | a payment from the frozen vault | ❌ `Frozen` | [`03cffd87…`](https://stellar.expert/explorer/testnet/tx/03cffd873b225e62608d5df138f1b2222941eff4f37e3f1e4d04910c58be71e6) |
| T6c | and brings all of it to the haven, the only place a freezer can send it | ✅ | [`a4d3eff0…`](https://stellar.expert/explorer/testnet/tx/a4d3eff03db20b77d04939147aa0c7cdea6661967d944ec538467188f1aaaedf) |
| T7 | two public days later, a member whose key was stolen is replaced | ✅ | [`5e073305…`](https://stellar.expert/explorer/testnet/tx/5e07330594ce2e0ee35e06bd759c66d349445e63574327f76620802414c69293) |
| T8 | the old key starts a payment | ❌ `WrongRole` | [`14efd062…`](https://stellar.expert/explorer/testnet/tx/14efd062e41fc13064e494809c09ef4bd32a47709b728959e5a7e2f1d7df4625) |
| L1 | one person's vault, with two heirs and a friend | ✅ | [`70a122ca…`](https://stellar.expert/explorer/testnet/tx/70a122cabd9c770772fbbccf2bfa33762004fd349ba59bd5f0de52fbca816cc3) |
| L2 | an heir can't wait | ❌ `StillAlive` | [`a854e966…`](https://stellar.expert/explorer/testnet/tx/a854e9666dd7dbbfaa4ffc8770dec1330169b1ebd8cc13d1b20793cca251d555) |
| L3 | after two silent days an heir says so, in public | ✅ | [`1a1d35bd…`](https://stellar.expert/explorer/testnet/tx/1a1d35bd369fcfbb71db37cbb79746f8ea34b717ef7af732df665a3c3fd5882d) |
| L4 | the owner was only travelling. One tap ends it | ✅ | [`f3ac57dd…`](https://stellar.expert/explorer/testnet/tx/f3ac57ddb29d0a67fc891f95166d259d941b60046c1e4d59684cbf622ee2976b) |
| L4a | the heirs try to go on | ❌ `NoEstate` | [`3f3e6e1e…`](https://stellar.expert/explorer/testnet/tx/3f3e6e1eda977ac4292a866ea19b4686ad88cf843303b3cca00375cc0c500e43) |
| L5 | silence again, and this time nobody answers | ✅ | [`16316025…`](https://stellar.expert/explorer/testnet/tx/16316025a59e39e54f3ea4516d59d01280ca44643717e50bfeec7912374764fb) |
| L5a | one heir alone isn't enough | ❌ `Signers` | [`5a923b53…`](https://stellar.expert/explorer/testnet/tx/5a923b534810c1558267f94f2cf04be9277d9254c55531e39af4254982d22b3d) |
| L5b | the friend agrees that it is time | ✅ | [`1e607152…`](https://stellar.expert/explorer/testnet/tx/1e60715291d8f93eee09ceb45965f3b74b73354995ed1cd9dca6c85bc6b83927) |
| L5c | the owner is called for one more day | ❌ `TooEarly` | [`c26a7c55…`](https://stellar.expert/explorer/testnet/tx/c26a7c556a4821c2b692f392b331cdb839a86a6c494ee1c29439c5131e7f23d8) |
| L6 | a quarter goes to the heirs, 60 to 40 | ✅ | [`fd05f318…`](https://stellar.expert/explorer/testnet/tx/fd05f3189e1e253172160164029f5f2184d9bd129de2979d8633efa040496f0b) |
| L6a | the rest has to wait: the owner could still come back | ❌ `NothingDue` | [`c57d0c53…`](https://stellar.expert/explorer/testnet/tx/c57d0c5368d2d54347879f1b1434a0a730fee169142ffbb4a5fbd79984509f00) |
| L7 | two days later the rest follows | ✅ | [`10e97f00…`](https://stellar.expert/explorer/testnet/tx/10e97f00b196780023288253223ba80df87fe394c7f73d8772ffff58a9383624) |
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
| `quanta-factory-v2` | [`CCPW5RFX2ZEKDGCO2ENPHJIWPGOSLMZDT4LZIW3LXTZG3V5S6JWHMYV6`](https://stellar.expert/explorer/testnet/contract/CCPW5RFX2ZEKDGCO2ENPHJIWPGOSLMZDT4LZIW3LXTZG3V5S6JWHMYV6) |
| `incident-registry` | [`CBND5TRPTHAWDX3AWOQMMDQP6MUOSZOQBA7N4SWFG6WWVLSW4236QCMV`](https://stellar.expert/explorer/testnet/contract/CBND5TRPTHAWDX3AWOQMMDQP6MUOSZOQBA7N4SWFG6WWVLSW4236QCMV) |
| `lifeboat`, for ordinary accounts | [`CBHKKMB4WSKHGAWKEYYPN44GOIH3J37QVMB27AQNI7YPIVMDHSYKI5IG`](https://stellar.expert/explorer/testnet/contract/CBHKKMB4WSKHGAWKEYYPN44GOIH3J37QVMB27AQNI7YPIVMDHSYKI5IG) |
| Example vault, robbed and rescued | [`CBDKFEPSMDHU5P7I7LYEOKUCJLRP3NXGXVYIMRQ6VFWILJ5OHQWR64ED`](https://stellar.expert/explorer/testnet/contract/CBDKFEPSMDHU5P7I7LYEOKUCJLRP3NXGXVYIMRQ6VFWILJ5OHQWR64ED) |
| Its haven | [`CBROMBUODFV5VZNEAZC2FXW62QVZN4WHBMOX4XZ3MEUI7HGCOBUNJMMR`](https://stellar.expert/explorer/testnet/contract/CBROMBUODFV5VZNEAZC2FXW62QVZN4WHBMOX4XZ3MEUI7HGCOBUNJMMR) |
| Example vault in two-key mode | [`CC4LJRROVY37X6YFSJZML2PNH45BJBXPLSE2DYJQYZ6QLFZO6KDOHJXG`](https://stellar.expert/explorer/testnet/contract/CC4LJRROVY37X6YFSJZML2PNH45BJBXPLSE2DYJQYZ6QLFZO6KDOHJXG) |
| `release-registry` of the **DRILL**, with a council we made up | [`CCGQYNL572HLI4PHHEJIQGKV2CFCSQMBZBQFIR6VVQ5VCDDTSHZQRWIC`](https://stellar.expert/explorer/testnet/contract/CCGQYNL572HLI4PHHEJIQGKV2CFCSQMBZBQFIR6VVQ5VCDDTSHZQRWIC) |
| Account A, follows every release | [`CDNUR4VJUN3HEL2YEUTG2OMNXYVSDMT53K5RF57H47ZLYIEBZRSXGER7`](https://stellar.expert/explorer/testnet/contract/CDNUR4VJUN3HEL2YEUTG2OMNXYVSDMT53K5RF57H47ZLYIEBZRSXGER7) |
| Account B, follows with rules | [`CAEAHOI7C56ZHOKUDB2ZO5MVRNXH3K7OQQIFVHR7MRP6NPLU2NDQNEQV`](https://stellar.expert/explorer/testnet/contract/CAEAHOI7C56ZHOKUDB2ZO5MVRNXH3K7OQQIFVHR7MRP6NPLU2NDQNEQV) |
| Account C, pinned | [`CAKMVNXSSWKPFRJLIHO4H5QGVEPYUKY4QYH6RNSNCM6YOFQ2QLQBPN3T`](https://stellar.expert/explorer/testnet/contract/CAKMVNXSSWKPFRJLIHO4H5QGVEPYUKY4QYH6RNSNCM6YOFQ2QLQBPN3T) |
<!-- contracts-v2:end -->

### Version 4

<!-- contracts-v4:start -->
| Contract | ID |
|---|---|
| `quanta-guard`, the policy for OpenZeppelin accounts. One for everybody | [`CCLB47A4YUQ7ZM4Z33PMYTTQCVMBIFG4M6XKMFAUE3RANVUKZOUXGDBU`](https://stellar.expert/explorer/testnet/contract/CCLB47A4YUQ7ZM4Z33PMYTTQCVMBIFG4M6XKMFAUE3RANVUKZOUXGDBU) |
| `witness-verifier` | [`CAVGZ662K5DP3YSFNSOPC3LLOFXP4AWQAWWI5XT66TVMV5ZNXM4D2KZB`](https://stellar.expert/explorer/testnet/contract/CAVGZ662K5DP3YSFNSOPC3LLOFXP4AWQAWWI5XT66TVMV5ZNXM4D2KZB) |
| `asset-passport`. Its three attesters are ours | [`CAEGOZFRTKNJJK256ZDWR5UI6ZH3455HJRCEALOASAAWTHQRFWKZ6QVK`](https://stellar.expert/explorer/testnet/contract/CAEGOZFRTKNJJK256ZDWR5UI6ZH3455HJRCEALOASAAWTHQRFWKZ6QVK) |
| `module-registry`, open to every auditor | [`CBBWELE4ZLCXTAQEOK7BKXREVIMTZJOXPOEYNP72DKB2WLZQASKX4OJM`](https://stellar.expert/explorer/testnet/contract/CBBWELE4ZLCXTAQEOK7BKXREVIMTZJOXPOEYNP72DKB2WLZQASKX4OJM) |
| `outcome` | [`CD72RJ6B44HT2GMEURO4IEPIWDLAUR6WWX7UZFBRDWWSHFBTX3ZATJRL`](https://stellar.expert/explorer/testnet/contract/CD72RJ6B44HT2GMEURO4IEPIWDLAUR6WWX7UZFBRDWWSHFBTX3ZATJRL) |
| USDC on testnet, verified by the passport | [`CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA`](https://stellar.expert/explorer/testnet/contract/CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA) |
| Example OpenZeppelin account with the guard | [`CCIZ2E6APXU52PH4PHABMJUPXPQMJYAUWOY27ZCEX2N4H62BCFAJ7ABM`](https://stellar.expert/explorer/testnet/contract/CCIZ2E6APXU52PH4PHABMJUPXPQMJYAUWOY27ZCEX2N4H62BCFAJ7ABM) |
| Example `quanta-vault` of six people, robbed and rescued | [`CBPI3A6TTFBY6TOGOVBS75XUKUAT5OWSU27OB52WRANTY5RVGIT6NMSW`](https://stellar.expert/explorer/testnet/contract/CBPI3A6TTFBY6TOGOVBS75XUKUAT5OWSU27OB52WRANTY5RVGIT6NMSW) |
| Example `quanta-vault` of one person, handed to the heirs | [`CB2FWLNCQDLGMXQ2NIMP32MJZ5V4JU5UL4WWUEIWRRR2JCR3GGOMK4CI`](https://stellar.expert/explorer/testnet/contract/CB2FWLNCQDLGMXQ2NIMP32MJZ5V4JU5UL4WWUEIWRRR2JCR3GGOMK4CI) |
| An asset of our own that calls itself USDC, **FAKE on purpose** | [`CB3BX3X53PI4AC26P7SFCUIFK6PL37LLJVTMZPNTRE4Q7JKNL3BGZ5OU`](https://stellar.expert/explorer/testnet/contract/CB3BX3X53PI4AC26P7SFCUIFK6PL37LLJVTMZPNTRE4Q7JKNL3BGZ5OU) |
<!-- contracts-v4:end -->
