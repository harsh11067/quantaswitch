//! `qs-verify` against the guard. The program reads the raw request and the raw
//! ledger with its own code; the contract is asked what it sees. They have to
//! name the same dangers, or the account would refuse an honest co-signature,
//! or worse, the program would call something harmless that isn't.

use asset_passport::Opinion;
use drill_market::DrillMarket;
use oz_types::Signer;
use policy_kernel::flag;
use proptest::{
    prelude::*,
    strategy::ValueTree,
    test_runner::{Config, RngAlgorithm, TestRng, TestRunner},
};
use qs_verify::{
    chain::{Chain, Moment, Source},
    decode,
    guarded::{danger, explain, Firewall, Known},
    meaning::Report,
    sign::{join, owners_signed, shared, Key as Seed},
    value::Entry,
};
use quanta_guard::{Cap, GuardError as G};
use quanta_tests::{guarded::*, CallResult};
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, MuxedAddress as _},
    vec,
    xdr::{self, Limits, ReadXdr, WriteXdr},
    Address, Bytes, BytesN, Env, IntoVal, Map, MuxedAddress, String as SorobanString, Symbol,
    TryFromVal, Val, Vec, U256,
};
use std::{collections::HashMap, rc::Rc, string::ToString, vec::Vec as StdVec};

const BOTH: &[Key] = &[Key::Ed, Key::Pq];

/// The ledger of a test, as an operator of the network would serve it.
struct Ledger {
    name: &'static str,
    entries: Rc<HashMap<StdVec<u8>, StdVec<u8>>>,
    now: Moment,
}
impl Source for Ledger {
    fn name(&self) -> &str {
        self.name
    }
    fn entries(&self, keys: &[StdVec<u8>]) -> Result<StdVec<Option<StdVec<u8>>>, String> {
        Ok(keys.iter().map(|k| self.entries.get(k).cloned()).collect())
    }
    fn latest(&self) -> Result<Moment, String> {
        Ok(self.now)
    }
}

fn chain(g: &Guarded) -> Chain {
    let raw = |x: &dyn Fn() -> Result<StdVec<u8>, xdr::Error>| x().unwrap();
    let snapshot = g.env().to_ledger_snapshot();
    let entries: HashMap<_, _> = snapshot
        .ledger_entries
        .iter()
        .map(|(k, (e, _))| {
            (
                raw(&|| k.to_xdr(Limits::none())),
                raw(&|| e.data.to_xdr(Limits::none())),
            )
        })
        .collect();
    let mut entries: HashMap<_, _> = entries;
    // The contracts of these tests are Rust, not Wasm, so the ledger holds a
    // placeholder for them. This is a real program without `symbol`.
    for e in entries.values_mut() {
        let data = xdr::LedgerEntryData::from_xdr(&*e, Limits::none()).unwrap();
        if let xdr::LedgerEntryData::ContractCode(mut c) = data {
            if !c.code.starts_with(b"\0asm") {
                c.code = b"\0asm\x01\0\0\0".try_into().unwrap();
                *e = raw(&|| xdr::LedgerEntryData::ContractCode(c.clone()).to_xdr(Limits::none()));
            }
        }
    }
    let now = Moment {
        secs: g.env().ledger().timestamp(),
        ledger: g.env().ledger().sequence(),
    };
    let entries = Rc::new(entries);
    let source = |name| -> Box<dyn Source> {
        Box::new(Ledger {
            name,
            entries: entries.clone(),
            now,
        })
    };
    Chain::new(
        std::vec![source("https://a.example/"), source("https://b.example/")],
        false,
    )
    .unwrap()
}

fn network(g: &Guarded) -> [u8; 32] {
    g.env().ledger().network_id().to_array()
}

fn read(g: &Guarded, chain: &Chain, raw: &[u8]) -> (Entry, Firewall, Report) {
    let e = decode(raw, &network(g)).unwrap();
    let rule = shared(&e).unwrap().rules[0];
    let fire = Firewall::read(chain, &e.account, rule).unwrap().unwrap();
    let report = {
        let known = Known::gather(chain, &e, &fire, &[]).unwrap();
        explain(&e, &known)
    };
    (e, fire, report)
}

