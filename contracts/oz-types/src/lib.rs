#![no_std]
//! What an OpenZeppelin smart account (`stellar-accounts` 0.8) passes to its
//! policies. The library itself needs another version of the SDK, so the types
//! are repeated here. `contracts/tests/tests/suite/guard.rs` runs them against
//! OpenZeppelin's own code.

use soroban_sdk::{contracttype, Address, Bytes, BytesN, String, Vec};

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Signer {
    /// Signs with its own authorization: a G-account or another contract.
    Delegated(Address),
    /// A verifier contract, and the key data it understands.
    External(Address, Bytes),
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextRuleType {
    Default,
    CallContract(Address),
    CreateContract(BytesN<32>),
    CreateContractExternalRef(Address, String),
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextRule {
    pub id: u32,
    pub context_type: ContextRuleType,
    pub name: String,
    pub signers: Vec<Signer>,
    pub signer_ids: Vec<u32>,
    pub policies: Vec<Address>,
    pub policy_ids: Vec<u32>,
    pub valid_until: Option<u32>,
}
