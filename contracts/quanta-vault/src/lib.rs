#![no_std]
//! `quanta-vault`: money that no single key can take.
//!
//! For a company, a protocol's admin rights, a family, or one person's savings.
//! Nothing leaves without an *intent* that is public first: somebody starts it,
//! others approve it, and the more leaves on a day, the more people and the
//! more time it takes. The contract holds the money, and it has no owner, no
//! upgrade and no exception.
//!
//! * Who starts a payment can't approve it.
//! * Cutting a payment into pieces changes nothing: a day's total counts.
//! * A verifier reads dangerous intents with software of its own, and has to
//!   have named every danger. It can't move anything itself.
//! * One freezer can stop everything, and bring it all to the haven.
//! * If the owners fall silent for good, their heirs get what they were meant to
//!   get, in the stages the owners chose. One sign of life ends that.
//!
//! All decisions come from `policy-kernel`, like those of the guard.

mod events;
mod plan;
mod policy;
pub mod types;

use policy::roles;
use policy_kernel::{
    self as kernel, Act, Asset, Breaker, Input, Moment, Payee, Signed, Verdict, Window,
};
use soroban_sdk::{
    contract, contractclient, contractimpl, panic_with_error, token::TokenClient, xdr::ToXdr,
    Address, BytesN, Env, IntoVal, Val, Vec,
};
pub use types::*;

const DAY: u32 = 17_280;

#[contractclient(name = "PassportClient")]
#[allow(dead_code)]
trait Passport {
    fn look(env: Env, token: Address) -> u32;
}

#[contractclient(name = "GuardClient")]
#[allow(dead_code)]
trait Guard {
    fn last_seen(env: Env, account: Address) -> Option<u64>;
}

#[contract]
pub struct QuantaVault;

#[contractimpl]
impl QuantaVault {
    pub fn __constructor(env: Env, policy: Policy) {
        if !policy::sound(&env, &policy) {
            panic_with_error!(&env, VaultError::InvalidPolicy);
        }
        let mut s = State {
            spent: Vec::new(&env),
            payments: 0,
            resets: Moment::PAST.into(),
            frozen_until: Moment::PAST.into(),
            seen: env.ledger().timestamp(),
            next_id: 0,
            stops: Vec::new(&env),
            estates: 0,
            estate: Vec::new(&env),
        };
        store(&env, &mut s, None, &policy);
        save(&env, &s);
    }

    // ---- intents ------------------------------------------------------------

    /// Starts something. `note` is the hash of whatever explains it.
    pub fn propose(env: Env, by: Address, what: What, note: BytesN<32>) -> Result<u64, VaultError> {
        let p = load(&env);
        let role = match what {
            What::Pay(_) | What::Run(_) => role::INITIATOR,
            What::Policy(_) | What::Thaw => role::ADMIN,
        };
        acts(&p, &by, role)?;
        let mut s = state(&env);
        alive(&env, &mut s, &by);
        if let What::Policy(new) = &what {
            if !policy::sound(&env, new) || new.day_secs != p.day_secs {
                return Err(VaultError::InvalidPolicy);
            }
        }
        let id = s.next_id;
        s.next_id += 1;
        let now = clock(&env);
        let intent = Intent {
            by: by.clone(),
            what: what.clone(),
            note: note.clone(),
            at: When {
                secs: now.secs,
                ledger: now.ledger,
            },
            approvals: Vec::new(&env),
            readings: Vec::new(&env),
            status: Status::Open,
            closed: 0,
        };
        // What can never happen shouldn't wait for days first.
        let n = needs(&env, &p, &s, &intent)?;
        let hopeless = [
            VaultError::Amount,
            VaultError::FakeAsset,
            VaultError::Opaque,
        ];
        if let Verdict::No(r) = kernel::decide(&all_signed(&n.input)) {
            let e = refused(Verdict::No(r));
            if hopeless.contains(&e) {
                return Err(e);
            }
        }
        put(&env, id, &intent);
        save(&env, &s);
        events::Proposed { id, by, what, note }.publish(&env);
        Ok(id)
    }