/// An account that has seen something: money spent today, a payee it remembers,
/// a list, and assets that people do and don't vouch for.
/// A token that isn't a Stellar asset, and keeps its name where such tokens do.
#[contract]
struct Coin;

#[contractimpl]
impl Coin {
    pub fn __constructor(env: Env, symbol: SorobanString) {
        let meta = Map::from_array(&env, [(Symbol::new(&env, "symbol"), symbol)]);
        let key = Symbol::new(&env, "METADATA");
        env.storage().instance().set(&key, &meta);
    }
    pub fn symbol(env: Env) -> SorobanString {
        let key = Symbol::new(&env, "METADATA");
        let m: Map<Symbol, SorobanString> = env.storage().instance().get(&key).unwrap();
        m.get(Symbol::new(&env, "symbol")).unwrap()
    }
}

struct Town {
    g: Guarded,
    places: StdVec<Address>,
    people: StdVec<Val>,
}

fn town() -> Town {
    let g = Guarded::new(|g, p| {
        p.witness = g.watched_by(flag::ALL);
        p.passport = Some(g.passport.clone());
        let market = |_| g.env().register(DrillMarket, ());
        p.callable = Vec::from_iter(g.env(), (0..2).map(market));
        p.trip_percent = 90;
        p.budgets.push_back(Cap {
            token: g.w.other_token.clone(),
            per_day: 7,
        });
    });
    let env = g.env();
    let real = asset(env, "USDC", &[1; 32]);
    let usdc = sac(env, &real);
    let fake = sac(env, &asset(env, "U5DC", &[2; 32]));
    let quiet = sac(env, &asset(env, "AQUA", &[3; 32]));
    let warned = asset(env, "SCAM", &[4; 32]);
    let scam = sac(env, &warned);
    g.vouch(&real, Opinion::Vouch, 2);
    g.vouch(&warned, Opinion::Warn, 2);
    let half = asset(env, "HALF", &[5; 32]);
    let disputed = sac(env, &half);
    g.vouch(&half, Opinion::Vouch, 1);
    // One attester covers for a fake, and two mean different issuers.
    let copy = asset(env, "USDC", &[6; 32]);
    let covered = sac(env, &copy);
    g.vouch(&copy, Opinion::Vouch, 1);
    let two = asset(env, "TWO", &[7; 32]);
    let split = sac(env, &two);
    g.vote(&two, Opinion::Vouch, "one.example", 0..1);
    g.vote(&two, Opinion::Vouch, "two.example", 1..2);
    // Verified once, and doubted since.
    let old = asset(env, "OLD", &[8; 32]);
    let doubted = sac(env, &old);
    g.vouch(&old, Opinion::Vouch, 2);
    g.vouch(&old, Opinion::Warn, 1);
    let xlm = sac(env, &soroban_sdk::Bytes::from_array(env, &[0; 4]));

    let coin = |name: &str| env.register(Coin, (SorobanString::from_str(env, name),));
    let coins = ["GOLD", "USDC", "USD\u{421}", "A long name for a coin"].map(coin);

    // Two contracts are listed, and one of them has been used.
    let listed = g.client().perimeter(&g.acct).unwrap().callable;
    let market = listed.get(0).unwrap();
    for f in ["swap", "transfer", "burn", "set_admin", "execute"] {
        g.familiar(&market, f);
    }

    // Somebody becomes known by an announcement.
    let friend = Address::generate(env);
    let w = |flags| [Key::Ed, Key::Witness(flags)];
    g.announce(&w(127), &g.payment(&friend, 3)).unwrap();
    g.wait(DAY);
    g.pay(&w(127), &friend, 3).unwrap();
    g.pay(&w(0), &g.alice, 40).unwrap();
    let known = |n: u8| BytesN::from_array(env, &[n; 32]);
    for n in 1..4u8 {
        let text = SorobanString::from_bytes(env, &[n; 32]);
        let number = U256::from_be_bytes(env, &known(n).into());
        g.names(&[
            known(n).into_val(env),
            text.into_val(env),
            number.into_val(env),
        ]);
    }
    g.names(&[
        friend.into_val(env),
        quiet.into_val(env),
        fake.into_val(env),
    ]);
    let base = Address::from_str(
        env,
        "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
    );
    let addresses = [
        &g.acct,
        &g.guard,
        &g.alice,
        &g.haven,
        &g.thief,
        &friend,
        &base,
        &usdc,
        &fake,
        &quiet,
        &scam,
        &disputed,
        &covered,
        &split,
        &doubted,
        &xlm,
        &g.w.token,
        &g.w.other_token,
        &g.attesters[0],
        &g.guardian.0,
    ];
    let mut people: StdVec<Val> = addresses.iter().map(|a| a.into_val(env)).collect();
    for a in coins.iter().chain(std::slice::from_ref(&market)) {
        people.push(a.into_val(env));
    }
    people.push(MuxedAddress::new(&base, 7u64).into_val(env));
    let places = std::vec![
        g.w.token.clone(),
        g.w.other_token.clone(),
        usdc,
        market.clone(),
        market,
        listed.get(1).unwrap(),
        g.attesters[1].clone(),
        g.acct.clone(),
        g.guard.clone(),
    ];
    Town { g, places, people }
}

