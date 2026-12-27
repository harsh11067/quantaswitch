//! The guard on OpenZeppelin's own compiled account. A thief here holds a real
//! key of the account and signs real authorizations.

use asset_passport::Opinion;
use drill_market::DrillMarket;
use oz_types::{ContextRuleType, Signer};
use policy_kernel::flag;
use quanta_guard::{Cap, Function, GuardError as G, Install, Mandate, Perimeter};
use quanta_tests::{guarded::*, wasm};
use soroban_sdk::{
    contract, contractimpl,
    testutils::{storage::Persistent as _, Address as _, MuxedAddress as _},
    token::{StellarAssetClient, TokenClient},
    vec, Address, BytesN, Env, IntoVal, Map, MuxedAddress, String, Symbol, Val, Vec,
};

const E: &[Key] = &[Key::Ed];

/// A name, and what makes good settings bad.
type Bad<'a, T> = (&'a str, &'a dyn Fn(&mut T));

/// Refused, and for this reason.
macro_rules! no {
    ($g:expr, $call:expr, $why:ident) => {
        assert_eq!($g.why(|| $call), G::$why as u32, stringify!($why))
    };
}

fn set(g: &Guarded, p: &Perimeter) -> quanta_tests::CallResult {
    g.guard_fn(E, "set", (g.acct.clone(), p.clone()).into_val(g.env()))
}

/// The owner's second rule, with the same guard.
fn second_rule(g: &Guarded, signer: Signer) {
    let env = g.env();
    let install = Install {
        threshold: 1,
        perimeter: vec![env],
        mandate: vec![env],
    };
    let args = g.rule_args(vec![env, signer], install);
    let call = g.call_of(&g.acct, "add_context_rule", args.clone());
    g.announce(E, &call).unwrap();
    g.wait(7 * DAY);
    g.own(E, "add_context_rule", args).unwrap();
}

// ---- budgets ----------------------------------------------------------------

#[test]
fn all_keys_and_all_rules_share_one_budget() {
    let g = Guarded::plain();
    second_rule(&g, g.pq.clone());
    g.pay(E, &g.alice, 60).unwrap();
    // Another key, another rule, the same day.
    no!(
        g,
        g.pay_token(1, &[Key::Pq], &g.w.token, &g.alice, 41),
        OverBudget
    );
    g.pay_token(1, &[Key::Pq], &g.w.token, &g.alice, 40)
        .unwrap();
    no!(g, g.pay(&[Key::Ed, Key::Pq], &g.alice, 1), OverBudget);
    assert_eq!(g.client().at_risk(&g.acct).get(0).unwrap().per_day, 0);
    g.wait(DAY);
    g.pay(E, &g.alice, 100).unwrap();
}

#[test]
fn a_token_without_a_budget_stays() {
    let g = Guarded::plain();
    let other = g.w.other_token.clone();
    no!(g, g.pay_token(0, E, &other, &g.alice, 1), NoBudget);
    // Except to the haven, always and without limit.
    g.pay_token(0, E, &other, &g.haven, FUNDS).unwrap();
    g.pay(E, &g.haven, FUNDS).unwrap();
    assert_eq!(g.holds(&g.haven), FUNDS);
}

#[test]
fn several_payments_in_one_request_count_together() {
    // A market that takes twice what was asked for.
    let g = Guarded::new(|g, p| p.callable.push_back(g.alice.clone()));
    let env = g.env();
    let market = env.register(DrillMarket, ());
    let mut p = g.client().perimeter(&g.acct).unwrap();
    p.callable = vec![env, market.clone()];
    p.known.push_back(market.clone());
    let args: Vec<Val> = (g.acct.clone(), p).into_val(env);
    g.announce(E, &g.call_of(&g.guard, "set", args.clone()))
        .unwrap();
    g.wait(7 * DAY);
    g.guard_fn(E, "set", args).unwrap();

    StellarAssetClient::new(env, &g.w.other_token)
        .mock_all_auths()
        .mint(&market, &1_000);
    env.set_auths(&[]);
    let swap = |n: i128| {
        let (sell, buy) = (g.w.token.clone(), g.w.other_token.clone());
        let args: Vec<Val> = (g.acct.clone(), sell.clone(), buy, n).into_val(env);
        let pay: Vec<Val> = (g.acct.clone(), market.clone(), n).into_val(env);
        let pay = g.w.invocation(&sell, "transfer", &pay, std::vec![]);
        let tree = g.w.invocation(&market, "swap", &args, std::vec![pay]);
        let e = g.sign_tree(tree, 0, E);
        g.w.submit(&[e], &market, "swap", args)
    };
    // The market is on the list, and this account has never used it.
    no!(g, swap(70), NewPayee);
    let (sell, buy) = (g.w.token.clone(), g.w.other_token.clone());
    let first = (g.acct.clone(), sell, buy, 70i128).into_val(env);
    g.announce(E, &g.call_of(&market, "swap", first)).unwrap();
    g.wait(DAY);
    swap(70).unwrap();
    no!(g, swap(31), OverBudget);
    swap(30).unwrap();
}

// ---- first payments and announcements ---------------------------------------

#[test]
fn a_first_payment_is_public_for_a_day_and_happens_once() {
    let g = Guarded::plain();
    no!(g, g.pay(E, &g.thief, 1), NewPayee);
    let big = g.payment(&g.thief, 500);
    g.announce(E, &big).unwrap();
    no!(g, g.pay(E, &g.thief, 500), NewPayee);
    g.wait(DAY - 5);
    no!(g, g.pay(E, &g.thief, 500), NewPayee);
    g.wait(5);
    no!(g, g.pay(E, &g.thief, 499), NewPayee);
    no!(g, g.pay(E, &g.alice, 500), OverBudget);
    g.pay(E, &g.thief, 500).unwrap();
    // Used up. The payee is known now, so the budget is open to them.
    no!(g, g.pay(E, &g.thief, 500), OverBudget);
    g.pay(E, &g.thief, 100).unwrap();
}

#[test]
fn announcements_run_out() {
    let g = Guarded::plain();
    g.announce(E, &g.payment(&g.thief, 500)).unwrap();
    g.wait(8 * DAY - 5);
    assert!(g.client().preview(&g.acct, &g.payment(&g.thief, 500)).now);
    g.wait(5);
    no!(g, g.pay(E, &g.thief, 500), NewPayee);
}

#[test]
fn a_day_needs_both_clocks() {
    let g = Guarded::plain();
    g.announce(E, &g.payment(&g.thief, 500)).unwrap();
    use soroban_sdk::testutils::Ledger as _;
    // The seconds jump, but hardly any ledger has closed.
    g.env().ledger().with_mut(|l| {
        l.timestamp += DAY;
        l.sequence_number += 10;
    });
    no!(g, g.pay(E, &g.thief, 500), NewPayee);
}

#[test]
fn guardians_and_owners_can_cancel() {
    let g = Guarded::plain();
    let env = g.env();
    let ids = |n: u64| vec![env, n];
    g.announce(E, &g.payment(&g.thief, 500)).unwrap();
    g.announce(E, &g.payment(&g.thief, 501)).unwrap();
    let by = |who: &Address, n| (g.acct.clone(), who.clone(), ids(n)).into_val(env);
    g.as_guardian("cancel", by(&g.guardian.0, 0)).unwrap();
    g.guard_fn(E, "cancel", by(&g.acct, 1)).unwrap();
    g.wait(DAY);
    no!(g, g.pay(E, &g.thief, 500), NewPayee);
    no!(g, g.pay(E, &g.thief, 501), NewPayee);
    no!(g, g.guard_fn(E, "cancel", by(&g.acct, 1)), NoSuchNotice);
    // Nobody else.
    env.mock_all_auths();
    let r = g.client().try_cancel(&g.acct, &g.thief, &ids(0));
    assert_eq!(r, Err(Ok(G::NotAGuardian)));
}

#[test]
fn only_so_many_announcements_wait() {
    let g = Guarded::plain();
    for n in 0..12 {
        g.announce(E, &g.payment(&g.thief, 500 + n)).unwrap();
    }
    no!(g, g.announce(E, &g.payment(&g.thief, 600)), NoticesFull);
    // With a guardian it always fits, and pushes out one that has none.
    for n in 0..12 {
        g.announce_backed(E, &g.payment(&g.alice, 900 + n)).unwrap();
    }
    no!(
        g,
        g.announce_backed(E, &g.payment(&g.alice, 950)),
        NoticesFull
    );
    g.wait(8 * DAY);
    g.announce(E, &g.payment(&g.thief, 600)).unwrap();
}

