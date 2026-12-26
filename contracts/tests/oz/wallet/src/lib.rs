#![no_std]
//! OpenZeppelin's smart account with its `execute` entry point, as wallets ship
//! it. Nothing else is added.

use soroban_sdk::{
    auth::{Context, CustomAccountInterface},
    contract, contractimpl,
    crypto::Hash,
    Address, BytesN, Env, Map, String, Symbol, Val, Vec,
};
use stellar_accounts::smart_account::{
    add_context_rule, do_check_auth, AuthDigestPreimage, AuthPayload, ContextRule, ContextRuleType,
    ExecutionEntryPoint, Signer, SmartAccount, SmartAccountError,
};

#[contract]
pub struct OzWallet;

#[contractimpl]
impl OzWallet {
    pub fn __constructor(e: &Env, signers: Vec<Signer>, policies: Map<Address, Val>) {
        let name = String::from_str(e, "default");
        add_context_rule(
            e,
            &ContextRuleType::Default,
            &name,
            None,
            &signers,
            &policies,
        );
    }
}

#[contractimpl]
impl CustomAccountInterface for OzWallet {
    type Signature = AuthPayload;
    type Error = SmartAccountError;

    fn __check_auth(
        e: Env,
        signature_payload: Hash<32>,
        signatures: AuthPayload,
        auth_contexts: Vec<Context>,
    ) -> Result<(), SmartAccountError> {
        do_check_auth(&e, &signature_payload, &signatures, &auth_contexts)
    }
}

#[contractimpl(contracttrait)]
impl SmartAccount for OzWallet {}

#[contractimpl(contracttrait)]
impl ExecutionEntryPoint for OzWallet {}
