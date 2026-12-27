//! The second decoder: the `stellar-xdr` library, generated from the network's
//! own definition files.

use crate::{
    text::sha256,
    value::{Address, Call, Entry, Node, Val},
};
use stellar_xdr as x;
use x::{ReadXdr, WriteXdr};

type R<T> = Result<T, String>;

fn limits(n: usize) -> x::Limits {
    x::Limits { depth: 200, len: n }
}

fn address(a: &x::ScAddress) -> R<Address> {
    Ok(match a {
        x::ScAddress::Account(x::AccountId(x::PublicKey::PublicKeyTypeEd25519(k))) => {
            Address::Account(k.0)
        }
        x::ScAddress::Contract(c) => Address::Contract(c.0 .0),
        x::ScAddress::MuxedAccount(m) => Address::MuxedAccount(m.ed25519.0, m.id),
        x::ScAddress::MuxedContract(m) => Address::MuxedContract(m.contract_id.0 .0, m.id),
        _ => return Err("an address that can't take part here".into()),
    })
}

pub fn val(v: &x::ScVal) -> R<Val> {
    use x::ScVal as V;
    let wide = |a: u64, b: u64, c: u64, d: u64| {
        let mut out = [0; 32];
        for (i, n) in [a, b, c, d].into_iter().enumerate() {
            out[i * 8..][..8].copy_from_slice(&n.to_be_bytes());
        }
        out
    };
    Ok(match v {
        V::Bool(b) => Val::Bool(*b),
        V::Void => Val::Void,
        V::U32(n) => Val::U32(*n),
        V::I32(n) => Val::I32(*n),
        V::U64(n) => Val::U64(*n),
        V::I64(n) => Val::I64(*n),
        V::Timepoint(n) => Val::Timepoint(n.0),
        V::Duration(n) => Val::Duration(n.0),
        V::U128(p) => Val::U128((p.hi as u128) << 64 | p.lo as u128),
        V::I128(p) => Val::I128((p.hi as i128) << 64 | p.lo as i128),
        V::U256(p) => Val::U256(wide(p.hi_hi, p.hi_lo, p.lo_hi, p.lo_lo)),
        V::I256(p) => Val::I256(wide(p.hi_hi as u64, p.hi_lo, p.lo_hi, p.lo_lo)),
        V::Bytes(b) => Val::Bytes(b.0.to_vec()),
        V::String(s) => Val::String(s.0.to_vec()),
        V::Symbol(s) => Val::Symbol(name(s)?),
        V::Vec(Some(l)) => Val::Vec(l.iter().map(val).collect::<R<_>>()?),
        V::Map(Some(m)) => Val::Map(
            m.iter()
                .map(|e| Ok((val(&e.key)?, val(&e.val)?)))
                .collect::<R<_>>()?,
        ),
        V::Address(a) => Val::Address(address(a)?),
        _ => return Err("a value that can't take part here".into()),
    })
}

fn name(s: &x::ScSymbol) -> R<String> {
    let ok = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_';
    if !s.0.iter().all(ok) {
        return Err("a name with strange characters".into());
    }
    s.0.to_utf8_string().map_err(|e| e.to_string())
}

fn node(i: &x::SorobanAuthorizedInvocation) -> R<Node> {
    let call = match &i.function {
        x::SorobanAuthorizedFunction::ContractFn(c) => Some(Call {
            contract: address(&c.contract_address)?,
            func: name(&c.function_name)?,
            args: c.args.iter().map(val).collect::<R<_>>()?,
        }),
        _ => None,
    };
    Ok(Node {
        call,
        below: i.sub_invocations.iter().map(node).collect::<R<_>>()?,
    })
}

pub fn parse(raw: &[u8]) -> R<x::SorobanAuthorizationEntry> {
    x::SorobanAuthorizationEntry::from_xdr(raw, limits(raw.len())).map_err(|e| e.to_string())
}

