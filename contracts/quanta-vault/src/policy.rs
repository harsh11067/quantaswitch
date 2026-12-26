//! Is this policy sound? A vault that can never be opened, or by anybody, must
//! not come into being.

use crate::types::*;
use policy_kernel::{flag, steps_ok, Step};
use soroban_sdk::{Address, Env, Vec};

pub fn roles(p: &Policy, who: &Address) -> u32 {
    p.members
        .iter()
        .find(|m| m.who == *who)
        .map_or(0, |m| m.roles)
}

pub fn steps(t: &Tier) -> impl Iterator<Item = Step> + '_ {
    t.levels.iter().map(|l| Step {
        upto: l.upto,
        approvals: l.approvals,
        hours: l.hours,
    })
}

pub fn sound(env: &Env, p: &Policy) -> bool {
    let me = env.current_contract_address();
    let with = |r: u32| p.members.iter().filter(|m| m.roles & r != 0).count() as u32;
    let members = p.members.len() <= MAX_MEMBERS
        && !twice(env, p.members.iter().map(|m| m.who))
        && p.members.iter().all(|m| {
            m.who != me
                && m.roles != 0
                && m.roles & !role::ALL == 0
                // Whoever reads for the others must not want anything.
                && (m.roles & role::VERIFIER == 0 || m.roles == role::VERIFIER)
        })
        && with(role::INITIATOR) > 0;
    let most = |f: fn(&Level) -> u32| {
        p.tiers
            .iter()
            .flat_map(|t| t.levels.iter())
            .map(|l| f(&l))
            .max()
            .unwrap_or(0)
    };
    let tiers = p.tiers.len() <= MAX_TIERS
        && !twice(env, p.tiers.iter().map(|t| t.token))
        && p.tiers
            .iter()
            .all(|t| t.levels.len() <= MAX_STEPS && steps_ok(steps(&t)));
    // Somebody has to be able to start a payment and still leave enough
    // approvers. Only admins start a change of the policy.
    let outsider = p
        .members
        .iter()
        .any(|m| m.roles & role::INITIATOR != 0 && m.roles & role::APPROVER == 0);
    let approvers = with(role::APPROVER).saturating_sub((p.separate && !outsider) as u32);
    let admins = with(role::ADMIN).saturating_sub(p.separate as u32);
    let enough = most(|l| l.approvals) <= approvers && (1..=admins).contains(&p.admin_approvals);
    // Beyond every level it is never easier than within one.
    let rising = p.admin_approvals >= most(|l| l.approvals)
        && p.admin_hours >= most(|l| l.hours)
        && p.admin_hours >= p.first_hours
        && (1..=720).contains(&p.admin_hours);
    let lists = p.payees.len() <= MAX_PAYEES
        && p.callable.len() <= MAX_LISTED
        && !p.callable.contains(&me)
        && !p.tiers.iter().any(|t| p.callable.contains(&t.token));
    let rest = p.haven.as_ref() != Some(&me)
        && (p.verify & !flag::ALL) == 0
        && (p.verify == 0 || with(role::VERIFIER) > 0)
        && (p.trip_percent == 0 || (10..=100).contains(&p.trip_percent))
        && (p.trip_count == 0 || p.trip_count >= 3)
        && !(p.verified_only && p.passport.is_none())
        && (24..=86_400).contains(&p.day_secs);
    members
        && tiers
        && enough
        && rising
        && lists
        && rest
        && p.will.len() <= 1
        && p.will.iter().all(|w| will_sound(env, &me, p, &w))
}

fn will_sound(env: &Env, me: &Address, p: &Policy, w: &Will) -> bool {
    let bps: u32 = w
        .heirs
        .iter()
        .fold(0u32, |sum, h| sum.saturating_add(h.bps));
    let mut last = (0u32, 0u32);
    let stages = w.stages.iter().enumerate().all(|(i, s)| {
        let up = s.bps > last.1 && (i == 0 || s.after_days > last.0);
        last = (s.after_days, s.bps);
        up
    });
    let freezers = p
        .members
        .iter()
        .filter(|m| m.roles & role::FREEZER != 0)
        .filter(|m| !w.heirs.iter().any(|h| h.who == m.who))
        .count() as u32;
    !w.heirs.is_empty()
        && w.heirs.len() <= MAX_HEIRS
        && !twice(env, w.heirs.iter().map(|h| h.who))
        && w.heirs.iter().all(|h| h.bps > 0 && h.who != *me)
        && bps == 10_000
        && w.stages.len() <= MAX_STAGES
        && stages
        && last.1 == 10_000
        && last.0 <= 3_650
        && (1..=3_650).contains(&w.silent_days)
        && (1..=365).contains(&w.contest_days)
        && (1..=w.heirs.len() + freezers).contains(&w.confirms)
        && w.pulse.len() <= 1
}

pub fn twice(env: &Env, list: impl Iterator<Item = Address>) -> bool {
    let mut seen = Vec::new(env);
    for a in list {
        if seen.contains(&a) {
            return true;
        }
        seen.push_back(a);
    }
    false
}
