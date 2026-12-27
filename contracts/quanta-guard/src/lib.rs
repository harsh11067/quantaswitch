#![no_std]
//! `quanta-guard`: the account is the firewall.
//!
//! A policy for OpenZeppelin smart accounts (`stellar-accounts` 0.8). The
//! account asks it before every authorized call, and no signature can lift what
//! it says, not even that of the owner:
//!
//! * a daily budget per token, for all keys and all rules of the account
//!   together;
//! * a first payment to anybody has to be public for a while before it happens;
//! * so does a call that names a stranger, or does something for the first time;
//! * no standing allowances, no calls to unlisted contracts, no fake assets;
//! * dangerous requests need a second, separately built reader;
//! * it freezes itself when too much leaves;
//! * and changes of the account, this guard included, have to be announced too.
//!   So a stolen key can't switch the firewall off.
//!
//! What would break a rule isn't lost: the owner announces the exact call, it
//! is public for some days in which any guardian can cancel it, and then it can
//! be made once.
//!
//! All decisions come from `policy-kernel`. This contract finds out what a call
//! means, asks, and writes down the answer.

mod events;
mod mandate;
mod perimeter;
mod read;
pub mod types;

pub use mandate::tag as trap_tag;
use oz_types::{ContextRule, Signer};
use policy_kernel::{self as kernel, Act, Breaker, Input, Moment, Payee, Signed, Verdict};
use soroban_sdk::{
    auth::Context, contract, contractclient, contractimpl, panic_with_error, xdr::ToXdr, Address,
    Bytes, BytesN, Env, Vec,
};
pub use types::*;

const DAY: u32 = 17_280;

#[contractclient(name = "WitnessClient")]
#[allow(dead_code)]
trait WitnessVerifier {
    fn said(env: Env, key_data: BytesN<32>) -> Option<u32>;
}

#[contractclient(name = "SmartAccountClient")]
#[allow(dead_code)]
trait SmartAccount {
    fn get_context_rules_count(e: Env) -> u32;
    fn get_context_rule(e: Env, context_rule_id: u32) -> ContextRule;
}

#[contract]
pub struct QuantaGuard;

#[contractimpl]
impl QuantaGuard {
    // ---- what the account calls ---------------------------------------------

    pub fn install(
        env: Env,
        install_params: Install,
        context_rule: ContextRule,
        smart_account: Address,
    ) {
        smart_account.require_auth();
        if let Err(e) = install(&env, install_params, &context_rule, &smart_account) {
            panic_with_error!(&env, e);
        }
    }

    pub fn uninstall(env: Env, context_rule: ContextRule, smart_account: Address) {
        smart_account.require_auth();
        let key = Key::Rule(smart_account.clone(), context_rule.id);
        let p = env.storage().persistent();
        if !p.has(&key) {
            panic_with_error!(&env, GuardError::NotInstalled);
        }
        p.remove(&key);
        let mut s = ok(&env, state(&env, &smart_account));
        s.rules = s.rules.saturating_sub(1);
        if s.rules == 0 {
            p.remove(&Key::State(smart_account.clone()));
            p.remove(&Key::Perimeter(smart_account.clone()));
        } else {
            save(&env, &smart_account, &s);
        }
        events::Unguarded {
            account: smart_account,
            rule: context_rule.id,
        }
        .publish(&env);
    }

    /// The account asks: may this happen? Returns, or stops everything.
    pub fn enforce(
        env: Env,
        context: Context,
        authenticated_signers: Vec<Signer>,
        context_rule: ContextRule,
        smart_account: Address,
    ) {
        smart_account.require_auth();
        if let Err(e) = enforce(
            &env,
            context,
            &authenticated_signers,
            &context_rule,
            &smart_account,
        ) {
            panic_with_error!(&env, e);
        }
    }

    // ---- what the owner calls, through the account's `execute` ---------------

