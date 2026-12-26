use crate::types::{Call, When};
use soroban_sdk::{contractevent, Address, BytesN, Vec};

#[contractevent(topics = ["qs4", "guarded"], data_format = "vec")]
pub struct Guarded {
    #[topic]
    pub account: Address,
    pub rule: u32,
    pub agent: bool,
}

#[contractevent(topics = ["qs4", "unguarded"], data_format = "single-value")]
pub struct Unguarded {
    #[topic]
    pub account: Address,
    pub rule: u32,
}

#[contractevent(topics = ["qs4", "announced"], data_format = "vec")]
pub struct Announced {
    #[topic]
    pub account: Address,
    pub id: u64,
    pub call: Call,
    pub flags: u32,
    pub ready: When,
    pub backed: bool,
}

#[contractevent(topics = ["qs4", "backed"], data_format = "vec")]
pub struct Backed {
    #[topic]
    pub account: Address,
    pub id: u64,
    pub by: Address,
}

#[contractevent(topics = ["qs4", "cancelled"], data_format = "vec")]
pub struct Cancelled {
    #[topic]
    pub account: Address,
    pub ids: Vec<u64>,
    pub by: Address,
}

#[contractevent(topics = ["qs4", "carried_out"], data_format = "single-value")]
pub struct CarriedOut {
    #[topic]
    pub account: Address,
    pub id: u64,
}

#[contractevent(topics = ["qs4", "spent"], data_format = "vec")]
pub struct SpentEvent {
    #[topic]
    pub account: Address,
    pub token: Address,
    pub amount: i128,
    pub left: i128,
    pub rule: u32,
}

/// `by` is the account itself when the breaker did it.
#[contractevent(topics = ["qs4", "frozen"], data_format = "vec")]
pub struct Frozen {
    #[topic]
    pub account: Address,
    pub by: Address,
    pub breaker: bool,
    pub until: When,
}

#[contractevent(topics = ["qs4", "thawed"], data_format = "single-value")]
pub struct Thawed {
    #[topic]
    pub account: Address,
    pub by: Address,
}

#[contractevent(topics = ["qs4", "perimeter"], data_format = "single-value")]
pub struct PerimeterSet {
    #[topic]
    pub account: Address,
    pub hash: BytesN<32>,
}

#[contractevent(topics = ["qs4", "revoked"], data_format = "single-value")]
pub struct MandateRevoked {
    #[topic]
    pub account: Address,
    pub rule: u32,
}

#[contractevent(topics = ["qs4", "wire"], data_format = "single-value")]
pub struct WireTripped {
    #[topic]
    pub account: Address,
    pub rule: u32,
}
