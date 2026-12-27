//! What does this call do? The only place that knows about token functions, the
//! account's own functions and the guard's.

use crate::types::*;
use call_names::Names;
use oz_types::Signer;
use policy_kernel::{Act, Asset, Clock, Payee, Window};
use soroban_sdk::{
    contractclient, symbol_short, xdr::ToXdr, Address, BytesN, Env, Map, MuxedAddress, Symbol,
    TryFromVal, Val, Vec,
};

const MAX_LOOKED_UP: u32 = 8;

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
    /// Hashes of everybody who isn't known yet.
    pub new: Vec<BytesN<32>>,
    /// The function that a Call uses, and the code behind it.
    pub uses: Option<(BytesN<32>, BytesN<32>)>,
    /// `announce(account, call, backer)`
    pub announces: Option<(Call, bool)>,
    /// Opens a rule without the guard.
    pub open_rule: bool,
}

impl Read {
    fn just(env: &Env, act: Act) -> Self {
        Read {
            act,
            token: None,
            new: Vec::new(env),
            uses: None,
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

/// What is used of the budgets for other tokens today.
pub fn others(p: &Perimeter, s: &State, token: Option<&Address>, now: Clock) -> u32 {
    let mut sum = 0u32;
    for b in p.budgets.iter().filter(|b| Some(&b.token) != token) {
        if let Some(w) = window(p, s, &b.token) {
            let w = w.rolled(now, p.day_secs);
            sum = sum.saturating_add(policy_kernel::used(w.spent, w.limit));
        }
    }
    sum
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

/// `agent` is the mandate, if it is an agent that asks.
pub fn read(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    call: &Call,
    agent: Option<&Mandate>,
) -> Read {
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
            return Read::just(
                env,
                Act::Allow {
                    amount,
                    ledgers: until.saturating_sub(env.ledger().sequence()),
                },
            );
        }
    }
    other(env, account, p, call, agent)
}

/// A call that this contract knows nothing about, except whom it names and
/// whether it has been made before.
fn other(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    call: &Call,
    agent: Option<&Mandate>,
) -> Read {
    let mut names = Names::new(env);
    let readable = names.read(env, &call.args);
    let (asset, vouched) = worst(env, account, p, &names, readable);
    let mut new = Vec::new(env);
    for a in names.who.iter() {
        let hash = || call_names::mark(env, &a.to_val());
        let known = a == *account
            || p.haven.as_ref() == Some(&a)
            || p.budgets.iter().any(|b| b.token == a)
            || vouched.contains(&a)
            || match agent {
                // Whom the owner knows is none of an agent's business.
                Some(m) => {
                    a == m.token
                        || m.payees.contains(&a)
                        || m.functions.iter().any(|f| f.contract == a)
                }
                None => {
                    p.known.contains(&a)
                        || p.callable.contains(&a)
                        || paid(env, account, hash())
                        || named(env, account, hash())
                }
            };
        if !known {
            new.push_back(hash());
        }
    }
    for m in names.marks.iter() {
        // Here too: an agent gets no use out of whom the owner pays.
        let paid = agent.is_none() && paid(env, account, m.clone());
        if !paid && !named(env, account, m.clone()) {
            new.push_back(m);
        }
    }
    let function = call_names::function(env, &call.contract, &call.func);
    let code = call_names::code(env, &call.contract);
    let before: Option<BytesN<32>> = env
        .storage()
        .persistent()
        .get(&Key::Used(account.clone(), function.clone()));
    Read {
        act: Act::Call {
            listed: p.callable.contains(&call.contract) && code.is_some() && before == code,
            stranger: !readable || !new.is_empty(),
            asset,
        },
        new,
        uses: code.map(|c| (function, c)),
        ..Read::just(env, Act::Opaque)
    }
}

fn named(env: &Env, account: &Address, hash: BytesN<32>) -> bool {
    env.storage()
        .persistent()
        .has(&Key::Named(account.clone(), hash))
}

fn paid(env: &Env, account: &Address, hash: BytesN<32>) -> bool {
    env.storage()
        .persistent()
        .has(&Key::Paid(account.clone(), hash))
}

fn pay(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    call: &Call,
    to: Option<Val>,
    amount: i128,
) -> Read {
    let mut new = Vec::new(env);
    let payee = match to {
        // Burnt: nobody gets it, so nobody becomes known.
        None => Payee::New,
        Some(to) => {
            let hash = call_names::mark(env, &to);
            let payee = whom(env, account, p, &to, &hash);
            if payee == Payee::New {
                new.push_back(hash);
            }
            payee
        }
    };
    Read {
        token: Some(call.contract.clone()),
        new,
        ..Read::just(env, Act::Pay { amount, payee })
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
    if paid(env, account, hash.clone()) {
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
        return Read::just(env, Act::Opaque);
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
        ..Read::just(
            env,
            Act::Settings {
                stricter: false,
                code: is("upgrade"),
                attested,
            },
        )
    }
}

/// Calls to the guard.
fn ours(env: &Env, account: &Address, p: &Perimeter, call: &Call) -> Read {
    let is = |s: &str| call.func == Symbol::new(env, s);
    let a = &call.args;
    let mine = arg::<Address>(env, a, 0).as_ref() == Some(account);
    // For this account, or for one that it guards.
    if is("cancel") || is("stop") || is("thaw") || is("back") {
        return Read::just(env, Act::Protect);
    }
    if !mine {
        return Read::just(env, Act::Opaque);
    }
    if is("revoke") {
        return Read::just(env, Act::Protect);
    }
    if is("set") {
        if let Some(new) = arg::<Perimeter>(env, a, 1) {
            return Read::just(
                env,
                Act::Settings {
                    stricter: crate::perimeter::stricter(p, &new),
                    code: false,
                    attested: true,
                },
            );
        }
    }
    if is("announce") {
        if let (Some(inner), Some(by)) = (arg::<Call>(env, a, 1), a.get(2)) {
            return Read {
                announces: Some((inner, !by.is_void())),
                ..Read::just(env, Act::Opaque)
            };
        }
    }
    // `install`, `uninstall` and `enforce` are for the account's own code.
    Read::just(env, Act::Opaque)
}

/// The worst asset that a call names, and those that somebody vouches for.
fn worst(
    env: &Env,
    account: &Address,
    p: &Perimeter,
    names: &Names,
    readable: bool,
) -> (Asset, Vec<Address>) {
    let mut vouched = Vec::new(env);
    let Some(passport) = &p.passport else {
        return (Asset::Fine, vouched);
    };
    if !readable || names.who.len() > MAX_LOOKED_UP {
        return (Asset::Unknown, vouched);
    }
    let passport = PassportClient::new(env, passport);
    let mut worst = Asset::Fine;
    for a in names.who.iter().filter(|a| a != account) {
        match passport.try_look(&a) {
            Ok(Ok(1)) => vouched.push_back(a),
            Ok(Ok(0)) => {}
            Ok(Ok(3 | 4)) => worst = Asset::Fake,
            // Read on even then: who else is vouched for matters as well.
            _ if worst == Asset::Fake => {}
            _ => worst = Asset::Unknown,
        }
    }
    (worst, vouched)
}

pub fn arg<T: TryFromVal<Env, Val>>(env: &Env, args: &Vec<Val>, i: u32) -> Option<T> {
    args.get(i).and_then(|v| T::try_from_val(env, &v).ok())
}