/// Numbers from which a request is made. Every value means something.
type Dice = (usize, usize, StdVec<(usize, usize)>, usize, usize);

const NAMES: [&str; 21] = [
    "transfer",
    "transfer",
    "transfer_from",
    "burn",
    "approve",
    "burn_from",
    "increase_allowance",
    "set_admin",
    "swap",
    "execute",
    "upgrade",
    "add_signer",
    "add_context_rule",
    "cancel",
    "stop",
    "revoke",
    "set",
    "announce",
    "back",
    "thaw",
    "uninstall",
];

impl Town {
    /// For a failure: a value in words.
    fn says(&self, v: Val) -> String {
        let v = xdr::ScVal::try_from_val(self.g.env(), &v).unwrap();
        format!("{v:?}")
    }

    fn value(&self, kind: usize, n: usize, depth: usize) -> Val {
        let env = self.g.env();
        let who = |n: usize| self.people[n % self.people.len()];
        let amounts = [0i128, 1, 7, 8, 60, 61, 100, 101, -1, i128::MAX, i128::MIN];
        let p = || self.g.client().perimeter(&self.g.acct).unwrap();
        if kind == 99 {
            // One of the assets, some of which it has met before.
            return self.people[7 + n % 4];
        }
        // Bytes, text and numbers: three of each are known, others aren't.
        let id = [n as u8 % 8; 32];
        match kind % 20 {
            0..=4 => who(n),
            5 | 6 => self.g.acct.into_val(env),
            7..=9 => amounts[n % amounts.len()].into_val(env),
            10 => (n as u32 % 9_000 * 1_000).into_val(env),
            11 => Val::VOID.into(),
            12 if depth > 0 => vec![env, self.value(n, n / 7, depth - 1), who(n)].into_val(env),
            13 if depth > 0 => {
                Map::from_array(env, [(1u32, self.value(n, n / 5, depth - 1))]).into_val(env)
            }
            14 if depth > 0 => Map::from_array(env, [(who(n), 1u32)]).into_val(env),
            16 if n.is_multiple_of(5) => Bytes::new(env).into_val(env),
            16 => BytesN::from_array(env, &id).into_val(env),
            17 if n.is_multiple_of(5) => SorobanString::from_str(env, "").into_val(env),
            17 => SorobanString::from_bytes(env, &id).into_val(env),
            18 => U256::from_be_bytes(env, &Bytes::from_array(env, &id)).into_val(env),
            19 => Symbol::new(env, &"abcdefghijklmnopqrstuvwxyz012"[..23 + n % 6]).into_val(env),
            15 => {
                let mut p = p();
                p.pay_days += n as u32 % 3;
                p.known_only = n.is_multiple_of(2);
                p.into_val(env)
            }
            _ => Symbol::new(env, NAMES[n % NAMES.len()]).into_val(env),
        }
    }

