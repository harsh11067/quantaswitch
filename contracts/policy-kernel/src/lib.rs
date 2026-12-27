#![no_std]
#![forbid(unsafe_code)]
//! One decision for every product: may this request do that, now?
//!
//! The kernel knows no storage, no addresses and no network. An adapter (the
//! guard policy, the vault, a server) looks things up and describes what it
//! found, [`decide`] answers, and the adapter writes down the effects. So the
//! same input gets the same answer everywhere.
//!
//! `packages/guard/src/model.ts` says the same a second time, written from
//! `docs/v4/KERNEL.md` and not from this file. `vectors/kernel.json` holds both
//! to the same answers.

/// What is dangerous about a request. A witness signs for exactly these bits.
pub mod flag {
    /// Money for somebody this account has never paid, or a call that names
    /// somebody it has never dealt with.
    pub const NEW_PAYEE: u32 = 1;
    /// More than may leave at once.
    pub const LARGE: u32 = 2;
    /// Lets somebody take money later.
    pub const ALLOWANCE: u32 = 4;
    /// Calls a contract the owner hasn't listed, or one of its functions for the
    /// first time.
    pub const CALLS: u32 = 8;
    /// Changes who controls the account, or its rules.
    pub const CONTROL: u32 = 16;
    /// Changes the program that the account runs.
    pub const CODE: u32 = 32;
    /// Deals with an asset nobody vouches for.
    pub const ASSET: u32 = 64;
    pub const ALL: u32 = 127;
}

/// Longest an allowance may live, in ledgers: about a week.
pub const MAX_ALLOWANCE_LEDGERS: u32 = 7 * 17_280;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub secs: u64,
    pub ledger: u32,
}

/// A moment on both clocks. Ledgers can close within the same second (CAP-88),
/// and seconds come from a single close time, so both must have passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub secs: u64,
    pub ledger: u32,
}

impl Moment {
    /// Has always passed.
    pub const PAST: Moment = Moment { secs: 0, ledger: 0 };

    /// One ledger per ten seconds is half the usual pace, so the ledger count
    /// matters only when the seconds jump.
    pub fn after(now: Clock, secs: u64) -> Self {
        let ledgers = u32::try_from(secs.div_ceil(10)).unwrap_or(u32::MAX);
        Moment {
            secs: now.secs.saturating_add(secs),
            ledger: now.ledger.saturating_add(ledgers),
        }
    }
    pub fn reached(self, now: Clock) -> bool {
        now.secs >= self.secs && now.ledger >= self.ledger
    }
}

/// What may leave at once in a day, and what has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub limit: i128,
    pub spent: i128,
    pub resets: Moment,
}

impl Window {
    pub fn open(limit: i128, now: Clock, day: u64) -> Self {
        Window {
            limit,
            spent: 0,
            resets: Moment::after(now, day),
        }
    }
    pub fn rolled(self, now: Clock, day: u64) -> Self {
        if self.resets.reached(now) {
            Window::open(self.limit, now, day)
        } else {
            self
        }
    }
    /// Never negative, also when the limit was lowered below what is spent.
    pub fn left(self) -> i128 {
        self.limit.saturating_sub(self.spent).max(0)
    }
    /// `None` if `amount` is negative or doesn't fit.
    pub fn charge(self, amount: i128, now: Clock, day: u64) -> Option<Self> {
        let w = self.rolled(now, day);
        (amount >= 0 && amount <= w.left()).then(|| Window {
            spent: w.spent.saturating_add(amount),
            ..w
        })
    }
}

/// How much of a budget is used, in hundredths of a percent, rounded up.
pub fn used(spent: i128, limit: i128) -> u32 {
    if spent <= 0 {
        return 0;
    }
    if limit <= 0 || spent >= limit {
        return FULL;
    }
    match spent.checked_mul(FULL as i128) {
        Some(x) => (x / limit) as u32 + (x % limit != 0) as u32,
        None => FULL,
    }
}

/// `bps` hundredths of a percent of `total`, rounded down. `bps` is at most
/// [`FULL`], and so nothing here can overflow.
pub fn part(total: i128, bps: u32) -> i128 {
    let (whole, rest) = (total / FULL as i128, total % FULL as i128);
    whole * bps as i128 + rest * bps as i128 / FULL as i128
}

