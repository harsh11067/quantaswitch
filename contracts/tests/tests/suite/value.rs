//! Money that no balance of the account shows.
//!
//! A pool keeps deposits in its own books and pays them to whoever a call
//! names. A review of 27 December 2026 took money out of all three accounts
//! that way, although every rule about payments held. The first part of this
//! file is that review: seven attacks that worked, and what they get now. The
//! rest is what a thief would try next, and a thief who tries things at random.

use proptest::prelude::*;
use quanta_account_v2::{Allowed, Bound, By, Call, Change, Grant, Shield};
use quanta_guard::{Function, GuardError as G, Perimeter};
use quanta_tests::{
    guarded::{asset, sac, Guarded, Key},
    v2::{BUDGET, DAY, K, V2},
    CallResult, Ed, Pq,
};
use quanta_vault::{Bound as VBound, Grant as VGrant};
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, MuxedAddress as _},
    token::{StellarAssetClient, TokenClient},
    vec,
    xdr::{FromXdr, ToXdr},
    Address, Bytes, BytesN, Env, IntoVal, Map, MuxedAddress, String, Symbol, Val, Vec, U256,
};

/// Keeps deposits in its own books. Every function that takes money out does it
/// in another way, as contracts do.
#[contract]
pub struct Bank;

#[contractimpl]
impl Bank {
    /// Stands for a deposit made long ago.
    pub fn credit(env: Env, who: Address, token: Address, amount: i128) {
        env.storage().instance().set(&0u32, &token);
        let b = Self::held(env.clone(), who.clone());
        env.storage().persistent().set(&who, &(b + amount));
    }
    pub fn held(env: Env, who: Address) -> i128 {
        env.storage().persistent().get(&who).unwrap_or(0)
    }
    fn move_out(env: &Env, who: &Address, amount: i128, to: &Address) {
        who.require_auth();
        let b = Self::held(env.clone(), who.clone());
        assert!(amount >= 0 && b >= amount);
        env.storage().persistent().set(who, &(b - amount));
        let token: Address = env.storage().instance().get(&0u32).unwrap();
        TokenClient::new(env, &token).transfer(&env.current_contract_address(), to, &amount);
    }
    pub fn withdraw(env: Env, who: Address, amount: i128, to: Address) {
        Self::move_out(&env, &who, amount, &to);
    }
    pub fn split(env: Env, who: Address, amount: i128, to: Vec<Address>) {
        to.iter()
            .for_each(|t| Self::move_out(&env, &who, amount, &t));
    }
    pub fn shares(env: Env, who: Address, to: Map<Address, i128>) {
        to.iter()
            .for_each(|(t, n)| Self::move_out(&env, &who, n, &t));
    }
    /// To an account by its bare key, as bridges name them.
    pub fn bridge(env: Env, who: Address, amount: i128, to: BytesN<32>) {
        let to: Address = env.storage().persistent().get(&to).unwrap();
        Self::move_out(&env, &who, amount, &to);
    }
    pub fn by_name(env: Env, who: Address, amount: i128, to: String) {
        let to: Address = env.storage().persistent().get(&to).unwrap();
        Self::move_out(&env, &who, amount, &to);
    }
    pub fn by_number(env: Env, who: Address, amount: i128, to: U256) {
        let to: Address = env.storage().persistent().get(&to).unwrap();
        Self::move_out(&env, &who, amount, &to);
    }
    pub fn to_customer(env: Env, who: Address, amount: i128, to: MuxedAddress) {
        let to: Address = env.storage().persistent().get(&to.address()).unwrap();
        Self::move_out(&env, &who, amount, &to);
    }
    /// Pays nobody. Whoever is named may help themselves afterwards.
    pub fn set_heir(env: Env, who: Address, to: Address) {
        who.require_auth();
        env.storage().persistent().set(&(who, 1u32), &to);
    }
    pub fn heir(env: Env, who: Address) -> Option<Address> {
        env.storage().persistent().get(&(who, 1u32))
    }
    /// What an owner does every day.
    pub fn harvest(_env: Env, who: Address) {
        who.require_auth();
    }
    /// Not everything has a name for somebody in it.
    pub fn close_all(env: Env, who: Address) {
        who.require_auth();
        env.storage().persistent().set(&who, &0i128);
    }
    /// The other names of an address.
    pub fn alias(env: Env, to: Address, key: BytesN<32>, name: String, number: U256, at: Address) {
        let s = env.storage().persistent();
        s.set(&key, &to);
        s.set(&name, &to);
        s.set(&number, &to);
        s.set(&at, &to);
    }
}

/// A pool that is its own token, like a share of a liquidity pool.
#[contract]
pub struct Share;

#[contractimpl]
impl Share {
    pub fn mint(env: Env, who: Address, amount: i128) {
        env.storage().persistent().set(&who, &amount);
    }
    pub fn balance(env: Env, id: Address) -> i128 {
        env.storage().persistent().get(&id).unwrap_or(0)
    }
    /// Gives back less than it takes: nothing.
    pub fn redeem(env: Env, who: Address, amount: i128) {
        who.require_auth();
        let b = Self::balance(env.clone(), who.clone());
        env.storage().persistent().set(&who, &(b - amount));
    }
}

/// A token that isn't a Stellar asset and calls itself what it likes.
#[contract]
pub struct Coin;

#[contractimpl]
impl Coin {
    pub fn __constructor(env: Env, symbol: String) {
        env.storage().instance().set(&0u32, &symbol);
    }
    pub fn symbol(env: Env) -> String {
        env.storage().instance().get(&0u32).unwrap()
    }
    pub fn balance(_env: Env, _id: Address) -> i128 {
        1_000_000
    }
}

