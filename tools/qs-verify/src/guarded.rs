//! OpenZeppelin accounts behind the guard. Written from `docs/v4/GUARD.md` and
//! `docs/v4/KERNEL.md`, not from the contract: the two have to find the same
//! dangers on their own. If this one overlooks something, the account refuses
//! the signature.

use crate::{
    chain::{at, Chain, Moment, Token},
    meaning::{addresses, args, show, Report},
    text::{amount, hex, lookalike, sha256},
    theirs,
    value::{Address, Call, Entry, Val},
};
use std::collections::BTreeMap;

type R<T> = Result<T, String>;

pub mod danger {
    pub const NEW_PAYEE: u32 = 1;
    pub const LARGE: u32 = 2;
    pub const ALLOWANCE: u32 = 4;
    pub const CALLS: u32 = 8;
    pub const CONTROL: u32 = 16;
    pub const CODE: u32 = 32;
    pub const ASSET: u32 = 64;
    pub const ALL: u32 = 127;
}

pub const DANGERS: [(u32, &str, &str); 7] = [
    (
        danger::NEW_PAYEE,
        "NEW DESTINATION",
        "this account has never paid this address",
    ),
    (
        danger::LARGE,
        "OVER THE BUDGET",
        "more than may leave at once today",
    ),
    (
        danger::ALLOWANCE,
        "ALLOWANCE",
        "someone else may take money later, without asking again",
    ),
    (
        danger::CALLS,
        "OTHER CONTRACTS",
        "a program that the owner hasn't listed acts in this account's name",
    ),
    (
        danger::CONTROL,
        "CONTROL",
        "this changes who controls the account, or how",
    ),
    (
        danger::CODE,
        "PROGRAM",
        "this changes the program that the account runs",
    ),
    (
        danger::ASSET,
        "ASSET",
        "nobody vouches for an asset in here, or it is a fake",
    ),
];

/// Functions that move money. A contract that is listed gets no credit for a
/// call of one of these that has another form than it should.
const MONEY: [&str; 7] = [
    "transfer",
    "transfer_from",
    "burn",
    "burn_from",
    "approve",
    "increase_allowance",
    "set_admin",
];
const DEPTH: u32 = 3;
const LOOKED_UP: usize = 8;
const VOTE_SECS: u64 = 180 * 86_400;

#[derive(Clone, Debug)]
pub struct Notice {
    pub id: u64,
    pub call: Vec<u8>,
    pub ready: Moment,
    pub backed: bool,
}

/// One rule of an account, and the guard's settings for all of it.
#[derive(Clone, Debug)]
pub struct Firewall {
    pub guard: Address,
    /// The settings as the chain has them.
    pub perimeter: Val,
    pub haven: Option<Address>,
    pub known: Vec<Address>,
    pub callable: Vec<Address>,
    pub guardians: Vec<Address>,
    pub passport: Option<Address>,
    /// The contract that checks the witness, the witness's key, and the dangers
    /// it is asked about.
    pub witness: Option<(Address, Vec<u8>, u32)>,
    /// What may leave at once in a day, what has left, and until when that counts.
    pub budgets: Vec<(Address, i128, i128, Moment)>,
    pub frozen_until: Moment,
    pub notices: Vec<Notice>,
    pub signers: Vec<Val>,
    pub threshold: u32,
}

fn moment(v: Option<&Val>) -> Option<Moment> {
    Some(Moment {
        secs: v?.get("secs")?.u64()?,
        ledger: v?.get("ledger")?.u32()?,
    })
}
fn name(s: &str) -> Val {
    Val::Symbol(s.into())
}

impl Firewall {
    pub fn is_witness(&self, verifier: &Address, key: &[u8]) -> bool {
        matches!(&self.witness, Some((v, k, _)) if v == verifier && k == key)
    }

