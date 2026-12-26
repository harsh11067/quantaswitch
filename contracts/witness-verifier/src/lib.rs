#![no_std]
//! A second reader for OpenZeppelin smart accounts.
//!
//! The witness is a program on another device that decodes a request by itself
//! and signs only what it has understood, together with the dangers it saw.
//! For the account it is one more signer. This contract checks its signature,
//! and remembers the dangers until the guard asks for them a moment later in
//! the same transaction.
//!
//! `sig_data` is `be32(flags) ‖ ML-DSA-65 public key ‖ signature`, and the
//! signature is over `sha256("QS4W" ‖ digest ‖ be32(flags))`.

use quanta_shared::{PqAlg, PqSig};
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Bytes, BytesN, Env, Vec,
};

/// FIPS 204 context. The witness's signature is worthless as an owner's.
pub const CONTEXT: &[u8] = b"quantaswitch-witness-v4";
const ALG: PqAlg = PqAlg::MlDsa65;

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum WitnessError {
    InvalidDigest = 1,
    InvalidLength = 2,
    WrongKey = 3,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub flags: u32,
    pub ledger: u32,
}

#[contracttype]
enum Key {
    Said(BytesN<32>),
}

#[contract]
pub struct WitnessVerifier;

pub fn message(env: &Env, digest: &[u8; 32], flags: u32) -> BytesN<32> {
    let mut b = [0u8; 40];
    b[..4].copy_from_slice(b"QS4W");
    b[4..36].copy_from_slice(digest);
    b[36..].copy_from_slice(&flags.to_be_bytes());
    env.crypto().sha256(&Bytes::from_slice(env, &b)).to_bytes()
}

#[contractimpl]
impl WitnessVerifier {
    /// `true`, or a trap.
    ///
    /// Anybody may call this with an old signature and so change what
    /// [`said`](Self::said) returns. That helps nobody: the guard only listens
    /// when the account has just had this key's signature for its own request
    /// checked, and that check wrote last.
    pub fn verify(env: Env, hash: Bytes, key_data: BytesN<32>, sig_data: Bytes) -> bool {
        let Ok(digest) = BytesN::<32>::try_from(&hash) else {
            panic_with_error!(&env, WitnessError::InvalidDigest)
        };
        if sig_data.len() != 4 + ALG.pk_len() + ALG.sig_len() {
            panic_with_error!(&env, WitnessError::InvalidLength);
        }
        let mut be = [0u8; 4];
        sig_data.slice(..4).copy_into_slice(&mut be);
        let flags = u32::from_be_bytes(be);
        let end = 4 + ALG.pk_len();
        let sig = PqSig {
            pk: sig_data.slice(4..end),
            sig: sig_data.slice(end..),
        };
        if env.crypto().sha256(&sig.pk).to_bytes() != key_data {
            panic_with_error!(&env, WitnessError::WrongKey);
        }
        let msg = message(&env, &digest.to_array(), flags);
        ALG.verify(&env, &sig, &msg.into(), CONTEXT);
        let ledger = env.ledger().sequence();
        env.storage()
            .temporary()
            .set(&Key::Said(key_data), &Said { flags, ledger });
        true
    }

    /// The dangers this key has last signed for, if that was in this ledger.
    pub fn said(env: Env, key_data: BytesN<32>) -> Option<u32> {
        let s: Said = env.storage().temporary().get(&Key::Said(key_data))?;
        (s.ledger == env.ledger().sequence()).then_some(s.flags)
    }

    pub fn canonicalize_key(_env: Env, key_data: BytesN<32>) -> Bytes {
        key_data.into()
    }

    pub fn batch_canonicalize_key(env: Env, key_data: Vec<BytesN<32>>) -> Vec<Bytes> {
        Vec::from_iter(&env, key_data.iter().map(Bytes::from))
    }
}