    /// Mostly the shapes that mean something, sometimes anything.
    fn call(&self, d: &Dice) -> (Address, &'static str, Vec<Val>) {
        let env = self.g.env();
        let (at, name, list, shape, _) = d;
        let name = NAMES[name % NAMES.len()];
        let mut args: StdVec<Val> = list.iter().map(|(k, n)| self.value(*k, *n, 4)).collect();
        let kinds: &[usize] = match name {
            "transfer" => &[5, 0, 7],
            "transfer_from" => &[0, 5, 0, 7],
            "burn" => &[5, 7],
            "swap" => &[5, 99],
            "approve" => &[5, 0, 7, 10],
            "set" => &[5, 15],
            "revoke" | "back" | "thaw" | "stop" => &[5, 0],
            _ => &[],
        };
        if shape % 4 != 0 {
            args.truncate(kinds.len());
            for (i, k) in kinds.iter().enumerate() {
                let n = list.get(i).map_or(i, |l| l.1);
                let v = self.value(*k, n, 0);
                if i < args.len() {
                    args[i] = v;
                } else {
                    args.push(v);
                }
            }
        }
        let at = match name {
            "set" | "revoke" | "announce" | "cancel" | "back" if shape % 5 != 0 => &self.g.guard,
            "upgrade" | "add_signer" | "add_context_rule" if shape % 5 != 0 => &self.g.acct,
            _ => &self.places[at % self.places.len()],
        };
        (at.clone(), name, Vec::from_iter(env, args))
    }
}

/// What both of them say about one request. `None`: the contract stops instead
/// of answering, so the request is refused, whatever anybody else says.
fn compare(t: &Town, chain: &Chain, d: &Dice) -> (Option<u32>, u32) {
    let (g, env) = (&t.g, t.g.env());
    let (at, name, args) = t.call(d);
    let call = g.call_of(&at, name, args.clone());
    let run = |at: &Address, name: &str, args: &Vec<Val>| -> Vec<Val> {
        (at.clone(), Symbol::new(env, name), args.clone()).into_val(env)
    };
    let preview = |call: &quanta_guard::Call| match g.client().try_preview(&g.acct, call) {
        Ok(Ok(p)) => Some(p.flags),
        _ => None,
    };
    let (tree, theirs) = match d.4 % 4 {
        // As it is
        0 | 1 => (
            g.w.invocation(&at, name, &args, std::vec![]),
            preview(&call),
        ),
        // Through the account
        2 => {
            let all = run(&at, name, &args);
            let seen = preview(&g.call_of(&g.acct, "execute", all.clone()));
            (g.w.invocation(&g.acct, "execute", &all, std::vec![]), seen)
        }
        // Announced. What is announced isn't unwrapped a second time.
        _ => {
            let args: Vec<Val> = (g.acct.clone(), call.clone(), None::<Address>).into_val(env);
            let all = run(&g.guard, "announce", &args);
            let twice = at == g.acct && name == "execute";
            (
                g.w.invocation(&g.acct, "execute", &all, std::vec![]),
                if twice {
                    Some(flag::ALL)
                } else {
                    preview(&call)
                },
            )
        }
    };
    // Announcing an announcement, by hand or by dice, is never allowed.
    let raw = g
        .sign_tree(tree, 0, &[Key::Ed])
        .to_xdr(Limits::none())
        .unwrap();
    (theirs, read(g, chain, &raw).2.flags)
}

/// One address at a time, so that a difference says where it comes from.
#[test]
fn it_judges_every_name_like_the_passport() {
    let t = town();
    let (g, env) = (&t.g, t.g.env());
    let c = chain(g);
    for v in &t.people {
        let args = vec![env, *v];
        let tree = g.w.invocation(&t.places[3], "swap", &args, std::vec![]);
        let raw = g.sign_tree(tree, 0, &[Key::Ed]).to_xdr(Limits::none());
        let ours = read(g, &c, &raw.unwrap()).2.flags;
        let theirs = g
            .client()
            .preview(&g.acct, &g.call_of(&t.places[3], "swap", args));
        assert_eq!(theirs.flags, ours, "{}", t.says(*v));
    }
}