    pub fn approve(env: Env, by: Address, id: u64) -> Result<(), VaultError> {
        let p = load(&env);
        acts(&p, &by, role::APPROVER | role::ADMIN)?;
        let mut i = opened(&env, &p, id)?;
        if p.separate && i.by == by {
            return Err(VaultError::OwnIntent);
        }
        if i.approvals.contains(&by) {
            return Err(VaultError::Twice);
        }
        i.approvals.push_back(by.clone());
        put(&env, id, &i);
        let mut s = state(&env);
        alive(&env, &mut s, &by);
        save(&env, &s);
        events::Approved { id, by }.publish(&env);
        Ok(())
    }

    /// A verifier says which dangers it has seen in this intent.
    pub fn attest(env: Env, by: Address, id: u64, flags: u32) -> Result<(), VaultError> {
        let p = load(&env);
        acts(&p, &by, role::VERIFIER)?;
        let mut i = opened(&env, &p, id)?;
        if let Some(at) = i.readings.iter().position(|r| r.by == by) {
            i.readings.remove(at as u32);
        }
        i.readings.push_back(Reading {
            by: by.clone(),
            flags,
        });
        put(&env, id, &i);
        events::Read { id, by, flags }.publish(&env);
        Ok(())
    }

    /// One "no" is enough, from anybody but a verifier.
    pub fn reject(env: Env, by: Address, id: u64) -> Result<(), VaultError> {
        let p = load(&env);
        acts(&p, &by, role::OWNERS | role::FREEZER)?;
        let mut i = opened(&env, &p, id)?;
        // Or a thief with one key could stop the others from locking them out.
        if let What::Policy(new) = &i.what {
            if roles(new, &by) == 0 {
                return Err(VaultError::NoSay);
            }
        }
        i.status = Status::Rejected;
        i.closed = env.ledger().timestamp();
        put(&env, id, &i);
        if roles(&p, &by) & role::OWNERS != 0 {
            let mut s = state(&env);
            alive(&env, &mut s, &by);
            save(&env, &s);
        }
        events::Rejected { id, by }.publish(&env);
        Ok(())
    }

    /// Does it, once it has everything it needs. Anybody can ask for that.
    /// Returns what it did to the vault's balances.
    pub fn run(env: Env, id: u64) -> Result<Vec<Bound>, VaultError> {
        let p = load(&env);
        let mut s = state(&env);
        let mut i = opened(&env, &p, id)?;
        let n = needs(&env, &p, &s, &i)?;
        let e = match kernel::decide(&n.input) {
            Verdict::Yes(e) => e,
            v => return Err(refused(v)),
        };
        let now = clock(&env);
        if !n.ready.reached(now) {
            return Err(VaultError::TooEarly);
        }
        i.status = Status::Done;
        i.closed = now.secs;
        put(&env, id, &i);
        s.payments = e.breaker.payments;
        s.resets = e.breaker.resets.into();
        if e.trips {
            let me = env.current_contract_address();
            freeze(&env, &p, &mut s, me);
        }
        let mut changes = Vec::new(&env);
        match &i.what {
            What::Pay(x) => {
                charge(&p, &mut s, &x.token, x.amount, now);
                save(&env, &s);
                if e.learns {
                    remember(&env, &Key::Paid(x.to.clone()), &());
                }
                send(&env, &x.token, &x.to, x.amount);
                changes.push_back(Bound {
                    asset: x.token.clone(),
                    min_change: x.amount.saturating_neg(),
                });
            }
            What::Run(plan) => {
                // What may leave counts, not what turns out to.
                for t in p.tiers.iter() {
                    let out = plan::least(plan, &t.token).saturating_neg();
                    if out > 0 {
                        charge(&p, &mut s, &t.token, out, now);
                    }
                }
                save(&env, &s);
                let t = plan::check(&env, &p, plan)?;
                if e.learns {
                    learn(&env, &t);
                }
                changes = plan::run(&env, &p, plan, &t.uses)?;
            }
            What::Policy(new) => {
                store(&env, &mut s, Some(&p), new);
                save(&env, &s);
            }
            What::Thaw => {
                s.frozen_until = Moment::PAST.into();
                s.payments = 0;
                save(&env, &s);
                events::Thawed {}.publish(&env);
            }
        }
        events::Done {
            id,
            changes: changes.clone(),
        }
        .publish(&env);
        Ok(changes)
    }

    // ---- emergencies --------------------------------------------------------

