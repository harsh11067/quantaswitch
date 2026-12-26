//! The verifier's own key, the check of the owner's signature with a second
//! implementation, and the co-signature.

use crate::{
    chain::Account,
    guarded::Firewall,
    text::{hex, sha256},
    theirs,
    value::{Address, Entry, Val},
};
use ml_dsa::{ExpandedSigningKey, MlDsa44, MlDsa65, MlDsa87, VerifyingKey};
use stellar_xdr as x;
use x::WriteXdr;

type R<T> = Result<T, String>;

/// Both must equal the account's constants.
const OWNER_CONTEXT: &[u8] = b"quantaswitch-v2";
const CONTEXT: &[u8] = b"quantaswitch-witness-v3";
/// The same for OpenZeppelin's accounts, as their verifier contracts have it.
const OZ_OWNER_CONTEXT: &[u8] = b"quantaswitch-oz-v1";
const OZ_CONTEXT: &[u8] = b"quantaswitch-witness-v4";

pub struct Key(ExpandedSigningKey<MlDsa65>);

impl Key {
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Key(ExpandedSigningKey::from_seed(&seed.into()))
    }
    pub fn public(&self) -> Vec<u8> {
        self.0.verifying_key().encode().to_vec()
    }
    /// What the account stores.
    pub fn hash(&self) -> [u8; 32] {
        sha256(&[&self.public()])
    }
    fn sign(&self, msg: &[u8], context: &[u8]) -> R<Vec<u8>> {
        let s = self.0.sign_deterministic(msg, context);
        Ok(s.map_err(|e| e.to_string())?.encode().to_vec())
    }
}

/// The owner's signature, unpacked.
pub struct Envelope<'a> {
    pub epoch: u32,
    pub expires_at: u64,
    pub inner: &'a Val,
    /// `sha256("QS2" ‖ payload ‖ be32(epoch) ‖ be64(expires_at))`
    pub digest: [u8; 32],
}

pub fn envelope(e: &Entry) -> R<Envelope<'_>> {
    let s = &e.signature;
    let (Some(epoch), Some(expires_at), Some(inner)) = (
        s.get("epoch").and_then(|v| v.u32()),
        s.get("expires_at").and_then(|v| v.u64()),
        s.get("inner"),
    ) else {
        return Err("the owner has to sign first. There is no signature in here".into());
    };
    let digest = sha256(&[
        b"QS2",
        &e.payload,
        &epoch.to_be_bytes(),
        &expires_at.to_be_bytes(),
    ]);
    Ok(Envelope {
        epoch,
        expires_at,
        inner,
        digest,
    })
}

fn ml_dsa(pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    macro_rules! check {
        ($p:ty) => {{
            let k = pk.try_into().ok().map(|k| VerifyingKey::<$p>::decode(&k));
            let s = ml_dsa::Signature::<$p>::try_from(sig).ok();
            matches!((k, s), (Some(k), Some(s)) if k.verify_with_context(msg, ctx, &s))
        }};
    }
    match pk.len() {
        1312 => check!(MlDsa44),
        1952 => check!(MlDsa65),
        2592 => check!(MlDsa87),
        _ => false,
    }
}

/// Who signed, checked with code that shares nothing with the network's or the
/// app's. A mistake in one of them would show here.
pub fn owner_signed(env: &Envelope, a: &Account) -> R<&'static str> {
    let bad = || "the owner's signature is not valid".to_string();
    let (tag, rest) = env.inner.variant().ok_or_else(bad)?;
    let pq = |v: &Val| -> R<()> {
        let (Some(pk), Some(sig)) = (
            v.get("pk").and_then(|v| v.bytes()),
            v.get("sig").and_then(|v| v.bytes()),
        ) else {
            return Err(bad());
        };
        if sha256(&[pk]).as_slice() != a.owner {
            return Err("this was signed with a key that isn't the owner's".into());
        }
        ml_dsa(pk, &env.digest, OWNER_CONTEXT, sig)
            .then_some(())
            .ok_or_else(bad)
    };
    match (tag, rest) {
        ("Pq", [s]) => pq(s).map(|_| "the owner's ML-DSA key"),
        ("Hybrid", [_, s]) => pq(s).map(|_| "both of the owner's keys"),
        ("Classical", [_]) => Ok("the Ed25519 key (not checked here)"),
        ("Session", _) => Ok("a session key (not checked here)"),
        ("Witnessed", _) => Err("this is co-signed already".into()),
        _ => Err("this kind of signature needs no second word".into()),
    }
}