/// All of it, in hundredths of a percent.
pub const FULL: u32 = 10_000;

/// What the breaker leaves of a budget today. Its line counts for all tokens
/// together: ten budgets don't make ten thefts. `others` is what is used of the
/// other budgets, added up. Nothing may cross the line at once, and a payment
/// that comes within a tenth of it freezes the account.
pub fn line(limit: i128, percent: u32, others: u32) -> Line {
    let at = |n: u32| {
        part(
            limit,
            (percent.min(100) * n).saturating_sub(others).min(FULL),
        )
    };
    if percent == 0 {
        Line {
            most: limit,
            trips: i128::MAX,
        }
    } else {
        Line {
            most: at(100),
            trips: at(90),
        }
    }
}

/// For one token, today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// No more than this may leave at once.
    pub most: i128,
    /// As soon as this much has left, everything stops.
    pub trips: i128,
}

/// Counts payments, and stops all of them when something looks wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breaker {
    pub payments: u32,
    pub resets: Moment,
    /// Frozen until then.
    pub until: Moment,
}

impl Breaker {
    pub const NEW: Breaker = Breaker {
        payments: 0,
        resets: Moment::PAST,
        until: Moment::PAST,
    };
    pub fn frozen(self, now: Clock) -> bool {
        !self.until.reached(now)
    }
}

/// The part of an account's rules that decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// A first payment has to be announced, however small.
    pub known_only: bool,
    /// Deals with unvouched assets have to be announced.
    pub verified_only: bool,
    /// At most this share of a day's budgets leaves at once, all tokens together,
    /// and near it the account freezes. 0: no such line.
    pub trip_percent: u32,
    /// Freeze after this many payments within a day. 0: never.
    pub trip_count: u32,
    /// Requests with one of these flags need the witness. 0: none.
    pub witness: u32,
    /// Seconds in this account's day.
    pub day: u64,
}

/// Where money goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payee {
    /// The owner's own haven.
    Haven,
    /// Listed by the owner or a mandate, or paid before after an announcement.
    Known,
    New,
}

/// The worst asset a call deals with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    /// None, or only assets that somebody vouches for.
    Fine,
    Unknown,
    /// Pretends to be another one, or was reported.
    Fake,
}

/// What a request wants to do. One authorized call is one act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Money leaves. Burning is paying a stranger.
    Pay { amount: i128, payee: Payee },
    /// Somebody may take money later, for `ledgers` from now.
    Allow { amount: i128, ledgers: u32 },
    /// Another contract does something.
    Call {
        /// The owner has listed it, and it has done exactly this kind of thing
        /// before, with the code it has now.
        listed: bool,
        /// It names somebody this account has never dealt with.
        stranger: bool,
        asset: Asset,
    },
    /// The account's own rules, signers or code.
    Settings {
        /// Only makes things stricter.
        stricter: bool,
        /// Changes the code.
        code: bool,
        /// Every program it brings in has been vouched for.
        attested: bool,
    },
    /// Can't cost anybody money: cancelling, freezing.
    Protect,
    /// Not readable, or never allowed.
    Opaque,
}

/// Whose signatures were checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signed {
    pub owners: u32,
    pub needed: u32,
    /// The flags the witness has signed for, if it has signed.
    pub witness: Option<u32>,
}

/// Why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Reason {
    Signers = 1,
    Frozen = 2,
    Amount = 3,
    NewPayee = 4,
    NoBudget = 5,
    OverBudget = 6,
    Allowance = 7,
    AllowanceTooLong = 8,
    UnknownContract = 9,
    UnknownAsset = 10,
    FakeAsset = 11,
    Settings = 12,
    Unattested = 13,
    Opaque = 14,
    WitnessMissing = 15,
    WitnessBlind = 16,
}

/// How long an announcement of this has to be public.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Payment,
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes(Effects),
    /// Yes, once it has been public for a while.
    Wait(Reason, Notice),
    No(Reason),
}

/// What the adapter has to write down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub flags: u32,
    pub window: Option<Window>,
    pub breaker: Breaker,
    /// The announcement is used up.
    pub uses_notice: bool,
    /// From now on this payee is known, or everybody that this call names, and
    /// what it does.
    pub learns: bool,
    /// The breaker tripped just now. This payment still goes through, and stays
    /// below the line: a refused one would be undone, and the freeze with it.
    pub trips: bool,
}