    /// Replaces the rules. Works at once if the new ones are stricter in every
    /// way, and has to be announced otherwise.
    pub fn set(env: Env, account: Address, perimeter: Perimeter) -> Result<(), GuardError> {
        account.require_auth();
        let old = load(&env, &account)?;
        if !perimeter::sound(&env, &account, &perimeter) || perimeter.day_secs != old.day_secs {
            return Err(GuardError::InvalidSetup);
        }
        let mut s = state(&env, &account)?;
        // What was spent today stays spent.
        let mut spent = Vec::new(&env);
        for b in perimeter.budgets.iter() {
            let i = old.budgets.iter().position(|o| o.token == b.token);
            spent.push_back(match i {
                Some(i) => s.spent.get_unchecked(i as u32),
                None => nothing(),
            });
        }
        s.spent = spent;
        save(&env, &account, &s);
        store(&env, &account, &perimeter);
        Ok(())
    }

    /// Says in public what is going to happen. `by` is a guardian that stands
    /// behind it, and stands in for the witness. Then only guardians can cancel
    /// it, so a thief can't stop the owner from throwing the stolen key out.
    pub fn announce(
        env: Env,
        account: Address,
        call: Call,
        by: Option<Address>,
    ) -> Result<u64, GuardError> {
        account.require_auth();
        let p = load(&env, &account)?;
        if let Some(by) = &by {
            guardian(&p, by)?;
        }
        let mut s = state(&env, &account)?;
        let i = input(&env, &account, &p, &s, &call, all_signed(), false, None)?;
        let Verdict::Wait(_, notice) = kernel::announce(&i.0) else {
            return Err(GuardError::Opaque);
        };
        let now = i.0.now;
        s.notices = open(&env, &s.notices, now);
        if s.notices.len() >= MAX_NOTICES {
            // A thief may have filled the list so that the rescue doesn't fit.
            let weak = s.notices.iter().position(|n| !n.backed);
            match weak.filter(|_| by.is_some()) {
                Some(at) => s.notices.remove(at as u32),
                None => return Err(GuardError::NoticesFull),
            };
        }
        let days = wait_days(&p, notice);
        let ready = Moment::after(now, days * p.day_secs);
        let id = s.next_id;
        s.next_id += 1;
        s.notices.push_back(Notice {
            id,
            call: read::hash(&env, &call),
            ready: ready.into(),
            expires: Moment::after(now, (days + OPEN_DAYS) * p.day_secs).into(),
            backed: by.is_some(),
        });
        save(&env, &account, &s);
        events::Announced {
            account,
            id,
            call,
            flags: kernel::dangers(&i.0),
            ready: ready.into(),
            backed: by.is_some(),
        }
        .publish(&env);
        Ok(id)
    }

    /// Ends an agent's mandate at once.
    pub fn revoke(env: Env, account: Address, rule_id: u32) -> Result<(), GuardError> {
        account.require_auth();
        let mut rule = rule(&env, &account, rule_id)?;
        let mut m = rule.mandate.get(0).ok_or(GuardError::MandateEnded)?;
        m.until = 0;
        rule.mandate.set(0, m);
        put(&env, &Key::Rule(account.clone(), rule_id), &rule);
        events::MandateRevoked {
            account,
            rule: rule_id,
        }
        .publish(&env);
        Ok(())
    }

    // ---- what guardians can do too ------------------------------------------

    /// "It wasn't me." Freezes the account for a day and cancels everything that
    /// no guardian stands behind.
    pub fn stop(env: Env, account: Address, by: Address) -> Result<(), GuardError> {
        let p = load(&env, &account)?;
        owner_or_guardian(&p, &account, &by)?;
        let mut s = state(&env, &account)?;
        let now = clock(&env);
        let gap = STOP_GAP_DAYS * p.day_secs;
        let mut stops = Vec::new(&env);
        for old in s.stops.iter() {
            if now.secs < old.at.saturating_add(gap) {
                if old.by == by {
                    return Err(GuardError::TooSoon);
                }
                stops.push_back(old);
            }
        }
        stops.push_back(Stop {
            by: by.clone(),
            at: now.secs,
        });
        s.stops = stops;
        let mut kept = Vec::new(&env);
        s.notices
            .iter()
            .filter(|n| n.backed)
            .for_each(|n| kept.push_back(n));
        s.notices = kept;
        freeze(&env, &account, &p, &mut s, by, false);
        save(&env, &account, &s);
        Ok(())
    }

