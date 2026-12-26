#![no_std]
//! `outcome`: sign what happens to your balances, not what a page promises.
//!
//! Works for every Stellar account, also an ordinary `G…` one with any wallet,
//! and needs no setup. The signer authorizes [`Outcome::run`] with the calls and
//! with bounds: "at most 40 XLM leave, at least 39 USDC arrive". This contract
//! notes the balances, makes the calls, and compares. If a bound doesn't hold,
//! everything is undone, whatever a simulation had shown.
//!
//! The contract holds nothing, stores nothing and has no owner.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token::TokenClient,
    Address, Env, Symbol, Val, Vec,
};

pub const MAX_CALLS: u32 = 8;
pub const MAX_BOUNDS: u32 = 8;

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum OutcomeError {
    InvalidPlan = 1,
    /// A balance didn't end up where the signer said it must.
    Broken = 2,
    /// Signed for an earlier time.
    TooLate = 3,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub contract: Address,
    pub func: Symbol,
    pub args: Vec<Val>,
}

/// The balance of `asset` must change by at least `min_change`. Negative: at
/// most that much may leave.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub asset: Address,
    pub min_change: i128,
}

#[contractevent(topics = ["qs4", "outcome"], data_format = "single-value")]
pub struct Done {
    #[topic]
    pub who: Address,
    pub changes: Vec<Bound>,
}

#[contract]
pub struct Outcome;

#[contractimpl]
impl Outcome {
    /// Makes the calls in the name of `who`, who has to authorize each call that
    /// asks for it, as always. Returns how the balances really changed.
    ///
    /// Only the assets in `bounds` are weighed. A wallet should name every asset
    /// the calls may touch.
    pub fn run(
        env: Env,
        who: Address,
        calls: Vec<Step>,
        bounds: Vec<Bound>,
        deadline: u64,
    ) -> Result<Vec<Bound>, OutcomeError> {
        who.require_auth();
        if env.ledger().timestamp() > deadline {
            return Err(OutcomeError::TooLate);
        }
        let twice = bounds
            .iter()
            .enumerate()
            .any(|(i, b)| bounds.iter().take(i).any(|o| o.asset == b.asset));
        let me = env.current_contract_address();
        if calls.is_empty()
            || calls.len() > MAX_CALLS
            || bounds.is_empty()
            || bounds.len() > MAX_BOUNDS
            || twice
            || who == me
        {
            return Err(OutcomeError::InvalidPlan);
        }
        let balance = |a: &Address| TokenClient::new(&env, a).balance(&who);
        let mut before = Vec::new(&env);
        bounds
            .iter()
            .for_each(|b| before.push_back(balance(&b.asset)));
        for c in calls.iter() {
            env.invoke_contract::<Val>(&c.contract, &c.func, c.args);
        }
        let mut changes = Vec::new(&env);
        for (b, old) in bounds.iter().zip(before.iter()) {
            let change = balance(&b.asset).saturating_sub(old);
            if change < b.min_change {
                return Err(OutcomeError::Broken);
            }
            changes.push_back(Bound {
                asset: b.asset,
                min_change: change,
            });
        }
        Done {
            who,
            changes: changes.clone(),
        }
        .publish(&env);
        Ok(changes)
    }
}
