//! What does this call do? The only place that knows about token functions, the
//! account's own functions and the guard's.

use crate::types::*;
use oz_types::Signer;
use policy_kernel::{Act, Asset, Payee, Window};
use soroban_sdk::{
    contractclient, symbol_short, xdr::ToXdr, Address, BytesN, Env, Map, MuxedAddress, Symbol,
    TryFromVal, Val, Vec,
};

const MAX_LOOKED_UP: u32 = 8;
const MAX_DEPTH: u32 = 3;

#[contractclient(name = "PassportClient")]
#[allow(dead_code)]
trait Passport {
    /// `asset_passport::Class`: 0 other, 1 verified, 2 unknown, 3 and 4 fake.
    fn look(env: Env, token: Address) -> u32;
}

#[contractclient(name = "RegistryClient")]
#[allow(dead_code)]
trait Registry {
    fn vouched(env: Env, module: Address, auditors: Vec<Address>) -> u32;
}

/// What the account's own contract is asked to do on behalf of the owner.
pub struct Read {
    pub act: Act,
    /// The token that is paid.
    pub token: Option<Address>,
    /// Hash of the payee, if it isn't known yet.
    pub payee: Option<BytesN<32>>,
    /// `announce(account, call, backer)`
    pub announces: Option<(Call, bool)>,
    /// Opens a rule without the guard.
    pub open_rule: bool,
}

impl Read {
    fn just(act: Act) -> Self {
        Read {
            act,
            token: None,
            payee: None,
            announces: None,
            open_rule: false,
        }
    }
}

/// The account's `execute(target, func, args)` makes a call without a word in
/// the authorization about what it is. So look inside.
pub fn unwrap(env: &Env, account: &Address, call: Call) -> Call {
    if call.contract != *account || call.func != Symbol::new(env, "execute") {
        return call;
    }
    match (
        arg::<Address>(env, &call.args, 0),
        arg::<Symbol>(env, &call.args, 1),
        arg::<Vec<Val>>(env, &call.args, 2),
        call.args.len(),
    ) {
        (Some(contract), Some(func), Some(args), 3) => Call {
            contract,
            func,
            args,
        },
        _ => call,
    }
}

pub fn hash(env: &Env, call: &Call) -> BytesN<32> {
    env.crypto().sha256(&call.clone().to_xdr(env)).to_bytes()
}

pub fn window(p: &Perimeter, s: &State, token: &Address) -> Option<Window> {
    let i = p.budgets.iter().position(|b| b.token == *token)? as u32;
    let used = s.spent.get(i)?;
    Some(Window {
        limit: p.budgets.get_unchecked(i).per_day,
        spent: used.amount,
        resets: (&used.resets).into(),
    })
}

pub fn read(env: &Env, account: &Address, p: &Perimeter, call: &Call) -> Read {
    let guard = env.current_contract_address();
    if call.contract == guard {
        return ours(env, account, p, call);
    }
    if call.contract == *account {
        return own(env, p, call);
    }
    let a = &call.args;
    let from = arg::<Address>(env, a, 0);
    let mine = from.as_ref() == Some(account);
    let is = |s: Symbol| call.func == s;
    if is(symbol_short!("transfer")) && mine && a.len() == 3 {
        if let (Some(to), Some(n)) = (a.get(1), arg::<i128>(env, a, 2)) {
            return pay(env, account, p, call, Some(to), n);
        }
    }
    // Money that this account may take from somebody, or from itself.
    if is(Symbol::new(env, "transfer_from"))
        && a.len() == 4
        && arg::<Address>(env, a, 1).as_ref() == Some(account)
    {
        if let (Some(to), Some(n)) = (a.get(2), arg::<i128>(env, a, 3)) {
            return pay(env, account, p, call, Some(to), n);
        }
    }
    if is(symbol_short!("burn")) && mine && a.len() == 2 {
        if let Some(n) = arg::<i128>(env, a, 1) {
            return pay(env, account, p, call, None, n);
        }
    }
    if is(symbol_short!("approve")) && mine && a.len() == 4 {
        if let (Some(amount), Some(until)) = (arg::<i128>(env, a, 2), arg::<u32>(env, a, 3)) {
            return Read::just(Act::Allow {
                amount,
                ledgers: until.saturating_sub(env.ledger().sequence()),
            });
        }
    }
    // A function with such a name that isn't understood gets no benefit from
    // its contract being listed.
    let money = [
        "transfer",
        "transfer_from",
        "burn",
        "burn_from",
        "approve",
        "increase_allowance",
        "set_admin",
    ]
    .iter()
    .any(|s| call.func == Symbol::new(env, s));
    Read::just(Act::Call {
        listed: !money && p.callable.contains(&call.contract),
        asset: worst(env, account, p, a),
    })
}

fn pay(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    call: &Call,
    to: Option<Val>,
    amount: i128,
) -> Read {
    let (payee, hash) = match to {
        // Burnt: nobody gets it, so nobody becomes known.
        None => (Payee::New, None),
        Some(to) => {
            let hash = env.crypto().sha256(&to.to_xdr(env)).to_bytes();
            (whom(env, account, p, &to, &hash), Some(hash))
        }
    };
    Read {
        token: Some(call.contract.clone()),
        payee: hash.filter(|_| payee == Payee::New),
        ..Read::just(Act::Pay { amount, payee })
    }
}