const DEPOSIT: i128 = 10_000;
const E: &[Key] = &[Key::Ed];

fn sym(env: &Env, s: &str) -> Symbol {
    Symbol::new(env, s)
}

fn bank_for(env: &Env, token: &Address, who: &Address) -> Address {
    let bank = env.register(Bank, ());
    StellarAssetClient::new(env, token)
        .mock_all_auths()
        .mint(&bank, &DEPOSIT);
    env.set_auths(&[]);
    BankClient::new(env, &bank).credit(who, token, &DEPOSIT);
    bank
}

/// Gives the address other code. What it is doesn't matter: nobody gets as far
/// as calling it.
fn turn(env: &Env, at: &Address) {
    env.register_at(at, quanta_tests::wasm("drill_market").as_slice(), ());
}

/// Every way of the bank to pay `to`, with the arguments for it.
fn ways(env: &Env, who: &Address, amount: i128, to: &Address) -> [(&'static str, Vec<Val>); 8] {
    let id = env.crypto().sha256(&to.clone().to_xdr(env)).to_bytes();
    let name = to.to_string();
    let number = U256::from_be_bytes(env, &id.clone().into());
    [
        ("withdraw", (who.clone(), amount, to.clone()).into_val(env)),
        (
            "split",
            (who.clone(), amount, vec![env, to.clone()]).into_val(env),
        ),
        (
            "shares",
            (who.clone(), Map::from_array(env, [(to.clone(), amount)])).into_val(env),
        ),
        ("bridge", (who.clone(), amount, id).into_val(env)),
        ("by_name", (who.clone(), amount, name).into_val(env)),
        ("by_number", (who.clone(), amount, number).into_val(env)),
        (
            "to_customer",
            (who.clone(), amount, customer(env, to)).into_val(env),
        ),
        ("set_heir", (who.clone(), to.clone()).into_val(env)),
    ]
}

fn alias(env: &Env, bank: &Address, to: &Address) {
    let id = env.crypto().sha256(&to.clone().to_xdr(env)).to_bytes();
    let number = U256::from_be_bytes(env, &id.clone().into());
    let at = customer(env, to).address();
    BankClient::new(env, bank).alias(to, &id, &to.to_string(), &number, &at);
}

/// Customer 7 of an exchange that will pass it on to `to`.
fn customer(env: &Env, to: &Address) -> MuxedAddress {
    let id = env.crypto().sha256(&to.clone().to_xdr(env)).to_array();
    MuxedAddress::new(account(env, id), 7u64)
}

/// An ordinary account. Only these have customers with numbers.
fn account(env: &Env, key: [u8; 32]) -> Address {
    let mut raw = std::vec![0u8, 0, 0, 18, 0, 0, 0, 0, 0, 0, 0, 0];
    raw.extend(key);
    Address::from_xdr(env, &Bytes::from_slice(env, &raw)).unwrap()
}

// ---- the account of version 2 ------------------------------------------------

fn shielded_with(change: impl FnOnce(&mut Shield)) -> V2 {
    let v = V2::armed();
    let mut s = Shield {
        known_only: true,
        trip_percent: 0,
        trip_count: 0,
        witness: vec![&v.env],
        landing: false,
        guardian_code: vec![&v.env],
    };
    change(&mut s);
    v.propose(v.cp(), By::Owner, Change::Shield(s)).unwrap();
    v
}
fn shielded() -> V2 {
    shielded_with(|_| {})
}

type Plan = (Vec<Call>, Vec<Bound>);

fn one(v: &V2, contract: &Address, func: &str, args: Vec<Val>) -> Plan {
    let env = &v.env;
    let c = Call {
        contract: contract.clone(),
        func: sym(env, func),
        args,
        grants: vec![env],
    };
    (vec![env, c], vec![env])
}

fn run(v: &V2, k: K, plan: &Plan) -> CallResult {
    v.own(k, "execute", plan.clone())
}

/// Through the queue, in public. Says how long that took.
fn in_public(v: &V2, plan: &Plan) -> u64 {
    v.own(v.cp(), "queue_execute", plan.clone()).unwrap();
    let q = v.client().queue().last().unwrap();
    let wait = q.ready.secs - v.now();
    v.advance(wait);
    v.open(q.id).unwrap();
    wait
}

/// An agent's key is held to its job also in what a call names. Whom the owner
/// knows is none of its business.
#[test]
fn an_agent_of_version_2_names_nobody_outside_its_mandate() {
    let v = shielded();
    let env = &v.env;
    let bank = bank_for(env, &v.token(), &v.acct);
    let market = env.register(drill_market::DrillMarket, ());
    let (key, shop, friend) = (Ed::new(60), Address::generate(env), Address::generate(env));
    v.propose(v.cp(), By::Owner, Change::Trust(friend.clone()))
        .unwrap();
    v.advance(3 * DAY);
    v.apply(v.client().pending().last().unwrap().id).unwrap();
    let mut p = crate::shield::mandate(&v, &key, &[&shop], None);
    let f = |c: &Address, f: &str| Allowed {
        contract: c.clone(),
        func: sym(env, f),
    };
    p.calls = vec![env, f(&bank, "split"), f(&market, "swap")];
    p.ttl_secs = 60 * DAY;
    v.propose(v.cp(), By::Owner, Change::Mandate(p)).unwrap();
    v.advance(3 * DAY);
    v.apply(v.client().pending().last().unwrap().id).unwrap();
    let ask = |who: &Address| {
        v.advance(DAY);
        let to = (v.acct.clone(), 1i128, vec![env, who.clone()]).into_val(env);
        run(&v, K::M(0, &key), &one(&v, &bank, "split", to)).map(|_| ())
    };
    for mine in [&shop, &market, &v.haven, &v.acct] {
        ask(mine).unwrap();
    }
    let over = Err(crate::code2(crate::E2::MandateExceeded));
    for other in [&v.thief, &friend] {
        assert_eq!(ask(other), over);
        assert_eq!(v.balance(other), 0);
    }
    // What it lets a contract do in its name is held to the same functions.
    v.advance(DAY);
    let inside = |c: &Address, func: &str| {
        let to = (v.acct.clone(), 1i128, vec![env, shop.clone()]).into_val(env);
        let mut plan = one(&v, &bank, "split", to);
        let mut call = plan.0.get(0).unwrap();
        call.grants = vec![
            env,
            Grant {
                contract: c.clone(),
                func: sym(env, func),
                args: vec![env],
                grants: vec![env],
            },
        ];
        plan.0.set(0, call);
        let r = run(&v, K::M(0, &key), &plan).map(|_| ());
        v.advance(DAY);
        r
    };
    inside(&market, "swap").unwrap();
    assert_eq!(inside(&market, "turn"), over);
    assert_eq!(inside(&bank, "swap"), over);
    // What the agent has signed for says nothing about who comes later, not
    // even with the same plan.
    let to = |who: &Address| {
        let args = (v.acct.clone(), 1i128, vec![env, who.clone()]).into_val(env);
        one(&v, &bank, "split", args)
    };
    in_public(&v, &to(&friend));
    v.advance(DAY);
    let ctx = vec![env, v.w.ctx(&v.acct, "execute", to(&friend).into_val(env))];
    v.check(K::M(0, &key), &ctx).unwrap();
    v.clocks(5, 1);
    run(&v, v.cp(), &to(&friend)).unwrap();
    // New code behind the old address isn't what the owner has agreed to.
    ask(&shop).unwrap();
    turn(env, &bank);
    assert_eq!(ask(&shop), over);
}

/// Runs into `why` and moves nothing.
#[track_caller]
fn stopped(v: &V2, k: K, plan: &Plan, why: crate::E2) {
    let r = run(v, k, plan).map(|_| ()).unwrap_err();
    assert_eq!(r, crate::code2(why), "{why:?}");
    assert_eq!(v.balance(&v.thief), 0);
}

/// The review, first attack. "A known pool pays a stranger at once."
#[test]
fn a_known_bank_pays_no_stranger_at_once() {
    let v = shielded();
    let bank = bank_for(&v.env, &v.token(), &v.acct);
    let to = |who: &Address| {
        let args = (v.acct.clone(), DEPOSIT / 2, who.clone()).into_val(&v.env);
        one(&v, &bank, "withdraw", args)
    };
    stopped(&v, v.cp(), &to(&v.acct), crate::E2::NewDestination);
    assert!(in_public(&v, &to(&v.acct)) >= DAY);
    assert_eq!(BankClient::new(&v.env, &bank).held(&v.acct), DEPOSIT / 2);
    assert!(v.client().familiar(&bank, &sym(&v.env, "withdraw")));

    // The bank and what it does are known now. The thief isn't.
    stopped(&v, v.cp(), &to(&v.thief), crate::E2::NewDestination);
    // Naming the thief somewhere else as well doesn't make them known.
    let mut plan = to(&v.thief);
    plan.1.push_back(Bound {
        asset: v.thief.clone(),
        min_change: 0,
    });
    assert!(run(&v, v.cp(), &plan).is_err());
    assert_eq!(v.balance(&v.thief), 0);
    // An owner who means it can still do it, for everybody to see.
    v.advance(DAY);
    assert!(in_public(&v, &to(&v.thief)) >= DAY);
    assert_eq!(v.balance(&v.thief), DEPOSIT / 2);
    // That was a name in a call, not a payment to them.
    assert!(!v.client().knows(&v.thief));
}

/// However the name is written.
#[test]
fn no_way_of_naming_a_stranger_gets_by() {
    let v = shielded();
    let env = &v.env;
    let bank = bank_for(env, &v.token(), &v.acct);
    let (friend, thief) = (Address::generate(env), Address::generate(env));
    alias(env, &bank, &friend);
    alias(env, &bank, &thief);
    StellarAssetClient::new(env, &v.token())
        .mock_all_auths()
        .set_authorized(&v.acct, &true);
    env.set_auths(&[]);
    for (f, args) in ways(env, &v.acct, 0, &v.acct) {
        // The account itself in another spelling is a new name as well.
        if f != "bridge" && f != "by_name" && f != "by_number" && f != "to_customer" {
            in_public(&v, &one(&v, &bank, f, args));
            v.advance(DAY);
        }
    }
    let known = ["withdraw", "split", "shares", "set_heir"];
    for (f, args) in ways(env, &v.acct, 1, &thief) {
        let r = run(&v, v.cp(), &one(&v, &bank, f, args)).map(|_| ());
        let why = crate::code2(crate::E2::NewDestination);
        assert_eq!(r.unwrap_err(), why, "{f}, known: {}", known.contains(&f));
    }
    assert_eq!(BankClient::new(env, &bank).held(&v.acct), DEPOSIT);
}

/// Before the shield nobody had a day to look. So nothing from then counts.
#[test]
fn what_was_called_without_the_shield_is_still_new() {
    let v = V2::armed();
    let env = &v.env;
    let bank = bank_for(env, &v.token(), &v.acct);
    v.propose(v.cp(), By::Owner, Change::Trust(bank.clone()))
        .unwrap();
    if let Some(p) = v.client().pending().last() {
        v.advance(3 * DAY);
        v.apply(p.id).unwrap();
    }
    let args = (v.acct.clone(), 1i128, v.acct.clone()).into_val(env);
    let plan = one(&v, &bank, "withdraw", args);
    in_public(&v, &plan);
    let friend = Address::generate(env);
    let args = (v.acct.clone(), 1i128, friend).into_val(env);
    let to_friend = one(&v, &bank, "withdraw", args);
    in_public(&v, &to_friend);
    let s = Shield {
        known_only: true,
        trip_percent: 0,
        trip_count: 0,
        witness: vec![env],
        landing: false,
        guardian_code: vec![env],
    };
    v.propose(v.cp(), By::Owner, Change::Shield(s)).unwrap();
    v.advance(DAY);
    stopped(&v, v.cp(), &plan, crate::E2::FirstUse);
    in_public(&v, &plan);
    v.advance(DAY);
    run(&v, v.cp(), &plan).unwrap();
    // The names from then are as new as the functions.
    stopped(&v, v.cp(), &to_friend, crate::E2::NewDestination);
}

/// Nobody has to know which functions are dangerous.
#[test]
fn a_function_that_was_never_used_waits() {
    let v = shielded();
    let bank = bank_for(&v.env, &v.token(), &v.acct);
    let f = |name: &str| one(&v, &bank, name, vec![&v.env, v.acct.into_val(&v.env)]);
    in_public(&v, &f("harvest"));
    run(&v, v.cp(), &f("harvest")).unwrap();
    // It names nobody, and it would lose everything.
    stopped(&v, v.cp(), &f("close_all"), crate::E2::FirstUse);
    // Handing the function to a program with a mandate doesn't get around it.
    let agent = Ed::new(60);
    let give = |func: &str| {
        let mut p = crate::shield::mandate(&v, &agent, &[&v.haven], None);
        p.calls.push_back(Allowed {
            contract: bank.clone(),
            func: sym(&v.env, func),
        });
        v.propose(v.cp(), By::Owner, Change::Mandate(p)).unwrap();
    };
    give("close_all");
    assert!(v.client().mandates().is_empty(), "it has to wait");
    give("harvest");
    assert_eq!(v.client().mandates().len(), 1);
}

/// Given other code, a contract is another contract.
#[test]
fn an_upgrade_starts_from_the_beginning() {
    let v = shielded();
    let bank = bank_for(&v.env, &v.token(), &v.acct);
    let harvest = one(&v, &bank, "harvest", vec![&v.env, v.acct.into_val(&v.env)]);
    in_public(&v, &harvest);
    run(&v, v.cp(), &harvest).unwrap();
    turn(&v.env, &bank);
    stopped(&v, v.cp(), &harvest, crate::E2::FirstUse);
}

/// The review, second attack: one of two keys emptied a position.
#[test]
fn one_quantum_key_calls_nothing_by_itself() {
    let v = V2::armed();
    let bank = bank_for(&v.env, &v.token(), &v.acct);
    let args: Vec<Val> = (v.acct.clone(), DEPOSIT, v.thief.clone()).into_val(&v.env);
    let ctx = vec![&v.env, v.w.ctx(&bank, "withdraw", args.clone())];
    for k in [v.p(), v.c()] {
        assert!(v.call(k, &bank, "withdraw", args.clone()).is_err());
        let e = v.check(k, &ctx).err();
        assert_eq!(e, crate::code2(crate::E2::InsufficientSignature));
    }
    // It still pays within the budget by itself, as before.
    v.pay(v.p(), &v.thief, BUDGET).unwrap();
    assert!(v.pay(v.p(), &v.thief, 1).is_err());
    // Without a shield, both keys together are the owner.
    v.call(v.cp(), &bank, "withdraw", args).unwrap();
}

/// The review, last attack: whoever talked the guardians round.
#[test]
fn probation_holds_for_plans_too() {
    let v = shielded_with(|s| (s.known_only, s.landing) = (false, true));
    let bank = bank_for(&v.env, &v.token(), &v.acct);
    let new = Pq::new(30);
    v.recover(&[0, 1], &new, None).unwrap();
    v.advance(2 * DAY);
    v.anyone("recovery_execute", ()).unwrap();
    assert!(v.client().probation().is_some());
    for (f, args) in ways(&v.env, &v.acct, DEPOSIT, &v.thief) {
        let r = run(&v, K::P(&new), &one(&v, &bank, f, args)).map(|_| ());
        assert!(r.is_err(), "{f}");
    }
    let args = (v.acct.clone(), DEPOSIT, v.thief.clone()).into_val(&v.env);
    let steal = one(&v, &bank, "withdraw", args);
    stopped(&v, K::P(&new), &steal, crate::E2::OnProbation);
}

/// What a contract keeps for us and calls a balance is weighed, asked or not.
#[test]
fn a_share_is_worth_something_too() {
    let v = shielded();
    let share = v.env.register(Share, ());
    let c = ShareClient::new(&v.env, &share);
    c.mint(&v.acct, &500);
    let redeem = |n: i128, bound: Option<i128>| {
        let args = (v.acct.clone(), n).into_val(&v.env);
        let mut plan = one(&v, &share, "redeem", args);
        if let Some(min_change) = bound {
            let asset = share.clone();
            plan.1.push_back(Bound { asset, min_change });
        }
        plan
    };
    in_public(&v, &redeem(0, None));
    assert_eq!(v.client().holdings(), vec![&v.env, share.clone()]);
    // The function is known. That it takes everything and gives nothing isn't.
    stopped(&v, v.cp(), &redeem(500, None), crate::E2::EffectBound);
    // Said openly, it is more than any budget allows at once.
    stopped(&v, v.cp(), &redeem(500, Some(-500)), crate::E2::UseQueue);
    assert_eq!(c.balance(&v.acct), 500);
}

/// The list of what is weighed. Nothing on it that isn't there, and nobody can
/// push off what was there first.
#[test]
fn what_is_weighed_is_what_it_has() {
    let v = shielded();
    let env = &v.env;
    let none = one(&v, &env.register(Share, ()), "redeem", {
        (v.acct.clone(), 0i128).into_val(env)
    });
    in_public(&v, &none);
    assert!(v.client().holdings().is_empty());
    let more = |n: usize| {
        let mut plan: Plan = (vec![env], vec![env]);
        for _ in 0..n {
            let share = env.register(Share, ());
            ShareClient::new(env, &share).mint(&v.acct, &5);
            let args = (v.acct.clone(), 0i128).into_val(env);
            plan.0.append(&one(&v, &share, "redeem", args).0);
        }
        env.cost_estimate().budget().reset_unlimited();
        in_public(&v, &plan);
        Vec::from_iter(env, plan.0.iter().map(|c| c.contract))
    };
    let mut first = more(7);
    let next = more(7);
    first.append(&next.slice(..5));
    assert_eq!(v.client().holdings(), first);
}

/// A trusted contract beside it makes nobody else trusted.
#[test]
fn a_plan_waits_for_the_least_known_in_it() {
    let v = shielded();
    let env = &v.env;
    let bank = || bank_for(env, &v.token(), &v.acct);
    let (trusted, known, strange) = (bank(), bank(), bank());
    v.propose(v.cp(), By::Owner, Change::Trust(trusted.clone()))
        .unwrap();
    v.advance(3 * DAY);
    v.apply(v.client().pending().last().unwrap().id).unwrap();
    let harvest = |banks: &[&Address], out: i128| {
        let mut plan: Plan = (vec![env], vec![env]);
        for b in banks {
            let me = vec![env, v.acct.into_val(env)];
            plan.0.append(&one(&v, b, "harvest", me).0);
        }
        plan.1.push_back(Bound {
            asset: v.token(),
            min_change: -out,
        });
        plan
    };
    let familiar = |b: &Address| v.client().familiar(b, &sym(env, "harvest"));
    assert!(!familiar(&known));
    in_public(&v, &harvest(&[&trusted, &known], 1));
    assert!(familiar(&known) && familiar(&trusted) && !familiar(&strange));
    let most = v.mine() * 2 / 3;
    let wait = |banks: &[&Address]| {
        v.own(v.cp(), "queue_execute", harvest(banks, most))
            .unwrap();
        let q = v.client().queue().last().unwrap();
        v.own(v.cp(), "cancel", (By::Owner, q.id)).unwrap();
        q.ready.secs - v.now()
    };
    assert_eq!(wait(&[&trusted]), DAY / 4);
    assert_eq!(wait(&[&trusted, &known]), 3 * DAY);
    assert_eq!(wait(&[&trusted, &strange]), 3 * DAY);
}

/// A name may hide deeper than the account looks. Then it is a stranger's.
#[test]
fn what_cant_be_read_is_never_known() {
    let v = shielded();
    let env = &v.env;
    let bank = bank_for(env, &v.token(), &v.acct);
    let harvest = |who: Val| one(&v, &bank, "harvest", vec![env, who]);
    in_public(&v, &harvest(v.acct.to_val()));
    v.advance(DAY);
    run(&v, v.cp(), &harvest(v.acct.to_val())).unwrap();
    let mut deep: Val = v.acct.to_val();
    for _ in 0..12 {
        deep = vec![env, deep].into_val(env);
    }
    stopped(&v, v.cp(), &harvest(deep), crate::E2::NewDestination);
}

// ---- the guard ---------------------------------------------------------------

/// A guarded account with money in a bank that the owner has listed.
struct Banked {
    g: Guarded,
    bank: Address,
}

impl Banked {
    fn new(change: impl FnOnce(&Guarded, &mut Perimeter)) -> Self {
        let g = Guarded::new(|g, p| {
            let bank = bank_for(g.env(), &g.w.token, &g.acct);
            p.callable.push_back(bank);
            change(g, p);
        });
        let p = g.client().perimeter(&g.acct).unwrap();
        let bank = p.callable.last().unwrap();
        BankClient::new(g.env(), &bank).credit(&g.acct, &g.w.token, &DEPOSIT);
        Banked { g, bank }
    }
    fn call(&self, f: &str, args: Vec<Val>) -> CallResult {
        self.g.call(0, E, &self.bank, f, args, &[])
    }
    fn why(&self, f: &str, args: Vec<Val>) -> u32 {
        self.g.why(|| self.call(f, args))
    }
    /// Announced, and done a day later.
    fn in_public(&self, f: &str, args: Vec<Val>) {
        let call = self.g.call_of(&self.bank, f, args.clone());
        self.g.announce(E, &call).unwrap();
        self.g.wait(quanta_tests::guarded::DAY);
        self.call(f, args).unwrap();
    }
    fn held(&self) -> i128 {
        BankClient::new(self.g.env(), &self.bank).held(&self.g.acct)
    }
}

/// The review, third attack: every key of the owner, and a listed pool.
#[test]
fn a_listed_bank_pays_no_stranger_at_once() {
    let b = Banked::new(|_, _| {});
    let (g, env) = (&b.g, b.g.env());
    let to = |who: &Address| -> Vec<Val> { (g.acct.clone(), 100i128, who.clone()).into_val(env) };
    // Known contract, known payee, and still it waits once.
    assert_eq!(b.why("withdraw", to(&g.alice)), G::UnknownContract as u32);
    b.in_public("withdraw", to(&g.alice));
    b.call("withdraw", to(&g.acct)).unwrap();
    assert_eq!(b.held(), DEPOSIT - 200);
    let (thief, before) = (Address::generate(env), b.held());
    alias(env, &b.bank, &thief);
    for (f, args) in ways(env, &g.acct, 100, &thief) {
        g.familiar(&b.bank, f);
        assert_eq!(b.why(f, args), G::NewPayee as u32, "{f}");
    }
    assert_eq!((b.held(), g.holds(&thief)), (before, 0));
    // Named in public once, they are known, but only as somebody to be named.
    b.in_public("withdraw", to(&g.thief));
    b.call("withdraw", to(&g.thief)).unwrap();
    let e = g.why(|| g.pay(E, &g.thief, 1));
    assert_eq!(e, G::NewPayee as u32);
}

/// It doesn't help that the owner doesn't care whom they pay.
#[test]
fn without_a_list_of_payees_a_bank_still_asks() {
    let b = Banked::new(|_, p| p.known_only = false);
    b.g.familiar(&b.bank, "withdraw");
    b.g.pay(E, &b.g.thief, 1).unwrap();
    let args = (b.g.acct.clone(), DEPOSIT, b.g.thief.clone()).into_val(b.g.env());
    assert_eq!(b.why("withdraw", args), G::NewPayee as u32);
}

#[test]
fn a_listed_contract_with_other_code_waits_again() {
    let b = Banked::new(|_, _| {});
    let me: Vec<Val> = vec![b.g.env(), b.g.acct.into_val(b.g.env())];
    b.in_public("harvest", me.clone());
    b.call("harvest", me.clone()).unwrap();
    assert_eq!(
        b.why("close_all", me.clone()),
        G::UnknownContract as u32,
        "another function"
    );
    let harvest = b.g.call_of(&b.bank, "harvest", me);
    assert!(b.g.client().preview(&b.g.acct, &harvest).now);
    turn(b.g.env(), &b.bank);
    let p = b.g.client().preview(&b.g.acct, &harvest);
    assert_eq!((p.now, p.reason), (false, G::UnknownContract as u32));
}

/// The review, fourth attack. An agent with one function of a pool.
#[test]
fn an_agent_names_nobody_outside_its_mandate() {
    let g = Guarded::new(|_, p| p.known_only = false);
    let env = g.env();
    let bank = bank_for(env, &g.w.token, &g.acct);
    let mut m = g.mandate();
    let f = |c: &Address, f: &str| Function {
        contract: c.clone(),
        func: sym(env, f),
    };
    let names = ways(env, &g.acct, 1, &g.acct);
    m.functions = Vec::from_iter(env, names.iter().skip(1).map(|(n, _)| f(&bank, n)));
    let market = env.register(drill_market::DrillMarket, ());
    m.functions.push_front(f(&market, "swap"));
    g.hire(E, m);
    let ask = |f: &str, args: Vec<Val>| g.call(1, &[Key::Agent], &bank, f, args, &[]);
    let (thief, friend) = (Address::generate(env), Address::generate(env));
    alias(env, &bank, &thief);
    alias(env, &bank, &friend);
    for (f, args) in ways(env, &g.acct, 1, &thief) {
        let e = g.why(|| ask(f, args));
        let why = match f {
            "withdraw" => G::MandateCall,
            _ => G::MandatePayee,
        };
        assert_eq!(e, why as u32, "{f}");
    }
    let to = |who: &Address| (g.acct.clone(), 1i128, vec![env, who.clone()]).into_val(env);
    ask("split", to(&g.acct)).unwrap();
    ask("split", to(&g.alice)).unwrap();
    // Somebody the owner pays is still nobody to the agent.
    g.announce(E, &g.payment(&friend, 1)).unwrap();
    g.wait(quanta_tests::guarded::DAY);
    g.pay(E, &friend, 1).unwrap();
    for (f, args) in ways(env, &g.acct, 1, &friend).into_iter().skip(1) {
        let e = g.why(|| ask(f, args));
        assert_eq!(e, G::MandatePayee as u32, "{f}");
    }
    assert_eq!(g.holds(&thief), 0);
    // The same function in other code isn't what the owner has agreed to.
    turn(env, &market);
    let t = g.w.token.clone();
    let swap = (g.acct.clone(), t.clone(), t, 0i128).into_val(env);
    let e = g.why(|| g.call(1, &[Key::Agent], &market, "swap", swap, &[]));
    assert_eq!(e, G::MandateCall as u32, "upgraded");
}

/// An allowance is a payment that comes later.
#[test]
fn an_agent_gets_no_other_function_of_its_money() {
    let g = Guarded::plain();
    let env = g.env();
    let mut m = g.mandate();
    m.functions = vec![
        env,
        Function {
            contract: g.w.token.clone(),
            func: sym(env, "burn_from"),
        },
    ];
    let i = quanta_guard::Install {
        threshold: 1,
        perimeter: vec![env],
        mandate: vec![env, m.clone()],
    };
    env.mock_all_auths();
    let args = g.rule_args(vec![env, g.agent.clone()], i);
    let call = g.call_of(&g.acct, "add_context_rule", args.clone());
    env.set_auths(&[]);
    g.announce(E, &call).unwrap();
    g.wait(7 * quanta_tests::guarded::DAY);
    let e = g.why(|| g.own(E, "add_context_rule", args));
    assert_eq!(e, G::InvalidSetup as u32);
    // Another token, which has a budget.
    m.token = g.w.other_token.clone();
    g.hire(E, m);
    let args = (g.acct.clone(), g.acct.clone(), 1i128).into_val(env);
    let e = g.why(|| g.call(1, &[Key::Agent], &g.w.token, "burn_from", args, &[]));
    assert_eq!(e, G::MandateCall as u32);
}

/// The review, fifth attack: a token contract called USDC was "something else".
#[test]
fn a_token_that_only_says_it_is_usdc() {
    let g = Guarded::plain();
    let env = g.env();
    let coin = |name: &str| env.register(Coin, (String::from_str(env, name),));
    let class = |a: &Address| g.passport().look(a) as u32;
    let before = coin("USDC");
    assert_eq!(class(&before), 0, "nobody has vouched for a real one yet");
    let real = asset(env, "USDC", &[1; 32]);
    let usdc = g.vouch(&real, asset_passport::Opinion::Vouch, 2);
    assert_eq!(class(&usdc), 1);
    for (name, is) in [
        ("USDC", 3),
        ("usdc", 3),
        ("U5DC", 3),
        // A Cyrillic С, a full-width C, and a space of no width.
        ("USD\u{421}", 3),
        ("USD\u{ff23}", 3),
        ("USDC\u{200b}", 3),
        ("AQUA", 0),
        ("USDC by Circle", 2),
    ] {
        assert_eq!(class(&coin(name)), is, "{name}");
    }
    assert_eq!(class(&sac(env, &asset(env, "USDC", &[2; 32]))), 3);
    // Somebody's account isn't asked what it is called, and pays no fee for it.
    assert_eq!(class(&account(env, [5; 32])), 0);
}

/// The review, sixth attack: "a breaker at 80 lets 100 leave".
#[test]
fn a_breaker_at_80_lets_80_leave() {
    let g = Guarded::new(|_, p| p.trip_percent = 80);
    g.pay(E, &g.alice, 71).unwrap();
    let e = g.why(|| g.pay(E, &g.alice, 29));
    assert_eq!((e, g.holds(&g.alice)), (G::OverBudget as u32, 71));
    g.pay(E, &g.alice, 9).unwrap();
    assert_eq!(g.holds(&g.alice), 80);
    let e = g.why(|| g.pay(E, &g.alice, 1));
    assert_eq!(e, G::Frozen as u32);
}

/// And two budgets aren't two lines.
#[test]
fn all_tokens_have_one_line() {
    let g = Guarded::new(|g, p| {
        p.trip_percent = 80;
        p.budgets.push_back(quanta_guard::Cap {
            token: g.w.other_token.clone(),
            per_day: 1_000,
        });
    });
    let other = g.w.other_token.clone();
    g.pay(E, &g.alice, 40).unwrap();
    // 40 of a hundred there, and 41 of a hundred here.
    let e = g.why(|| g.pay_token(0, E, &other, &g.alice, 410));
    assert_eq!(e, G::OverBudget as u32);
    g.pay_token(0, E, &other, &g.alice, 400).unwrap();
    let e = g.why(|| g.pay(E, &g.alice, 1));
    assert_eq!(e, G::Frozen as u32);
}

/// A tag belongs to its account. Copied, it can't be opened with the secret
/// that somebody has already shown.
#[test]
fn a_tag_works_for_one_account() {
    let (a, b) = (
        Guarded::new(|_, _| {}),
        Guarded::new(|g, _| {
            // Not the same address as `a`, although it is another ledger.
            g.env().register(Bank, ());
        }),
    );
    let env = b.env();
    let mut m = b.mandate();
    let copied = a.secret_tag(b"secret").to_array();
    assert_ne!(copied, m.tag.to_array(), "two accounts, one secret");
    m.tag = BytesN::from_array(env, &copied);
    b.hire(E, m);
    b.pay_token(1, &[Key::Agent], &b.w.token, &b.alice, 1)
        .unwrap();
    let secret = Bytes::from_slice(env, b"secret");
    let r = b.client().try_trip_wire(&b.acct, &1, &secret);
    assert_eq!(r, Err(Ok(G::WrongSecret)));
}

// ---- the vault ---------------------------------------------------------------

/// The same for people who sign for each other: one approver isn't enough for
/// a name or a function that the vault has never seen.
#[test]
fn a_vault_asks_its_admins_about_names_and_first_calls() {
    let t = crate::vault::banked(|e, usd, at| {
        let bank = bank_for(e, usd, at);
        let share = e.register(Share, ());
        ShareClient::new(e, &share).mint(at, &500);
        std::vec![bank, share]
    });
    let e = t.env();
    let (bank, share) = (&t.listed()[0], &t.listed()[1]);
    let plan = |c: &Address, f: &str, args: Vec<Val>| quanta_vault::Plan {
        calls: vec![
            e,
            VGrant {
                contract: c.clone(),
                func: sym(e, f),
                args,
                grants: vec![e],
            },
        ],
        bounds: Vec::<VBound>::new(e),
    };
    let me = t.at();
    let to = |who: &Address| (me.clone(), 100i128, who.clone()).into_val(e);
    assert!(t.admins(&plan(bank, "withdraw", to(&me))));
    t.in_public(&plan(bank, "withdraw", to(&me)));
    assert!(!t.admins(&plan(bank, "withdraw", to(&me))));
    // Another contract of the list is nobody new, even if it was never named.
    assert!(!t.admins(&plan(bank, "withdraw", to(share))));
    let thief = Address::generate(e);
    for (f, args) in ways(e, &me, 100, &thief) {
        assert!(t.admins(&plan(bank, f, args)), "{f}");
    }
    // A name may hide deeper than the vault looks. Then that is the reason.
    let mut deep: Val = me.to_val();
    for _ in 0..8 {
        deep = vec![e, deep].into_val(e);
    }
    let args = vec![e, me.to_val(), 100i128.into_val(e), deep];
    assert!(t.admins(&plan(bank, "withdraw", args)));
    assert!(t.admins(&plan(bank, "close_all", vec![e, me.into_val(e)])));
    // What it holds of a contract that it calls is weighed.
    t.in_public(&plan(share, "redeem", (me.clone(), 0i128).into_val(e)));
    let all = plan(share, "redeem", (me.clone(), 500i128).into_val(e));
    assert!(!t.admins(&all));
    assert_eq!(t.try_run(&all), Err(quanta_vault::VaultError::Broken));
    // New code behind an old name: also what it did before has to wait again.
    assert!(!t.admins(&plan(bank, "withdraw", to(&me))));
    turn(e, bank);
    assert!(t.admins(&plan(bank, "withdraw", to(&me))));
    let me: Vec<Val> = vec![e, me.into_val(e)];
    assert!(t.admins(&plan(bank, "harvest", me)));
}

// ---- a thief who tries everything ----------------------------------------------

/// What came out for the thief, and what they may still take later.
fn loot(env: &Env, bank: &Address, token: &Address, who: &Address, thief: &Address) -> i128 {
    let c = BankClient::new(env, bank);
    let later = c.heir(who).as_ref() == Some(thief);
    TokenClient::new(env, token).balance(thief) + if later { DEPOSIT } else { 0 }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(
        std::env::var("PROPTEST_CASES").map_or(24, |n| n.parse().unwrap())
    ))]

    /// Every key of the owner is stolen, and the account has used everything
    /// that the bank can do, for a friend. Until somebody has had a day to look,
    /// the thief gets nothing: not directly, not through the bank, and no right
    /// to anything either.
    #[test]
    fn a_thief_with_every_key_has_nothing_before_the_day_is_over(
        tries in proptest::collection::vec((0usize..12, 0i128..200, any::<bool>()), 1..14)
    ) {
        let b = Banked::new(|_, p| p.trip_percent = 0);
        let (g, env) = (&b.g, b.g.env());
        let (friend, thief) = (Address::generate(env), Address::generate(env));
        alias(env, &b.bank, &friend);
        alias(env, &b.bank, &thief);
        for (f, _) in ways(env, &g.acct, 0, &friend) {
            g.familiar(&b.bank, f);
        }
        for (kind, amount, through) in tries {
            let mut all: std::vec::Vec<(Address, &str, Vec<Val>)> = ways(env, &g.acct, amount, &thief)
                .into_iter()
                .map(|(f, a)| (b.bank.clone(), f, a))
                .collect();
            let token = g.w.token.clone();
            all.push((token.clone(), "transfer", (g.acct.clone(), thief.clone(), amount).into_val(env)));
            let until = env.ledger().sequence() + 100;
            all.push((token.clone(), "approve", (g.acct.clone(), thief.clone(), amount, until).into_val(env)));
            all.push((token, "transfer", (g.acct.clone(), MuxedAddress::new(&thief, 9u64), amount).into_val(env)));
            all.push((b.bank.clone(), "close_all", vec![env, g.acct.into_val(env)]));
            let (at, f, args) = all[kind].clone();
            // Announcing it is allowed. It only doesn't help yet.
            let _ = g.announce(E, &g.call_of(&at, f, args.clone()));
            g.wait(60);
            let r = if through {
                g.execute(E, &at, f, args, &[])
            } else {
                g.call(0, E, &at, f, args, &[])
            };
            let empty = amount == 0 && (f == "approve" || f == "transfer");
            prop_assert!(r.is_err() || empty, "{f}");
            prop_assert_eq!(loot(env, &b.bank, &g.w.token, &g.acct, &thief), 0);
            prop_assert_eq!(b.held(), DEPOSIT);
        }
        let left = TokenClient::new(env, &g.w.token).allowance(&g.acct, &thief);
        prop_assert_eq!(left, 0);
    }

    /// The same with the shield of version 2, where plans have several calls.
    #[test]
    fn a_thief_with_every_key_gets_no_plan_through(
        plans in proptest::collection::vec(
            proptest::collection::vec((0usize..8, 0i128..200, any::<bool>()), 1..5), 1..5)
    ) {
        let v = shielded();
        let env = &v.env;
        let bank = bank_for(env, &v.token(), &v.acct);
        let (friend, thief) = (Address::generate(env), Address::generate(env));
        alias(env, &bank, &friend);
        alias(env, &bank, &thief);
        // The friend is known by every name they have.
        let honest: std::vec::Vec<Call> = ways(env, &v.acct, 0, &friend)
            .into_iter()
            .map(|(f, args)| one(&v, &bank, f, args).0.get(0).unwrap())
            .collect();
        in_public(&v, &(Vec::from_iter(env, honest), vec![env]));
        for plan in plans {
            let bad = plan.iter().any(|(_, _, to_thief)| *to_thief);
            let calls = plan.iter().map(|(kind, n, to_thief)| {
                let to = if *to_thief { &thief } else { &friend };
                let (f, args) = ways(env, &v.acct, *n, to)[*kind].clone();
                one(&v, &bank, f, args).0.get(0).unwrap()
            });
            let plan = (Vec::from_iter(env, calls), vec![env]);
            let before = BankClient::new(env, &bank).held(&v.acct);
            let r = run(&v, v.cp(), &plan);
            prop_assert_eq!(r.is_err(), bad, "{:?}", r);
            if bad {
                prop_assert_eq!(BankClient::new(env, &bank).held(&v.acct), before);
            }
            prop_assert_eq!(loot(env, &bank, &v.token(), &v.acct, &thief), 0);
        }
    }
}
