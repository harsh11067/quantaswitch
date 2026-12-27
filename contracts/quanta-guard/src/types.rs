use policy_kernel::{Clock, Moment};
use soroban_sdk::{contracterror, contracttype, Address, Bytes, BytesN, Env, Symbol, Val, Vec};

pub const MAX_BUDGETS: u32 = 8;
pub const MAX_KNOWN: u32 = 24;
pub const MAX_LISTED: u32 = 12;
pub const MAX_GUARDIANS: u32 = 7;
pub const MAX_NOTICES: u32 = 12;
/// Stands in [`crate::QuantaGuard::open_rules`] for rules it couldn't look at.
pub const UNSEEN: u32 = u32::MAX;
/// Days a matured announcement can be used.
pub const OPEN_DAYS: u64 = 7;
/// Days between two stops by the same person, so nobody can lock an account
/// forever.
pub const STOP_GAP_DAYS: u64 = 3;

/// 1 to 16 are the kernel's reasons.
#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GuardError {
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

    NotInstalled = 20,
    InvalidSetup = 21,
    /// A new rule without this guard would be a door around it.
    OpenRule = 22,
    NotAGuardian = 23,
    NoSuchNotice = 24,
    NoticesFull = 25,
    /// A guardian stands behind it, so only a guardian can cancel it.
    Backed = 26,
    TooSoon = 27,

    MandateOver = 30,
    MandatePayee = 31,
    MandateCall = 32,
    MandateEnded = 33,
    WrongSecret = 34,
}

/// Up to `per_day` of `token` may leave at once. The rest has to be announced.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    pub token: Address,
    pub per_day: i128,
}

/// A signer that has to have read dangerous requests by itself.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    /// A `witness-verifier` contract.
    pub verifier: Address,
    pub key: BytesN<32>,
    /// For which dangers: see `policy_kernel::flag`.
    pub flags: u32,
}

/// Only programs that `min` of these auditors vouch for can be installed.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modules {
    pub registry: Address,
    pub auditors: Vec<Address>,
    pub min: u32,
}

/// The rules of one account. They hold for all its context rules together:
/// ten keys don't make ten budgets.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Perimeter {
    pub budgets: Vec<Cap>,
    /// Always reachable, also in a freeze and without limit.
    pub haven: Option<Address>,
    /// Payees that count as known from the start.
    pub known: Vec<Address>,
    /// Contracts whose functions may be called again without an announcement,
    /// once they have been called after one.
    pub callable: Vec<Address>,
    /// The first payment to anybody has to be announced.
    pub known_only: bool,
    /// An `asset-passport` contract. Deals with fakes are refused.
    pub passport: Option<Address>,
    /// Deals with assets nobody vouches for have to be announced.
    pub verified_only: bool,
    /// At most this share of the budgets leaves in a day, all tokens together.
    /// Near it the account freezes. 0: no such line.
    pub trip_percent: u32,
    /// Freezes after this many payments in a day. 0: never.
    pub trip_count: u32,
    /// At most one.
    pub witness: Vec<Witness>,
    /// At most one.
    pub modules: Vec<Modules>,
    /// Can stop, cancel and back. Can never spend.
    pub guardians: Vec<Address>,
    /// How long payments and calls have to be public before they happen.
    pub pay_days: u32,
    /// The same for changes of the account itself.
    pub control_days: u32,
    /// 86,400 for a real account. Fixed forever.
    pub day_secs: u64,
}

/// One function of one contract.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub contract: Address,
    pub func: Symbol,
}

/// What an agent gets instead of a key: a purpose.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mandate {
    pub token: Address,
    pub per_call: i128,
    pub per_day: i128,
    pub payees: Vec<Address>,
    pub functions: Vec<Function>,
    /// In seconds since 1970.
    pub until: u64,
    /// Hash of the text that says what it is for.
    pub purpose: BytesN<32>,
    /// `sha256("QSTW" ‖ xdr(account) ‖ secret)`. Whoever knows the secret can
    /// stop the account when a key that nobody should use has been used. Every mandate has a tag, so a trap
    /// looks like any other.
    pub tag: BytesN<32>,
}

/// What an account passes when it puts the guard on one of its rules.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    /// Signers needed on this rule. The witness doesn't count.
    pub threshold: u32,
    /// The account's first rule brings the perimeter, the others bring nothing.
    pub perimeter: Vec<Perimeter>,
    /// At most one. Makes this an agent's rule.
    pub mandate: Vec<Mandate>,
}

/// A call as it is authorized.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub contract: Address,
    pub func: Symbol,
    pub args: Vec<Val>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct When {
    pub secs: u64,
    pub ledger: u32,
}

impl From<Moment> for When {
    fn from(m: Moment) -> Self {
        When {
            secs: m.secs,
            ledger: m.ledger,
        }
    }
}
impl From<&When> for Moment {
    fn from(w: &When) -> Self {
        Moment {
            secs: w.secs,
            ledger: w.ledger,
        }
    }
}

/// Something that will be possible soon, said in public.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: u64,
    /// `sha256(xdr(Call))`
    pub call: BytesN<32>,
    pub ready: When,
    pub expires: When,
    /// A guardian stands behind it.
    pub backed: bool,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spent {
    pub amount: i128,
    pub resets: When,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub by: Address,
    pub at: u64,
}

/// What changes with use.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// One per budget, in the same order.
    pub spent: Vec<Spent>,
    pub payments: u32,
    pub resets: When,
    pub frozen_until: When,
    /// When an owner's key was last used. Heirs wait for it to fall silent.
    pub seen: u64,
    pub next_id: u64,
    /// How many of the account's rules carry the guard.
    pub rules: u32,
    pub notices: Vec<Notice>,
    pub stops: Vec<Stop>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MandateUse {
    pub spent: Spent,
    pub payments: u32,
    pub total: i128,
    pub last: u64,
    /// The code of the contract behind each function when the owner allowed it.
    pub code: Vec<BytesN<32>>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub threshold: u32,
    pub mandate: Vec<Mandate>,
    /// One if there is a mandate.
    pub used: Vec<MandateUse>,
}

/// An answer before anybody signs.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Could happen now.
    pub now: bool,
    /// Could happen after an announcement of this many seconds.
    pub wait_secs: Option<u64>,
    /// 0, or a [`GuardError`].
    pub reason: u32,
    pub flags: u32,
}

#[contracttype]
pub enum Key {
    Perimeter(Address),
    State(Address),
    Rule(Address, u32),
    /// By the hash of the payee, as it stands in the transfer.
    Paid(Address, BytesN<32>),
    /// Somebody or something that an announced call has named, by the hash of
    /// its XDR. That doesn't make them a payee.
    Named(Address, BytesN<32>),
    /// A function that was called after an announcement, by `call_names::
    /// function`. Holds the code that the contract had then.
    Used(Address, BytesN<32>),
}

pub fn clock(env: &Env) -> Clock {
    Clock {
        secs: env.ledger().timestamp(),
        ledger: env.ledger().sequence(),
    }
}

pub fn key_bytes(k: &BytesN<32>) -> Bytes {
    k.clone().into()
}