    /// Stops all payments for a day. One freezer is enough.
    pub fn freeze(env: Env, by: Address) -> Result<(), VaultError> {
        let p = load(&env);
        acts(&p, &by, role::FREEZER)?;
        let mut s = state(&env);
        let now = env.ledger().timestamp();
        let mut stops = Vec::new(&env);
        for old in s.stops.iter() {
            if now < old.at.saturating_add(STOP_GAP_DAYS * p.day_secs) {
                if old.by == by {
                    return Err(VaultError::TooSoon);
                }
                stops.push_back(old);
            }
        }
        stops.push_back(Stop {
            by: by.clone(),
            at: now,
        });
        s.stops = stops;
        freeze(&env, &p, &mut s, by);
        save(&env, &s);
        Ok(())
    }

    /// In a freeze, one freezer can bring everything to the haven. It is the
    /// only way out for a single person, and it leads home.
    pub fn sweep(env: Env, by: Address, tokens: Vec<Address>) -> Result<Vec<Bound>, VaultError> {
        let p = load(&env);
        acts(&p, &by, role::FREEZER)?;
        let s = state(&env);
        if Moment::from(&s.frozen_until).reached(clock(&env)) {
            return Err(VaultError::NotFrozen);
        }
        let haven = p.haven.ok_or(VaultError::NoHaven)?;
        let me = env.current_contract_address();
        let mut taken = Vec::new(&env);
        for t in tokens.iter() {
            let all = TokenClient::new(&env, &t).balance(&me);
            if all > 0 {
                send(&env, &t, &haven, all);
                taken.push_back(Bound {
                    asset: t,
                    min_change: all.saturating_neg(),
                });
            }
        }
        events::Swept {
            by,
            taken: taken.clone(),
        }
        .publish(&env);
        Ok(taken)
    }

    // ---- heirs --------------------------------------------------------------

    /// "We are here." Everything an owner does says so too.
    pub fn check_in(env: Env, by: Address) -> Result<(), VaultError> {
        let p = load(&env);
        acts(&p, &by, role::OWNERS)?;
        let mut s = state(&env);
        alive(&env, &mut s, &by);
        save(&env, &s);
        events::Alive { by }.publish(&env);
        Ok(())
    }

    /// An heir says that the owners have been silent for too long. From now on
    /// everybody can see it, and any owner can end it.
    pub fn estate_open(env: Env, by: Address) -> Result<(), VaultError> {
        let p = load(&env);
        let w = p.will.first().ok_or(VaultError::NoEstate)?;
        if !w.heirs.iter().any(|h| h.who == by) {
            return Err(VaultError::NotAnHeir);
        }
        by.require_auth();
        let mut s = state(&env);
        let last = seen(&env, &w, &s);
        // One that a sign of life has ended makes room for a new one.
        match s.estate.pop_front() {
            Some(e) if !e.ended(last) => return Err(VaultError::Twice),
            _ => {}
        }
        let now = clock(&env);
        let silent = last.saturating_add(w.silent_days as u64 * p.day_secs);
        if now.secs < silent {
            return Err(VaultError::StillAlive);
        }
        s.estates += 1;
        let ready = Moment::after(now, w.contest_days as u64 * p.day_secs);
        s.estate.push_back(Estate {
            number: s.estates,
            opened: now.secs,
            ready: ready.into(),
            confirmed: Vec::from_array(&env, [by.clone()]),
        });
        save(&env, &s);
        events::EstateOpened {
            by,
            ready: ready.into(),
        }
        .publish(&env);
        Ok(())
    }

    /// An heir or a freezer agrees that it is time.
    pub fn estate_confirm(env: Env, by: Address) -> Result<(), VaultError> {
        let p = load(&env);
        let w = p.will.first().ok_or(VaultError::NoEstate)?;
        if !w.heirs.iter().any(|h| h.who == by) && roles(&p, &by) & role::FREEZER == 0 {
            return Err(VaultError::NotAnHeir);
        }
        by.require_auth();
        let mut s = state(&env);
        let mut e = s.estate.first().ok_or(VaultError::NoEstate)?;
        if e.confirmed.contains(&by) {
            return Err(VaultError::Twice);
        }
        e.confirmed.push_back(by.clone());
        s.estate.set(0, e);
        save(&env, &s);
        events::EstateConfirmed { by }.publish(&env);
        Ok(())
    }

