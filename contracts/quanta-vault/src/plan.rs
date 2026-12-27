//! Calls to other contracts, held to what they may do to the vault's balances.

use crate::{policy::twice, types::*};
use call_names::Names;
use soroban_sdk::{
    auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation},
    symbol_short,
    token::TokenClient,
    Address, Env, Symbol, TryFromVal, Val, Vec,
};

/// All levels of a plan together.
const MAX_GRANTS: u32 = 16;

/// What a plan deals with.
pub struct Touched {
    /// Everybody it names, wherever in it.
    pub names: Names,
    /// Every function that it calls, or lets others call for the vault.
    pub uses: Vec<Grant>,
    /// Gives somebody a right that outlasts the calls. No balance shows it.
    pub gives: bool,
    /// Some of it can't be read.
    pub opaque: bool,
}

/// Every token with a tier is weighed too, and may not shrink unless the plan
/// says so.
fn weighed(env: &Env, p: &Policy, plan: &Plan) -> Vec<Address> {
    let mut out = Vec::new(env);
    plan.bounds.iter().for_each(|b| out.push_back(b.asset));
    for t in p.tiers.iter() {
        if !out.contains(&t.token) {
            out.push_back(t.token);
        }
    }
    out
}

pub fn check(env: &Env, p: &Policy, plan: &Plan) -> Result<Touched, VaultError> {
    let n = plan.calls.len();
    if n == 0
        || n > MAX_CALLS
        || plan.bounds.len() > MAX_BOUNDS
        || twice(env, plan.bounds.iter().map(|b| b.asset))
    {
        return Err(VaultError::InvalidPlan);
    }
    let me = env.current_contract_address();
    let assets = weighed(env, p, plan);
    let mut t = Touched {
        names: Names::new(env),
        uses: Vec::new(env),
        gives: false,
        opaque: false,
    };
    let mut left = MAX_GRANTS;
    for c in plan.calls.iter() {
        // Called directly by the vault, a token needs no grant, so this would
        // be a payment that nobody reads as one.
        if c.contract == me || moves(env, &c.func) {
            return Err(VaultError::InvalidPlan);
        }
        note(&mut t, env, &c);
        grants(env, &me, &c.grants, &assets, &mut t, &mut left)?;
    }
    Ok(t)
}

fn grants(
    env: &Env,
    me: &Address,
    list: &Vec<Grant>,
    assets: &Vec<Address>,
    t: &mut Touched,
    left: &mut u32,
) -> Result<(), VaultError> {
    for g in list.iter() {
        *left = left.checked_sub(1).ok_or(VaultError::InvalidPlan)?;
        if g.contract == *me {
            return Err(VaultError::InvalidPlan);
        }
        if moves(env, &g.func) {
            let who = |i| {
                let v: Option<Val> = g.args.get(i);
                v.and_then(|v| Address::try_from_val(env, &v).ok())
            };
            // Only the vault's own money, and only money that is weighed.
            if who(0).as_ref() != Some(me) || !assets.contains(&g.contract) {
                return Err(VaultError::InvalidPlan);
            }
            if g.func == symbol_short!("transfer") {
                t.names.add(who(1).ok_or(VaultError::InvalidPlan)?);
            }
        } else {
            note(t, env, &g);
        }
        grants(env, me, &g.grants, assets, t, left)?;
    }
    Ok(())
}

fn note(t: &mut Touched, env: &Env, g: &Grant) {
    t.names.add(g.contract.clone());
    t.opaque |= !t.names.read(env, &g.args);
    t.uses.push_back(g.clone());
    t.gives |= g.func == symbol_short!("approve")
        || g.func == symbol_short!("set_admin")
        || g.func == Symbol::new(env, "increase_allowance");
}

fn moves(env: &Env, f: &Symbol) -> bool {
    *f == symbol_short!("transfer")
        || *f == symbol_short!("burn")
        || *f == Symbol::new(env, "transfer_from")
        || *f == Symbol::new(env, "burn_from")
}

/// Makes the calls and compares the balances. Returns what has changed.
///
/// Every contract that is called with the vault's authority is asked for the
/// vault's balance too: a share in a pool is worth something even if no tier
/// names it.
pub fn run(
    env: &Env,
    p: &Policy,
    plan: &Plan,
    uses: &Vec<Grant>,
) -> Result<Vec<Bound>, VaultError> {
    let me = env.current_contract_address();
    let balance = |a: &Address| TokenClient::new(env, a).balance(&me);
    let mut before = Vec::new(env);
    let assets = weighed(env, p, plan);
    for asset in assets.iter() {
        let min_change = balance(&asset);
        before.push_back(Bound { asset, min_change });
    }
    let mut asked = assets;
    for g in uses.iter() {
        if asked.contains(&g.contract) {
            continue;
        }
        asked.push_back(g.contract.clone());
        if let Ok(Ok(min_change)) = TokenClient::new(env, &g.contract).try_balance(&me) {
            let asset = g.contract;
            before.push_back(Bound { asset, min_change });
        }
    }
    for c in plan.calls.iter() {
        if !c.grants.is_empty() {
            env.authorize_as_current_contract(entries(env, &c.grants));
        }
        env.invoke_contract::<Val>(&c.contract, &c.func, c.args);
    }
    let mut changes = Vec::new(env);
    for b in before.iter() {
        let change = balance(&b.asset).saturating_sub(b.min_change);
        if change < least(plan, &b.asset) {
            return Err(VaultError::Broken);
        }
        if change != 0 {
            changes.push_back(Bound {
                asset: b.asset,
                min_change: change,
            });
        }
    }
    Ok(changes)
}

pub fn least(plan: &Plan, asset: &Address) -> i128 {
    plan.bounds
        .iter()
        .find(|b| b.asset == *asset)
        .map_or(0, |b| b.min_change)
}

fn entries(env: &Env, list: &Vec<Grant>) -> Vec<InvokerContractAuthEntry> {
    let mut out = Vec::new(env);
    for g in list.iter() {
        out.push_back(InvokerContractAuthEntry::Contract(SubContractInvocation {
            sub_invocations: entries(env, &g.grants),
            context: ContractContext {
                contract: g.contract,
                fn_name: g.func,
                args: g.args,
            },
        }));
    }
    out
}