#[test]
fn an_exchange_customer_is_a_number_too() {
    let g = Guarded::plain();
    let env = g.env();
    let base = Address::from_str(
        env,
        "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
    );
    // The token has to be able to pay a classic account.
    let muxed = |id: u64| MuxedAddress::new(&base, id);
    let pay = |to: &MuxedAddress, n: i128| {
        let args = (g.acct.clone(), to.clone(), n).into_val(env);
        let token = g.w.token.clone();
        g.why(|| g.call(0, E, &token, "transfer", args, &[]))
    };
    assert_eq!(pay(&muxed(1), 5), G::NewPayee as u32);
    // Even if the account behind it is known.
    let g2 = Guarded::new(|g, p| {
        p.known.push_back(Address::from_str(
            g.env(),
            "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
        ))
    });
    let env = g2.env();
    let base = Address::from_str(
        env,
        "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
    );
    let call = |to: MuxedAddress| {
        g2.call_of(
            &g2.w.token,
            "transfer",
            (g2.acct.clone(), to, 5i128).into_val(env),
        )
    };
    let plain = g2.call_of(
        &g2.w.token,
        "transfer",
        (g2.acct.clone(), base.clone(), 5i128).into_val(env),
    );
    assert!(g2.client().preview(&g2.acct, &plain).now);
    let p = g2
        .client()
        .preview(&g2.acct, &call(MuxedAddress::new(&base, 7u64)));
    assert_eq!((p.now, p.reason), (false, G::NewPayee as u32));
}

// ---- ways around it ---------------------------------------------------------

#[test]
fn execute_is_no_way_around() {
    let g = Guarded::plain();
    let env = g.env();
    let pay = |to: &Address, n: i128| -> Vec<Val> { (g.acct.clone(), to.clone(), n).into_val(env) };
    let token = g.w.token.clone();
    let run = |args| g.execute(E, &token, "transfer", args, &[]);
    no!(g, run(pay(&g.thief, 1)), NewPayee);
    no!(g, run(pay(&g.alice, 101)), OverBudget);
    run(pay(&g.alice, 100)).unwrap();
    no!(g, g.pay(E, &g.alice, 1), OverBudget);
    // One inside another.
    let inner: Vec<Val> = (
        token.clone(),
        Symbol::new(env, "transfer"),
        pay(&g.thief, 1),
    )
        .into_val(env);
    no!(g, g.execute(E, &g.acct, "execute", inner, &[]), Opaque);
}

#[test]
fn the_guard_cannot_be_removed_by_calling_it() {
    let g = Guarded::plain();
    let env = g.env();
    let rule = oz_types::ContextRule {
        id: 0,
        context_type: ContextRuleType::Default,
        name: String::from_str(env, "default"),
        signers: vec![env],
        signer_ids: vec![env],
        policies: vec![env],
        policy_ids: vec![env],
        valid_until: None,
    };
    let args = || -> Vec<Val> { (rule.clone(), g.acct.clone()).into_val(env) };
    no!(g, g.guard_fn(E, "uninstall", args()), Opaque);
    // Announcing it doesn't help either.
    let call = g.call_of(&g.guard, "uninstall", args());
    no!(g, g.announce(E, &call), Opaque);
    // Straight to the guard, the account has to ask the guard, which is busy.
    assert!(g.call(0, E, &g.guard, "uninstall", args(), &[]).is_err());
    let p = g.client().perimeter(&g.acct).unwrap();
    let args: Vec<Val> = (g.acct.clone(), p).into_val(env);
    assert!(g.call(0, E, &g.guard, "set", args, &[]).is_err());
    // And nobody else can speak for the account.
    assert!(g.client().try_uninstall(&rule, &g.acct).is_err());
    assert_eq!(g.client().state(&g.acct).unwrap().rules, 1);
}

#[test]
fn changes_of_the_account_wait_a_week() {
    let g = Guarded::plain();
    let env = g.env();
    let thief = Signer::Delegated(g.thief.clone());
    let changes: [(&str, Vec<Val>); 6] = [
        ("add_signer", (0u32, thief.clone()).into_val(env)),
        ("remove_signer", (0u32, 0u32).into_val(env)),
        ("remove_policy", (0u32, 0u32).into_val(env)),
        ("remove_context_rule", (0u32,).into_val(env)),
        (
            "update_context_rule_valid_until",
            (0u32, Some(5u32)).into_val(env),
        ),
        (
            "update_context_rule_name",
            (0u32, String::from_str(env, "x")).into_val(env),
        ),
    ];
    // This wallet has no `upgrade`. Others do.
    let up = (BytesN::from_array(env, &[0; 32]),).into_val(env);
    let up = g
        .client()
        .preview(&g.acct, &g.call_of(&g.acct, "upgrade", up));
    assert_eq!((up.now, up.wait_secs), (false, Some(7 * DAY)));
    assert_eq!(up.flags, flag::CONTROL | flag::CODE);
    for (f, args) in &changes {
        no!(g, g.own(E, f, args.clone()), Settings);
        let args: Vec<Val> = (g.acct.clone(), Symbol::new(env, f), args.clone()).into_val(env);
        // Through `execute` it is an execute of itself.
        assert!(g.call(0, E, &g.acct, "execute", args, &[]).is_err());
    }
    let (f, args) = &changes[2];
    g.announce(E, &g.call_of(&g.acct, f, args.clone())).unwrap();
    g.wait(7 * DAY - 5);
    no!(g, g.own(E, f, args.clone()), Settings);
    g.wait(5);
    g.own(E, f, args.clone()).unwrap();
    assert_eq!(g.client().perimeter(&g.acct), None);
    assert_eq!(g.client().state(&g.acct), None);
}

#[test]
fn no_new_rule_without_the_guard() {
    let g = Guarded::plain();
    let env = g.env();
    let args: Vec<Val> = (
        ContextRuleType::Default,
        String::from_str(env, "backdoor"),
        None::<u32>,
        vec![env, Signer::Delegated(g.thief.clone())],
        Map::<Address, Val>::new(env),
    )
        .into_val(env);
    let call = g.call_of(&g.acct, "add_context_rule", args.clone());
    no!(g, g.announce(E, &call), OpenRule);
    no!(g, g.own(E, "add_context_rule", args), OpenRule);
    let p = g.client().preview(&g.acct, &call);
    assert_eq!((p.now, p.reason), (false, G::OpenRule as u32));
    assert!(g.client().open_rules(&g.acct).is_empty());
}

#[test]
fn a_rule_that_was_there_before_is_named() {
    let g = Guarded::plain();
    let env = g.env();
    second_rule(&g, g.pq.clone());
    // Taking the guard off the second rule takes a week and leaves a door.
    let off: Vec<Val> = (1u32, 0u32).into_val(env);
    g.announce(E, &g.call_of(&g.acct, "remove_policy", off.clone()))
        .unwrap();
    g.wait(7 * DAY);
    g.own(E, "remove_policy", off).unwrap();
    assert_eq!(g.client().open_rules(&g.acct), vec![env, 1]);
    assert_eq!(quanta_guard::UNSEEN, u32::MAX);
    // The perimeter stays for the first rule.
    assert_eq!(g.client().state(&g.acct).unwrap().rules, 1);
    no!(g, g.pay(E, &g.thief, 1), NewPayee);
}

/// Ids are never used twice. After 256 of them there can be a rule that nobody
/// looks at, and then the answer has to say so.
#[test]
fn rules_that_nobody_can_look_at_are_named_too() {
    let g = Guarded::plain();
    let env = g.env();
    // What the account answers when it is asked for its rules.
    let answers = |id: u32| {
        let a = env.register(ManyRules, (id, g.guard.clone()));
        env.cost_estimate().budget().reset_unlimited();
        g.client().open_rules(&a)
    };
    assert!(answers(0).is_empty());
    assert!(answers(255).is_empty());
    assert_eq!(answers(256), vec![env, u32::MAX]);
}

/// An account with a single rule, which has this id and carries the guard.
#[contract]
pub struct ManyRules;

