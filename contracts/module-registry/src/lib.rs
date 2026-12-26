#![no_std]
//! `module-registry`: who has looked at this program?
//!
//! Smart accounts grow by installing programs: policies, signature verifiers.
//! One bad program is enough to lose everything. Here auditors say which
//! programs they have checked, by the hash of the code and not by an address.
//! An account decides whose word it trusts. The registry has no admin and no
//! opinion.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, BytesN, Env,
    Executable, String, Vec,
};

const DAY: u32 = 17_280;

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RegistryError {
    NotFound = 1,
    InThePast = 2,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attestation {
    /// Where the report is, and its SHA-256.
    pub report: String,
    pub report_hash: BytesN<32>,
    pub at: u64,
    /// An audit doesn't stay true forever.
    pub until: u64,
}

#[contracttype]
enum Key {
    Of(BytesN<32>, Address),
}

#[contractevent(topics = ["qs4", "module_ok"], data_format = "vec")]
pub struct Attested {
    #[topic]
    pub wasm: BytesN<32>,
    pub by: Address,
    pub report_hash: BytesN<32>,
    pub until: u64,
}

#[contractevent(topics = ["qs4", "module_gone"], data_format = "single-value")]
pub struct Revoked {
    #[topic]
    pub wasm: BytesN<32>,
    pub by: Address,
}

#[contract]
pub struct ModuleRegistry;

#[contractimpl]
impl ModuleRegistry {
    pub fn attest(
        env: Env,
        by: Address,
        wasm: BytesN<32>,
        report: String,
        report_hash: BytesN<32>,
        until: u64,
    ) -> Result<(), RegistryError> {
        by.require_auth();
        let at = env.ledger().timestamp();
        if until <= at {
            return Err(RegistryError::InThePast);
        }
        let key = Key::Of(wasm.clone(), by.clone());
        let a = Attestation {
            report,
            report_hash: report_hash.clone(),
            at,
            until,
        };
        env.storage().persistent().set(&key, &a);
        env.storage()
            .persistent()
            .extend_ttl(&key, 90 * DAY, 180 * DAY);
        Attested {
            wasm,
            by,
            report_hash,
            until,
        }
        .publish(&env);
        Ok(())
    }

    /// Works at once, for every account that trusts `by`.
    pub fn revoke(env: Env, by: Address, wasm: BytesN<32>) -> Result<(), RegistryError> {
        by.require_auth();
        let key = Key::Of(wasm.clone(), by.clone());
        if !env.storage().persistent().has(&key) {
            return Err(RegistryError::NotFound);
        }
        env.storage().persistent().remove(&key);
        Revoked { wasm, by }.publish(&env);
        Ok(())
    }

    pub fn attestation(env: Env, wasm: BytesN<32>, by: Address) -> Option<Attestation> {
        env.storage().persistent().get(&Key::Of(wasm, by))
    }

    /// How many of `auditors` vouch for this code today.
    pub fn count(env: Env, wasm: BytesN<32>, auditors: Vec<Address>) -> u32 {
        let now = env.ledger().timestamp();
        auditors
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                let first = !auditors.iter().take(*i).any(|b| b == *a);
                first
                    && Self::attestation(env.clone(), wasm.clone(), a.clone())
                        .is_some_and(|x| now < x.until)
            })
            .count() as u32
    }

    /// The same for a deployed contract. A contract without fixed code of its
    /// own counts as unknown.
    pub fn vouched(env: Env, module: Address, auditors: Vec<Address>) -> u32 {
        match module.executable() {
            Some(Executable::Wasm(hash)) => Self::count(env, hash, auditors),
            _ => 0,
        }
    }
}
