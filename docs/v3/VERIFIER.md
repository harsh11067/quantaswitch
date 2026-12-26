# `qs-verify`: a second pair of eyes

In 2025, the signers of a large exchange saw a harmless transfer on their screens and signed away 1.46 billion dollars. Their keys were fine. Their screens lied.

`qs-verify` is a separate program, written in Rust, that shares no code with the web app and the SDK. It takes the request itself and not anybody's description of it, says what it does, and co-signs only after you have confirmed. With a verifier in its shield, an account refuses dangerous requests without that signature.

## Try it

```bash
cargo build --release -p qs-verify
qs-verify keygen                 # makes its key, prints what to register
qs-verify inspect request.txt    # only shows
qs-verify sign request.txt > signed.txt
```

The **Shield** page of the app does the rest: it opens an account with your verifier and hands you two requests. For one of them the page lies on purpose. Your verifier shows the truth, and the account refuses the request without it.

Run it on **another device** than the wallet. On the same one, whoever controls the wallet may control both.

## What it does

1. **Reads the bytes twice.** Two decoders, one written by us for this purpose and one from Stellar's own library, read the request separately. If they disagree on anything, it stops.
2. **Asks the chain, not the request.** The account's budgets, trusted addresses, haven and code come from at least two RPC operators, which must agree (`--one-operator` turns that off). Token names come from the token contract.
3. **Checks the owner's signature** with another ML-DSA implementation than the one that made it.
4. **Says it in words,** with the danger flags, and warns of an address that looks like one you know.
5. **Makes you read.** You type the last characters of each new address. It refuses to ask when nobody is at the keyboard. On a machine of its own it can run without a person (`--unattended`), and then signs only what a list allows.
6. **Signs** the request's digest with the flags it found. If it overlooked one, the account refuses.

## OpenZeppelin's accounts

It also reads accounts whose code is [OpenZeppelin's](https://github.com/OpenZeppelin/stellar-contracts), if [our guard](../v4/GUARD.md) is on them. Nothing changes for whoever uses it: the same three commands. It then

- looks into `execute` and into an announcement, so that the words are about the payment inside
- takes the account's rules, its budget and whom it has paid from the guard's records
- works out for itself what the asset passport would say about each asset
- checks the signature of every owner, Ed25519 or ML-DSA
- signs as the account's second reader, which can't spend

`npm run drill:reader` plays it on testnet in a minute: the page says 150 XLM to Alice, the request says 900 XLM to somebody else, and the program says so.

## What it won't do

- It never shows a name or a label that came with the request.
- Its signature alone does nothing. The account demands the owner's too.
- It sends nothing. You carry the text back.

## How it is tested

| What | Where |
|---|---|
| The same requests in TypeScript, Rust and the contract, with the flags each must find | `vectors/witness.json`, made by `scripts/gen-witness-vectors.ts` |
| Guarded accounts: 60,000 random requests, where it has to name the same dangers as the contract. The program reads the raw ledger, the contract is asked | `contracts/tests/tests/suite/second_reader.rs` |
| The same on testnet, with the program on its own | `scripts/drill-reader.ts` |
| Fuzzing: bent versions of real requests. The decoders may not crash or read two different things | `fuzz/fuzz_targets/verifier_decode.rs`: 3.5 million inputs on 2026-12-26, nothing found |
| The lying page, the honest one, and a request without the co-signature, on testnet | `app/e2e/lab.spec.ts` with `QS_VERIFY` set |
| Bybit's theft, with and without it | [REPLAY-LAB](./REPLAY-LAB.md#bybit) |

## Limits

- The key is a file that only you can read (`0600`). It isn't encrypted.
- `execute` and direct payments live for two minutes, so you have to be quick.
- Both decoders are ours to choose. A mistake in the XDR specification itself would fool both.
- It isn't audited.
