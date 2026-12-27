//! What the chain says, as told by at least two operators who don't know of
//! each other. One of them may lie or be hacked; then they disagree, and the
//! program stops.

use crate::{
    theirs,
    value::{Address, Val},
};
use std::{collections::BTreeMap, time::Duration};
use stellar_xdr as x;
use x::{ReadXdr, WriteXdr};

type R<T> = Result<T, String>;

/// Something that answers for ledger entries. Tests bring their own.
pub trait Source {
    fn name(&self) -> &str;
    /// The entry for each key, or `None` where there is none.
    fn entries(&self, keys: &[Vec<u8>]) -> R<Vec<Option<Vec<u8>>>>;
    /// The newest ledger, and when it closed.
    fn latest(&self) -> R<Moment> {
        Err("this source has no clock".into())
    }
}

/// Contracts wait for a time and for a ledger. Both have to pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub secs: u64,
    pub ledger: u32,
}
impl Moment {
    pub fn reached(self, now: Moment) -> bool {
        now.secs >= self.secs && now.ledger >= self.ledger
    }
}

pub struct Rpc {
    url: String,
    agent: ureq::Agent,
}

impl Rpc {
    pub fn new(url: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into();
        Rpc {
            url: url.into(),
            agent,
        }
    }
    fn ask(&self, method: &str, params: serde_json::Value) -> R<serde_json::Value> {
        let body = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": method, "params": params,
        });
        let mut r = self
            .agent
            .post(&self.url)
            .send_json(&body)
            .map_err(|e| format!("{}: {e}", self.url))?;
        let r: serde_json::Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
        match r.get("result") {
            Some(v) => Ok(v.clone()),
            None => Err(format!("{}: {}", self.url, r["error"])),
        }
    }
}