    /// Ends a freeze early. Takes the account and one of its guardians.
    pub fn thaw(env: Env, account: Address, by: Address) -> Result<(), GuardError> {
        account.require_auth();
        let p = load(&env, &account)?;
        guardian(&p, &by)?;
        let mut s = state(&env, &account)?;
        s.frozen_until = Moment::PAST.into();
        s.payments = 0;
        save(&env, &account, &s);
        events::Thawed { account, by }.publish(&env);
        Ok(())
    }

    /// A guardian stands behind an announcement.
    pub fn back(env: Env, account: Address, by: Address, id: u64) -> Result<(), GuardError> {
        let p = load(&env, &account)?;
        guardian(&p, &by)?;
        let mut s = state(&env, &account)?;
        let i = s
            .notices
            .iter()
            .position(|n| n.id == id)
            .ok_or(GuardError::NoSuchNotice)? as u32;
        let mut n = s.notices.get_unchecked(i);
        n.backed = true;
        s.notices.set(i, n);
        save(&env, &account, &s);
        events::Backed { account, id, by }.publish(&env);
        Ok(())
    }

    pub fn cancel(
        env: Env,
        account: Address,
        by: Address,
        ids: Vec<u64>,
    ) -> Result<(), GuardError> {
        let p = load(&env, &account)?;
        owner_or_guardian(&p, &account, &by)?;
        let owner = by == account;
        let mut s = state(&env, &account)?;
        for id in ids.iter() {
            let i = s
                .notices
                .iter()
                .position(|n| n.id == id)
                .ok_or(GuardError::NoSuchNotice)? as u32;
            if owner && s.notices.get_unchecked(i).backed {
                return Err(GuardError::Backed);
            }
            s.notices.remove(i);
        }
        save(&env, &account, &s);
        events::Cancelled { account, ids, by }.publish(&env);
        Ok(())
    }

    /// Someone used a key that nobody should have. Whoever knows the secret
    /// behind the mandate's tag can say so, normally the watchtower.
    pub fn trip_wire(
        env: Env,
        account: Address,
        rule_id: u32,
        secret: Bytes,
    ) -> Result<(), GuardError> {
        let mut rule = rule(&env, &account, rule_id)?;
        let mut m = rule.mandate.get(0).ok_or(GuardError::MandateEnded)?;
        // A trap that nobody has touched proves nothing, so it doesn't close.
        let touched = rule.used.iter().any(|u| u.last != 0);
        if !touched || mandate::tag(&env, &account, &secret) != m.tag {
            return Err(GuardError::WrongSecret);
        }
        // Once: the secret is public now.
        if m.until == 0 {
            return Err(GuardError::MandateEnded);
        }
        m.until = 0;
        rule.mandate.set(0, m);
        put(&env, &Key::Rule(account.clone(), rule_id), &rule);
        let p = load(&env, &account)?;
        let mut s = state(&env, &account)?;
        let me = env.current_contract_address();
        freeze(&env, &account, &p, &mut s, me, false);
        save(&env, &account, &s);
        events::WireTripped {
            account,
            rule: rule_id,
        }
        .publish(&env);
        Ok(())
    }

    // ---- questions ----------------------------------------------------------

    pub fn perimeter(env: Env, account: Address) -> Option<Perimeter> {
        env.storage().persistent().get(&Key::Perimeter(account))
    }

    pub fn state(env: Env, account: Address) -> Option<State> {
        env.storage().persistent().get(&Key::State(account))
    }

    pub fn rule(env: Env, account: Address, rule_id: u32) -> Option<Rule> {
        env.storage().persistent().get(&Key::Rule(account, rule_id))
    }