#[contractimpl]
impl ManyRules {
    pub fn __constructor(env: Env, id: u32, guard: Address) {
        env.storage().instance().set(&0u32, &(id, guard));
    }
    pub fn get_context_rules_count(_env: Env) -> u32 {
        1
    }
    pub fn get_context_rule(env: Env, id: u32) -> oz_types::ContextRule {
        let (mine, guard): (u32, Address) = env.storage().instance().get(&0u32).unwrap();
        assert_eq!(id, mine);
        oz_types::ContextRule {
            id,
            context_type: ContextRuleType::Default,
            name: String::from_str(&env, "only"),
            signers: vec![&env],
            signer_ids: vec![&env],
            policies: vec![&env, guard],
            policy_ids: vec![&env, 0],
            valid_until: None,
        }
    }
}

#[test]
fn nobody_signs_for_nothing() {
    let g = Guarded::plain();
    // OpenZeppelin leaves the count to the policies.
    no!(g, g.pay(&[], &g.alice, 1), Signers);
    let g = Guarded::new(|g, p| p.witness = g.watched_by(flag::ALL));
    no!(g, g.pay(&[Key::Witness(127)], &g.alice, 1), Signers);
    g.pay(E, &g.alice, 1).unwrap();
}

// ---- settings ---------------------------------------------------------------

#[test]
fn stricter_works_at_once_and_looser_waits() {
    let g = Guarded::plain();
    let env = g.env();
    let base = g.client().perimeter(&g.acct).unwrap();
    let with = |f: &dyn Fn(&mut Perimeter)| {
        let mut p = g.client().perimeter(&g.acct).unwrap();
        f(&mut p);
        p
    };
    let cap = |n| Cap {
        token: g.w.token.clone(),
        per_day: n,
    };
    let looser: [&dyn Fn(&mut Perimeter); 9] = [
        &|p| p.budgets = vec![env, cap(101)],
        &|p| {
            p.budgets.push_back(Cap {
                token: g.w.other_token.clone(),
                per_day: 1,
            })
        },
        &|p| p.known.push_back(g.thief.clone()),
        &|p| p.callable.push_back(g.thief.clone()),
        &|p| p.known_only = false,
        &|p| p.haven = Some(g.thief.clone()),
        &|p| p.guardians = vec![env, g.thief.clone()],
        &|p| p.passport = Some(g.passport.clone()),
        &|p| p.witness = g.watched_by(1),
    ];
    for f in looser {
        no!(g, set(&g, &with(f)), Settings);
    }
    assert_eq!(g.client().perimeter(&g.acct), Some(base));

    g.pay(E, &g.alice, 30).unwrap();
    let stricter = with(&|p| {
        p.budgets = vec![env, cap(50)];
        p.trip_percent = 90;
        p.trip_count = 9;
        p.pay_days = 2;
        p.control_days = 9;
    });
    set(&g, &stricter).unwrap();
    // What was spent today stays spent.
    no!(g, g.pay(E, &g.alice, 21), OverBudget);
    g.pay(E, &g.alice, 5).unwrap();
    // Each of them can't be taken back at once.
    for f in [
        &(|p: &mut Perimeter| p.trip_percent = 0) as &dyn Fn(&mut Perimeter),
        &|p| p.trip_percent = 91,
        &|p| p.trip_count = 0,
        &|p| p.trip_count = 10,
        &|p| p.pay_days = 1,
        &|p| p.control_days = 8,
    ] {
        no!(g, set(&g, &with(f)), Settings);
    }
    // Neither of them waits when it gets stricter, whatever the other one says.
    set(&g, &with(&|p| p.trip_percent = 80)).unwrap();
    set(&g, &with(&|p| p.trip_count = 8)).unwrap();
    let back = with(&|p| p.budgets = vec![env, cap(100)]);
    let call = g.call_of(
        &g.guard,
        "set",
        (g.acct.clone(), back.clone()).into_val(env),
    );
    g.announce(E, &call).unwrap();
    g.wait(7 * DAY);
    no!(g, set(&g, &back), Settings);
    g.wait(2 * DAY);
    set(&g, &back).unwrap();
    no!(g, g.pay(E, &g.alice, 81), OverBudget);
    g.pay(E, &g.alice, 80).unwrap();
}

#[test]
fn unsound_rules_are_refused() {
    let g = Guarded::plain();
    let env = g.env();
    let good = g.client().perimeter(&g.acct).unwrap();
    let cap = |t: &Address, n| Cap {
        token: t.clone(),
        per_day: n,
    };
    let t = &g.w.token;
    let bad: [Bad<Perimeter>; 26] = [
        ("zero budget", &|p| p.budgets = vec![env, cap(t, 0)]),
        ("twice", &|p| p.budgets = vec![env, cap(t, 5), cap(t, 5)]),
        ("many budgets", &|p| {
            p.budgets = Vec::from_iter(env, (0..9).map(|_| cap(&Address::generate(env), 1)))
        }),
        ("many known", &|p| {
            p.known = Vec::from_iter(env, (0..25).map(|_| Address::generate(env)))
        }),
        ("many callable", &|p| {
            p.callable = Vec::from_iter(env, (0..13).map(|_| Address::generate(env)))
        }),
        ("many guardians", &|p| {
            p.guardians = Vec::from_iter(env, (0..8).map(|_| Address::generate(env)))
        }),
        ("its own guardian", &|p| {
            p.guardians = vec![env, g.acct.clone()]
        }),
        ("its own haven", &|p| p.haven = Some(g.acct.clone())),
        ("calls itself", &|p| p.callable = vec![env, g.acct.clone()]),
        ("calls the guard", &|p| {
            p.callable = vec![env, g.guard.clone()]
        }),
        ("calls a budgeted token", &|p| {
            p.callable = vec![env, t.clone()]
        }),
        ("9 percent", &|p| p.trip_percent = 9),
        ("101 percent", &|p| p.trip_percent = 101),
        ("2 payments", &|p| p.trip_count = 2),
        ("no days", &|p| p.pay_days = 0),
        ("31 days", &|p| {
            p.pay_days = 31;
            p.control_days = 31
        }),
        ("control sooner than pay", &|p| {
            p.pay_days = 8;
            p.control_days = 7
        }),
        ("61 days", &|p| p.control_days = 61),
        ("another clock", &|p| p.day_secs = 10),
        ("blind witness", &|p| p.witness = g.watched_by(0)),
        ("unknown flag", &|p| p.witness = g.watched_by(128)),
        ("two witnesses", &|p| {
            p.witness = g.watched_by(1);
            p.witness.append(&g.watched_by(2))
        }),
        ("a witness and no guardian", &|p| {
            p.witness = g.watched_by(1);
            p.guardians = vec![env]
        }),
        ("no auditor", &|p| {
            let mut m = g.vetted().get(0).unwrap();
            m.min = 2;
            p.modules = vec![env, m]
        }),
        ("anybody", &|p| {
            let mut m = g.vetted().get(0).unwrap();
            m.min = 0;
            p.modules = vec![env, m]
        }),
        ("verified by whom", &|p| p.verified_only = true),
    ];
    for (name, f) in bad {
        let mut p = good.clone();
        f(&mut p);
        env.mock_all_auths();
        let r = g.client().try_set(&g.acct, &p);
        assert_eq!(r, Err(Ok(G::InvalidSetup)), "{name}");
        let install = Install {
            threshold: 1,
            perimeter: vec![env, p],
            mandate: vec![env],
        };
        if name != "another clock" && !name.contains("itself") && !name.contains("its own") {
            let fresh = Address::generate(env);
            let r = g.client().try_install(&install, &some_rule(&g, 0), &fresh);
            assert!(r.is_err(), "{name}");
        }
    }
    env.set_auths(&[]);
    assert_eq!(g.client().perimeter(&g.acct), Some(good));
}

fn some_rule(g: &Guarded, id: u32) -> oz_types::ContextRule {
    let env = g.env();
    oz_types::ContextRule {
        id,
        context_type: ContextRuleType::Default,
        name: String::from_str(env, "r"),
        signers: vec![env, g.ed.clone(), g.witness.clone()],
        signer_ids: vec![env, 0, 1],
        policies: vec![env],
        policy_ids: vec![env],
        valid_until: None,
    }
}

