#![no_std]
//! `asset-passport`: is this really the asset it says it is?
//!
//! Anybody can issue an asset called USDC on Stellar, and hundreds have. A
//! ticker proves nothing, so this contract keeps what several attesters say
//! about the asset itself: its address, which the contract derives on its own
//! from code and issuer. Nobody can attest one asset and mean another.
//!
//! Once an asset is verified, its ticker is protected. Every other classic asset
//! whose ticker looks the same counts as a [`Class::Lookalike`] from then on,
//! without anybody having to find and report it first.

use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype, Address,
    Bytes, BytesN, Env, Executable, String, Vec,
};

const DAY: u32 = 17_280;
pub const MAX_ATTESTERS: u32 = 12;
/// A vote that nobody renews counts for half a year.
pub const VOTE_SECS: u64 = 180 * 86_400;
const MAX_CODE: usize = 12;

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PassportError {
    NotAnAttester = 1,
    /// Not the XDR of a classic asset.
    BadAsset = 2,
    InvalidSetup = 3,
    NoProposal = 4,
    TooEarly = 5,
    TooFewVotes = 6,
    AlreadyVoted = 7,
}

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Class {
    /// Not known to be an asset at all: an account, a pool, a contract.
    Other = 0,
    /// Enough attesters vouch for it, and none objects.
    Verified = 1,
    /// An asset that nobody vouches for, or that is disputed.
    Unknown = 2,
    /// Its ticker looks like that of a verified asset, and it isn't that one.
    Lookalike = 3,
    /// Enough attesters warn of it.
    Flagged = 4,
}

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Opinion {
    Vouch = 0,
    Warn = 1,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vote {
    pub by: Address,
    pub opinion: Opinion,
    /// Whose asset it is, according to this attester: `circle.com`. Vouching for
    /// two different ones is a doubt and not an agreement.
    pub domain: String,
    /// SHA-256 of what the attester looked at: the issuer's `stellar.toml`, for
    /// example.
    pub evidence: BytesN<32>,
    pub at: u64,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Empty for a contract token.
    pub code: String,
    /// Enough attesters have agreed on it at some time. Doubts and expired votes
    /// make such an asset unknown. Any other one is judged by its ticker as long
    /// as the attesters are undecided, or one of them could cover for a fake.
    pub verified_once: bool,
    pub votes: Vec<Vote>,
}

/// A new set of attesters, agreed on by the old one, after a public wait.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub attesters: Vec<Address>,
    pub min: u32,
    pub yes: Vec<Address>,
    pub ready: u64,
}

#[contracttype]
enum Key {
    Attesters,
    Min,
    Notice,
    Proposal,
    Record(Address),
    /// Folded ticker of a verified asset. See [`fold`].
    Ticker(BytesN<12>),
}

#[contractevent(topics = ["qs4", "vouched"], data_format = "vec")]
pub struct Voted {
    #[topic]
    pub asset: Address,
    pub by: Address,
    pub opinion: Opinion,
    pub evidence: BytesN<32>,
}

#[contractevent(topics = ["qs4", "vote_gone"], data_format = "single-value")]
pub struct Withdrawn {
    #[topic]
    pub asset: Address,
    pub by: Address,
}

/// An objection by anybody. It changes nothing by itself: it is for attesters.
#[contractevent(topics = ["qs4", "objection"], data_format = "vec")]
pub struct Objection {
    #[topic]
    pub asset: Address,
    pub by: Address,
    pub evidence: BytesN<32>,
}

#[contractevent(topics = ["qs4", "attesters"], data_format = "vec")]
pub struct AttestersChanged {
    pub attesters: Vec<Address>,
    pub min: u32,
}

#[contractclient(name = "SymbolClient")]
#[allow(dead_code)]
trait HasSymbol {
    fn symbol(env: Env) -> String;
}

#[contract]
pub struct AssetPassport;