    /// What may still leave today, per budget: what a stolen key could take.
    pub fn at_risk(env: Env, account: Address) -> Vec<Cap> {
        let mut out = Vec::new(&env);
        let (Ok(p), Ok(s)) = (load(&env, &account), state(&env, &account)) else {
            return out;
        };
        let now = clock(&env);
        let frozen = !Moment::from(&s.frozen_until).reached(now);
        for b in p.budgets.iter() {
            let others = read::others(&p, &s, Some(&b.token), now);
            let left = read::window(&p, &s, &b.token)
                .filter(|_| !frozen)
                .map_or(0, |w| {
                    let w = w.rolled(now, p.day_secs);
                    let line = kernel::line(w.limit, p.trip_percent, others);
                    w.left().min(line.most.saturating_sub(w.spent)).max(0)
                });
            out.push_back(Cap {
                token: b.token,
                per_day: left,
            });
        }
        out
    }

    /// When an owner last used the account.
    pub fn last_seen(env: Env, account: Address) -> Option<u64> {
        Self::state(env, account).map(|s| s.seen)
    }

    /// What would the guard say to this call, if enough owners and the witness
    /// sign it? For wallets, before they ask anybody for a signature.
    pub fn preview(env: Env, account: Address, call: Call) -> Result<Preview, GuardError> {
        let p = load(&env, &account)?;
        let s = state(&env, &account)?;
        let call = read::unwrap(&env, &account, call);
        let announced = matured(&env, &s, &call).is_some();
        let (i, r) = input(&env, &account, &p, &s, &call, all_signed(), announced, None)?;
        let flags = kernel::dangers(&i);
        if r.open_rule {
            return Ok(Preview {
                now: false,
                wait_secs: None,
                reason: GuardError::OpenRule as u32,
                flags,
            });
        }
        let (now, wait_secs, reason) = match kernel::decide(&i) {
            Verdict::Yes(_) => (true, None, 0),
            Verdict::Wait(r, n) => (false, Some(wait_days(&p, n) * p.day_secs), r as u32),
            Verdict::No(r) => (false, None, r as u32),
        };
        Ok(Preview {
            now,
            wait_secs,
            reason,
            flags,
        })
    }

    /// The ids of the account's rules that don't carry this guard. Every one of
    /// them is a door around it. If the account has had so many rules that some
    /// couldn't be looked at, the last one is [`UNSEEN`].
    pub fn open_rules(env: Env, account: Address) -> Vec<u32> {
        let a = SmartAccountClient::new(&env, &account);
        let me = env.current_contract_address();
        let mut left = a.get_context_rules_count();
        let mut out = Vec::new(&env);
        // Ids of removed rules stay empty, so there are more ids than rules.
        for id in 0..256 {
            if left == 0 {
                return out;
            }
            if let Ok(Ok(r)) = a.try_get_context_rule(&id) {
                left -= 1;
                if !r.policies.contains(&me) {
                    out.push_back(id);
                }
            }
        }
        if left > 0 {
            out.push_back(UNSEEN);
        }
        out
    }
}

fn ok<T>(env: &Env, r: Result<T, GuardError>) -> T {
    r.unwrap_or_else(|e| panic_with_error!(env, e))
}

fn install(env: &Env, i: Install, rule: &ContextRule, account: &Address) -> Result<(), GuardError> {
    let store_ = env.storage().persistent();
    let key = Key::Rule(account.clone(), rule.id);
    let old: Option<Perimeter> = store_.get(&Key::Perimeter(account.clone()));
    if store_.has(&key) || i.perimeter.len() > 1 || i.mandate.len() > 1 {
        return Err(GuardError::InvalidSetup);
    }
    let agent = !i.mandate.is_empty();
    let p = match (old, i.perimeter.first()) {
        (None, Some(p)) if !agent && perimeter::sound(env, account, &p) => {
            store(env, account, &p);
            let mut spent = Vec::new(env);
            p.budgets.iter().for_each(|_| spent.push_back(nothing()));
            let s = State {
                spent,
                payments: 0,
                resets: Moment::PAST.into(),
                frozen_until: Moment::PAST.into(),
                seen: env.ledger().timestamp(),
                next_id: 0,
                rules: 0,
                notices: Vec::new(env),
                stops: Vec::new(env),
            };
            save(env, account, &s);
            p
        }
        (Some(p), None) => p,
        _ => return Err(GuardError::InvalidSetup),
    };
    let owners = owners(&p, &rule.signers);
    if i.threshold == 0
        || i.threshold > owners
        || !i.mandate.iter().all(|m| mandate::sound(env, account, &m))
    {
        return Err(GuardError::InvalidSetup);
    }
    let mut used = Vec::new(env);
    for m in i.mandate.iter() {
        used.push_back(MandateUse {
            spent: nothing(),
            payments: 0,
            total: 0,
            last: 0,
            code: mandate::code(env, &m).ok_or(GuardError::InvalidSetup)?,
        });
    }
    put(
        env,
        &key,
        &Rule {
            threshold: i.threshold,
            mandate: i.mandate,
            used,
        },
    );
    let mut s = state(env, account)?;
    s.rules += 1;
    save(env, account, &s);
    events::Guarded {
        account: account.clone(),
        rule: rule.id,
        agent,
    }
    .publish(env);
    Ok(())
}