    /// `None` if this isn't an account of OpenZeppelin's.
    pub fn read(chain: &Chain, account: &Address, rule: u32) -> R<Option<Firewall>> {
        let numbered = |k: &str, ids: &[Val]| {
            ids.iter()
                .map(|n| vec![name(k), n.clone()])
                .collect::<Vec<_>>()
        };
        let Some(entry) = chain
            .stored(account, vec![vec![name("ContextRuleData"), Val::U32(rule)]])?
            .remove(0)
        else {
            return Ok(None);
        };
        let ids = |k: &str| entry.get(k).and_then(|v| v.vec()).unwrap_or(&[]);
        let field = |list: Vec<Option<Val>>, k: &str| {
            list.iter()
                .map(|v| v.as_ref()?.get(k).cloned())
                .collect::<Option<Vec<_>>>()
                .ok_or("this account's rules can't be read".to_string())
        };
        let signers = field(
            chain.stored(account, numbered("SignerData", ids("signer_ids")))?,
            "signer",
        )?;
        let policies = field(
            chain.stored(account, numbered("PolicyData", ids("policy_ids")))?,
            "policy",
        )?;
        let me = || Val::Address(account.clone());
        let mut found = vec![];
        for p in policies.iter().filter_map(|p| p.address()) {
            let keys = vec![
                vec![name("Perimeter"), me()],
                vec![name("State"), me()],
                vec![name("Rule"), me(), Val::U32(rule)],
            ];
            if let [Some(perimeter), Some(state), Some(rule)] = &chain.stored(p, keys)?[..] {
                let f = Self::parse(p, perimeter, state, rule, &signers);
                found.push(f.ok_or("the guard's settings can't be read")??);
            }
        }
        match found.len() {
            1 => Ok(found.pop()),
            0 => Err("this rule of the account has no guard, so nobody asks for a witness".into()),
            _ => Err("this account has two guards. This program knows only one kind".into()),
        }
    }

    fn parse(
        guard: &Address,
        p: &Val,
        s: &Val,
        rule: &Val,
        signers: &[Val],
    ) -> Option<R<Firewall>> {
        if !rule.get("mandate")?.vec()?.is_empty() {
            return Some(Err(
                "this is the key of an agent. Its limits are fixed, and nobody asks for a witness"
                    .into(),
            ));
        }
        let list = |k: &str| {
            p.get(k)?
                .vec()?
                .iter()
                .map(|v| v.address().cloned())
                .collect::<Option<Vec<_>>>()
        };
        let maybe = |k: &str| match p.get(k)? {
            Val::Void => Some(None),
            v => Some(Some(v.address()?.clone())),
        };
        let spent = s.get("spent")?.vec()?;
        let mut budgets = vec![];
        for (cap, used) in p.get("budgets")?.vec()?.iter().zip(spent) {
            budgets.push((
                cap.get("token")?.address()?.clone(),
                cap.get("per_day")?.i128()?,
                used.get("amount")?.i128()?,
                moment(used.get("resets"))?,
            ));
        }
        let mut notices = vec![];
        for n in s.get("notices")?.vec()? {
            notices.push(Notice {
                id: n.get("id")?.u64()?,
                call: n.get("call")?.bytes()?.to_vec(),
                ready: moment(n.get("ready"))?,
                backed: n.get("backed") == Some(&Val::Bool(true)),
            });
        }
        let witness = match p.get("witness")?.vec()? {
            [] => None,
            [w, ..] => Some((
                w.get("verifier")?.address()?.clone(),
                w.get("key")?.bytes()?.to_vec(),
                w.get("flags")?.u32()?,
            )),
        };
        Some(Ok(Firewall {
            guard: guard.clone(),
            perimeter: p.clone(),
            haven: maybe("haven")?,
            known: list("known")?,
            callable: list("callable")?,
            guardians: list("guardians")?,
            passport: maybe("passport")?,
            witness,
            budgets,
            frozen_until: moment(s.get("frozen_until"))?,
            notices,
            signers: signers.to_vec(),
            threshold: rule.get("threshold")?.u32()?,
        }))
    }
}