/// Puts the co-signature around the owner's. Everything else stays as it was.
pub fn co_sign(raw: &[u8], env: &Envelope, key: &Key, flags: u32) -> R<Vec<u8>> {
    let msg = sha256(&[b"QS3W", &env.digest, &flags.to_be_bytes()]);
    let sig = key.sign(&msg, CONTEXT)?;
    let mut e = theirs::parse(raw)?;
    let (x::SorobanCredentials::Address(c) | x::SorobanCredentials::AddressV2(c)) =
        &mut e.credentials
    else {
        return Err("unreachable".into());
    };
    let x::ScVal::Map(Some(old)) = &c.signature else {
        return Err("unreachable".into());
    };
    let symbol = |s: &str| x::ScVal::Symbol(x::ScSymbol(s.try_into().unwrap()));
    let bytes = |b: Vec<u8>| x::ScVal::Bytes(x::ScBytes(b.try_into().unwrap()));
    let list = |v: Vec<x::ScVal>| x::ScVal::Vec(Some(x::ScVec(v.try_into().unwrap())));
    let map = |v: Vec<(&str, x::ScVal)>| {
        let v: Vec<_> = v
            .into_iter()
            .map(|(k, val)| x::ScMapEntry {
                key: symbol(k),
                val,
            })
            .collect();
        x::ScVal::Map(Some(x::ScMap(v.try_into().unwrap())))
    };
    let field = |k: &str| {
        let e = old.0.iter().find(|e| e.key == symbol(k));
        e.map(|e| e.val.clone()).ok_or("a field is missing")
    };
    let sig = map(vec![("pk", bytes(key.public())), ("sig", bytes(sig))]);
    let seen = map(vec![("flags", x::ScVal::U32(flags)), ("sig", sig)]);
    let inner = list(vec![symbol("Witnessed"), list(vec![field("inner")?]), seen]);
    c.signature = map(vec![
        ("epoch", field("epoch")?),
        ("expires_at", field("expires_at")?),
        ("inner", inner),
    ]);
    e.to_xdr(x::Limits::none()).map_err(|e| e.to_string())
}

// ---- OpenZeppelin's accounts --------------------------------------------------

/// What an OpenZeppelin account gets as its signature, unpacked.
pub struct Shared {
    /// The account's rule for each call, in order.
    pub rules: Vec<u32>,
    pub signed: Vec<(Val, Vec<u8>)>,
    /// `sha256(xdr({account, context_rule_ids, signature_payload}))`
    pub digest: [u8; 32],
}

pub fn shared(e: &Entry) -> R<Shared> {
    let missing = || "the owners have to sign first. There is no signature in here".to_string();
    let ids = e.signature.get("context_rule_ids").ok_or_else(missing)?;
    let rules = ids.vec().ok_or_else(missing)?.iter().map(|v| v.u32());
    let rules: Vec<u32> = rules.collect::<Option<_>>().ok_or_else(missing)?;
    let Some(Val::Map(signers)) = e.signature.get("signers") else {
        return Err(missing());
    };
    let signed = signers
        .iter()
        .map(|(who, sig)| Some((who.clone(), sig.bytes()?.to_vec())));
    let field = |k: &str, v: Val| (Val::Symbol(k.into()), v);
    let digest = theirs::hash(&Val::Map(vec![
        field("account", Val::Address(e.account.clone())),
        field("context_rule_ids", ids.clone()),
        field("signature_payload", Val::Bytes(e.payload.to_vec())),
    ]))?;
    Ok(Shared {
        rules,
        signed: signed.collect::<Option<_>>().ok_or_else(missing)?,
        digest,
    })
}

