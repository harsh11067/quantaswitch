//! Is this perimeter sound, and is it stricter than that one?

use crate::types::*;
use policy_kernel::flag;
use soroban_sdk::{Address, Env, Vec};

pub fn sound(env: &Env, account: &Address, p: &Perimeter) -> bool {
    let guard = env.current_contract_address();
    let budgets = p.budgets.len() <= MAX_BUDGETS
        && p.budgets
            .iter()
            .enumerate()
            .all(|(i, b)| b.per_day > 0 && !p.budgets.iter().take(i).any(|o| o.token == b.token));
    let lists = p.known.len() <= MAX_KNOWN
        && p.callable.len() <= MAX_LISTED
        && p.guardians.len() <= MAX_GUARDIANS
        && !p.guardians.contains(account)
        && !p.callable.contains(account)
        && !p.callable.contains(&guard)
        && !p.budgets.iter().any(|b| p.callable.contains(&b.token));
    let breaker = (p.trip_percent == 0 || (10..=100).contains(&p.trip_percent))
        && (p.trip_count == 0 || p.trip_count >= 3);
    // If the witness is lost, a guardian has to be able to stand in for it.
    let witness = p.witness.is_empty()
        || (p.witness.len() == 1
            && !p.guardians.is_empty()
            && p.witness
                .iter()
                .all(|w| w.flags != 0 && w.flags & !flag::ALL == 0));
    let modules = p.modules.is_empty()
        || (p.modules.len() == 1
            && p.modules
                .iter()
                .all(|m| m.min > 0 && m.min <= m.auditors.len() && m.auditors.len() <= 8));
    let time = (1..=30).contains(&p.pay_days)
        && (p.pay_days..=60).contains(&p.control_days)
        && (10..=86_400).contains(&p.day_secs);
    budgets
        && lists
        && breaker
        && witness
        && modules
        && time
        && p.haven.as_ref() != Some(account)
        && !(p.verified_only && p.passport.is_none())
}

/// `new` allows nothing that `old` doesn't. Whoever holds a stolen key may do
/// that at once, and gains nothing.
pub fn stricter(old: &Perimeter, new: &Perimeter) -> bool {
    let within = |a: &Vec<Address>, b: &Vec<Address>| a.iter().all(|x| b.contains(&x));
    let sooner = |new: u32, old: u32| old == 0 || (new != 0 && new <= old);
    let budgets = new.budgets.iter().all(|n| {
        old.budgets
            .iter()
            .any(|o| o.token == n.token && n.per_day <= o.per_day)
    });
    budgets
        && within(&new.known, &old.known)
        && within(&new.callable, &old.callable)
        && (new.known_only || !old.known_only)
        && (new.verified_only || !old.verified_only)
        && sooner(new.trip_percent, old.trip_percent)
        && sooner(new.trip_count, old.trip_count)
        && new.pay_days >= old.pay_days
        && new.control_days >= old.control_days
        // With these a thief could lock the owner out, or point to a program
        // that says yes to everything. So they always wait.
        && new.haven == old.haven
        && new.passport == old.passport
        && new.witness == old.witness
        && new.modules == old.modules
        && new.guardians == old.guardians
        && new.day_secs == old.day_secs
}