#[test]
fn it_sees_the_same_dangers_as_the_guard() {
    let t = town();
    let chain = chain(&t.g);
    let cases = std::env::var("PROPTEST_CASES").map_or(1_500, |n| n.parse().unwrap());
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[41; 32]);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let dice = (
        any::<usize>(),
        any::<usize>(),
        proptest::collection::vec((any::<usize>(), any::<usize>()), 0..5),
        any::<usize>(),
        any::<usize>(),
    );
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut stopped = 0;
    for n in 0..cases {
        let d: Dice = dice.new_tree(&mut runner).unwrap().current();
        let (theirs, ours) = compare(&t, &chain, &d);
        let Some(theirs) = theirs else {
            stopped += 1;
            continue;
        };
        let (at, name, args) = t.call(&d);
        assert_eq!(
            theirs,
            ours,
            "case {n}, way {}: {name} on {at:?} with {}",
            d.4 % 4,
            (0..args.len())
                .map(|i| t.says(args.get(i).unwrap()))
                .collect::<StdVec<_>>()
                .join(", ")
        );
        *seen.entry(theirs).or_default() += 1;
    }
    assert!(stopped * 50 < cases, "{stopped} of {cases} had no answer");
    // Not all of them the same boring answer.
    let kinds: StdVec<u32> = seen.keys().copied().collect();
    for f in [0, 1, 2, 3, 4, 8, 16, 48, 64, 72, 127] {
        assert!(kinds.contains(&f), "never saw {f}: {seen:?}");
    }
}

// ---- a request that travels --------------------------------------------------

/// The owners sign, the program on the other device reads and adds its word.
fn travel(
    g: &Guarded,
    keys: &[Key],
    at: &Address,
    func: &str,
    args: Vec<Val>,
    lie: u32,
) -> CallResult {
    let tree = g.w.invocation(at, func, &args, std::vec![]);
    let raw = g.sign_tree(tree, 0, keys).to_xdr(Limits::none()).unwrap();
    let (e, fire, report) = read(g, &chain(g), &raw);
    let s = shared(&e).unwrap();
    owners_signed(&s, &fire).unwrap();
    let key = Seed::from_seed([77; 32]);
    let (verifier, hash, _) = fire.witness.as_ref().unwrap();
    assert_eq!(*hash, key.hash(), "the test's witness key");
    let out = join(&raw, &s, &key, verifier, report.flags & !lie).unwrap();
    let entry = xdr::SorobanAuthorizationEntry::from_xdr(&out, Limits::none()).unwrap();
    // It doesn't sign twice.
    let e = decode(&out, &network(g)).unwrap();
    let again = owners_signed(&shared(&e).unwrap(), &fire);
    assert!(again.unwrap_err().contains("already"));
    g.w.submit(&[entry], at, func, args)
}

#[test]
fn the_account_accepts_its_word() {
    let t = town();
    let (g, env) = (&t.g, t.g.env());
    let pay = |to: &Address, n: i128| -> Vec<Val> { (g.acct.clone(), to.clone(), n).into_val(env) };
    travel(
        g,
        BOTH,
        &g.w.token,
        "transfer",
        pay(&g.alice, 5),
        danger::ALL,
    )
    .unwrap();

    let theft = g.payment(&g.thief, 900);
    let args: Vec<Val> = (g.acct.clone(), theft, None::<Address>).into_val(env);
    let args: Vec<Val> = (g.guard.clone(), Symbol::new(env, "announce"), args).into_val(env);
    let announce = |lie| travel(g, &[Key::Ed], &g.acct, "execute", args.clone(), lie);
    // One danger kept quiet is enough for a no.
    for lie in [danger::NEW_PAYEE, danger::LARGE] {
        assert_eq!(g.why(|| announce(lie)), G::WitnessBlind as u32);
    }
    announce(0).unwrap();
    g.wait(DAY);
    travel(g, &[Key::Ed], &g.w.token, "transfer", pay(&g.thief, 900), 0).unwrap();
    assert_eq!(g.holds(&g.thief), 900);
}