    /// Hands out what is due of `token` by now. Anybody can ask for that, again
    /// for each stage, and again if something has arrived since.
    pub fn settle(env: Env, token: Address) -> Result<i128, VaultError> {
        let p = load(&env);
        let w = p.will.first().ok_or(VaultError::NoEstate)?;
        let s = state(&env);
        let e = s.estate.first().ok_or(VaultError::NoEstate)?;
        // An owner who only uses the everyday account is alive too.
        if e.ended(seen(&env, &w, &s)) {
            return Err(VaultError::StillAlive);
        }
        if e.confirmed.len() < w.confirms {
            return Err(VaultError::Signers);
        }
        let now = clock(&env);
        if !Moment::from(&e.ready).reached(now) {
            return Err(VaultError::TooEarly);
        }
        let open = |days: u32| now.secs >= e.ready.secs + days as u64 * p.day_secs;
        let bps = w
            .stages
            .iter()
            .filter(|s| open(s.after_days))
            .map(|s| s.bps)
            .max()
            .unwrap_or(0);
        let key = Key::Released(e.number, token.clone());
        let store = env.storage().persistent();
        let mut r: Released = store.get(&key).unwrap_or(Released {
            total: 0,
            owed: Vec::new(&env),
        });
        let mut waiting: i128 = 0;
        r.owed.iter().for_each(|o| waiting += o.amount);
        let me = env.current_contract_address();
        let free = TokenClient::new(&env, &token).balance(&me) - waiting;
        let all = free.saturating_add(r.total);
        let due = kernel::share(all, bps, 0, bps == 10_000)
            .saturating_sub(r.total)
            .max(0);
        if due == 0 && waiting == 0 {
            return Err(VaultError::NothingDue);
        }
        r.total = r.total.saturating_add(due);
        let mut owed = Vec::new(&env);
        let mut given = 0;
        let last = w.heirs.len() - 1;
        for (n, h) in w.heirs.iter().enumerate() {
            let part = kernel::share(due, h.bps, given, n as u32 == last);
            given += part;
            let old = r.owed.iter().find(|o| o.who == h.who);
            let amount = part + old.map_or(0, |o| o.amount);
            if amount == 0 {
                continue;
            }
            // One heir who can't hold this token mustn't keep the others from
            // getting theirs.
            let delivered = matches!(
                TokenClient::new(&env, &token).try_transfer(&me, &h.who, &amount),
                Ok(Ok(()))
            );
            if !delivered {
                owed.push_back(Owed {
                    who: h.who.clone(),
                    amount,
                });
            }
            events::Inherited {
                heir: h.who,
                token: token.clone(),
                amount,
                delivered,
            }
            .publish(&env);
        }
        r.owed = owed;
        store.set(&key, &r);
        store.extend_ttl(&key, 90 * DAY, 180 * DAY);
        Ok(due)
    }

    // ---- questions ----------------------------------------------------------

    pub fn policy(env: Env) -> Policy {
        load(&env)
    }
    pub fn state(env: Env) -> State {
        state(&env)
    }
    pub fn intent(env: Env, id: u64) -> Option<Intent> {
        env.storage().persistent().get(&Key::Intent(id))
    }
    pub fn released(env: Env, token: Address) -> Option<Released> {
        let n = state(&env).estates;
        env.storage().persistent().get(&Key::Released(n, token))
    }
    pub fn last_seen(env: Env) -> u64 {
        let s = state(&env);
        match load(&env).will.first() {
            Some(w) => seen(&env, &w, &s),
            None => s.seen,
        }
    }

    /// What is still missing before this intent can run.
    pub fn needs(env: Env, id: u64) -> Result<Needs, VaultError> {
        let p = load(&env);
        let i = opened(&env, &p, id)?;
        let n = needs(&env, &p, &state(&env), &i)?;
        let reason = match kernel::decide(&n.input) {
            Verdict::Yes(_) if n.ready.reached(clock(&env)) => 0,
            Verdict::Yes(_) => VaultError::TooEarly as u32,
            v => refused(v) as u32,
        };
        Ok(Needs {
            approvals: n.input.signed.needed,
            have: n.input.signed.owners,
            admins: n.admins,
            ready: n.ready.into(),
            flags: kernel::dangers(&n.input),
            reason,
        })
    }
}

/// An intent, described to the kernel.
struct Judged {
    input: Input,
    admins: bool,
    ready: Moment,
}