impl Source for Rpc {
    fn name(&self) -> &str {
        &self.url
    }
    fn latest(&self) -> R<Moment> {
        let r = self.ask("getLatestLedger", serde_json::json!({}))?;
        // Some servers write the time as text.
        let time = &r["closeTime"];
        let secs = time
            .as_u64()
            .or_else(|| time.as_str().and_then(|s| s.parse().ok()));
        match (secs, r["sequence"].as_u64()) {
            (Some(secs), Some(n)) => Ok(Moment {
                secs,
                ledger: n as u32,
            }),
            _ => Err(format!("{}: no ledger", self.url)),
        }
    }
    fn entries(&self, keys: &[Vec<u8>]) -> R<Vec<Option<Vec<u8>>>> {
        let text: Vec<String> = keys.iter().map(|k| base64(k)).collect();
        let r = self.ask("getLedgerEntries", serde_json::json!({ "keys": text }))?;
        let list = r["entries"].as_array().cloned().unwrap_or_default();
        text.iter()
            .map(|k| {
                let hit = list.iter().find(|e| e["key"].as_str() == Some(k));
                match hit.map(|e| e["xdr"].as_str()) {
                    None => Ok(None),
                    Some(Some(b)) => unbase64(b).map(Some),
                    Some(None) => Err(format!("{}: an entry without data", self.url)),
                }
            })
            .collect()
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(b: &[u8]) -> String {
    b.chunks(3)
        .flat_map(|c| {
            let n = c.iter().fold(0u32, |a, x| a << 8 | *x as u32) << (8 * (3 - c.len()));
            (0..4).map(move |i| match i <= c.len() {
                true => B64[(n >> (18 - 6 * i)) as usize & 63] as char,
                false => '=',
            })
        })
        .collect()
}

pub fn unbase64(s: &str) -> R<Vec<u8>> {
    let s = s.trim().trim_end_matches('=');
    let (mut acc, mut bits, mut out) = (0u32, 0, Vec::with_capacity(s.len() * 3 / 4));
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = B64.iter().position(|x| *x == c).ok_or("not base64")? as u32;
        acc = (acc << 6 | v) & 0xffffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

// ---- agreement --------------------------------------------------------------

pub struct Chain {
    sources: Vec<Box<dyn Source>>,
}

impl Chain {
    /// `alone` accepts a single operator. Then the answers are only as honest
    /// as that one.
    pub fn new(sources: Vec<Box<dyn Source>>, alone: bool) -> R<Self> {
        let mut hosts: Vec<&str> = sources
            .iter()
            .map(|s| s.name().split('/').nth(2).unwrap_or(s.name()))
            .collect();
        hosts.sort();
        hosts.dedup();
        if hosts.len() != sources.len() {
            return Err("the same operator twice is still one operator".into());
        }
        if hosts.len() < 2 && !(alone && hosts.len() == 1) {
            return Err("this needs two operators (--rpc A --rpc B)".into());
        }
        Ok(Chain { sources })
    }

    /// As late as all of them agree it is.
    pub fn now(&self) -> R<Moment> {
        let all = self
            .sources
            .iter()
            .map(|s| s.latest())
            .collect::<R<Vec<_>>>()?;
        let secs = all.iter().map(|m| m.secs).min();
        let ledger = all.iter().map(|m| m.ledger).min();
        Ok(Moment {
            secs: secs.unwrap_or(0),
            ledger: ledger.unwrap_or(0),
        })
    }

    /// What a contract keeps under each of these keys.
    pub fn stored(&self, at: &Address, keys: Vec<Vec<Val>>) -> R<Vec<Option<Val>>> {
        let Address::Contract(id) = at else {
            return Err("not a contract".into());
        };
        if keys.is_empty() {
            return Ok(vec![]);
        }
        let keys = keys
            .into_iter()
            .map(|k| Ok(contract_key(id, theirs::scval(&Val::Vec(k))?)))
            .collect::<R<Vec<_>>>()?;
        self.read(&keys)?.into_iter().map(persistent).collect()
    }

    /// What a contract keeps in its own entry.
    pub fn instance(&self, at: &Address) -> R<Option<Vec<(Val, Val)>>> {
        let Address::Contract(id) = at else {
            return Ok(None);
        };
        let key = contract_key(id, x::ScVal::LedgerKeyContractInstance);
        Ok(storage(self.read(&[key])?.remove(0)).map(|s| s.1))
    }

    /// Every operator has to say the same. A few tries, because one can be a
    /// ledger ahead of the other.
    fn read(&self, keys: &[x::LedgerKey]) -> R<Vec<Option<x::LedgerEntryData>>> {
        let keys: Vec<Vec<u8>> = keys
            .iter()
            .map(|k| k.to_xdr(x::Limits::none()).map_err(|e| e.to_string()))
            .collect::<R<_>>()?;
        for attempt in 0..4 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(1_500));
            }
            let answers = self
                .sources
                .iter()
                .map(|s| s.entries(&keys))
                .collect::<R<Vec<_>>>()?;
            if answers.windows(2).all(|w| w[0] == w[1]) {
                return answers[0]
                    .iter()
                    .map(|e| match e {
                        None => Ok(None),
                        Some(b) => {
                            let l = x::Limits {
                                depth: 200,
                                len: b.len(),
                            };
                            let e = x::LedgerEntryData::from_xdr(b, l);
                            e.map(Some).map_err(|e| e.to_string())
                        }
                    })
                    .collect();
            }
        }
        let names: Vec<&str> = self.sources.iter().map(|s| s.name()).collect();
        Err(format!(
            "{} tell different stories about the chain. Don't sign anything",
            names.join(" and ")
        ))
    }
}

fn contract_key(id: &[u8; 32], key: x::ScVal) -> x::LedgerKey {
    x::LedgerKey::ContractData(x::LedgerKeyContractData {
        contract: x::ScAddress::Contract(x::ContractId(x::Hash(*id))),
        key,
        durability: x::ContractDataDurability::Persistent,
    })
}