// ---- what a call is -----------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Nobody gets what is burnt.
    Pay {
        token: Address,
        to: Option<Val>,
        amount: i128,
    },
    Allow {
        token: Address,
        to: Val,
        amount: i128,
        until: u32,
    },
    Other,
    Settings {
        code: bool,
    },
    Protect,
    /// Can't be read, or is never allowed.
    Opaque,
}

/// A call, and whether it is made or only announced.
#[derive(Clone, Debug)]
pub struct Asked {
    pub call: Call,
    /// `Some(true)`: a guardian stands behind the announcement.
    pub announced: Option<bool>,
}

fn call_of(v: &Val) -> Option<Call> {
    let Val::Map(m) = v else { return None };
    if m.len() != 3 {
        return None;
    }
    Some(Call {
        contract: plain(v.get("contract")?)?.clone(),
        func: v.get("func")?.symbol()?.into(),
        args: v.get("args")?.vec()?.to_vec(),
    })
}
/// An address without a number behind it. Contracts take no other kind.
fn plain(v: &Val) -> Option<&Address> {
    v.address().filter(|a| a.number().is_none())
}

/// What a call really asks for: looks into `execute`, and into an announcement.
pub fn asked(me: &Address, guard: &Address, c: &Call) -> Asked {
    let mut call = c.clone();
    if call.contract == *me && call.func == "execute" {
        if let [target, Val::Symbol(func), Val::Vec(list)] = call.args.as_slice() {
            if let Some(contract) = plain(target).cloned() {
                call = Call {
                    contract,
                    func: func.clone(),
                    args: list.clone(),
                };
            }
        }
    }
    if call.contract == *guard && call.func == "announce" {
        if let [who, inner, by] = call.args.as_slice() {
            if let (true, Some(inner)) = (plain(who) == Some(me), call_of(inner)) {
                return Asked {
                    call: inner,
                    announced: Some(*by != Val::Void),
                };
            }
        }
    }
    Asked {
        call,
        announced: None,
    }
}

pub fn act(me: &Address, guard: &Address, c: &Call) -> Act {
    let is_me = |v: &Val| plain(v) == Some(me);
    let list = c.args.as_slice();
    if c.contract == *guard {
        return match (c.func.as_str(), list) {
            ("cancel" | "stop" | "thaw" | "back", _) => Act::Protect,
            ("revoke", [a, ..]) if is_me(a) => Act::Protect,
            ("set", [a, p, ..]) if is_me(a) && settings(p) => Act::Settings { code: false },
            _ => Act::Opaque,
        };
    }
    if c.contract == *me {
        return match c.func.as_str() {
            "execute" => Act::Opaque,
            f => Act::Settings {
                code: f == "upgrade",
            },
        };
    }
    let token = c.contract.clone();
    match (c.func.as_str(), list) {
        ("transfer", [from, to, Val::I128(n)]) if is_me(from) => Act::Pay {
            token,
            to: Some(to.clone()),
            amount: *n,
        },
        ("transfer_from", [_, from, to, Val::I128(n)]) if is_me(from) => Act::Pay {
            token,
            to: Some(to.clone()),
            amount: *n,
        },
        ("burn", [from, Val::I128(n)]) if is_me(from) => Act::Pay {
            token,
            to: None,
            amount: *n,
        },
        ("approve", [from, to, Val::I128(n), Val::U32(until)]) if is_me(from) => Act::Allow {
            token,
            to: to.clone(),
            amount: *n,
            until: *until,
        },
        _ => Act::Other,
    }
}