pub fn entry(raw: &[u8], network: &[u8; 32]) -> R<Entry> {
    let e = parse(raw)?;
    let (v2, c) = match &e.credentials {
        x::SorobanCredentials::Address(c) => (false, c),
        x::SorobanCredentials::AddressV2(c) => (true, c),
        _ => return Err("credentials that no QuantaSwitch account signs".into()),
    };
    let network_id = x::Hash(*network);
    let (nonce, until) = (c.nonce, c.signature_expiration_ledger);
    let invocation = e.root_invocation.clone();
    let preimage = if v2 {
        x::HashIdPreimage::SorobanAuthorizationWithAddress(
            x::HashIdPreimageSorobanAuthorizationWithAddress {
                network_id,
                nonce,
                signature_expiration_ledger: until,
                address: c.address.clone(),
                invocation,
            },
        )
    } else {
        x::HashIdPreimage::SorobanAuthorization(x::HashIdPreimageSorobanAuthorization {
            network_id,
            nonce,
            signature_expiration_ledger: until,
            invocation,
        })
    };
    let preimage = preimage
        .to_xdr(limits(raw.len() + 1_000))
        .map_err(|e| e.to_string())?;
    Ok(Entry {
        v2,
        account: address(&c.address)?,
        nonce,
        until_ledger: until,
        signature: val(&c.signature)?,
        root: node(&e.root_invocation)?,
        payload: sha256(&[&preimage]),
    })
}

// ---- the way back ------------------------------------------------------------

/// What `val` has read, as the network writes it. Hashes are taken of this.
pub fn scval(v: &Val) -> R<x::ScVal> {
    use x::ScVal as V;
    let long = |_| "too long".to_string();
    let four =
        |b: &[u8; 32]| [0, 8, 16, 24].map(|i| u64::from_be_bytes(b[i..i + 8].try_into().unwrap()));
    Ok(match v {
        Val::Void => V::Void,
        Val::Bool(b) => V::Bool(*b),
        Val::U32(n) => V::U32(*n),
        Val::I32(n) => V::I32(*n),
        Val::U64(n) => V::U64(*n),
        Val::I64(n) => V::I64(*n),
        Val::Timepoint(n) => V::Timepoint(x::TimePoint(*n)),
        Val::Duration(n) => V::Duration(x::Duration(*n)),
        Val::U128(n) => V::U128(x::UInt128Parts {
            hi: (n >> 64) as u64,
            lo: *n as u64,
        }),
        Val::I128(n) => V::I128(x::Int128Parts {
            hi: (n >> 64) as i64,
            lo: *n as u64,
        }),
        Val::U256(b) => {
            let [hi_hi, hi_lo, lo_hi, lo_lo] = four(b);
            V::U256(x::UInt256Parts {
                hi_hi,
                hi_lo,
                lo_hi,
                lo_lo,
            })
        }
        Val::I256(b) => {
            let [hi, hi_lo, lo_hi, lo_lo] = four(b);
            V::I256(x::Int256Parts {
                hi_hi: hi as i64,
                hi_lo,
                lo_hi,
                lo_lo,
            })
        }
        Val::Bytes(b) => V::Bytes(x::ScBytes(b.clone().try_into().map_err(long)?)),
        Val::String(b) => V::String(x::ScString(b.clone().try_into().map_err(long)?)),
        Val::Symbol(s) => V::Symbol(x::ScSymbol(s.as_str().try_into().map_err(long)?)),
        Val::Vec(l) => {
            let l: Vec<_> = l.iter().map(scval).collect::<R<_>>()?;
            V::Vec(Some(x::ScVec(l.try_into().map_err(long)?)))
        }
        Val::Map(m) => {
            let entry = |(k, v): &(Val, Val)| {
                Ok(x::ScMapEntry {
                    key: scval(k)?,
                    val: scval(v)?,
                })
            };
            let m: Vec<_> = m.iter().map(entry).collect::<R<_>>()?;
            V::Map(Some(x::ScMap(m.try_into().map_err(long)?)))
        }
        Val::Address(a) => V::Address(match a {
            Address::Account(k) => x::ScAddress::Account(x::AccountId(
                x::PublicKey::PublicKeyTypeEd25519(x::Uint256(*k)),
            )),
            Address::Contract(k) => x::ScAddress::Contract(x::ContractId(x::Hash(*k))),
            Address::MuxedAccount(k, id) => x::ScAddress::MuxedAccount(x::MuxedEd25519Account {
                id: *id,
                ed25519: x::Uint256(*k),
            }),
            Address::MuxedContract(k, id) => x::ScAddress::MuxedContract(x::MuxedContract {
                id: *id,
                contract_id: x::ContractId(x::Hash(*k)),
            }),
        }),
    })
}

pub fn raw(v: &Val) -> R<Vec<u8>> {
    scval(v)?
        .to_xdr(x::Limits::none())
        .map_err(|e| e.to_string())
}

pub fn hash(v: &Val) -> R<[u8; 32]> {
    Ok(sha256(&[&raw(v)?]))
}