fn needs(env: &Env, p: &Policy, s: &State, i: &Intent) -> Result<Judged, VaultError> {
    let now = clock(env);
    let day = p.day_secs;
    let window = |token: &Address| -> Option<Window> {
        let n = p.tiers.iter().position(|t| t.token == *token)? as u32;
        let used = s.spent.get(n)?;
        let top = p.tiers.get(n)?.levels.last()?.upto;
        let w = Window {
            limit: top,
            spent: used.amount,
            resets: (&used.resets).into(),
        };
        Some(w.rolled(now, day))
    };
    // What is used of the other tiers today.
    let others = |token: &Address| {
        p.tiers
            .iter()
            .filter(|t| t.token != *token)
            .filter_map(|t| window(&t.token))
            .fold(0u32, |sum, w| {
                sum.saturating_add(kernel::used(w.spent, w.limit))
            })
    };
    // Beyond the breaker's line it takes the admins, as beyond every tier.
    let level = |token: &Address, amount: i128| -> Option<kernel::Step> {
        let t = p.tiers.iter().find(|t| t.token == *token)?;
        let w = window(token)?;
        let line = kernel::line(w.limit, p.trip_percent, others(token));
        let step = kernel::step(policy::steps(&t), w.spent, amount)?;
        (w.spent.saturating_add(amount) <= line.most).then_some(step)
    };
    // By default, what only admins can allow.
    let (mut approvals, mut hours, mut admins) = (p.admin_approvals, p.admin_hours, true);
    let mut announced = true;
    let (mut budget, mut used) = (None, 0);
    let act = match &i.what {
        What::Pay(x) => {
            let payee = whom(env, p, &x.to);
            (budget, used) = (window(&x.token), others(&x.token));
            if let Some(l) = level(&x.token, x.amount) {
                let new = payee == Payee::New;
                (approvals, admins) = (l.approvals, false);
                hours = l.hours.max(if new { p.first_hours } else { 0 });
                // The kernel lets a new payee through only after a notice. Here
                // the hours above are that notice.
                announced = new;
            }
            Act::Pay {
                amount: x.amount,
                payee,
            }
        }
        What::Run(plan) => {
            let t = plan::check(env, p, plan)?;
            let known = |a: &Address| {
                *a == env.current_contract_address()
                    || p.callable.contains(a)
                    || whom(env, p, a) != Payee::New
                    || p.tiers.iter().any(|t| t.token == *a)
                    || has(env, &Key::Named(call_names::mark(env, &a.to_val())))
            };
            let stranger = t.opaque
                || !t.names.who.iter().all(|a| known(&a))
                || !t.names.marks.iter().all(|m| has(env, &Key::Named(m)));
            // Listed, and the same code has done it before.
            let familiar = |g: Grant| {
                let key = Key::Used(call_names::function(env, &g.contract, &g.func));
                let before: Option<BytesN<32>> = env.storage().persistent().get(&key);
                p.callable.contains(&g.contract)
                    && before.is_some()
                    && before == call_names::code(env, &g.contract)
            };
            let mut worst = Some((1, 0));
            for b in plan.bounds.iter().filter(|b| b.min_change < 0) {
                let l = level(&b.asset, b.min_change.saturating_neg());
                worst = worst
                    .zip(l)
                    .map(|(w, l)| (w.0.max(l.approvals), w.1.max(l.hours)));
            }
            let asset = judge(env, p, plan);
            // More than any level allows is as unknown as an unknown contract.
            let listed = !t.gives && worst.is_some() && t.uses.iter().all(familiar);
            if let (true, Some((a, h))) = (listed && !stranger, worst) {
                if asset != Asset::Unknown || !p.verified_only {
                    (approvals, hours, admins, announced) = (a, h, false, false);
                }
            }
            Act::Call {
                listed,
                stranger,
                asset,
            }
        }
        What::Policy(_) => Act::Settings {
            stricter: false,
            code: false,
            attested: true,
        },
        What::Thaw => {
            hours = 0;
            Act::Settings {
                stricter: true,
                code: false,
                attested: true,
            }
        }
    };
    let role = if admins { role::ADMIN } else { role::APPROVER };
    let counts = |who: &Address| roles(p, who) & role != 0;
    let mut owners = i.approvals.iter().filter(|a| counts(a)).count() as u32;
    // In a vault without separation, starting it is agreeing to it.
    if !p.separate && counts(&i.by) && !i.approvals.contains(&i.by) {
        owners += 1;
    }
    let mut input = Input {
        now,
        rules: kernel::Rules {
            known_only: true,
            verified_only: p.verified_only,
            trip_percent: p.trip_percent,
            trip_count: p.trip_count,
            witness: p.verify,
            day,
        },
        signed: Signed {
            owners,
            needed: approvals,
            witness: None,
        },
        act,
        window: budget,
        others: used,
        breaker: Breaker {
            payments: s.payments,
            resets: (&s.resets).into(),
            until: (&s.frozen_until).into(),
        },
        announced,
    };
    let found = kernel::dangers(&input);
    // One verifier has to have seen all of it.
    for r in i.readings.iter() {
        if roles(p, &r.by) & role::VERIFIER != 0
            && input.signed.witness.is_none_or(|w| found & !w != 0)
        {
            input.signed.witness = Some(r.flags);
        }
    }
    Ok(Judged {
        input,
        admins,
        ready: Moment {
            secs: i.at.secs,
            ledger: i.at.ledger,
        }
        .plus(hours as u64 * day / 24),
    })
}