const SETTINGS: [&str; 15] = [
    "budgets",
    "callable",
    "control_days",
    "day_secs",
    "guardians",
    "haven",
    "known",
    "known_only",
    "modules",
    "passport",
    "pay_days",
    "trip_count",
    "trip_percent",
    "verified_only",
    "witness",
];
fn settings(v: &Val) -> bool {
    matches!(v, Val::Map(m) if m.len() == SETTINGS.len())
        && SETTINGS.iter().all(|k| v.get(k).is_some())
}

// ---- what the chain has to be asked --------------------------------------------

/// The calls in a request, unwrapped. `None`: it deploys a contract.
pub fn requests(e: &Entry, f: &Firewall) -> Vec<Option<Asked>> {
    e.root
        .all()
        .iter()
        .map(|n| n.call.as_ref().map(|c| asked(&e.account, &f.guard, c)))
        .collect()
}

/// Every address in the arguments of a call. `None`: too many, or too deep.
fn mentioned(list: &[Val]) -> Option<Vec<Address>> {
    fn walk(list: &[&Val], out: &mut Vec<Address>, deeper: u32) -> bool {
        list.iter().all(|v| match v {
            Val::Address(a) if a.number().is_none() => {
                if !out.contains(a) {
                    out.push(a.clone());
                }
                out.len() <= LOOKED_UP
            }
            Val::Vec(l) => deeper > 0 && walk(&l.iter().collect::<Vec<_>>(), out, deeper - 1),
            Val::Map(m) => {
                let both: Vec<_> = m.iter().flat_map(|(k, v)| [k, v]).collect();
                deeper > 0 && walk(&both, out, deeper - 1)
            }
            _ => true,
        })
    }
    let mut out = vec![];
    walk(&list.iter().collect::<Vec<_>>(), &mut out, DEPTH).then_some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Fine,
    Unknown,
    Fake,
}

