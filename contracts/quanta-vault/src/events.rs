use crate::types::{Bound, What, When};
use soroban_sdk::{contractevent, Address, BytesN, Vec};

#[contractevent(topics = ["qs4v", "proposed"], data_format = "vec")]
pub struct Proposed {
    #[topic]
    pub id: u64,
    pub by: Address,
    pub what: What,
    pub note: BytesN<32>,
}

#[contractevent(topics = ["qs4v", "approved"], data_format = "single-value")]
pub struct Approved {
    #[topic]
    pub id: u64,
    pub by: Address,
}

#[contractevent(topics = ["qs4v", "read"], data_format = "vec")]
pub struct Read {
    #[topic]
    pub id: u64,
    pub by: Address,
    pub flags: u32,
}

#[contractevent(topics = ["qs4v", "rejected"], data_format = "single-value")]
pub struct Rejected {
    #[topic]
    pub id: u64,
    pub by: Address,
}

/// What it did to the vault's balances.
#[contractevent(topics = ["qs4v", "done"], data_format = "single-value")]
pub struct Done {
    #[topic]
    pub id: u64,
    pub changes: Vec<Bound>,
}

/// `by` is the vault itself when the breaker did it.
#[contractevent(topics = ["qs4v", "frozen"], data_format = "vec")]
pub struct Frozen {
    pub by: Address,
    pub until: When,
}

#[contractevent(topics = ["qs4v", "thawed"], data_format = "vec")]
pub struct Thawed {}

#[contractevent(topics = ["qs4v", "policy"], data_format = "single-value")]
pub struct PolicySet {
    pub hash: BytesN<32>,
}

#[contractevent(topics = ["qs4v", "swept"], data_format = "vec")]
pub struct Swept {
    pub by: Address,
    pub taken: Vec<Bound>,
}

#[contractevent(topics = ["qs4v", "alive"], data_format = "single-value")]
pub struct Alive {
    pub by: Address,
}

#[contractevent(topics = ["qs4v", "estate"], data_format = "vec")]
pub struct EstateOpened {
    pub by: Address,
    pub ready: When,
}

#[contractevent(topics = ["qs4v", "estate_yes"], data_format = "single-value")]
pub struct EstateConfirmed {
    pub by: Address,
}

#[contractevent(topics = ["qs4v", "estate_end"], data_format = "single-value")]
pub struct EstateEnded {
    pub by: Address,
}

#[contractevent(topics = ["qs4v", "inherited"], data_format = "vec")]
pub struct Inherited {
    #[topic]
    pub heir: Address,
    pub token: Address,
    pub amount: i128,
    /// `false`: it waits here until the heir can hold this token.
    pub delivered: bool,
}