#[contractimpl]
impl AssetPassport {
    pub fn __constructor(
        env: Env,
        attesters: Vec<Address>,
        min: u32,
        notice_secs: u64,
    ) -> Result<(), PassportError> {
        check_setup(&attesters, min)?;
        let s = env.storage().instance();
        s.set(&Key::Attesters, &attesters);
        s.set(&Key::Min, &min);
        s.set(&Key::Notice, &notice_secs);
        // XLM needs no attester, but others may call themselves that.
        protect(&env, b"XLM");
        protect(&env, b"NATIVE");
        Ok(())
    }

    /// An attester's word on a classic asset. `asset` is its XDR. The address
    /// comes from there, so a vote can't be about something else.
    pub fn attest(
        env: Env,
        by: Address,
        asset: Bytes,
        domain: String,
        opinion: Opinion,
        evidence: BytesN<32>,
    ) -> Result<Address, PassportError> {
        let code = code_of(&asset).ok_or(PassportError::BadAsset)?;
        let token = env
            .deployer()
            .with_stellar_asset(asset.clone())
            .deployed_address();
        vote(&env, by, &token, Some(&code), domain, opinion, evidence)?;
        Ok(token)
    }

    /// The same for a token that is a contract of its own.
    pub fn attest_contract(
        env: Env,
        by: Address,
        token: Address,
        domain: String,
        opinion: Opinion,
        evidence: BytesN<32>,
    ) -> Result<(), PassportError> {
        vote(&env, by, &token, None, domain, opinion, evidence)
    }

    /// Takes a vote back.
    pub fn withdraw(env: Env, by: Address, token: Address) -> Result<(), PassportError> {
        by.require_auth();
        let key = Key::Record(token.clone());
        let mut r: Record = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(PassportError::NotAnAttester)?;
        let at = r
            .votes
            .iter()
            .position(|v| v.by == by)
            .ok_or(PassportError::NotAnAttester)?;
        r.votes.remove(at as u32);
        env.storage().persistent().set(&key, &r);
        Withdrawn { asset: token, by }.publish(&env);
        Ok(())
    }

    /// Anybody can object, with evidence. Attesters decide what it is worth.
    pub fn object(env: Env, by: Address, token: Address, evidence: BytesN<32>) {
        by.require_auth();
        Objection {
            asset: token,
            by,
            evidence,
        }
        .publish(&env);
    }

    /// What is known about `token`. One attester's doubt is enough to suspend a
    /// verified asset, so it never has to win a vote first.
    pub fn look(env: Env, token: Address) -> Class {
        if token == native(&env) {
            return Class::Verified;
        }
        let record = record(&env, &token);
        if let Some(r) = &record {
            match judge(&env, r) {
                // Undecided, so its ticker counts: one attester alone can't
                // cover for a fake.
                Class::Unknown if !r.verified_once => {}
                clear => return clear,
            }
        }
        let undecided = if classic(&token) || record.is_some() {
            Class::Unknown
        } else {
            Class::Other
        };
        if token.executable().is_none_or(|e| e == Executable::Account) {
            // Asking an account for its ticker would stop the caller, too.
            return undecided;
        }
        let Ok(Ok(s)) = SymbolClient::new(&env, &token).try_symbol() else {
            // A pool, a wallet, a market. Or a classic asset that is being
            // called right now.
            return undecided;
        };
        let mut raw = [0u8; MAX_CODE];
        let n = s.len() as usize;
        if n > MAX_CODE {
            return Class::Unknown;
        }
        s.copy_into_slice(&mut raw[..n]);
        let key = Key::Ticker(BytesN::from_array(&env, &fold(&raw[..n])));
        // No classic asset can have a ticker outside ASCII, and a Cyrillic С
        // looks like any other C.
        if !raw.is_ascii() || env.storage().persistent().has(&key) {
            Class::Lookalike
        } else {
            undecided
        }
    }

    pub fn record(env: Env, token: Address) -> Option<Record> {
        record(&env, &token)
    }

    pub fn attesters(env: Env) -> (Vec<Address>, u32) {
        (attesters(&env), min(&env))
    }