fn symbol(s: &str) -> x::ScVal {
    x::ScVal::Symbol(x::ScSymbol(s.try_into().unwrap()))
}

fn keyed(items: Vec<x::ScVal>) -> x::ScVal {
    x::ScVal::Vec(Some(x::ScVec(items.try_into().unwrap())))
}

fn sc_address(a: &Address) -> R<x::ScVal> {
    Ok(x::ScVal::Address(match a {
        Address::Account(k) => x::ScAddress::Account(x::AccountId(
            x::PublicKey::PublicKeyTypeEd25519(x::Uint256(*k)),
        )),
        Address::Contract(k) => x::ScAddress::Contract(x::ContractId(x::Hash(*k))),
        _ => return Err("a numbered address is no key".into()),
    }))
}

// ---- what is read -----------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Account {
    /// SHA-256 of the owner's ML-DSA key.
    pub owner: Vec<u8>,
    pub haven: Option<Address>,
    pub trusted: Vec<Address>,
    /// The verifier's key and the dangers it is asked about.
    pub witness: Option<(Vec<u8>, u32)>,
    pub known_only: bool,
    pub queue: Vec<Val>,
    /// The calls behind queued items that are more than a payment.
    pub plans: BTreeMap<u64, Val>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// `XLM`, or code and issuer. Only the network's own asset contract can
    /// be believed about its name.
    pub name: String,
    pub decimals: u32,
}

/// What runs at an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub code: [u8; 32],
    pub ticker: Ticker,
}

/// What a program calls itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ticker {
    /// It has no function that says so. No token, then.
    None,
    Is(String),
    /// It has one, but what that says isn't stored where token contracts
    /// usually keep it. Only running it would tell.
    Hidden,
}

/// Does this Wasm module export a function called `symbol`? `None`: it can't be
/// read. <https://webassembly.github.io/spec/core/binary/modules.html>
fn says_symbol(wasm: &[u8]) -> Option<bool> {
    fn number(b: &mut &[u8]) -> Option<usize> {
        let mut n = 0u64;
        for shift in (0..35).step_by(7) {
            let (&x, rest) = b.split_first()?;
            *b = rest;
            n |= u64::from(x & 0x7f) << shift;
            if x & 0x80 == 0 {
                return usize::try_from(n).ok();
            }
        }
        None
    }
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, rest) = b.split_at_checked(n)?;
        *b = rest;
        Some(a)
    }
    let mut b = wasm.strip_prefix(b"\0asm\x01\0\0\0")?;
    while !b.is_empty() {
        let kind = take(&mut b, 1)?[0];
        let size = number(&mut b)?;
        let mut section = take(&mut b, size)?;
        if kind != 7 {
            continue;
        }
        for _ in 0..number(&mut section)? {
            let n = number(&mut section)?;
            let name = take(&mut section, n)?;
            let what = take(&mut section, 1)?[0];
            number(&mut section)?;
            if name == b"symbol" && what == 0 {
                return Some(true);
            }
        }
    }
    Some(false)
}

fn storage(e: Option<x::LedgerEntryData>) -> Option<(x::ContractExecutable, Vec<(Val, Val)>)> {
    let Some(x::LedgerEntryData::ContractData(d)) = e else {
        return None;
    };
    let x::ScVal::ContractInstance(i) = d.val else {
        return None;
    };
    // An entry in a form we don't know can't be one that we need.
    let s = i.storage.map(|m| {
        m.iter()
            .filter_map(|e| Some((theirs::val(&e.key).ok()?, theirs::val(&e.val).ok()?)))
            .collect()
    });
    Some((i.executable, s.unwrap_or_default()))
}

fn persistent(e: Option<x::LedgerEntryData>) -> R<Option<Val>> {
    match e {
        None => Ok(None),
        Some(x::LedgerEntryData::ContractData(d)) => theirs::val(&d.val).map(Some),
        Some(_) => Err("the chain sent something else than was asked for".into()),
    }
}