#[test]
fn installing_twice_or_without_enough_signers_fails() {
    let g = Guarded::plain();
    let env = g.env();
    env.mock_all_auths();
    let fresh = Address::generate(env);
    let mut p = g.perimeter();
    p.witness = g.watched_by(1);
    let i = |threshold, perimeter: Vec<Perimeter>, mandate: Vec<Mandate>| Install {
        threshold,
        perimeter,
        mandate,
    };
    let some = vec![env, p.clone()];
    let none = || vec![env];
    let r = some_rule(&g, 0);
    let bad = [
        ("nobody", i(0, some.clone(), vec![env])),
        ("the witness is nobody", i(2, some.clone(), vec![env])),
        ("no rules", i(1, none(), vec![env])),
        ("two", i(1, vec![env, p.clone(), p.clone()], vec![env])),
        ("agent first", i(1, some.clone(), vec![env, g.mandate()])),
    ];
    for (name, x) in bad {
        let e = g.client().try_install(&x, &r, &fresh).unwrap_err().unwrap();
        assert_eq!(e, G::InvalidSetup.into(), "{name}");
    }
    g.client()
        .install(&i(1, some.clone(), vec![env]), &r, &fresh);
    for (name, x, rule) in [
        ("same rule", i(1, none(), vec![env]), r.clone()),
        ("other rules", i(1, some, vec![env]), some_rule(&g, 1)),
        (
            "two mandates",
            i(1, none(), vec![env, g.mandate(), g.mandate()]),
            some_rule(&g, 1),
        ),
    ] {
        let e = g.client().try_install(&x, &rule, &fresh);
        assert_eq!(e.unwrap_err().unwrap(), G::InvalidSetup.into(), "{name}");
    }
    g.client()
        .install(&i(1, none(), vec![env]), &some_rule(&g, 1), &fresh);
    assert_eq!(g.client().state(&fresh).unwrap().rules, 2);
    env.set_auths(&[]);
    assert!(g
        .client()
        .try_install(&i(1, none(), vec![env]), &some_rule(&g, 2), &fresh)
        .is_err());
}

// ---- allowances and calls ---------------------------------------------------

#[test]
fn allowances_wait_and_never_last() {
    let g = Guarded::plain();
    let env = g.env();
    let token = g.w.token.clone();
    let args = |n: i128, ledgers: u32| -> Vec<Val> {
        let until = env.ledger().sequence() + ledgers;
        (g.acct.clone(), g.thief.clone(), n, until).into_val(env)
    };
    let approve = |a: &Vec<Val>| g.call(0, E, &token, "approve", a.clone(), &[]);
    no!(g, approve(&args(1, 100)), Allowance);
    let long = args(50, 9 * 17_280 + 1);
    no!(
        g,
        g.announce(E, &g.call_of(&token, "approve", long)),
        AllowanceTooLong
    );
    // The end is a ledger, so it comes closer while the announcement waits.
    let ok = args(50, 2 * 17_280);
    g.announce(E, &g.call_of(&token, "approve", ok.clone()))
        .unwrap();
    g.wait(DAY);
    approve(&ok).unwrap();
    // Taking it back always works.
    approve(&args(0, 0)).unwrap();
    assert_eq!(
        TokenClient::new(env, &token).allowance(&g.acct, &g.thief),
        0
    );
}

#[test]
fn burning_and_taking_are_paying() {
    let g = Guarded::plain();
    let env = g.env();
    let token = g.w.token.clone();
    let burn: Vec<Val> = (g.acct.clone(), 5i128).into_val(env);
    no!(g, g.call(0, E, &token, "burn", burn.clone(), &[]), NewPayee);
    g.announce(E, &g.call_of(&token, "burn", burn.clone()))
        .unwrap();
    g.wait(DAY);
    g.call(0, E, &token, "burn", burn.clone(), &[]).unwrap();
    // Burning makes nobody known.
    no!(g, g.call(0, E, &token, "burn", burn, &[]), NewPayee);
    let me = g.acct.clone();
    let take: Vec<Val> = (me.clone(), me.clone(), g.thief.clone(), 5i128).into_val(env);
    no!(
        g,
        g.call(0, E, &token, "transfer_from", take, &[]),
        NewPayee
    );
    // Somebody else's money: the budget says nothing about it.
    let take: Vec<Val> = (me, g.alice.clone(), g.thief.clone(), 5i128).into_val(env);
    no!(
        g,
        g.call(0, E, &token, "transfer_from", take, &[]),
        NewPayee
    );
}

#[test]
fn a_list_is_worth_nothing_to_a_stranger_or_a_first_call() {
    let g = Guarded::new(|g, p| p.callable = vec![g.env(), g.w.other_token.clone()]);
    let env = g.env();
    let (new, first) = (G::NewPayee, G::UnknownContract);
    let odd: [(&str, G, Vec<Val>); 5] = [
        (
            "transfer",
            new,
            (g.acct.clone(), g.thief.clone()).into_val(env),
        ),
        (
            "transfer",
            new,
            (g.thief.clone(), g.alice.clone(), 5i128).into_val(env),
        ),
        ("approve", first, (g.acct.clone(),).into_val(env)),
        ("set_admin", new, (g.thief.clone(),).into_val(env)),
        (
            "burn_from",
            first,
            (g.acct.clone(), g.acct.clone(), 5i128).into_val(env),
        ),
    ];
    for used in [false, true] {
        for (f, why, args) in odd.clone() {
            let p = g
                .client()
                .preview(&g.acct, &g.call_of(&g.w.other_token, f, args));
            let flags = if used { 0 } else { flag::CALLS };
            if why == new {
                assert_eq!(p.reason, new as u32, "{f}");
                assert_eq!(p.flags, flags | flag::NEW_PAYEE, "{f}");
                assert_eq!(p.wait_secs, Some(DAY));
            } else {
                assert_eq!((p.now, p.flags), (used, flags), "{f}");
            }
        }
        // From here on, none of it is new to the account. The thief still is.
        for (f, ..) in &odd {
            g.familiar(&g.w.other_token, f);
        }
    }
    let minus: Vec<Val> = (g.acct.clone(), g.alice.clone(), -5i128).into_val(env);
    let p = g
        .client()
        .preview(&g.acct, &g.call_of(&g.w.token, "transfer", minus));
    assert_eq!((p.reason, p.wait_secs), (G::Amount as u32, None));
    // A function that names nobody waits once.
    let c = g.call_of(&g.w.other_token, "anything", vec![env]);
    assert!(!g.client().preview(&g.acct, &c).now);
    g.familiar(&g.w.other_token, "anything");
    assert!(g.client().preview(&g.acct, &c).now);
    let c = g.call_of(&g.thief, "anything", vec![env]);
    assert_eq!(
        g.client().preview(&g.acct, &c).reason,
        G::UnknownContract as u32
    );
}

/// Nearly the same call is another call.
#[test]
fn a_disguise_is_read_as_what_it_is() {
    let g = Guarded::new(|g, p| p.callable = vec![g.env(), g.w.other_token.clone()]);
    let env = g.env();
    let listed = g.w.other_token.clone();
    for f in ["vote", "burn", "approve"] {
        g.familiar(&listed, f);
    }
    let see = |to: &Address, f: &str, args: Vec<Val>| {
        let p = g.client().preview(&g.acct, &g.call_of(to, f, args));
        (p.now, p.reason)
    };
    let (yes, stranger) = ((true, 0), (false, G::NewPayee as u32));
    let unknown = (false, G::UnknownContract as u32);
    let pay: Vec<Val> = (g.acct.clone(), g.alice.clone(), 5i128).into_val(env);
    let inside: Vec<Val> = (g.w.token.clone(), Symbol::new(env, "transfer"), pay).into_val(env);
    // The account's own `execute` is what it carries. Somebody else's isn't.
    assert_eq!(see(&g.acct, "execute", inside.clone()), yes);
    assert_eq!(see(&listed, "execute", inside.clone()), unknown);
    let why = see(&g.acct, "remove_policy", inside.clone());
    assert_eq!(why, (false, G::Settings as u32));
    let mut longer = inside;
    longer.push_back(1u32.into_val(env));
    let why = see(&g.acct, "execute", longer);
    assert_eq!(why, (false, G::Opaque as u32));
    // Another function that happens to take an amount.
    let two: Vec<Val> = (g.acct.clone(), 5i128).into_val(env);
    let four =
        |who: &Address| -> Vec<Val> { (who.clone(), g.thief.clone(), 5i128, 9u32).into_val(env) };
    assert_eq!(see(&listed, "vote", two.clone()), yes);
    assert_eq!(see(&listed, "vote", four(&g.acct)), stranger);
    // Someone else's money, or too many words.
    let theirs: Vec<Val> = (g.thief.clone(), 5i128).into_val(env);
    assert_eq!(see(&listed, "burn", theirs), stranger);
    assert_eq!(see(&listed, "approve", four(&g.thief)), stranger);
    let mut long = four(&g.acct);
    long.push_back(1u32.into_val(env));
    assert_eq!(see(&listed, "approve", long), stranger);
    // A token with a budget can't be listed (`unsound_rules_are_refused`), so
    // there nothing gets by without being counted, however often it was done.
    g.familiar(&g.w.token, "vote");
    g.familiar(&g.w.token, "burn");
    assert_eq!(see(&g.w.token, "vote", two), unknown);
    let long: Vec<Val> = (g.acct.clone(), 5i128, 1u32).into_val(env);
    assert_eq!(see(&g.w.token, "burn", long), unknown);
}