trait Plus {
    fn plus(self, secs: u64) -> Moment;
}
impl Plus for Moment {
    fn plus(self, secs: u64) -> Moment {
        Moment::after(
            kernel::Clock {
                secs: self.secs,
                ledger: self.ledger,
            },
            secs,
        )
    }
}

fn whom(env: &Env, p: &Policy, to: &Address) -> Payee {
    if p.haven.as_ref() == Some(to) {
        Payee::Haven
    } else if p.payees.contains(to) || has(env, &Key::Paid(to.clone())) {
        Payee::Known
    } else {
        Payee::New
    }
}

/// The worst asset that a plan trades.
fn judge(env: &Env, p: &Policy, plan: &Plan) -> Asset {
    let Some(passport) = &p.passport else {
        return Asset::Fine;
    };
    let passport = PassportClient::new(env, passport);
    let mut worst = Asset::Fine;
    for b in plan.bounds.iter() {
        match passport.try_look(&b.asset) {
            Ok(Ok(1)) => {}
            Ok(Ok(3 | 4)) => return Asset::Fake,
            _ => worst = Asset::Unknown,
        }
    }
    worst
}

fn all_signed(i: &Input) -> Input {
    Input {
        signed: Signed {
            owners: i.signed.needed,
            needed: i.signed.needed,
            witness: Some(kernel::flag::ALL),
        },
        ..*i
    }
}

fn refused(v: Verdict) -> VaultError {
    use kernel::Reason as R;
    let r = match v {
        Verdict::Yes(_) => return VaultError::Opaque,
        Verdict::Wait(r, _) | Verdict::No(r) => r,
    };
    match r {
        R::Signers => VaultError::Signers,
        R::Frozen => VaultError::Frozen,
        R::Amount => VaultError::Amount,
        R::NewPayee => VaultError::NewPayee,
        R::NoBudget => VaultError::NoBudget,
        R::OverBudget => VaultError::OverBudget,
        R::Allowance => VaultError::Allowance,
        R::AllowanceTooLong => VaultError::AllowanceTooLong,
        R::UnknownContract => VaultError::UnknownContract,
        R::UnknownAsset => VaultError::UnknownAsset,
        R::FakeAsset => VaultError::FakeAsset,
        R::Settings => VaultError::Settings,
        R::Unattested => VaultError::Unattested,
        R::Opaque => VaultError::Opaque,
        R::WitnessMissing => VaultError::WitnessMissing,
        R::WitnessBlind => VaultError::WitnessBlind,
    }
}

/// A member with one of these roles, and it is really them.
fn acts(p: &Policy, by: &Address, role: u32) -> Result<(), VaultError> {
    if roles(p, by) & role == 0 {
        return Err(VaultError::WrongRole);
    }
    by.require_auth();
    Ok(())
}

fn alive(env: &Env, s: &mut State, by: &Address) {
    s.seen = env.ledger().timestamp();
    if s.estate.pop_front().is_some() {
        events::EstateEnded { by: by.clone() }.publish(env);
    }
}

fn seen(env: &Env, w: &Will, s: &State) -> u64 {
    // A guard that doesn't answer can neither open the estate nor block it.
    let pulse = w.pulse.first().and_then(|x| {
        match GuardClient::new(env, &x.guard).try_last_seen(&x.account) {
            Ok(Ok(t)) => t,
            _ => None,
        }
    });
    s.seen.max(pulse.unwrap_or(0))
}