    pub fn proposal(env: Env) -> Option<Proposal> {
        env.storage().instance().get(&Key::Proposal)
    }

    /// Starts a change of the attesters. Replaces a proposal that is waiting,
    /// and with it all its votes.
    pub fn propose(
        env: Env,
        by: Address,
        attesters: Vec<Address>,
        min: u32,
    ) -> Result<(), PassportError> {
        must_attest(&env, &by)?;
        check_setup(&attesters, min)?;
        let notice: u64 = env.storage().instance().get(&Key::Notice).unwrap_or(0);
        let p = Proposal {
            attesters,
            min,
            yes: Vec::from_array(&env, [by]),
            ready: env.ledger().timestamp().saturating_add(notice),
        };
        env.storage().instance().set(&Key::Proposal, &p);
        Ok(())
    }

    /// Agrees to exactly these attesters.
    pub fn agree(
        env: Env,
        by: Address,
        attesters: Vec<Address>,
        min: u32,
    ) -> Result<(), PassportError> {
        must_attest(&env, &by)?;
        let mut p = Self::proposal(env.clone()).ok_or(PassportError::NoProposal)?;
        if p.attesters != attesters || p.min != min {
            return Err(PassportError::NoProposal);
        }
        if p.yes.contains(&by) {
            return Err(PassportError::AlreadyVoted);
        }
        p.yes.push_back(by);
        env.storage().instance().set(&Key::Proposal, &p);
        Ok(())
    }

    /// Anybody can put an agreed change into effect once its wait is over.
    pub fn apply(env: Env) -> Result<(), PassportError> {
        let p = Self::proposal(env.clone()).ok_or(PassportError::NoProposal)?;
        if env.ledger().timestamp() < p.ready {
            return Err(PassportError::TooEarly);
        }
        let now = attesters(&env);
        let yes = p.yes.iter().filter(|a| now.contains(a)).count() as u32;
        if yes < min(&env) {
            return Err(PassportError::TooFewVotes);
        }
        let s = env.storage().instance();
        s.set(&Key::Attesters, &p.attesters);
        s.set(&Key::Min, &p.min);
        s.remove(&Key::Proposal);
        AttestersChanged {
            attesters: p.attesters,
            min: p.min,
        }
        .publish(&env);
        Ok(())
    }
}

fn check_setup(attesters: &Vec<Address>, min: u32) -> Result<(), PassportError> {
    let n = attesters.len();
    let twice = attesters
        .iter()
        .enumerate()
        .any(|(i, a)| attesters.iter().take(i).any(|b| a == b));
    if n == 0 || n > MAX_ATTESTERS || min == 0 || min > n || twice {
        return Err(PassportError::InvalidSetup);
    }
    Ok(())
}

fn attesters(env: &Env) -> Vec<Address> {
    let s = env.storage().instance();
    s.extend_ttl(30 * DAY, 120 * DAY);
    s.get(&Key::Attesters).unwrap_or(Vec::new(env))
}

/// Fails closed: without a number, no number of votes is enough.
fn min(env: &Env) -> u32 {
    env.storage().instance().get(&Key::Min).unwrap_or(u32::MAX)
}

fn must_attest(env: &Env, by: &Address) -> Result<(), PassportError> {
    by.require_auth();
    if attesters(env).contains(by) {
        Ok(())
    } else {
        Err(PassportError::NotAnAttester)
    }
}

fn record(env: &Env, token: &Address) -> Option<Record> {
    env.storage().persistent().get(&Key::Record(token.clone()))
}

fn native(env: &Env) -> Address {
    env.deployer()
        .with_stellar_asset(Bytes::from_array(env, &[0; 4]))
        .deployed_address()
}

/// Votes of today's attesters that haven't run out: for and against.
/// Only the network's own asset contract is known to tell the truth about its
/// ticker.
fn classic(token: &Address) -> bool {
    token.executable() == Some(Executable::StellarAsset)
}