#[test]
fn a_false_signature_never_gets_that_far() {
    let t = town();
    let g = &t.g;
    let args = (g.acct.clone(), g.alice.clone(), 5i128).into_val(g.env());
    let tree = g.w.invocation(&g.w.token, "transfer", &args, std::vec![]);
    let c = chain(g);
    let with = |keys: &[Key], net: &[u8; 32]| {
        let raw = g
            .sign_tree(tree.clone(), 0, keys)
            .to_xdr(Limits::none())
            .unwrap();
        let e = decode(&raw, net).unwrap();
        let fire = Firewall::read(&c, &e.account, 0).unwrap().unwrap();
        owners_signed(&shared(&e).unwrap(), &fire)
    };
    let net = network(g);
    assert!(with(BOTH, &net).unwrap().contains("Ed25519 key"));
    // Signed for another network
    for keys in [&[Key::Ed][..], &[Key::Pq]] {
        assert!(with(keys, &[9; 32]).unwrap_err().contains("not valid"));
    }
    assert!(with(&[], &net).unwrap_err().contains("no owner"));
    // Good, but nobody's here.
    let stranger = with(&[Key::Agent], &net).unwrap_err();
    assert!(stranger.contains("isn't an owner"), "{stranger}");
}

#[test]
fn its_words_say_what_happens() {
    let t = town();
    let (g, env) = (&t.g, t.g.env());
    let c = chain(g);
    let words = |at: &Address, func: &str, args: Vec<Val>| {
        let tree = g.w.invocation(at, func, &args, std::vec![]);
        let raw = g
            .sign_tree(tree, 0, &[Key::Ed])
            .to_xdr(Limits::none())
            .unwrap();
        let r = read(g, &c, &raw).2;
        // Whatever is dangerous has something to compare.
        assert_eq!(r.flags & !danger::LARGE == 0, r.check.is_empty(), "{r:?}");
        [r.lines.join("\n"), r.warnings.join("\n")].join("\n")
    };
    let thief = g.thief.to_string().to_string();
    let args: Vec<Val> = (g.acct.clone(), g.thief.clone(), 900i128).into_val(env);
    let text = words(&g.w.token, "transfer", args.clone());
    assert!(text.contains("PAY 0.00009 aaa issued by"), "{text}");
    assert!(text.contains(&thief), "{text}");

    // Another key gets in, disguised as a harmless name.
    let agent = Signer::Delegated(g.thief.clone());
    let text = words(&g.acct, "add_signer", (0u32, agent).into_val(env));
    assert!(text.contains("LET ANOTHER KEY IN"), "{text}");
    assert!(text.contains(&thief), "{text}");

    // A rule without the guard, and one with an agent's limits.
    let none = Map::<Address, Val>::new(env);
    let rule: Vec<Val> = (
        oz_types::ContextRuleType::Default,
        soroban_sdk::String::from_str(env, "helper"),
        None::<u32>,
        vec![env, g.agent.clone()],
        none,
    )
        .into_val(env);
    let text = words(&g.acct, "add_context_rule", rule);
    assert!(text.contains("a door around all the others"), "{text}");
    let install = quanta_guard::Install {
        threshold: 1,
        perimeter: vec![env],
        mandate: vec![env, g.mandate()],
    };
    let rule = g.rule_args(vec![env, g.agent.clone()], install);
    let text = words(&g.acct, "add_context_rule", rule);
    assert!(text.contains("for an agent"), "{text}");
    assert!(text.contains(&g.alice.to_string().to_string()), "{text}");

    // Only what is new in new rules.
    let mut p = g.client().perimeter(&g.acct).unwrap();
    p.known.push_back(g.thief.clone());
    let set: Vec<Val> = (g.acct.clone(), p).into_val(env);
    let set: Vec<Val> = (g.guard.clone(), Symbol::new(env, "set"), set).into_val(env);
    let text = words(&g.acct, "execute", set);
    assert!(text.contains("known:") && text.contains(&thief), "{text}");
    assert!(!text.contains("pay_days"), "{text}");

    // A deal with something that only looks like USDC.
    let fake = t.people[8];
    let deal: Vec<Val> = vec![env, g.acct.into_val(env), fake];
    let text = words(&g.attesters[1], "swap", deal);
    assert!(text.contains("pretends to be another asset"), "{text}");
}