fn enforce(
    env: &Env,
    context: Context,
    signers: &Vec<Signer>,
    context_rule: &ContextRule,
    account: &Address,
) -> Result<(), GuardError> {
    let p = load(env, account)?;
    let mut s = state(env, account)?;
    let mut rule = rule(env, account, context_rule.id)?;
    // Deploying a contract costs the account nothing that it couldn't do from
    // another address, so there is no way to allow it.
    let Context::Contract(c) = context else {
        return Err(GuardError::Opaque);
    };
    let call = Call {
        contract: c.contract,
        func: c.fn_name,
        args: c.args,
    };
    let agent = !rule.mandate.is_empty();
    let mut signed = Signed {
        owners: owners(&p, signers),
        needed: rule.threshold,
        witness: witness(env, &p, signers),
    };
    let now = clock(env);
    let call = if agent {
        // An agent's call is taken as it is. Whatever goes through the account
        // itself isn't in any mandate.
        mandate::admit(env, account, &mut rule, &call, now, p.day_secs)?;
        // It was checked when the mandate was given, and that took a witness.
        signed.witness = Some(kernel::flag::ALL);
        put(env, &Key::Rule(account.clone(), context_rule.id), &rule);
        call
    } else {
        s.seen = now.secs;
        read::unwrap(env, account, call)
    };

    // An agent can't use what the owner has announced for themselves.
    let notice = matured(env, &s, &call).filter(|_| !agent);
    if notice.as_ref().is_some_and(|n| n.backed) {
        signed.witness = Some(kernel::flag::ALL);
    }
    let mandate = rule.mandate.first();
    let by = mandate.as_ref();
    let (mut i, r) = input(env, account, &p, &s, &call, signed, notice.is_some(), by)?;
    if let Some((inner, backed)) = r.announces {
        // The guardian's authorization is checked by `announce` itself.
        if backed {
            i.signed.witness = Some(kernel::flag::ALL);
        }
        let (mut inner, r) = input(env, account, &p, &s, &inner, i.signed, false, None)?;
        inner.announced = false;
        if r.open_rule {
            return Err(GuardError::OpenRule);
        }
        return match kernel::announce(&inner) {
            Verdict::Wait(..) => {
                save(env, account, &s);
                Ok(())
            }
            v => Err(refused(v)),
        };
    }
    if r.open_rule {
        return Err(GuardError::OpenRule);
    }
    if agent {
        // The owner named these payees and functions, after a public wait.
        let token = by.map(|m| m.token.clone());
        i.act = match i.act {
            Act::Pay { amount, .. } if r.token == token => Act::Pay {
                amount,
                payee: Payee::Known,
            },
            // It would spend a budget without anybody counting.
            Act::Call { .. } if p.budgets.iter().any(|b| b.token == call.contract) => {
                return Err(GuardError::MandateCall)
            }
            Act::Call { stranger: true, .. } => return Err(GuardError::MandatePayee),
            Act::Call { asset, .. } => Act::Call {
                listed: true,
                stranger: false,
                asset,
            },
            _ => return Err(GuardError::MandateCall),
        };
    }
    let e = match kernel::decide(&i) {
        Verdict::Yes(e) => e,
        v => return Err(refused(v)),
    };
    if let (Some(w), Some(token), Act::Pay { amount, .. }) = (e.window, &r.token, i.act) {
        if let Some(at) = p.budgets.iter().position(|b| b.token == *token) {
            s.spent.set(
                at as u32,
                Spent {
                    amount: w.spent,
                    resets: w.resets.into(),
                },
            );
        }
        events::SpentEvent {
            account: account.clone(),
            token: token.clone(),
            amount,
            left: w.left(),
            rule: context_rule.id,
        }
        .publish(env);
    }
    s.payments = e.breaker.payments;
    s.resets = e.breaker.resets.into();
    if e.trips {
        freeze(env, account, &p, &mut s, account.clone(), true);
    }
    if let (true, Some(n)) = (e.uses_notice, notice) {
        if let Some(at) = s.notices.iter().position(|x| x.id == n.id) {
            s.notices.remove(at as u32);
        }
        events::CarriedOut {
            account: account.clone(),
            id: n.id,
        }
        .publish(env);
    }
    if e.learns {
        let pays = matches!(i.act, Act::Pay { .. });
        for who in r.new.iter() {
            let account = account.clone();
            let key = if pays {
                Key::Paid(account, who)
            } else {
                Key::Named(account, who)
            };
            put(env, &key, &());
        }
        if let Some((function, code)) = r.uses {
            put(env, &Key::Used(account.clone(), function), &code);
        }
    }
    save(env, account, &s);
    // The rules must not be archived while the account is in use.
    for key in [
        Key::Perimeter(account.clone()),
        Key::Rule(account.clone(), context_rule.id),
    ] {
        extend(env, &key);
    }
    env.storage().instance().extend_ttl(30 * DAY, 120 * DAY);
    Ok(())
}