/// Which owners signed. One bad signature is enough to stop.
pub fn owners_signed(s: &Shared, f: &Firewall) -> R<String> {
    let mut good = vec![];
    for (who, sig) in &s.signed {
        if !f.signers.contains(who) {
            return Err("somebody has signed who isn't an owner of this account".into());
        }
        let Some(("External", [Val::Address(verifier), Val::Bytes(key)])) = who.variant() else {
            good.push(format!("{} (not checked here)", crate::meaning::show(who)));
            continue;
        };
        if f.is_witness(verifier, key) {
            return Err("this is co-signed already".into());
        }
        let ok = match (key.len(), sig.len()) {
            (32, 64) => {
                let k = ed25519_dalek::VerifyingKey::from_bytes(key.as_slice().try_into().unwrap());
                let sig = ed25519_dalek::Signature::from_slice(sig);
                matches!((k, sig), (Ok(k), Ok(sig)) if k.verify_strict(&s.digest, &sig).is_ok())
            }
            (32, n) if n > 1952 => {
                let (pk, sig) = sig.split_at(1952);
                sha256(&[pk]).as_slice() == key.as_slice()
                    && ml_dsa(pk, &s.digest, OZ_OWNER_CONTEXT, sig)
            }
            _ => {
                good.push(format!("a key of a kind unknown here, {}", hex(key)));
                continue;
            }
        };
        if !ok {
            return Err("the signature of an owner is not valid".into());
        }
        let kind = if sig.len() == 64 { "Ed25519" } else { "ML-DSA" };
        good.push(format!("the {kind} key {}…", &hex(key)[..12]));
    }
    if good.is_empty() {
        return Err("no owner has signed yet".into());
    }
    let need = match (good.len() as u32, f.threshold) {
        (n, t) if n < t => format!(". {} more must sign", t - n),
        _ => String::new(),
    };
    Ok(format!("{}{need}", good.join(" and ")))
}

/// Adds the witness to those who have signed. Everything else stays as it was.
pub fn join(raw: &[u8], s: &Shared, key: &Key, verifier: &Address, flags: u32) -> R<Vec<u8>> {
    let msg = sha256(&[b"QS4W", &s.digest, &flags.to_be_bytes()]);
    let mut data = flags.to_be_bytes().to_vec();
    data.extend(key.public());
    data.extend(key.sign(&msg, OZ_CONTEXT)?);
    let mut e = theirs::parse(raw)?;
    let (x::SorobanCredentials::Address(c) | x::SorobanCredentials::AddressV2(c)) =
        &mut e.credentials
    else {
        return Err("unreachable".into());
    };
    let x::ScVal::Map(Some(fields)) = &c.signature else {
        return Err("unreachable".into());
    };
    let who = Val::Vec(vec![
        Val::Symbol("External".into()),
        Val::Address(verifier.clone()),
        Val::Bytes(key.hash().to_vec()),
    ]);
    let mine = x::ScMapEntry {
        key: theirs::scval(&who)?,
        val: theirs::scval(&Val::Bytes(data))?,
    };
    let mut fields = fields.0.to_vec();
    for f in &mut fields {
        let x::ScVal::Map(Some(signers)) = &f.val else {
            continue;
        };
        let mut all = signers.0.to_vec();
        all.push(mine.clone());
        // The network wants the keys of a map in order.
        all.sort_by(|a, b| a.key.cmp(&b.key));
        f.val = x::ScVal::Map(Some(x::ScMap(all.try_into().map_err(|_| "too many")?)));
    }
    c.signature = x::ScVal::Map(Some(x::ScMap(fields.try_into().map_err(|_| "too many")?)));
    e.to_xdr(x::Limits::none()).map_err(|e| e.to_string())
}