/// Everything there is to know about one act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub now: Clock,
    pub rules: Rules,
    pub signed: Signed,
    pub act: Act,
    /// The budget of the token that is paid, if it has one.
    pub window: Option<Window>,
    /// What is used of today's other budgets, each in hundredths of a percent,
    /// added up. See [`used`].
    pub others: u32,
    pub breaker: Breaker,
    /// Exactly this has been announced, and its time has come.
    pub announced: bool,
}

/// The window after a payment that may leave at once.
fn charged(i: &Input, amount: i128) -> Option<Window> {
    let w = i.window?.charge(amount, i.now, i.rules.day)?;
    (w.spent <= line(w.limit, i.rules.trip_percent, i.others).most).then_some(w)
}

/// The dangers of an act, whether or not it is allowed.
pub fn dangers(i: &Input) -> u32 {
    match i.act {
        Act::Pay {
            payee: Payee::Haven,
            ..
        }
        | Act::Pay { amount: 0, .. }
        | Act::Allow { amount: 0, .. }
        | Act::Protect => 0,
        Act::Pay { amount, payee } => {
            let new = if payee == Payee::New {
                flag::NEW_PAYEE
            } else {
                0
            };
            let fits = charged(i, amount).is_some();
            new | if fits { 0 } else { flag::LARGE }
        }
        Act::Allow { .. } => flag::ALLOWANCE,
        Act::Call {
            listed,
            stranger,
            asset,
        } => {
            let calls = if listed { 0 } else { flag::CALLS };
            let new = if stranger { flag::NEW_PAYEE } else { 0 };
            calls | new | if asset == Asset::Fine { 0 } else { flag::ASSET }
        }
        Act::Settings { code, .. } => flag::CONTROL | if code { flag::CODE } else { 0 },
        Act::Opaque => flag::ALL,
    }
}

/// May this happen now?
pub fn decide(i: &Input) -> Verdict {
    if i.signed.needed == 0 || i.signed.owners < i.signed.needed {
        return Verdict::No(Reason::Signers);
    }
    let effects = match judge(i) {
        Ok(e) => e,
        Err(v) => return v,
    };
    match witnessed(i) {
        Some(r) => Verdict::No(r),
        None => Verdict::Yes(effects),
    }
}

/// May this be announced? The witness has to have seen it by then: later is too
/// late to warn anybody.
pub fn announce(i: &Input) -> Verdict {
    if i.signed.needed == 0 || i.signed.owners < i.signed.needed {
        return Verdict::No(Reason::Signers);
    }
    let settings = matches!(i.act, Act::Settings { .. });
    if i.breaker.frozen(i.now) && !settings {
        return Verdict::No(Reason::Frozen);
    }
    let asked = Input {
        announced: false,
        ..*i
    };
    let verdict = match judge(&asked) {
        // Announcing what needs no announcement does no harm.
        Ok(_) => Verdict::Wait(
            Reason::Settings,
            if settings {
                Notice::Control
            } else {
                Notice::Payment
            },
        ),
        Err(v) => v,
    };
    match (verdict, witnessed(i)) {
        (Verdict::Wait(..), Some(r)) => Verdict::No(r),
        (v, _) => v,
    }
}

fn witnessed(i: &Input) -> Option<Reason> {
    let found = dangers(i);
    if found & i.rules.witness == 0 {
        return None;
    }
    match i.signed.witness {
        None => Some(Reason::WitnessMissing),
        Some(seen) if found & !seen != 0 => Some(Reason::WitnessBlind),
        Some(_) => None,
    }
}