// ---- stopping ---------------------------------------------------------------

#[test]
fn one_guardian_stops_a_theft_and_cannot_steal() {
    let g = Guarded::plain();
    let env = g.env();
    g.announce(E, &g.payment(&g.thief, 9_000)).unwrap();
    g.wait(DAY - 60);
    let args: Vec<Val> = (g.acct.clone(), g.guardian.0.clone()).into_val(env);
    g.as_guardian("stop", args.clone()).unwrap();
    g.wait(60);
    no!(g, g.pay(E, &g.thief, 9_000), Frozen);
    no!(g, g.pay(E, &g.alice, 1), Frozen);
    no!(g, g.announce(E, &g.payment(&g.thief, 9_000)), Frozen);
    assert_eq!(g.client().at_risk(&g.acct).get(0).unwrap().per_day, 0);
    // The haven stays open.
    g.pay(E, &g.haven, 7_000).unwrap();
    // The announcement is gone for good, and the freeze ends by itself.
    g.wait(DAY);
    no!(g, g.pay(E, &g.thief, 9_000), NewPayee);
    g.pay(E, &g.alice, 1).unwrap();
    // The same guardian can't keep the account closed.
    no!(g, g.as_guardian("stop", args.clone()), TooSoon);
    g.wait(2 * DAY - 65);
    no!(g, g.as_guardian("stop", args.clone()), TooSoon);
    g.wait(5);
    g.as_guardian("stop", args).unwrap();
}

#[test]
fn a_freeze_ends_early_only_with_a_guardian() {
    let g = Guarded::plain();
    let env = g.env();
    let me: Vec<Val> = (g.acct.clone(), g.acct.clone()).into_val(env);
    g.guard_fn(E, "stop", me.clone()).unwrap();
    no!(g, g.guard_fn(E, "thaw", me), NotAGuardian);
    let args: Vec<Val> = (g.acct.clone(), g.guardian.0.clone()).into_val(env);
    // Neither of them alone.
    assert!(g.guard_fn(E, "thaw", args.clone()).is_err());
    assert!(g.as_guardian("thaw", args.clone()).is_err());
    let more = g.guardian_signs(&g.guard, "thaw", &args);
    g.execute(E, &g.guard, "thaw", args, &[more]).unwrap();
    g.pay(E, &g.alice, 1).unwrap();
}

#[test]
fn the_owner_throws_a_stolen_key_out_while_the_thief_objects() {
    let g = Guarded::plain();
    let env = g.env();
    // Both have the Ed25519 key. The owner also has a guardian.
    let out: Vec<Val> = (0u32, 0u32).into_val(env);
    let call = g.call_of(&g.acct, "remove_signer", out.clone());
    g.announce_backed(E, &call).unwrap();
    let mine =
        |n: u64| -> Vec<Val> { (g.acct.clone(), g.acct.clone(), vec![env, n]).into_val(env) };
    no!(g, g.guard_fn(E, "cancel", mine(0)), Backed);
    // Nor does stopping everything get rid of it, and a freeze doesn't delay it.
    let me: Vec<Val> = (g.acct.clone(), g.acct.clone()).into_val(env);
    g.guard_fn(E, "stop", me.clone()).unwrap();
    g.wait(7 * DAY - 60);
    g.guard_fn(E, "stop", me).unwrap();
    g.wait(60);
    g.own(E, "remove_signer", out).unwrap();
    assert!(g.pay(E, &g.alice, 1).is_err());
    g.wait(DAY);
    g.pay(&[Key::Pq], &g.alice, 1).unwrap();
}

#[test]
fn a_guardian_can_back_an_announcement_later() {
    let g = Guarded::plain();
    let env = g.env();
    g.announce(E, &g.payment(&g.thief, 500)).unwrap();
    let args = |id: u64| -> Vec<Val> { (g.acct.clone(), g.guardian.0.clone(), id).into_val(env) };
    no!(g, g.as_guardian("back", args(5)), NoSuchNotice);
    g.as_guardian("back", args(0)).unwrap();
    let mine: Vec<Val> = (g.acct.clone(), g.acct.clone(), vec![env, 0u64]).into_val(env);
    no!(g, g.guard_fn(E, "cancel", mine), Backed);
    let theirs: Vec<Val> = (g.acct.clone(), g.guardian.0.clone(), vec![env, 0u64]).into_val(env);
    g.as_guardian("cancel", theirs).unwrap();
    assert!(g.client().state(&g.acct).unwrap().notices.is_empty());
    // The account can't name itself or a stranger as a guardian.
    for by in [&g.acct, &g.thief] {
        let args: Vec<Val> =
            (g.acct.clone(), g.payment(&g.thief, 5), Some(by.clone())).into_val(env);
        no!(g, g.guard_fn(E, "announce", args), NotAGuardian);
    }
}

#[test]
fn it_freezes_itself() {
    let g = Guarded::new(|_, p| p.trip_percent = 80);
    g.pay(E, &g.alice, 71).unwrap();
    // The line is 80. Nothing gets across it, and close to it is close enough.
    no!(g, g.pay(E, &g.alice, 10), OverBudget);
    g.pay(E, &g.alice, 1).unwrap();
    no!(g, g.pay(E, &g.alice, 1), Frozen);
    g.wait(DAY);
    g.pay(E, &g.alice, 1).unwrap();

    let g = Guarded::new(|_, p| p.trip_count = 3);
    (0..3).for_each(|_| g.pay(E, &g.alice, 1).map(|_| ()).unwrap());
    no!(g, g.pay(E, &g.alice, 1), Frozen);
    g.wait(DAY);
    (0..2).for_each(|_| g.pay(E, &g.alice, 1).map(|_| ()).unwrap());
    // Spread over days it isn't a burst.
    g.wait(DAY);
    (0..2).for_each(|_| g.pay(E, &g.alice, 1).map(|_| ()).unwrap());
}

// ---- the second reader ------------------------------------------------------

#[test]
fn danger_needs_the_second_reader() {
    let g = Guarded::new(|g, p| p.witness = g.watched_by(flag::ALL));
    let env = g.env();
    let both = |f: u32| [Key::Ed, Key::Witness(f)];
    // Nothing dangerous, no second reader.
    g.pay(E, &g.alice, 10).unwrap();
    let call = g.payment(&g.thief, 500);
    no!(g, g.announce(E, &call), WitnessMissing);
    no!(g, g.announce(&both(flag::NEW_PAYEE), &call), WitnessBlind);
    no!(g, g.announce(&both(0), &call), WitnessBlind);
    g.announce(&both(flag::NEW_PAYEE | flag::LARGE), &call)
        .unwrap();
    g.wait(DAY);
    // And once more when it happens.
    no!(g, g.pay(E, &g.thief, 500), WitnessMissing);
    no!(g, g.pay(&[Key::Witness(127)], &g.thief, 500), Signers);
    g.pay(&both(flag::ALL), &g.thief, 500).unwrap();
    // It was in this ledger, but for another request.
    let out: Vec<Val> = (0u32, 0u32).into_val(env);
    let call = g.call_of(&g.acct, "remove_signer", out.clone());
    no!(g, g.announce(E, &call), WitnessMissing);
    no!(g, g.announce(&both(flag::CODE), &call), WitnessBlind);
    // If the witness is lost, a guardian stands in for it.
    g.announce_backed(E, &call).unwrap();
    g.wait(7 * DAY);
    g.own(E, "remove_signer", out).unwrap();
}