pub fn at<'a>(s: &'a [(Val, Val)], key: &str) -> Option<&'a Val> {
    s.iter()
        .find(|(k, _)| k.variant() == Some((key, &[])) || k.symbol() == Some(key))
        .map(|(_, v)| v)
}

impl Chain {
    pub fn account(&self, id: &Address) -> R<Account> {
        let Address::Contract(id) = id else {
            return Err("this is about an ordinary account, not a QuantaSwitch one".into());
        };
        let mut entries = self.read(&[
            contract_key(id, x::ScVal::LedgerKeyContractInstance),
            contract_key(id, keyed(vec![symbol("Queue")])),
        ])?;
        let queue = match persistent(entries.pop().flatten())? {
            Some(Val::Vec(q)) => q,
            None => vec![],
            Some(_) => return Err("this account's queue can't be read".into()),
        };
        let (_, s) = storage(entries.remove(0)).ok_or("no such account")?;
        let mut plans = BTreeMap::new();
        for item in &queue {
            let kind = item.get("kind").and_then(|k| k.variant());
            if let (Some(("Execute", _)), Some(n)) = (kind, item.get("id").and_then(|v| v.u64())) {
                let key = contract_key(id, keyed(vec![symbol("Plan"), x::ScVal::U64(n)]));
                if let Some(p) = persistent(self.read(&[key])?.remove(0))? {
                    plans.insert(n, p);
                }
            }
        }
        let cfg = at(&s, "Config").ok_or("this contract is not a QuantaSwitch account")?;
        let list = |v: Option<&Val>| v.and_then(|v| v.vec()).unwrap_or(&[]).to_vec();
        let shield = at(&s, "Shield");
        let witness = list(shield.and_then(|s| s.get("witness"))).pop();
        let of = |k: &Val| Some(k.get("pk_hash")?.bytes()?.to_vec());
        Ok(Account {
            owner: cfg
                .get("pq")
                .and_then(of)
                .ok_or("this contract is not a QuantaSwitch account")?,
            haven: cfg.get("haven").and_then(|h| h.address()).cloned(),
            trusted: list(cfg.get("trusted"))
                .iter()
                .filter_map(|v| v.address().cloned())
                .collect(),
            witness: witness.and_then(|w| Some((of(w.get("key")?)?, w.get("flags")?.u32()?))),
            known_only: shield.and_then(|s| s.get("known_only")) == Some(&Val::Bool(true)),
            queue,
            plans,
        })
    }

    /// Which of these addresses the account has paid before.
    pub fn paid(&self, account: &Address, who: &[Address]) -> R<Vec<bool>> {
        let Address::Contract(id) = account else {
            return Err("not a contract".into());
        };
        if who.is_empty() {
            return Ok(vec![]);
        }
        let keys = who
            .iter()
            .map(|a| {
                let base = sc_address(&a.base())?;
                Ok(contract_key(
                    id,
                    match a.number() {
                        None => keyed(vec![symbol("Paid"), base]),
                        Some(n) => keyed(vec![symbol("PaidId"), base, x::ScVal::U64(n)]),
                    },
                ))
            })
            .collect::<R<Vec<_>>>()?;
        Ok(self.read(&keys)?.iter().map(|e| e.is_some()).collect())
    }