fn judge(i: &Input) -> Result<Effects, Verdict> {
    use Verdict::{No, Wait};
    let mut e = Effects {
        flags: dangers(i),
        window: None,
        breaker: i.breaker,
        uses_notice: false,
        learns: false,
        trips: false,
    };
    let frozen = i.breaker.frozen(i.now);
    let wait = |r| Err(Wait(r, Notice::Payment));
    match i.act {
        Act::Protect => Ok(e),
        Act::Opaque => Err(No(Reason::Opaque)),
        // A thief can't use the time that a freeze buys, and the owner may
        // need it to throw a stolen key out. Settings have their own wait.
        Act::Settings {
            stricter, attested, ..
        } => {
            if !attested {
                Err(No(Reason::Unattested))
            } else if stricter {
                Ok(e)
            } else if i.announced {
                e.uses_notice = true;
                Ok(e)
            } else {
                Err(Wait(Reason::Settings, Notice::Control))
            }
        }
        Act::Pay { amount, .. } if amount < 0 => Err(No(Reason::Amount)),
        Act::Allow { amount, .. } if amount < 0 => Err(No(Reason::Amount)),
        Act::Pay {
            payee: Payee::Haven,
            ..
        }
        | Act::Allow { amount: 0, .. } => Ok(e),
        _ if frozen => Err(No(Reason::Frozen)),
        Act::Pay { amount: 0, .. } => Ok(e),
        Act::Pay { amount, payee } => {
            if i.announced {
                e.uses_notice = true;
                e.learns = payee == Payee::New;
            } else {
                if payee == Payee::New && i.rules.known_only {
                    return wait(Reason::NewPayee);
                }
                if i.window.is_none() {
                    return wait(Reason::NoBudget);
                }
                let Some(w) = charged(i, amount) else {
                    return wait(Reason::OverBudget);
                };
                e.window = Some(w);
            }
            watch(i, &mut e);
            Ok(e)
        }
        Act::Allow { ledgers, .. } => {
            if ledgers > MAX_ALLOWANCE_LEDGERS {
                Err(No(Reason::AllowanceTooLong))
            } else if i.announced {
                e.uses_notice = true;
                Ok(e)
            } else {
                wait(Reason::Allowance)
            }
        }
        Act::Call {
            listed,
            stranger,
            asset,
        } => {
            if asset == Asset::Fake {
                Err(No(Reason::FakeAsset))
            } else if i.announced {
                e.uses_notice = true;
                e.learns = stranger || !listed;
                Ok(e)
            } else if asset == Asset::Unknown && i.rules.verified_only {
                wait(Reason::UnknownAsset)
            } else if stranger {
                // No budget limits what a contract pays out of its own books,
                // so this holds even where a small first payment doesn't wait.
                wait(Reason::NewPayee)
            } else if listed {
                Ok(e)
            } else {
                wait(Reason::UnknownContract)
            }
        }
    }
}

/// Counts a payment, and freezes the account if it was one too many.
fn watch(i: &Input, e: &mut Effects) {
    let r = &i.rules;
    if r.trip_percent == 0 && r.trip_count == 0 {
        return;
    }
    let b = &mut e.breaker;
    if b.resets.reached(i.now) {
        b.payments = 0;
        b.resets = Moment::after(i.now, r.day);
    }
    b.payments = b.payments.saturating_add(1);
    let much = r.trip_percent > 0
        && e.window
            .is_some_and(|w| w.spent >= line(w.limit, r.trip_percent, i.others).trips);
    if much || (r.trip_count > 0 && b.payments >= r.trip_count) {
        b.until = Moment::after(i.now, r.day);
        // Counts from zero after the freeze, or the next payment would trip
        // it again.
        b.payments = 0;
        e.trips = true;
    }
}

// ---- several people ---------------------------------------------------------

/// Payments that bring the day's total to at most `upto` need this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub upto: i128,
    pub approvals: u32,
    pub hours: u32,
}

/// The step for a payment, judged by all that leaves on that day: cutting a
/// large payment into small ones changes nothing. `steps` must be sorted.
/// `None`: more than any step allows.
pub fn step<I: IntoIterator<Item = Step>>(steps: I, spent: i128, amount: i128) -> Option<Step> {
    let total = spent.checked_add(amount)?;
    steps.into_iter().find(|s| total <= s.upto)
}

/// More money never needs fewer people or less time.
pub fn steps_ok<I: IntoIterator<Item = Step>>(steps: I) -> bool {
    let mut last: Option<Step> = None;
    for s in steps {
        let up = last
            .is_none_or(|l| s.upto > l.upto && s.approvals >= l.approvals && s.hours >= l.hours);
        if !up || s.upto <= 0 || s.approvals == 0 {
            return false;
        }
        last = Some(s);
    }
    last.is_some()
}

/// What each heir gets of `total`, in hundredths of a percent. The last one gets
/// what rounding leaves, so nothing stays behind.
pub fn share(total: i128, bps: u32, given: i128, last: bool) -> i128 {
    if last {
        return total.saturating_sub(given).max(0);
    }
    part(total, bps)
}