#[test]
fn a_witness_may_look_at_some_dangers_only() {
    let g = Guarded::new(|g, p| p.witness = g.watched_by(flag::CONTROL));
    g.announce(E, &g.payment(&g.thief, 500)).unwrap();
    let out: Vec<Val> = (0u32, 0u32).into_val(g.env());
    let call = g.call_of(&g.acct, "remove_signer", out);
    no!(g, g.announce(E, &call), WitnessMissing);
}

// ---- programs ---------------------------------------------------------------

#[test]
fn only_programs_that_auditors_know() {
    let g = Guarded::new(|g, p| p.modules = g.vetted());
    let env = g.env();
    // A policy as it is compiled, so that it has a hash.
    let code = wasm("canary_policy");
    let hash = env.deployer().upload_contract_wasm(code.as_slice());
    let policy = env.register(code.as_slice(), ());
    let rule: Vec<Val> = (0u32, policy.clone(), 0u32).into_val(env);
    let add = g.call_of(&g.acct, "add_policy", rule);
    let verifier = Signer::External(policy.clone(), quanta_tests::Ed::new(9).pk(env).into());
    let signer = g.call_of(
        &g.acct,
        "add_signer",
        (0u32, verifier.clone()).into_val(env),
    );
    let many = (0u32, vec![env, verifier]).into_val(env);
    let many = g.call_of(&g.acct, "batch_add_signer", many);
    for call in [&add, &signer, &many] {
        no!(g, g.announce(E, call), Unattested);
    }
    let text = String::from_str(env, "https://example.org/report");
    let report = BytesN::from_array(env, &[1; 32]);
    let until = env.ledger().timestamp() + 30 * DAY;
    env.mock_all_auths();
    // Somebody else's word is worth nothing.
    g.registry().attest(&g.thief, &hash, &text, &report, &until);
    env.set_auths(&[]);
    no!(g, g.announce(E, &add), Unattested);
    env.mock_all_auths();
    g.registry()
        .attest(&g.auditor, &hash, &text, &report, &until);
    env.set_auths(&[]);
    for call in [&add, &signer, &many] {
        g.announce(E, call).unwrap();
    }
    // Found to be bad in the meantime.
    g.wait(7 * DAY);
    assert!(g.client().preview(&g.acct, &add).now);
    env.mock_all_auths();
    g.registry().revoke(&g.auditor, &hash);
    env.set_auths(&[]);
    assert_eq!(
        g.client().preview(&g.acct, &add).reason,
        G::Unattested as u32
    );
    // An ordinary signer brings no program.
    let plain = (0u32, Signer::Delegated(g.alice.clone())).into_val(env);
    g.announce(E, &g.call_of(&g.acct, "add_signer", plain))
        .unwrap();
    // And nothing that can't be read.
    let odd = g.call_of(&g.acct, "add_signer", (0u32, 5u32).into_val(env));
    assert!(g.announce(E, &odd).is_err());
}

#[test]
fn the_registry_counts_each_auditor_once_and_forgets() {
    let g = Guarded::plain();
    let env = g.env();
    let r = g.registry();
    let hash = BytesN::from_array(env, &[4; 32]);
    let text = String::from_str(env, "");
    let now = env.ledger().timestamp();
    env.mock_all_auths();
    let late = r.try_attest(&g.auditor, &hash, &text, &hash, &now);
    assert_eq!(late, Err(Ok(module_registry::RegistryError::InThePast)));
    r.attest(&g.auditor, &hash, &text, &hash, &(now + 100));
    r.attest(&g.alice, &hash, &text, &hash, &(now + 200));
    let who = vec![
        env,
        g.auditor.clone(),
        g.auditor.clone(),
        g.alice.clone(),
        g.thief.clone(),
    ];
    assert_eq!(r.count(&hash, &who), 2);
    g.wait(100);
    assert_eq!(r.count(&hash, &who), 1);
    let gone = r.try_revoke(&g.thief, &hash);
    assert_eq!(gone, Err(Ok(module_registry::RegistryError::NotFound)));
    r.revoke(&g.alice, &hash);
    assert_eq!(r.count(&hash, &who), 0);
    assert_eq!(r.attestation(&hash, &g.auditor).unwrap().until, now + 100);
    // Accounts, asset contracts and addresses without code are no programs.
    for a in [&g.w.token, &g.alice] {
        assert_eq!(r.vouched(a, &who), 0);
    }
    env.set_auths(&[]);
    assert!(r
        .try_attest(&g.auditor, &hash, &text, &hash, &(now + 900))
        .is_err());
}

// ---- agents -----------------------------------------------------------------

const A: &[Key] = &[Key::Agent];

#[test]
fn an_agent_has_a_purpose_and_nothing_else() {
    let g = Guarded::plain();
    let env = g.env();
    g.hire(E, g.mandate());
    let pay = |to: &Address, n| g.pay_token(1, A, &g.w.token, to, n);
    pay(&g.alice, 5).unwrap();
    no!(g, pay(&g.alice, 6), MandateOver);
    no!(g, pay(&g.thief, 1), MandatePayee);
    no!(g, pay(&g.haven, 1), MandatePayee);
    no!(
        g,
        g.pay_token(1, A, &g.w.other_token, &g.alice, 1),
        MandateCall
    );
    (0..3).for_each(|_| pay(&g.alice, 5).map(|_| ()).unwrap());
    no!(g, pay(&g.alice, 1), MandateOver);
    // Not through the account, not the guard, not the owner's rule.
    let args: Vec<Val> = (g.acct.clone(), g.alice.clone(), 1i128).into_val(env);
    let run: Vec<Val> = (g.w.token.clone(), Symbol::new(env, "transfer"), args).into_val(env);
    no!(g, g.call(1, A, &g.acct, "execute", run, &[]), MandateCall);
    let mine: Vec<Val> = (g.acct.clone(), g.acct.clone()).into_val(env);
    assert!(g.call(1, A, &g.guard, "stop", mine, &[]).is_err());
    assert!(g.pay_token(0, A, &g.w.token, &g.alice, 1).is_err());
    let used = g.client().rule(&g.acct, &1).unwrap().used.get(0).unwrap();
    assert_eq!((used.payments, used.total), (4, 20));
    // The owner's budget is the agent's too.
    no!(g, g.pay(E, &g.alice, 81), OverBudget);
    g.pay(E, &g.alice, 80).unwrap();
    g.wait(DAY - 5);
    no!(g, pay(&g.alice, 1), MandateOver);
    g.wait(5);
    pay(&g.alice, 5).unwrap();
    g.wait(90 * DAY);
    no!(g, pay(&g.alice, 1), MandateEnded);
}

#[test]
fn the_account_has_the_last_word_over_an_agent() {
    let g = Guarded::plain();
    let env = g.env();
    let mut m = g.mandate();
    (m.per_call, m.per_day) = (1_000, 1_000);
    g.hire(E, m);
    let pay = |n| g.pay_token(1, A, &g.w.token, &g.alice, n);
    no!(g, pay(101), OverBudget);
    pay(100).unwrap();
    g.wait(DAY);
    // Its owner's silence isn't broken by an agent that goes on working.
    let seen = g.client().last_seen(&g.acct).unwrap();
    pay(1).unwrap();
    assert_eq!(g.client().last_seen(&g.acct), Some(seen));
    let stop: Vec<Val> = (g.acct.clone(), g.guardian.0.clone()).into_val(env);
    g.as_guardian("stop", stop).unwrap();
    no!(g, pay(1), Frozen);
    g.wait(DAY);
    pay(1).unwrap();
    let end: Vec<Val> = (g.acct.clone(), 1u32).into_val(env);
    g.guard_fn(E, "revoke", end.clone()).unwrap();
    no!(g, pay(1), MandateEnded);
    let owner: Vec<Val> = (g.acct.clone(), 0u32).into_val(env);
    no!(g, g.guard_fn(E, "revoke", owner), MandateEnded);
}