/// What the attesters say, without a look at the ticker.
fn judge(env: &Env, r: &Record) -> Class {
    let now = env.ledger().timestamp();
    let who = attesters(env);
    let min = min(env);
    let (mut yes, mut no) = (0, 0);
    let mut domain: Option<String> = None;
    let mut agree = true;
    for v in r.votes.iter() {
        if !who.contains(&v.by) || now >= v.at.saturating_add(VOTE_SECS) {
            continue;
        }
        match v.opinion {
            Opinion::Vouch => {
                yes += 1;
                agree &= domain.get_or_insert(v.domain.clone()) == &v.domain;
            }
            Opinion::Warn => no += 1,
        }
    }
    if no >= min {
        Class::Flagged
    } else if no == 0 && agree && yes >= min {
        Class::Verified
    } else {
        Class::Unknown
    }
}

fn vote(
    env: &Env,
    by: Address,
    token: &Address,
    code: Option<&[u8]>,
    domain: String,
    opinion: Opinion,
    evidence: BytesN<32>,
) -> Result<(), PassportError> {
    must_attest(env, &by)?;
    let mut r = record(env, token).unwrap_or(Record {
        code: String::from_bytes(env, code.unwrap_or(&[])),
        verified_once: false,
        votes: Vec::new(env),
    });
    // Votes of former attesters go, so the list can't grow forever.
    let who = attesters(env);
    let mut votes = Vec::new(env);
    for v in r.votes.iter() {
        if v.by != by && who.contains(&v.by) {
            votes.push_back(v);
        }
    }
    votes.push_back(Vote {
        by: by.clone(),
        opinion,
        domain,
        evidence: evidence.clone(),
        at: env.ledger().timestamp(),
    });
    r.votes = votes;
    if judge(env, &r) == Class::Verified {
        r.verified_once = true;
        if let Some(code) = code {
            protect(env, code);
        }
    }
    let key = Key::Record(token.clone());
    env.storage().persistent().set(&key, &r);
    env.storage()
        .persistent()
        .extend_ttl(&key, 90 * DAY, 180 * DAY);
    Voted {
        asset: token.clone(),
        by,
        opinion,
        evidence,
    }
    .publish(env);
    Ok(())
}

fn protect(env: &Env, code: &[u8]) {
    let key = Key::Ticker(BytesN::from_array(env, &fold(code)));
    env.storage().persistent().set(&key, &());
    env.storage()
        .persistent()
        .extend_ttl(&key, 90 * DAY, 180 * DAY);
}

/// Code of a classic asset from its XDR, or `None` if that isn't one.
fn code_of(asset: &Bytes) -> Option<CodeBuf> {
    let size = match (asset.len(), asset.get(3)?) {
        (44, 1) => 4,
        (52, 2) => 12,
        _ => return None,
    };
    if asset.slice(..3) != Bytes::from_array(asset.env(), &[0; 3]) {
        return None;
    }
    let mut raw = [0u8; MAX_CODE];
    asset
        .slice(4..4 + size as u32)
        .copy_into_slice(&mut raw[..size]);
    let len = raw.iter().position(|c| *c == 0).unwrap_or(MAX_CODE);
    Some(CodeBuf { raw, len })
}

struct CodeBuf {
    raw: [u8; MAX_CODE],
    len: usize,
}
impl core::ops::Deref for CodeBuf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.raw[..self.len]
    }
}

/// Tickers that a hurried eye takes for the same get the same key: case, and
/// digits that look like letters.
pub fn fold(code: &[u8]) -> [u8; MAX_CODE] {
    let mut out = [0u8; MAX_CODE];
    for (o, c) in out.iter_mut().zip(code) {
        *o = match c.to_ascii_uppercase() {
            b'0' => b'O',
            b'1' | b'L' => b'I',
            b'2' => b'Z',
            b'3' => b'E',
            b'4' => b'A',
            b'5' => b'S',
            b'6' => b'G',
            b'7' => b'T',
            b'8' => b'B',
            c => c,
        };
    }
    out
}