/// Everything that leaves counts towards the day's total, also what admins
/// allowed.
impl Estate {
    /// Nobody had been seen for long when it was opened, so a sign of life in
    /// the same second came after it.
    fn ended(&self, last_seen: u64) -> bool {
        last_seen >= self.opened
    }
}

fn charge(p: &Policy, s: &mut State, token: &Address, amount: i128, now: kernel::Clock) {
    let Some(n) = p.tiers.iter().position(|t| t.token == *token) else {
        return;
    };
    let old = s.spent.get_unchecked(n as u32);
    let w = Window {
        limit: 0,
        spent: old.amount,
        resets: (&old.resets).into(),
    }
    .rolled(now, p.day_secs);
    s.spent.set(
        n as u32,
        Spent {
            amount: w.spent.saturating_add(amount),
            resets: w.resets.into(),
        },
    );
}

fn send(env: &Env, token: &Address, to: &Address, amount: i128) {
    TokenClient::new(env, token).transfer(&env.current_contract_address(), to, &amount);
}

fn freeze(env: &Env, p: &Policy, s: &mut State, by: Address) {
    s.frozen_until = Moment::after(clock(env), p.day_secs).into();
    events::Frozen {
        by,
        until: s.frozen_until.clone(),
    }
    .publish(env);
}

// ---- storage ----------------------------------------------------------------

fn load(env: &Env) -> Policy {
    let s = env.storage().instance();
    s.extend_ttl(60 * DAY, 180 * DAY);
    match s.get(&Key::Policy) {
        Some(p) => p,
        None => panic_with_error!(env, VaultError::InvalidPolicy),
    }
}

fn state(env: &Env) -> State {
    match env.storage().instance().get(&Key::State) {
        Some(s) => s,
        None => panic_with_error!(env, VaultError::InvalidPolicy),
    }
}

fn save(env: &Env, s: &State) {
    env.storage().instance().set(&Key::State, s);
}

/// What was spent today stays spent.
fn store(env: &Env, s: &mut State, old: Option<&Policy>, new: &Policy) {
    let mut spent = Vec::new(env);
    for t in new.tiers.iter() {
        let at = old.and_then(|o| o.tiers.iter().position(|x| x.token == t.token));
        spent.push_back(match at {
            Some(n) => s.spent.get_unchecked(n as u32),
            None => Spent {
                amount: 0,
                resets: Moment::PAST.into(),
            },
        });
    }
    s.spent = spent;
    env.storage().instance().set(&Key::Policy, new);
    events::PolicySet {
        hash: env.crypto().sha256(&new.clone().to_xdr(env)).to_bytes(),
    }
    .publish(env);
}

fn opened(env: &Env, p: &Policy, id: u64) -> Result<Intent, VaultError> {
    let i: Intent = env
        .storage()
        .persistent()
        .get(&Key::Intent(id))
        .filter(|i: &Intent| i.status == Status::Open)
        .ok_or(VaultError::NoSuchIntent)?;
    let end =
        i.at.secs
            .saturating_add(OPEN_DAYS.max(p.admin_hours as u64 / 24 + 7) * p.day_secs);
    if env.ledger().timestamp() >= end {
        return Err(VaultError::Expired);
    }
    Ok(i)
}

fn put(env: &Env, id: u64, i: &Intent) {
    let key = Key::Intent(id);
    env.storage().persistent().set(&key, i);
    env.storage()
        .persistent()
        .extend_ttl(&key, 90 * DAY, 180 * DAY);
}

fn has(env: &Env, key: &Key) -> bool {
    env.storage().persistent().has(key)
}

fn remember<T: IntoVal<Env, Val>>(env: &Env, key: &Key, v: &T) {
    env.storage().persistent().set(key, v);
    env.storage()
        .persistent()
        .extend_ttl(key, 90 * DAY, 180 * DAY);
}

/// The admins have allowed this plan, so nothing in it is new any more.
fn learn(env: &Env, t: &plan::Touched) {
    for a in t.names.who.iter() {
        remember(env, &Key::Named(call_names::mark(env, &a.to_val())), &());
    }
    for m in t.names.marks.iter() {
        remember(env, &Key::Named(m), &());
    }
    for g in t.uses.iter() {
        if let Some(code) = call_names::code(env, &g.contract) {
            let key = Key::Used(call_names::function(env, &g.contract, &g.func));
            remember(env, &key, &code);
        }
    }
}