#[test]
fn an_agent_calls_only_the_functions_it_was_given() {
    let g = Guarded::plain();
    let env = g.env();
    let market = env.register(DrillMarket, ());
    let mut m = g.mandate();
    let f = |c: &Address, f: &str| Function {
        contract: c.clone(),
        func: Symbol::new(env, f),
    };
    m.functions = vec![env, f(&market, "swap"), f(&g.w.other_token, "transfer")];
    g.hire(E, m);
    let ctx = |c: &Address, f: &str, args: Vec<Val>| g.w.ctx(c, f, args);
    let rule = {
        let mut r = some_rule(&g, 1);
        r.signers = vec![env, g.agent.clone()];
        r
    };
    let ask = |c: soroban_sdk::auth::Context| {
        env.mock_all_auths();
        let r = g
            .client()
            .try_enforce(&c, &vec![env, g.agent.clone()], &rule, &g.acct);
        env.set_auths(&[]);
        r.map(|_| ()).map_err(|e| e.unwrap())
    };
    assert_eq!(ask(ctx(&market, "swap", vec![env])), Ok(()));
    assert_eq!(
        ask(ctx(&market, "turn", vec![env])),
        Err(G::MandateCall.into())
    );
    let minus = (g.acct.clone(), g.alice.clone(), -1i128).into_val(env);
    assert_eq!(
        ask(ctx(&g.w.token, "transfer", minus)),
        Err(G::MandateOver.into())
    );
    // Money functions of other tokens don't become calls by being listed.
    let args = (g.acct.clone(), g.thief.clone(), 1i128).into_val(env);
    assert_eq!(
        ask(ctx(&g.w.other_token, "transfer", args)),
        Err(G::MandateCall.into())
    );
}

#[test]
fn unsound_mandates_are_refused() {
    let g = Guarded::plain();
    let env = g.env();
    env.mock_all_auths();
    let f = |c: &Address| {
        vec![
            env,
            Function {
                contract: c.clone(),
                func: Symbol::new(env, "x"),
            },
        ]
    };
    let bad: [Bad<Mandate>; 9] = [
        ("nothing per call", &|m| m.per_call = 0),
        ("less per day than per call", &|m| m.per_day = 4),
        ("over", &|m| m.until = env.ledger().timestamp()),
        ("for nobody", &|m| m.payees = vec![env]),
        ("the guard", &|m| m.functions = f(&g.guard)),
        ("the account", &|m| m.functions = f(&g.acct)),
        ("many", &|m| {
            m.payees = Vec::from_iter(env, (0..17).map(|_| Address::generate(env)))
        }),
        ("many functions", &|m| {
            m.functions = Vec::from_iter(env, (0..9).map(|_| f(&g.thief).get(0).unwrap()))
        }),
        ("less than nothing", &|m| (m.per_call, m.per_day) = (-5, -5)),
    ];
    for (name, change) in bad {
        let mut m = g.mandate();
        change(&mut m);
        let i = Install {
            threshold: 1,
            perimeter: vec![env],
            mandate: vec![env, m],
        };
        let e = g.client().try_install(&i, &some_rule(&g, 3), &g.acct);
        assert_eq!(e.unwrap_err().unwrap(), G::InvalidSetup.into(), "{name}");
    }
}

#[test]
fn a_wire_freezes_the_account_once() {
    let g = Guarded::plain();
    let env = g.env();
    g.hire(E, g.mandate());
    let secret = |s: &[u8]| soroban_sdk::Bytes::from_slice(env, s);
    let r = g.client().try_trip_wire(&g.acct, &1, &secret(b"guess"));
    assert_eq!(r, Err(Ok(G::WrongSecret)));
    let r = g.client().try_trip_wire(&g.acct, &0, &secret(b"secret"));
    assert_eq!(r, Err(Ok(G::MandateEnded)));
    // The trap has to have been stepped on. Else whoever leaked the secret
    // could freeze an account that nothing has happened to.
    let r = g.client().try_trip_wire(&g.acct, &1, &secret(b"secret"));
    assert_eq!(r, Err(Ok(G::WrongSecret)));
    g.pay_token(1, A, &g.w.token, &g.alice, 1).unwrap();
    // Nobody has to sign: the secret is enough.
    g.client().trip_wire(&g.acct, &1, &secret(b"secret"));
    no!(g, g.pay(E, &g.alice, 1), Frozen);
    no!(g, g.pay_token(1, A, &g.w.token, &g.alice, 1), MandateEnded);
    // Everybody has read it by now.
    g.wait(DAY);
    let r = g.client().try_trip_wire(&g.acct, &1, &secret(b"secret"));
    assert_eq!(r, Err(Ok(G::MandateEnded)));
    g.pay(E, &g.alice, 1).unwrap();
}

// ---- assets -----------------------------------------------------------------

#[test]
fn deals_with_fake_assets_are_refused() {
    let g = Guarded::new(|g, p| {
        p.passport = Some(g.passport.clone());
        p.verified_only = true;
        let market = g.env().register(DrillMarket, ());
        p.callable = vec![g.env(), market];
    });
    let env = g.env();
    let listed = g.client().perimeter(&g.acct).unwrap().callable;
    let market = listed.get(0).unwrap();
    g.familiar(&market, "swap");
    let real = asset(env, "USDC", &[1; 32]);
    let fake = sac(env, &asset(env, "USDC", &[2; 32]));
    let sly = sac(env, &asset(env, "U5DC", &[2; 32]));
    let other = sac(env, &asset(env, "AQUA", &[3; 32]));
    let usdc = sac(env, &real);
    let swap = |t: &Address| {
        let inside: Vec<Val> = vec![env, (t.clone(), 5i128).into_val(env)];
        let c = g.call_of(&market, "swap", (g.acct.clone(), inside).into_val(env));
        g.client().preview(&g.acct, &c)
    };
    // Before anybody has verified the real one, all of them are just unknown.
    assert_eq!(swap(&fake).reason, G::UnknownAsset as u32);
    assert_eq!(g.vouch(&real, Opinion::Vouch, 2), usdc);
    assert!(swap(&usdc).now);
    assert_eq!(swap(&usdc).flags, 0);
    for t in [&fake, &sly] {
        let p = swap(t);
        assert_eq!((p.reason, p.wait_secs), (G::FakeAsset as u32, None));
        assert_eq!(p.flags, flag::ASSET | flag::NEW_PAYEE);
    }
    let p = swap(&other);
    assert_eq!((p.reason, p.wait_secs), (G::UnknownAsset as u32, Some(DAY)));
    // An unknown asset beside a fake one doesn't hide it, wherever it stands.
    for pair in [[&fake, &other], [&other, &fake]] {
        let both: Vec<Val> = vec![
            env,
            pair[0].into_val(env),
            pair[1].into_val(env),
            5i128.into_val(env),
        ];
        let p = g
            .client()
            .preview(&g.acct, &g.call_of(&market, "swap", both));
        assert_eq!((p.reason, p.wait_secs), (G::FakeAsset as u32, None));
    }
    // More addresses than the guard wants to look up.
    let see = |args: Val| {
        let c = g.call_of(&market, "swap", vec![env, args]);
        g.client().preview(&g.acct, &c).reason
    };
    let many = |n| Vec::<Address>::from_iter(env, (0..n).map(|_| Address::generate(env)));
    assert_eq!(see(many(8).into_val(env)), G::NewPayee as u32);
    assert_eq!(see(many(9).into_val(env)), G::UnknownAsset as u32);
    // Hidden in lists and maps, as a value or as a name. Deeper than that the
    // guard doesn't look, and doesn't say yes either.
    let (found, lost) = (G::FakeAsset as u32, G::UnknownAsset as u32);
    let wraps: [&dyn Fn(Val) -> Val; 3] = [
        &|v| vec![env, v].into_val(env),
        &|v| Map::from_array(env, [(1u32, v)]).into_val(env),
        &|v| Map::from_array(env, [(v, 1u32)]).into_val(env),
    ];
    let list: Val = vec![env, fake.clone()].into_val(env);
    let value: Val = Map::from_array(env, [(1u32, fake.clone())]).into_val(env);
    let name: Val = Map::from_array(env, [(fake.clone(), 1u32)]).into_val(env);
    for hidden in [list, value, name] {
        assert_eq!(see(hidden), found);
        for deeper in wraps {
            assert_eq!(see(deeper(deeper(hidden))), found);
            assert_eq!(see(deeper(deeper(deeper(hidden)))), lost);
        }
    }
}