/// An exchange customer is an address and a number (`M…`). Paying one number
/// says nothing about another, so there only the pair counts.
fn whom(env: &Env, account: &Address, p: &Perimeter, to: &Val, hash: &BytesN<32>) -> Payee {
    if let Ok(m) = MuxedAddress::try_from_val(env, to) {
        if m.id().is_none() {
            let a = m.address();
            if a == *account || p.haven.as_ref() == Some(&a) {
                return Payee::Haven;
            }
            if p.known.contains(&a) {
                return Payee::Known;
            }
        }
    }
    let key = Key::Paid(account.clone(), hash.clone());
    if env.storage().persistent().has(&key) {
        Payee::Known
    } else {
        Payee::New
    }
}

/// Calls to the account itself. All of them change who controls it.
fn own(env: &Env, p: &Perimeter, call: &Call) -> Read {
    let guard = env.current_contract_address();
    let is = |s: &str| call.func == Symbol::new(env, s);
    // An `execute` that couldn't be read, or one inside another.
    if is("execute") {
        return Read::just(Act::Opaque);
    }
    let a = &call.args;
    let mut modules: Vec<Address> = Vec::new(env);
    let mut readable = true;
    let mut open_rule = false;
    let mut signer = |s: Option<Signer>, list: &mut Vec<Address>| match s {
        Some(Signer::External(verifier, _)) => list.push_back(verifier),
        Some(Signer::Delegated(_)) => {}
        None => readable = false,
    };
    if is("add_signer") {
        signer(arg(env, a, 1), &mut modules);
    } else if is("batch_add_signer") {
        match arg::<Vec<Signer>>(env, a, 1) {
            Some(l) => l.iter().for_each(|s| signer(Some(s), &mut modules)),
            None => signer(None, &mut modules),
        }
    } else if is("add_policy") {
        match arg(env, a, 1) {
            Some(policy) => modules.push_back(policy),
            None => readable = false,
        }
    } else if is("add_context_rule") {
        match (
            arg::<Vec<Signer>>(env, a, 3),
            arg::<Map<Address, Val>>(env, a, 4),
        ) {
            (Some(signers), Some(policies)) => {
                signers.iter().for_each(|s| signer(Some(s), &mut modules));
                open_rule = !policies.contains_key(guard.clone());
                policies.keys().iter().for_each(|k| modules.push_back(k));
            }
            _ => readable = false,
        }
    }
    let attested = readable
        && p.modules.iter().all(|m| {
            modules.iter().all(|x| {
                x == guard
                    || RegistryClient::new(env, &m.registry)
                        .try_vouched(&x, &m.auditors)
                        .is_ok_and(|n| n.is_ok_and(|n| n >= m.min))
            })
        });
    Read {
        open_rule,
        ..Read::just(Act::Settings {
            stricter: false,
            code: is("upgrade"),
            attested,
        })
    }
}

/// Calls to the guard.
fn ours(env: &Env, account: &Address, p: &Perimeter, call: &Call) -> Read {
    let is = |s: &str| call.func == Symbol::new(env, s);
    let a = &call.args;
    let mine = arg::<Address>(env, a, 0).as_ref() == Some(account);
    // For this account, or for one that it guards.
    if is("cancel") || is("stop") || is("thaw") || is("back") {
        return Read::just(Act::Protect);
    }
    if !mine {
        return Read::just(Act::Opaque);
    }
    if is("revoke") {
        return Read::just(Act::Protect);
    }
    if is("set") {
        if let Some(new) = arg::<Perimeter>(env, a, 1) {
            return Read::just(Act::Settings {
                stricter: crate::perimeter::stricter(p, &new),
                code: false,
                attested: true,
            });
        }
    }
    if is("announce") {
        if let (Some(inner), Some(by)) = (arg::<Call>(env, a, 1), a.get(2)) {
            return Read {
                announces: Some((inner, !by.is_void())),
                ..Read::just(Act::Opaque)
            };
        }
    }
    // `install`, `uninstall` and `enforce` are for the account's own code.
    Read::just(Act::Opaque)
}

/// The worst asset that a call names, however deep in its arguments.
fn worst(env: &Env, account: &Address, p: &Perimeter, args: &Vec<Val>) -> Asset {
    let Some(passport) = &p.passport else {
        return Asset::Fine;
    };
    let mut found = Vec::new(env);
    if !collect(env, args, &mut found, MAX_DEPTH) {
        return Asset::Unknown;
    }
    let passport = PassportClient::new(env, passport);
    let mut worst = Asset::Fine;
    for a in found.iter() {
        if a == *account {
            continue;
        }
        match passport.try_look(&a) {
            Ok(Ok(0 | 1)) => {}
            Ok(Ok(3 | 4)) => return Asset::Fake,
            _ => worst = Asset::Unknown,
        }
    }
    worst
}

/// `false` if there is too much to look at.
fn collect(env: &Env, args: &Vec<Val>, out: &mut Vec<Address>, depth: u32) -> bool {
    for v in args.iter() {
        let ok = if let Ok(a) = Address::try_from_val(env, &v) {
            if !out.contains(&a) {
                out.push_back(a);
            }
            out.len() <= MAX_LOOKED_UP
        } else if let Ok(l) = Vec::<Val>::try_from_val(env, &v) {
            depth > 0 && collect(env, &l, out, depth - 1)
        } else if let Ok(m) = Map::<Val, Val>::try_from_val(env, &v) {
            depth > 0
                && collect(env, &m.values(), out, depth - 1)
                && collect(env, &m.keys(), out, depth - 1)
        } else {
            true
        };
        if !ok {
            return false;
        }
    }
    true
}

pub fn arg<T: TryFromVal<Env, Val>>(env: &Env, args: &Vec<Val>, i: u32) -> Option<T> {
    args.get(i).and_then(|v| T::try_from_val(env, &v).ok())
}