/// Tickers that a hurried eye takes for the same.
fn fold(ticker: &str) -> [u8; 12] {
    let mut out = [0; 12];
    for (o, c) in out.iter_mut().zip(ticker.bytes()) {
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

/// What the passport would say about each of these, worked out from its votes.
pub fn classes(
    chain: &Chain,
    passport: &Address,
    who: &[Address],
    tokens: &BTreeMap<Address, Token>,
    now: Moment,
) -> R<BTreeMap<Address, Class>> {
    let own = chain
        .instance(passport)?
        .ok_or("the account's passport is gone")?;
    let attesters = at(&own, "Attesters").and_then(|v| v.vec()).unwrap_or(&[]);
    let min = at(&own, "Min")
        .and_then(|v| v.u32())
        .ok_or("the account's passport can't be read")? as usize;
    let keys = who
        .iter()
        .map(|a| vec![name("Record"), Val::Address(a.clone())]);
    let records = chain.stored(passport, keys.collect())?;
    // Nobody has decided about it, so its name speaks for itself.
    let ticker = |t: &Token| -> R<Class> {
        let code = t.name.split(' ').next().unwrap_or("");
        let key = vec![name("Ticker"), Val::Bytes(fold(code).to_vec())];
        Ok(match chain.stored(passport, vec![key])?.remove(0) {
            Some(_) => Class::Fake,
            None => Class::Unknown,
        })
    };
    let mut out = BTreeMap::new();
    for (a, record) in who.iter().zip(records) {
        let token = tokens.get(a);
        let class = if token.is_some_and(|t| t.name == "XLM") {
            Class::Fine
        } else if let Some(r) = record {
            let votes = r.get("votes").and_then(|v| v.vec()).unwrap_or(&[]);
            let fresh = |t: u64| now.secs < t.saturating_add(VOTE_SECS);
            let (vouch, rest): (Vec<_>, Vec<_>) = votes
                .iter()
                .filter(|v| {
                    v.get("by").is_some_and(|b| attesters.contains(b))
                        && v.get("at").and_then(|t| t.u64()).is_some_and(fresh)
                })
                .partition(|v| v.get("opinion").and_then(|o| o.u32()) == Some(0));
            let same = vouch
                .windows(2)
                .all(|w| w[0].get("domain") == w[1].get("domain"));
            if rest.len() >= min {
                Class::Fake
            } else if rest.is_empty() && same && vouch.len() >= min {
                Class::Fine
            } else {
                match token {
                    Some(t) if r.get("verified_once") != Some(&Val::Bool(true)) => ticker(t)?,
                    _ => Class::Unknown,
                }
            }
        } else if let Some(t) = token {
            ticker(t)?
        } else {
            Class::Fine
        };
        out.insert(a.clone(), class);
    }
    Ok(out)
}

/// All that the words and the dangers depend on.
pub struct Known<'a> {
    pub me: &'a Address,
    pub fire: &'a Firewall,
    /// Hashes of the payees the account remembers.
    pub paid: Vec<[u8; 32]>,
    pub tokens: BTreeMap<Address, Token>,
    pub classes: BTreeMap<Address, Class>,
    pub now: Moment,
    pub book: &'a [(Address, String)],
}

impl<'a> Known<'a> {
    pub fn gather(
        chain: &Chain,
        e: &'a Entry,
        fire: &'a Firewall,
        book: &'a [(Address, String)],
    ) -> R<Known<'a>> {
        let now = chain.now()?;
        let me = &e.account;
        let mut payees = vec![];
        let mut assets: Vec<Address> = vec![];
        for a in requests(e, fire).into_iter().flatten() {
            match act(me, &fire.guard, &a.call) {
                Act::Pay { to: Some(to), .. } => payees.push(theirs::hash(&to)?),
                Act::Other => assets.extend(mentioned(&a.call.args).unwrap_or_default()),
                _ => {}
            }
        }
        assets.retain(|a| a != me);
        assets.sort();
        assets.dedup();
        let mut tokens = BTreeMap::new();
        for a in addresses(e) {
            if let Some(t) = chain.token(&a)? {
                tokens.insert(a, t);
            }
        }
        let classes = match &fire.passport {
            Some(p) => classes(chain, p, &assets, &tokens, now)?,
            None => BTreeMap::new(),
        };
        let key = |h: &[u8; 32]| {
            vec![
                name("Paid"),
                Val::Address(me.clone()),
                Val::Bytes(h.to_vec()),
            ]
        };
        let paid = chain.stored(&fire.guard, payees.iter().map(key).collect())?;
        let paid = payees.into_iter().zip(paid).filter(|p| p.1.is_some());
        Ok(Known {
            me,
            fire,
            paid: paid.map(|p| p.0).collect(),
            tokens,
            classes,
            now,
            book,
        })
    }

    fn worst(&self, list: &[Val]) -> Class {
        if self.fire.passport.is_none() {
            return Class::Fine;
        }
        let Some(all) = mentioned(list) else {
            return Class::Unknown;
        };
        let of = |a: &Address| self.classes.get(a).copied().unwrap_or(Class::Unknown);
        let all: Vec<Class> = all.iter().filter(|a| *a != self.me).map(of).collect();
        [Class::Fake, Class::Unknown]
            .into_iter()
            .find(|c| all.contains(c))
            .unwrap_or(Class::Fine)
    }
    fn haven(&self, to: &Val) -> bool {
        plain(to).is_some_and(|a| a == self.me || self.fire.haven.as_ref() == Some(a))
    }
    fn knows(&self, to: &Val) -> bool {
        self.haven(to)
            || plain(to).is_some_and(|a| self.fire.known.contains(a))
            || theirs::hash(to).is_ok_and(|h| self.paid.contains(&h))
    }
    fn fits(&self, token: &Address, amount: i128) -> bool {
        let budget = self.fire.budgets.iter().find(|b| b.0 == *token);
        budget.is_some_and(|(_, limit, spent, resets)| {
            let spent = if resets.reached(self.now) { 0 } else { *spent };
            amount >= 0 && amount <= limit.saturating_sub(spent).max(0)
        })
    }

    pub fn dangers(&self, c: &Call) -> u32 {
        use danger::*;
        match act(self.me, &self.fire.guard, c) {
            Act::Protect => 0,
            Act::Opaque => ALL,
            Act::Settings { code } => CONTROL | if code { CODE } else { 0 },
            Act::Allow { amount: 0, .. } | Act::Pay { amount: 0, .. } => 0,
            Act::Allow { .. } => ALLOWANCE,
            Act::Pay { to: Some(to), .. } if self.haven(&to) => 0,
            Act::Pay { token, to, amount } => {
                let new = !to.is_some_and(|to| self.knows(&to));
                (if new { NEW_PAYEE } else { 0 })
                    | if self.fits(&token, amount) { 0 } else { LARGE }
            }
            Act::Other => {
                let listed =
                    self.fire.callable.contains(&c.contract) && !MONEY.contains(&c.func.as_str());
                (if listed { 0 } else { CALLS })
                    | match self.worst(&c.args) {
                        Class::Fine => 0,
                        _ => ASSET,
                    }
            }
        }
    }

    // ---- words ----------------------------------------------------------------

    fn money(&self, token: &Address, n: i128) -> String {
        match self.tokens.get(token) {
            Some(t) => format!("{} {}", amount(n, t.decimals), t.name),
            None => format!("{n} units of the unknown token {token}"),
        }
    }
    fn who(&self, v: &Val) -> String {
        let Some(a) = v.address() else {
            return show(v);
        };
        let note = if Some(a) == self.fire.haven.as_ref() {
            " (this account's haven)"
        } else if a == self.me {
            " (this account itself)"
        } else if a == &self.fire.guard {
            " (this account's guard)"
        } else if self.fire.guardians.contains(a) {
            " (a guardian of this account)"
        } else if self.knows(v) {
            " (known to this account)"
        } else {
            ""
        };
        match self.book.iter().find(|(b, _)| b == a) {
            Some((_, n)) => format!("{a} \"{n}\"{note}"),
            None => format!("{a}{note}"),
        }
    }

    fn tell(&self, r: &mut Report, c: &Call) {
        let contract = Val::Address(c.contract.clone());
        match act(self.me, &self.fire.guard, c) {
            Act::Protect => r.say(format!("PROTECT: {}{}", c.func, args(&c.args))),
            Act::Opaque => {
                r.warnings.push(format!(
                    "{} can't be read, or is something this account never allows",
                    c.func
                ));
                r.say(format!(
                    "{} {} on {}",
                    c.func,
                    args(&c.args),
                    self.who(&contract)
                ));
                r.ask("the contract", &c.contract);
            }
            Act::Pay {
                token,
                to: None,
                amount,
            } => {
                r.say(format!("DESTROY {}", self.money(&token, amount)));
                r.ask("the token", &token);
            }
            Act::Pay {
                token,
                to: Some(to),
                amount,
            } => {
                r.say(format!(
                    "PAY {} to {}",
                    self.money(&token, amount),
                    self.who(&to)
                ));
                if !self.knows(&to) {
                    r.ask("the address that gets the money", &show(&to));
                }
            }
            Act::Allow { to, amount: 0, .. } => r.say(format!(
                "PROTECT: {} may take nothing any more",
                self.who(&to)
            )),
            Act::Allow {
                token,
                to,
                amount,
                until,
            } => {
                r.say(format!(
                    "ALLOW {} to take up to {} until ledger {until}",
                    self.who(&to),
                    self.money(&token, amount)
                ));
                r.ask("the address that may take money", &show(&to));
            }
            Act::Settings { .. } if c.contract == self.fire.guard => self.new_rules(r, c),
            Act::Settings { .. } => self.new_control(r, c),
            Act::Other => {
                r.say(format!(
                    "CALL {}{} on {}",
                    c.func,
                    args(&c.args),
                    self.who(&contract)
                ));
                r.ask("the contract", &c.contract);
                for a in mentioned(&c.args).unwrap_or_default() {
                    let token = self
                        .tokens
                        .get(&a)
                        .map_or("something".into(), |t| t.name.clone());
                    match self.classes.get(&a) {
                        Some(Class::Fake) => r.warnings.push(format!(
                            "{a} is {token}. It pretends to be another asset, or attesters warn of it"
                        )),
                        Some(Class::Unknown) => {
                            r.say(format!("   {a} is {token}. Nobody vouches for it"));
                            r.ask("the asset", &a);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// `set`: what is different from today.
    fn new_rules(&self, r: &mut Report, c: &Call) {
        r.say("CHANGE THE RULES of this account's guard:");
        let (old, Some(Val::Map(new))) = (&self.fire.perimeter, c.args.get(1)) else {
            return;
        };
        let mut seen = vec![];
        let mut fresh = vec![];
        gather(old, &mut seen);
        for (k, v) in new {
            let k = k.symbol().unwrap_or("?");
            if old.get(k) != Some(v) {
                let before = old.get(k).map(show).unwrap_or_default();
                r.say(format!("   {k}: {before} becomes {}", show(v)));
                gather(v, &mut fresh);
            }
        }
        r.ask("the account", self.me);
        for a in fresh.iter().filter(|a| !seen.contains(a)) {
            r.ask("a new address in the rules", a);
        }
    }

    /// The account's own functions.
    fn new_control(&self, r: &mut Report, c: &Call) {
        r.ask("the account", self.me);
        match (c.func.as_str(), c.args.as_slice()) {
            ("upgrade", [Val::Bytes(hash), ..]) => {
                r.say(format!(
                    "REPLACE THE PROGRAM of this account by {}",
                    hex(hash)
                ));
                r.ask("the hash of the new program", &hex(hash));
            }
            ("add_signer", [Val::U32(rule), s]) => {
                let key = self.key(r, s);
                r.say(format!("LET ANOTHER KEY IN, for rule {rule}: {key}"));
            }
            (
                "add_context_rule",
                [_, Val::String(n), until, Val::Vec(keys), Val::Map(policies)],
            ) => {
                let keys: Vec<String> = keys.iter().map(|k| self.key(r, k)).collect();
                let end = match until {
                    Val::Void => String::new(),
                    v => format!(", until ledger {}", show(v)),
                };
                r.say(format!(
                    "ADD A RULE called \"{}\" for {}{end}",
                    crate::text::plain(n),
                    keys.join(" and ")
                ));
                let guard = Val::Address(self.fire.guard.clone());
                match policies.iter().find(|(k, _)| *k == guard) {
                    None => r.warnings.push(
                        "The new rule has no guard. It would be a door around all the others"
                            .into(),
                    ),
                    Some((_, v)) => self.mandate(r, v),
                }
                for (p, _) in policies.iter().filter(|(k, _)| *k != guard) {
                    r.say(format!("   with the program {}", self.who(p)));
                    r.ask("the program", &show(p));
                }
            }
            (func, list) => r.say(format!(
                "CHANGE WHO CONTROLS THIS ACCOUNT: {func}{}",
                args(list)
            )),
        }
    }
    fn key(&self, r: &mut Report, s: &Val) -> String {
        match s.variant() {
            Some(("External", [verifier, Val::Bytes(k)])) => {
                r.ask("the new key", &hex(k));
                format!("the key {}, checked by {}", hex(k), self.who(verifier))
            }
            Some(("Delegated", [a])) => {
                r.ask("the new owner", &show(a));
                format!("whoever controls {}", self.who(a))
            }
            _ => {
                r.warnings.push("A new key can't be read".into());
                show(s)
            }
        }
    }
    fn mandate(&self, r: &mut Report, install: &Val) {
        let read = || -> Option<Vec<String>> {
            let Some(m) = install.get("mandate")?.vec()?.first() else {
                return Some(vec![format!(
                    "   as another owner's rule, with {} signatures",
                    install.get("threshold")?.u32()?
                )]);
            };
            let token = m.get("token")?.address()?;
            let mut out = vec![format!(
                "   for an agent: {} at a time, {} a day, until {} seconds after 1970",
                self.money(token, m.get("per_call")?.i128()?),
                self.money(token, m.get("per_day")?.i128()?),
                m.get("until")?.u64()?
            )];
            for p in m.get("payees")?.vec()? {
                out.push(format!("   it may pay {}", self.who(p)));
            }
            for f in m.get("functions")?.vec()? {
                let (func, at) = (f.get("func")?.symbol()?, f.get("contract")?);
                out.push(format!("   it may call {func} on {}", self.who(at)));
            }
            Some(out)
        };
        match read() {
            Some(lines) => lines.into_iter().for_each(|l| r.say(l)),
            None => r
                .warnings
                .push("What the new rule may do can't be read".into()),
        }
    }
}

fn gather(v: &Val, out: &mut Vec<Address>) {
    match v {
        Val::Address(a) => out.push(a.clone()),
        Val::Vec(l) => l.iter().for_each(|v| gather(v, out)),
        Val::Map(m) => m.iter().for_each(|(k, v)| {
            gather(k, out);
            gather(v, out);
        }),
        _ => {}
    }
}

pub fn explain(e: &Entry, k: &Known) -> Report {
    let mut r = Report {
        table: &DANGERS,
        ..Report::default()
    };
    for a in requests(e, k.fire) {
        let Some(Asked { call, announced }) = a else {
            r.flags |= danger::ALL;
            r.say("DEPLOY a new contract. A guarded account never allows that");
            r.warnings
                .push("The account will refuse this, whoever signs".into());
            r.ask("the account", &e.account);
            continue;
        };
        r.flags |= k.dangers(&call);
        match announced {
            Some(backed) => {
                r.say("ANNOUNCE, so that it can happen after a public wait:");
                if backed {
                    r.say("(a guardian stands behind it, so this account needs no witness)");
                }
            }
            None => k.waited(&mut r, &call),
        }
        k.tell(&mut r, &call);
    }
    if !k.fire.frozen_until.reached(k.now) {
        r.say("(the account is frozen, so only its haven can be paid)");
    }
    k.look(&mut r, e);
    r
}

impl Known<'_> {
    /// Was this call announced?
    fn waited(&self, r: &mut Report, c: &Call) {
        let hash = theirs::hash(&Val::Map(vec![
            (name("args"), Val::Vec(c.args.clone())),
            (name("contract"), Val::Address(c.contract.clone())),
            (name("func"), Val::Symbol(c.func.clone())),
        ]));
        let hash = hash.unwrap_or_else(|_| sha256(&[]));
        if let Some(n) = self.fire.notices.iter().find(|n| n.call == hash) {
            let ready = if n.ready.reached(self.now) {
                "Its wait is over"
            } else {
                "It still has to wait"
            };
            let by = if n.backed {
                ", and a guardian stands behind it"
            } else {
                ""
            };
            r.say(format!("(announced as number {}{by}. {ready})", n.id));
        }
    }

    /// Addresses that only look like known ones.
    fn look(&self, r: &mut Report, e: &Entry) {
        let own = self.fire.known.iter().chain(&self.fire.haven);
        let known: Vec<String> = own
            .chain(&self.fire.guardians)
            .chain(self.book.iter().map(|(a, _)| a))
            .chain([self.me, &self.fire.guard])
            .map(|a| a.to_string())
            .collect();
        for a in addresses(e) {
            let a = a.base().to_string();
            for k in known.iter().filter(|k| lookalike(&a, k)) {
                r.warnings.push(format!(
                    "{a} is made to look like {k}. It is another address"
                ));
            }
        }
    }
}