/// Describes a call to the kernel.
#[allow(clippy::too_many_arguments)]
fn input(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    s: &State,
    call: &Call,
    signed: Signed,
    announced: bool,
    agent: Option<&Mandate>,
) -> Result<(Input, read::Read), GuardError> {
    let r = read::read(env, account, p, call, agent);
    let now = clock(env);
    let i = Input {
        now,
        rules: kernel::Rules {
            known_only: p.known_only,
            verified_only: p.verified_only,
            trip_percent: p.trip_percent,
            trip_count: p.trip_count,
            witness: p.witness.first().map_or(0, |w| w.flags),
            day: p.day_secs,
        },
        signed,
        act: r.act,
        window: r.token.as_ref().and_then(|t| read::window(p, s, t)),
        others: read::others(p, s, r.token.as_ref(), now),
        breaker: Breaker {
            payments: s.payments,
            resets: (&s.resets).into(),
            until: (&s.frozen_until).into(),
        },
        announced,
    };
    Ok((i, r))
}

fn all_signed() -> Signed {
    Signed {
        owners: 1,
        needed: 1,
        witness: Some(kernel::flag::ALL),
    }
}

fn refused(v: Verdict) -> GuardError {
    use kernel::Reason as R;
    let r = match v {
        Verdict::Yes(_) => return GuardError::Opaque,
        Verdict::Wait(r, _) | Verdict::No(r) => r,
    };
    match r {
        R::Signers => GuardError::Signers,
        R::Frozen => GuardError::Frozen,
        R::Amount => GuardError::Amount,
        R::NewPayee => GuardError::NewPayee,
        R::NoBudget => GuardError::NoBudget,
        R::OverBudget => GuardError::OverBudget,
        R::Allowance => GuardError::Allowance,
        R::AllowanceTooLong => GuardError::AllowanceTooLong,
        R::UnknownContract => GuardError::UnknownContract,
        R::UnknownAsset => GuardError::UnknownAsset,
        R::FakeAsset => GuardError::FakeAsset,
        R::Settings => GuardError::Settings,
        R::Unattested => GuardError::Unattested,
        R::Opaque => GuardError::Opaque,
        R::WitnessMissing => GuardError::WitnessMissing,
        R::WitnessBlind => GuardError::WitnessBlind,
    }
}