    /// `None`: there is no program at this address.
    pub fn program(&self, id: &Address) -> R<Option<Program>> {
        let Address::Contract(raw) = id else {
            return Ok(None);
        };
        let key = contract_key(raw, x::ScVal::LedgerKeyContractInstance);
        let Some((code, s)) = storage(self.read(&[key])?.remove(0)) else {
            return Ok(None);
        };
        let kept = ["METADATA", "Metadata", "Meta"].iter().find_map(|k| {
            match at(&s, k)?.get("symbol")? {
                Val::String(b) => Some(String::from_utf8_lossy(b).into_owned()),
                _ => None,
            }
        });
        let (code, says) = match code {
            x::ContractExecutable::Wasm(h) => {
                let key = x::LedgerKey::ContractCode(x::LedgerKeyContractCode { hash: h.clone() });
                let says = match self.read(&[key])?.remove(0) {
                    Some(x::LedgerEntryData::ContractCode(c)) => says_symbol(&c.code),
                    // Archived, or not what was asked for.
                    _ => None,
                };
                (h.0, says)
            }
            // `token` reads what the network's own contract calls itself.
            x::ContractExecutable::StellarAsset => ([1; 32], Some(true)),
            #[allow(unreachable_patterns)]
            _ => return Err(format!("{id} runs in a way that this program doesn't know")),
        };
        let ticker = match (kept, says) {
            (Some(t), _) => Ticker::Is(t),
            (None, Some(false)) => Ticker::None,
            _ => Ticker::Hidden,
        };
        Ok(Some(Program { code, ticker }))
    }

    pub fn token(&self, id: &Address) -> R<Option<Token>> {
        let Address::Contract(raw) = id else {
            return Ok(None);
        };
        let key = contract_key(raw, x::ScVal::LedgerKeyContractInstance);
        let Some((code, s)) = storage(self.read(&[key])?.remove(0)) else {
            return Ok(None);
        };
        if code != x::ContractExecutable::StellarAsset {
            return Ok(None);
        }
        let name = match at(&s, "AssetInfo").and_then(|v| v.variant()) {
            Some(("Native", _)) => "XLM".to_string(),
            Some((_, [info])) => {
                let code = match info.get("asset_code") {
                    Some(Val::String(b) | Val::Bytes(b)) => crate::text::plain(b),
                    _ => return Ok(None),
                };
                let code = code.trim_end_matches("\\x00").to_string();
                let issuer: Option<[u8; 32]> = match info.get("issuer") {
                    Some(Val::Bytes(b)) => b.clone().try_into().ok(),
                    Some(Val::Address(Address::Account(k))) => Some(*k),
                    _ => None,
                };
                let issuer = issuer.ok_or("an asset without an issuer")?;
                format!("{code} issued by {}", Address::Account(issuer))
            }
            _ => return Ok(None),
        };
        Ok(Some(Token { name, decimals: 7 }))
    }
}

#[cfg(test)]
mod tests {
    use super::says_symbol;

    #[test]
    fn it_reads_what_a_program_exports() {
        let built = |name: &str| {
            let at = format!(
                "{}/../../target/wasm/{name}.wasm",
                env!("CARGO_MANIFEST_DIR")
            );
            std::fs::read(at).unwrap_or_else(|e| panic!("{name}: {e}. Run contracts:build"))
        };
        assert_eq!(says_symbol(&built("outcome")), Some(false));
        assert_eq!(says_symbol(&built("quanta_vault")), Some(false));
        // Written by hand: one function, exported as `symbol`, then as `symbox`.
        let module = |name: &[u8; 6], kind: u8| {
            let mut b = b"\0asm\x01\0\0\0".to_vec();
            b.extend([1, 4, 1, 0x60, 0, 0, 3, 2, 1, 0, 7, 10, 1, 6]);
            b.extend(name);
            b.extend([kind, 0, 10, 4, 1, 2, 0, 0x0b]);
            b
        };
        assert_eq!(says_symbol(&module(b"symbol", 0)), Some(true));
        assert_eq!(says_symbol(&module(b"symbox", 0)), Some(false));
        // A memory of that name is no function.
        assert_eq!(says_symbol(&module(b"symbol", 2)), Some(false));
        // Cut off anywhere, or something else altogether: no answer, no panic.
        let whole = module(b"symbol", 0);
        for n in 0..24 {
            assert_ne!(says_symbol(&whole[..n]), Some(true), "{n}");
        }
        assert_eq!(says_symbol(&whole[..22]), None);
        assert_eq!(says_symbol(b"#!/bin/sh"), None);
        assert_eq!(says_symbol(&[]), None);
    }
}
