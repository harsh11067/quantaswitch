use policy_kernel::{Clock, Moment};
use soroban_sdk::{contracterror, contracttype, Address, BytesN, Env, Symbol, Val, Vec};

pub const MAX_MEMBERS: u32 = 16;
pub const MAX_TIERS: u32 = 8;
pub const MAX_STEPS: u32 = 4;
pub const MAX_PAYEES: u32 = 24;
pub const MAX_LISTED: u32 = 12;
pub const MAX_HEIRS: u32 = 8;
pub const MAX_STAGES: u32 = 6;
pub const MAX_CALLS: u32 = 8;
pub const MAX_BOUNDS: u32 = 8;
/// Days an intent stays open.
pub const OPEN_DAYS: u64 = 14;
/// Days between two freezes by the same person.
pub const STOP_GAP_DAYS: u64 = 3;

/// 1 to 16 are the kernel's reasons.
#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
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

    InvalidPolicy = 20,
    /// Not a member, or not with this role.
    WrongRole = 21,
    /// Who starts a payment can't approve it.
    OwnIntent = 22,
    Twice = 23,
    NoSuchIntent = 24,
    TooEarly = 25,
    Expired = 26,
    /// The new policy leaves this member out, so they have no say about it.
    NoSay = 27,
    TooSoon = 28,
    InvalidPlan = 29,
    /// A balance didn't end up where the plan said it must.
    Broken = 30,
    NoHaven = 31,
    NotFrozen = 32,

    NoEstate = 40,
    StillAlive = 41,
    NotAnHeir = 42,
    NothingDue = 43,
}

/// What a member may do. Add them up.
pub mod role {
    /// Starts payments and calls.
    pub const INITIATOR: u32 = 1;
    /// Approves them.
    pub const APPROVER: u32 = 2;
    /// Approves what is beyond every step, and the policy itself.
    pub const ADMIN: u32 = 4;
    /// Reads every dangerous intent with other software, and says what it saw.
    /// Can do nothing else.
    pub const VERIFIER: u32 = 8;
    /// Freezes, rejects, and brings everything to the haven.
    pub const FREEZER: u32 = 16;
    pub const ALL: u32 = 31;
    /// An action of these shows that the owners are alive.
    pub const OWNERS: u32 = INITIATOR | APPROVER | ADMIN;
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub who: Address,
    pub roles: u32,
}

/// Payments that bring the day's total to at most `upto` need this.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub upto: i128,
    pub approvals: u32,
    pub hours: u32,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
    pub token: Address,
    pub levels: Vec<Level>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heir {
    pub who: Address,
    /// In hundredths of a percent.
    pub bps: u32,
}

/// So much of everything, in total, this many days after the estate is open.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub after_days: u32,
    pub bps: u32,
}

/// Using an everyday account shows that its owner is alive.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pulse {
    /// A `quanta-guard`.
    pub guard: Address,
    pub account: Address,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Will {
    pub heirs: Vec<Heir>,
    /// The owners have to be silent for so long.
    pub silent_days: u32,
    /// Then they are called for so long, in public.
    pub contest_days: u32,
    /// So many heirs and freezers have to agree that it is time.
    pub confirms: u32,
    pub stages: Vec<Stage>,
    /// Hash of a letter, encrypted for the heirs. It isn't stored here.
    pub letter: BytesN<32>,
    /// At most one.
    pub pulse: Vec<Pulse>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    pub members: Vec<Member>,
    pub tiers: Vec<Tier>,
    /// Payees that count as known from the start.
    pub payees: Vec<Address>,
    /// Contracts that may be called like paying somebody known, as soon as the
    /// admins have allowed the same function once.
    pub callable: Vec<Address>,
    /// Can be reached in a freeze, by one freezer.
    pub haven: Option<Address>,
    /// The first payment to anybody waits at least so long.
    pub first_hours: u32,
    /// Nobody approves what they started.
    pub separate: bool,
    pub admin_approvals: u32,
    pub admin_hours: u32,
    /// The dangers for which a verifier has to have read the intent. See
    /// `policy_kernel::flag`.
    pub verify: u32,
    pub trip_percent: u32,
    pub trip_count: u32,
    pub passport: Option<Address>,
    pub verified_only: bool,
    /// At most one.
    pub will: Vec<Will>,
    /// 86,400 for a real vault. Fixed forever.
    pub day_secs: u64,
}

/// An authorization that a call may use, for exactly these arguments.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub contract: Address,
    pub func: Symbol,
    pub args: Vec<Val>,
    pub grants: Vec<Grant>,
}

/// The balance of `asset` must change by at least `min_change`. Negative: at
/// most that much may leave.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub asset: Address,
    pub min_change: i128,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    pub token: Address,
    pub to: Address,
    pub amount: i128,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub calls: Vec<Grant>,
    pub bounds: Vec<Bound>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum What {
    Pay(Payment),
    Run(Plan),
    Policy(Policy),
    /// Ends a freeze early.
    Thaw,
}

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Status {
    Open = 0,
    Done = 1,
    Rejected = 2,
}

/// What a verifier says it has seen.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub by: Address,
    pub flags: u32,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    pub by: Address,
    pub what: What,
    /// Hash of the invoice, the minutes, whatever explains it.
    pub note: BytesN<32>,
    pub at: When,
    pub approvals: Vec<Address>,
    pub readings: Vec<Reading>,
    pub status: Status,
    pub closed: u64,
}

/// What an intent needs, by today's policy and today's spending.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Needs {
    pub approvals: u32,
    pub have: u32,
    /// Admins have to approve, not approvers.
    pub admins: bool,
    pub ready: When,
    pub flags: u32,
    /// 0 if it could run now, or a [`VaultError`].
    pub reason: u32,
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

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Estate {
    pub number: u32,
    pub opened: u64,
    /// The owners can end it until then, and after that too, for what is left.
    pub ready: When,
    pub confirmed: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// One per tier, in the same order.
    pub spent: Vec<Spent>,
    pub payments: u32,
    pub resets: When,
    pub frozen_until: When,
    pub seen: u64,
    pub next_id: u64,
    pub stops: Vec<Stop>,
    pub estates: u32,
    /// At most one.
    pub estate: Vec<Estate>,
}

/// Shares that couldn't be delivered, because the heir can't hold the token yet.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    pub who: Address,
    pub amount: i128,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Released {
    pub total: i128,
    pub owed: Vec<Owed>,
}

#[contracttype]
pub enum Key {
    Policy,
    State,
    Intent(u64),
    Paid(Address),
    /// Somebody or something that a plan has named, by the hash of its XDR. That
    /// doesn't make them a payee.
    Named(BytesN<32>),
    /// A function that a plan has used, and the code that did it.
    Used(BytesN<32>),
    Released(u32, Address),
}

pub fn clock(env: &Env) -> Clock {
    Clock {
        secs: env.ledger().timestamp(),
        ledger: env.ledger().sequence(),
    }
}