fn wait_days(p: &Perimeter, n: kernel::Notice) -> u64 {
    match n {
        kernel::Notice::Payment => p.pay_days as u64,
        kernel::Notice::Control => p.control_days as u64,
    }
}

fn is_witness(p: &Perimeter, s: &Signer) -> bool {
    p.witness
        .iter()
        .any(|w| matches!(s, Signer::External(v, k) if *v == w.verifier && *k == key_bytes(&w.key)))
}

/// The witness reads. It never decides, so it doesn't count.
fn owners(p: &Perimeter, signers: &Vec<Signer>) -> u32 {
    signers.iter().filter(|s| !is_witness(p, s)).count() as u32
}

fn witness(env: &Env, p: &Perimeter, signers: &Vec<Signer>) -> Option<u32> {
    let w = p.witness.first()?;
    if !signers.iter().any(|s| is_witness(p, &s)) {
        return None;
    }
    WitnessClient::new(env, &w.verifier).said(&w.key)
}

fn guardian(p: &Perimeter, by: &Address) -> Result<(), GuardError> {
    if !p.guardians.contains(by) {
        return Err(GuardError::NotAGuardian);
    }
    by.require_auth();
    Ok(())
}

/// Asks for an authorization once: a second question in the same call fails.
fn owner_or_guardian(p: &Perimeter, account: &Address, by: &Address) -> Result<(), GuardError> {
    if by == account {
        by.require_auth();
        return Ok(());
    }
    guardian(p, by)
}

fn freeze(env: &Env, account: &Address, p: &Perimeter, s: &mut State, by: Address, breaker: bool) {
    s.frozen_until = Moment::after(clock(env), p.day_secs).into();
    events::Frozen {
        account: account.clone(),
        by,
        breaker,
        until: s.frozen_until.clone(),
    }
    .publish(env);
}

fn open(env: &Env, list: &Vec<Notice>, now: kernel::Clock) -> Vec<Notice> {
    let mut out = Vec::new(env);
    list.iter()
        .filter(|n| !Moment::from(&n.expires).reached(now))
        .for_each(|n| out.push_back(n));
    out
}

/// The announcement that makes exactly this call possible now.
fn matured(env: &Env, s: &State, call: &Call) -> Option<Notice> {
    if s.notices.is_empty() {
        return None;
    }
    let now = clock(env);
    let h = read::hash(env, call);
    s.notices.iter().find(|n| {
        n.call == h && Moment::from(&n.ready).reached(now) && !Moment::from(&n.expires).reached(now)
    })
}

fn nothing() -> Spent {
    Spent {
        amount: 0,
        resets: Moment::PAST.into(),
    }
}

// ---- storage ----------------------------------------------------------------

fn load(env: &Env, account: &Address) -> Result<Perimeter, GuardError> {
    env.storage()
        .persistent()
        .get(&Key::Perimeter(account.clone()))
        .ok_or(GuardError::NotInstalled)
}

fn state(env: &Env, account: &Address) -> Result<State, GuardError> {
    env.storage()
        .persistent()
        .get(&Key::State(account.clone()))
        .ok_or(GuardError::NotInstalled)
}

fn rule(env: &Env, account: &Address, id: u32) -> Result<Rule, GuardError> {
    env.storage()
        .persistent()
        .get(&Key::Rule(account.clone(), id))
        .ok_or(GuardError::NotInstalled)
}

fn store(env: &Env, account: &Address, p: &Perimeter) {
    put(env, &Key::Perimeter(account.clone()), p);
    events::PerimeterSet {
        account: account.clone(),
        hash: env.crypto().sha256(&p.clone().to_xdr(env)).to_bytes(),
    }
    .publish(env);
}

fn save(env: &Env, account: &Address, s: &State) {
    put(env, &Key::State(account.clone()), s);
}

fn put<T: soroban_sdk::IntoVal<Env, soroban_sdk::Val>>(env: &Env, key: &Key, v: &T) {
    env.storage().persistent().set(key, v);
    extend(env, key);
}

fn extend(env: &Env, key: &Key) {
    env.storage()
        .persistent()
        .extend_ttl(key, 60 * DAY, 180 * DAY);
}