#[test]
fn a_silent_passport_is_no_yes() {
    let g = Guarded::new(|g, p| {
        // Not a passport at all.
        p.passport = Some(g.registry.clone());
        p.verified_only = true;
        p.callable = vec![g.env(), g.haven.clone()];
    });
    let c = g.call_of(
        &g.haven,
        "x",
        vec![g.env(), g.alice.clone().into_val(g.env())],
    );
    assert_eq!(
        g.client().preview(&g.acct, &c).reason,
        G::UnknownAsset as u32
    );
}

// ---- the rest ---------------------------------------------------------------

#[test]
fn deploying_is_not_the_accounts_business() {
    let g = Guarded::plain();
    let env = g.env();
    let ctx = soroban_sdk::auth::Context::CreateContractHostFn(
        soroban_sdk::auth::CreateContractHostFnContext {
            executable: soroban_sdk::auth::ContractExecutable::Wasm(BytesN::from_array(
                env, &[0; 32],
            )),
            salt: BytesN::from_array(env, &[0; 32]),
        },
    );
    env.mock_all_auths();
    let r = g
        .client()
        .try_enforce(&ctx, &vec![env, g.ed.clone()], &some_rule(&g, 0), &g.acct);
    assert_eq!(r.unwrap_err().unwrap(), G::Opaque.into());
    // An account without the guard gets no answer.
    let ctx = g.w.ctx(&g.w.token, "x", vec![env]);
    let r = g
        .client()
        .try_enforce(&ctx, &vec![env, g.ed.clone()], &some_rule(&g, 0), &g.alice);
    assert_eq!(r.unwrap_err().unwrap(), G::NotInstalled.into());
}

#[test]
fn a_guarded_account_can_guard_another() {
    let g = Guarded::plain();
    let env = g.env();
    // This account is a guardian of a friend. Its own guard lets it help.
    let c = |f: &str, a: Vec<Val>| g.client().preview(&g.acct, &g.call_of(&g.guard, f, a));
    let friend = Address::generate(env);
    for f in ["stop", "back", "cancel", "thaw"] {
        assert!(
            c(f, (friend.clone(), g.acct.clone()).into_val(env)).now,
            "{f}"
        );
    }
    // But not speak for it.
    let p = g.perimeter();
    assert_eq!(
        c("set", (friend.clone(), p).into_val(env)).reason,
        G::Opaque as u32
    );
    assert_eq!(
        c("revoke", (friend, 1u32).into_val(env)).reason,
        G::Opaque as u32
    );
}

#[test]
fn its_records_stay_alive_while_the_account_is_used() {
    let g = Guarded::plain();
    let env = g.env();
    let key: Vec<Val> = (Symbol::new(env, "State"), g.acct.clone()).into_val(env);
    let peri: Vec<Val> = (Symbol::new(env, "Perimeter"), g.acct.clone()).into_val(env);
    let ttl = |k: &Vec<Val>| env.as_contract(&g.guard, || env.storage().persistent().get_ttl(k));
    assert_eq!((ttl(&key), ttl(&peri)), (180 * 17_280, 180 * 17_280));
    g.wait(130 * DAY);
    assert!(ttl(&peri) < 60 * 17_280);
    g.pay(E, &g.alice, 1).unwrap();
    assert_eq!((ttl(&key), ttl(&peri)), (180 * 17_280, 180 * 17_280));
}

#[test]
fn the_guard_itself_stays_alive_too() {
    let g = Guarded::plain();
    let env = g.env();
    let ttl = || {
        env.as_contract(&g.guard, || {
            soroban_sdk::testutils::storage::Instance::get_ttl(&env.storage().instance())
        })
    };
    g.pay(E, &g.alice, 1).unwrap();
    assert_eq!(ttl(), 120 * 17_280);
    g.wait(100 * DAY);
    g.pay(E, &g.alice, 1).unwrap();
    assert_eq!(ttl(), 120 * 17_280);
    // What an auditor said lives on when it is said again.
    let hash = BytesN::from_array(env, &[4; 32]);
    let key: Vec<Val> = (Symbol::new(env, "Of"), hash.clone(), g.auditor.clone()).into_val(env);
    let ttl = || env.as_contract(&g.registry, || env.storage().persistent().get_ttl(&key));
    for _ in 0..2 {
        let until = env.ledger().timestamp() + 900 * DAY;
        env.mock_all_auths();
        g.registry()
            .attest(&g.auditor, &hash, &String::from_str(env, ""), &hash, &until);
        env.set_auths(&[]);
        assert_eq!(ttl(), 180 * 17_280);
        g.wait(130 * DAY);
    }
}

#[test]
fn it_knows_when_the_owner_was_last_seen() {
    let g = Guarded::plain();
    let now = || Some(g.env().ledger().timestamp());
    g.wait(DAY);
    g.pay(E, &g.alice, 1).unwrap();
    let then = now();
    assert_eq!(g.client().last_seen(&g.acct), then);
    // A guardian isn't the owner.
    g.wait(DAY);
    g.as_guardian(
        "stop",
        (g.acct.clone(), g.guardian.0.clone()).into_val(g.env()),
    )
    .unwrap();
    assert_eq!(g.client().last_seen(&g.acct), then);
    assert_eq!(g.client().last_seen(&g.thief), None);
}

#[test]
fn compiled_it_fits_the_network() {
    let g = Guarded::from_wasm(|g, p| {
        p.witness = g.watched_by(flag::ALL);
        p.passport = Some(g.passport.clone());
        p.trip_percent = 90;
        p.trip_count = 5;
    });
    let env = g.env();
    env.cost_estimate().budget().reset_default();
    g.pay(&[Key::Pq], &g.alice, 10).unwrap();
    let small = env.cost_estimate().budget().cpu_instruction_cost();
    env.cost_estimate().budget().reset_default();
    let keys = [Key::Ed, Key::Pq, Key::Witness(flag::ALL)];
    g.announce(&keys, &g.payment(&g.thief, 500)).unwrap();
    let large = env.cost_estimate().budget().cpu_instruction_cost();
    println!("payment {small}, announcement with three signatures {large}");
    // Testnet and Mainnet allow 100 million per transaction and more.
    assert!(small < 60_000_000 && large < 90_000_000);
}

// ---- the second reader's verifier -------------------------------------------

#[test]
fn the_verifier_trusts_only_the_right_key_for_the_right_flags() {
    use witness_verifier::{WitnessVerifier, WitnessVerifierClient};
    let g = Guarded::plain();
    let env = g.env();
    let v = WitnessVerifierClient::new(env, &env.register(WitnessVerifier, ()));
    let key = g.witness_key.key_ref(env).pk_hash;
    let digest = [9u8; 32];
    let bytes = |b: &[u8]| soroban_sdk::Bytes::from_slice(env, b);
    let sig = witness_signature(&g.witness_key, &digest, 5);
    assert_eq!(v.said(&key), None);
    assert!(v.verify(&bytes(&digest), &key, &bytes(&sig)));
    assert_eq!(v.said(&key), Some(5));
    let refuse = |hash: &[u8], key: &BytesN<32>, sig: &[u8]| {
        assert!(v.try_verify(&bytes(hash), key, &bytes(sig)).is_err());
    };
    // The same signature for other flags, another request, another key.
    let mut other = sig.clone();
    other[3] = 7;
    refuse(&digest, &key, &other);
    refuse(&[8; 32], &key, &sig);
    refuse(&digest, &g.w.pq.key_ref(env).pk_hash, &sig);
    refuse(&digest[..31], &key, &sig);
    refuse(&digest, &key, &sig[..sig.len() - 1]);
    // What an owner signs with this key is no witness's word.
    let owner = [
        5u32.to_be_bytes().to_vec(),
        g.witness_key.pk.clone(),
        g.witness_key.raw_sign(&digest, mldsa_verifier::OZ_CONTEXT),
    ]
    .concat();
    refuse(&digest, &key, &owner);
    // It holds for one ledger.
    g.wait(5);
    assert_eq!(v.said(&key), None);
    assert_eq!(v.canonicalize_key(&key), key.clone().into());
    assert_eq!(v.batch_canonicalize_key(&vec![env, key.clone()]).len(), 1);
}
