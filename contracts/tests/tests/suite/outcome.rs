//! Signing what happens to one's balances, for any account.

use drill_market::{DrillMarket, DrillMarketClient, Mode};
use outcome::{Bound, Outcome, OutcomeClient, OutcomeError as O, Step};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    vec, Address, Env, IntoVal, Symbol, Vec,
};

struct T {
    env: Env,
    out: Address,
    market: Address,
    xlm: Address,
    usdc: Address,
    who: Address,
}

impl T {
    fn new() -> Self {
        let env = quanta_tests::env();
        env.ledger().with_mut(|l| l.timestamp = 1_000);
        let token = || {
            env.register_stellar_asset_contract_v2(Address::generate(&env))
                .address()
        };
        let t = T {
            out: env.register(Outcome, ()),
            market: env.register(DrillMarket, ()),
            xlm: token(),
            usdc: token(),
            who: Address::generate(&env),
            env: env.clone(),
        };
        env.mock_all_auths_allowing_non_root_auth();
        StellarAssetClient::new(&env, &t.xlm).mint(&t.who, &200);
        StellarAssetClient::new(&env, &t.usdc).mint(&t.market, &100);
        t
    }
    fn swap(&self, n: i128) -> Step {
        Step {
            contract: self.market.clone(),
            func: Symbol::new(&self.env, "swap"),
            args: (self.who.clone(), self.xlm.clone(), self.usdc.clone(), n).into_val(&self.env),
        }
    }
    fn bound(&self, asset: &Address, min_change: i128) -> Bound {
        Bound {
            asset: asset.clone(),
            min_change,
        }
    }
    fn run(&self, calls: Vec<Step>, bounds: Vec<Bound>) -> Result<Vec<Bound>, O> {
        OutcomeClient::new(&self.env, &self.out)
            .try_run(&self.who, &calls, &bounds, &1_000)
            .map(|r| r.unwrap())
            .map_err(|e| e.unwrap())
    }
    fn held(&self) -> (i128, i128) {
        let of = |t| TokenClient::new(&self.env, t).balance(&self.who);
        (of(&self.xlm), of(&self.usdc))
    }
}

#[test]
fn what_was_signed_happens_or_nothing_does() {
    let t = T::new();
    let e = &t.env;
    let bounds = vec![e, t.bound(&t.xlm, -40), t.bound(&t.usdc, 39)];
    let changes = t.run(vec![e, t.swap(40)], bounds.clone()).unwrap();
    assert_eq!(changes, vec![e, t.bound(&t.xlm, -40), t.bound(&t.usdc, 40)]);
    // The market turns bad after the simulation.
    for mode in [Mode::Keeps, Mode::Greedy] {
        DrillMarketClient::new(e, &t.market).turn(&mode);
        assert_eq!(t.run(vec![e, t.swap(40)], bounds.clone()), Err(O::Broken));
        assert_eq!(t.held(), (160, 40));
    }
    // Several calls are weighed together.
    DrillMarketClient::new(e, &t.market).turn(&Mode::Honest);
    let two = vec![e, t.swap(20), t.swap(21)];
    assert_eq!(t.run(two, bounds.clone()), Err(O::Broken));
    t.run(vec![e, t.swap(20), t.swap(20)], bounds).unwrap();
    assert_eq!(t.held(), (120, 80));
}

#[test]
fn unsound_plans_are_refused() {
    let t = T::new();
    let e = &t.env;
    let ok = vec![e, t.bound(&t.xlm, -40)];
    let bad = [
        (vec![e], ok.clone()),
        (vec![e, t.swap(1)], vec![e]),
        (Vec::from_iter(e, (0..9).map(|_| t.swap(1))), ok.clone()),
        (
            vec![e, t.swap(1)],
            Vec::from_iter(e, (0..9).map(|_| t.bound(&Address::generate(e), 0))),
        ),
        (
            vec![e, t.swap(1)],
            vec![e, t.bound(&t.xlm, -40), t.bound(&t.xlm, -9)],
        ),
    ];
    for (calls, bounds) in bad {
        assert_eq!(t.run(calls, bounds), Err(O::InvalidPlan));
    }
    e.ledger().with_mut(|l| l.timestamp = 1_001);
    assert_eq!(t.run(vec![e, t.swap(1)], ok), Err(O::TooLate));
    assert_eq!(t.held(), (200, 0));
}

#[test]
fn eight_calls_and_eight_bounds_fit() {
    let t = T::new();
    let e = &t.env;
    let mut bounds = vec![e, t.bound(&t.xlm, -40), t.bound(&t.usdc, 8)];
    for _ in 0..6 {
        let other = e.register_stellar_asset_contract_v2(Address::generate(e));
        bounds.push_back(t.bound(&other.address(), 0));
    }
    let calls = Vec::from_iter(e, (0..8).map(|_| t.swap(1)));
    assert_eq!(t.run(calls, bounds).unwrap().len(), 8);
    assert_eq!(t.held(), (192, 8));
}

#[test]
fn nobody_else_can_run_it() {
    let t = T::new();
    let e = &t.env;
    e.set_auths(&[]);
    let r = OutcomeClient::new(e, &t.out).try_run(
        &t.who,
        &vec![e, t.swap(1)],
        &vec![e, t.bound(&t.xlm, -40)],
        &1_000,
    );
    assert!(r.is_err());
}
