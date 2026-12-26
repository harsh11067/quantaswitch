//! An agent's rule: this much, to these, for these calls, until then. The
//! account's perimeter holds on top of it.

use crate::{read::arg, types::*};
use policy_kernel::{Clock, Window};
use soroban_sdk::{symbol_short, Address, Env, MuxedAddress};

pub fn sound(env: &Env, account: &Address, m: &Mandate) -> bool {
    m.per_call > 0
        && m.per_day >= m.per_call
        && m.payees.len() <= 16
        && m.functions.len() <= 8
        && m.until > env.ledger().timestamp()
        && !(m.payees.is_empty() && m.functions.is_empty())
        && !m
            .functions
            .iter()
            .any(|f| f.contract == env.current_contract_address() || f.contract == *account)
}

/// Checks the call, and counts what it spends.
pub fn admit(
    env: &Env,
    account: &Address,
    rule: &mut Rule,
    call: &Call,
    now: Clock,
    day: u64,
) -> Result<(), GuardError> {
    let m = rule.mandate.get(0).ok_or(GuardError::NotInstalled)?;
    let mut used = rule.used.get(0).ok_or(GuardError::NotInstalled)?;
    if now.secs >= m.until {
        return Err(GuardError::MandateEnded);
    }
    if call.contract == m.token && call.func == symbol_short!("transfer") {
        let a = &call.args;
        let mine = arg::<Address>(env, a, 0).as_ref() == Some(account);
        let to = arg::<MuxedAddress>(env, a, 1).filter(|t| t.id().is_none());
        if !mine || !to.is_some_and(|t| m.payees.contains(t.address())) {
            return Err(GuardError::MandatePayee);
        }
        let amount = arg::<i128>(env, a, 2).ok_or(GuardError::Amount)?;
        if amount > m.per_call {
            return Err(GuardError::MandateOver);
        }
        let w = Window {
            limit: m.per_day,
            spent: used.spent.amount,
            resets: (&used.spent.resets).into(),
        }
        .charge(amount, now, day)
        .ok_or(GuardError::MandateOver)?;
        used.spent = Spent {
            amount: w.spent,
            resets: w.resets.into(),
        };
        used.payments += 1;
        used.total = used.total.saturating_add(amount);
    } else if !m
        .functions
        .iter()
        .any(|f| f.contract == call.contract && f.func == call.func)
    {
        return Err(GuardError::MandateCall);
    }
    used.last = now.secs;
    rule.used.set(0, used);
    Ok(())
}
