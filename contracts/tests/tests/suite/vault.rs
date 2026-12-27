//! Money that no single key can take. Every call is authorized for exactly its
//! arguments and once, as on the network.

use asset_passport::{AssetPassport, AssetPassportClient, Opinion};
use drill_market::{DrillMarket, DrillMarketClient, Mode};
use outcome::Outcome;
use policy_kernel::flag;
use proptest::prelude::*;
use quanta_tests::guarded::{asset, sac, DAY};
use quanta_vault::{
    role, Bound, Grant, Heir, Level, Member, Payment, Plan, Policy, Pulse, QuantaVault,
    QuantaVaultClient, Stage, Tier, VaultError as V, What, Will,
};
use soroban_sdk::{
    contract, contractimpl, symbol_short,
    testutils::{
        storage::Persistent as _, Address as _, IssuerFlags, Ledger as _, MockAuth, MockAuthInvoke,
    },
    token::{StellarAssetClient, TokenClient},
    vec, Address, BytesN, Env, Error, IntoVal, Symbol, TryFromVal, Val, Vec,
};

const HOUR: u64 = 3_600;
const FUNDS: i128 = 10_000;

/// Anna starts, Ben and Cleo approve, Ben, Cleo and Dora are admins, Vera
/// reads, Fred freezes.
pub struct T {
    env: Env,
    at: Address,
    usd: Address,
    eur: Address,
    market: Address,
    anna: Address,
    ben: Address,
    cleo: Address,
    dora: Address,
    vera: Address,
    fred: Address,
    shop: Address,
    haven: Address,
    heirs: [Address; 3],
}

impl T {
    fn plain() -> Self {
        Self::new(|_, _| {})
    }
    fn new(change: impl FnOnce(&T, &mut Policy)) -> Self {
        let env = quanta_tests::env();
        env.ledger().with_mut(|l| {
            l.timestamp = 1_800_000_000;
            l.sequence_number = 5_000_000;
            l.max_entry_ttl = 20_000_000;
        });
        let who = || Address::generate(&env);
        let token = || {
            env.register_stellar_asset_contract_v2(Address::generate(&env))
                .address()
        };
        let mut t = T {
            at: who(),
            usd: token(),
            eur: token(),
            market: env.register(DrillMarket, ()),
            anna: who(),
            ben: who(),
            cleo: who(),
            dora: who(),
            vera: who(),
            fred: who(),
            shop: who(),
            haven: who(),
            heirs: [who(), who(), who()],
            env: env.clone(),
        };
        let mut p = t.policy();
        change(&t, &mut p);
        t.at = env.register(QuantaVault, (p,));
        for x in [&t.usd, &t.eur] {
            env.mock_all_auths();
            StellarAssetClient::new(&env, x).mint(&t.at, &FUNDS);
            StellarAssetClient::new(&env, x).mint(&t.market, &FUNDS);
        }
        env.set_auths(&[]);
        t
    }
    /// The vault has met its market before: the admins have looked at it, and it
    /// has waited in public.
    fn met(&self) {
        let id = self
            .propose(&self.anna, What::Run(self.swap(0, 0)))
            .unwrap();
        let n = self.c().needs(&id);
        assert_eq!((n.approvals, n.admins), (2, true));
        assert_eq!(n.flags & 9, flag::CALLS | flag::NEW_PAYEE);
        self.yes(&[&self.ben, &self.cleo], id);
        self.wait(72 * HOUR);
        self.run(id).unwrap();
    }
    fn policy(&self) -> Policy {
        let e = &self.env;
        let m = |who: &Address, roles| Member {
            who: who.clone(),
            roles,
        };
        let l = |upto, approvals, hours| Level {
            upto,
            approvals,
            hours,
        };
        Policy {
            members: vec![
                e,
                m(&self.anna, role::INITIATOR),
                m(&self.ben, role::INITIATOR | role::APPROVER | role::ADMIN),
                m(&self.cleo, role::APPROVER | role::ADMIN),
                m(&self.dora, role::ADMIN),
                m(&self.vera, role::VERIFIER),
                m(&self.fred, role::FREEZER),
            ],
            tiers: vec![
                e,
                Tier {
                    token: self.usd.clone(),
                    levels: vec![e, l(100, 1, 0), l(1_000, 2, 4)],
                },
            ],
            payees: vec![e, self.shop.clone()],
            callable: vec![e, self.market.clone()],
            haven: Some(self.haven.clone()),
            first_hours: 24,
            separate: true,
            admin_approvals: 2,
            admin_hours: 72,
            verify: 0,
            trip_percent: 0,
            trip_count: 0,
            passport: None,
            verified_only: false,
            will: vec![e],
            day_secs: DAY,
        }
    }
    fn will(&self) -> Will {
        let e = &self.env;
        let h = |n: usize, bps| Heir {
            who: self.heirs[n].clone(),
            bps,
        };
        Will {
            heirs: vec![e, h(0, 5_000), h(1, 3_333), h(2, 1_667)],
            silent_days: 100,
            contest_days: 30,
            confirms: 2,
            stages: vec![
                e,
                Stage {
                    after_days: 0,
                    bps: 2_500,
                },
                Stage {
                    after_days: 365,
                    bps: 10_000,
                },
            ],
            letter: self.hash(1),
            pulse: vec![e],
        }
    }
    fn hash(&self, n: u8) -> BytesN<32> {
        BytesN::from_array(&self.env, &[n; 32])
    }
    fn c(&self) -> QuantaVaultClient<'_> {
        QuantaVaultClient::new(&self.env, &self.at)
    }
    fn wait(&self, secs: u64) {
        self.env.ledger().with_mut(|l| {
            l.timestamp += secs;
            l.sequence_number += (secs / 5) as u32;
        });
    }
    /// `who` authorizes exactly this call, once.
    fn by<R: TryFromVal<Env, Val>>(
        &self,
        who: &Address,
        func: &str,
        args: Vec<Val>,
    ) -> Result<R, V> {
        self.env.mock_auths(&[MockAuth {
            address: who,
            invoke: &MockAuthInvoke {
                contract: &self.at,
                fn_name: func,
                args: args.clone(),
                sub_invokes: &[],
            },
        }]);
        let f = Symbol::new(&self.env, func);
        let r = self.env.try_invoke_contract::<R, Error>(&self.at, &f, args);
        self.env.set_auths(&[]);
        match r {
            Ok(v) => Ok(v.unwrap_or_else(|_| panic!("{func} returned something else"))),
            Err(Ok(e)) => Err(V::try_from(e).unwrap_or_else(|_| panic!("{func}: {e:?}"))),
            Err(Err(e)) => panic!("{func}: {e:?}"),
        }
    }
    fn propose(&self, who: &Address, what: What) -> Result<u64, V> {
        self.by(
            who,
            "propose",
            (who.clone(), what, self.hash(0)).into_val(&self.env),
        )
    }
    fn pay(&self, to: &Address, amount: i128) -> What {
        self.pay_in(&self.usd, to, amount)
    }
    fn pay_in(&self, token: &Address, to: &Address, amount: i128) -> What {
        What::Pay(Payment {
            token: token.clone(),
            to: to.clone(),
            amount,
        })
    }
    fn on(&self, who: &Address, func: &str, id: u64) -> Result<(), V> {
        self.by(who, func, (who.clone(), id).into_val(&self.env))
    }
    fn ttl(&self, key: &Vec<Val>) -> u32 {
        self.env
            .as_contract(&self.at, || self.env.storage().persistent().get_ttl(key))
    }
    fn just(&self, who: &Address, func: &str) -> Result<(), V> {
        self.by(who, func, (who.clone(),).into_val(&self.env))
    }
    fn yes(&self, who: &[&Address], id: u64) {
        for w in who {
            self.on(w, "approve", id).unwrap();
        }
    }
    fn read(&self, id: u64, flags: u32) -> Result<(), V> {
        self.by(
            &self.vera,
            "attest",
            (self.vera.clone(), id, flags).into_val(&self.env),
        )
    }
    /// Nobody has to sign this.
    fn run(&self, id: u64) -> Result<Vec<Bound>, V> {
        self.by(&self.shop, "run", (id,).into_val(&self.env))
    }
    fn holds(&self, token: &Address, who: &Address) -> i128 {
        TokenClient::new(&self.env, token).balance(who)
    }
    fn usd_of(&self, who: &Address) -> i128 {
        self.holds(&self.usd, who)
    }
    /// Changes the policy the proper way.
    fn set(&self, p: &Policy) {
        let id = self.propose(&self.ben, What::Policy(p.clone())).unwrap();
        self.yes(&[&self.cleo, &self.dora], id);
        self.wait(72 * HOUR);
        self.run(id).unwrap();
    }
    fn swap(&self, amount: i128, least: i128) -> Plan {
        let e = &self.env;
        let (me, m) = (self.at.clone(), self.market.clone());
        let args = (me.clone(), self.usd.clone(), self.eur.clone(), amount).into_val(e);
        let pay = Grant {
            contract: self.usd.clone(),
            func: symbol_short!("transfer"),
            args: (me, m.clone(), amount).into_val(e),
            grants: vec![e],
        };
        let bound = |asset: &Address, min_change| Bound {
            asset: asset.clone(),
            min_change,
        };
        Plan {
            calls: vec![
                e,
                Grant {
                    contract: m,
                    func: symbol_short!("swap"),
                    args,
                    grants: vec![e, pay],
                },
            ],
            bounds: vec![e, bound(&self.usd, -amount), bound(&self.eur, least)],
        }
    }
}

// ---- payments ---------------------------------------------------------------

#[test]
fn a_payment_needs_another_person() {
    let t = T::plain();
    let id = t.propose(&t.anna, t.pay(&t.shop, 100)).unwrap();
    assert_eq!(t.run(id), Err(V::Signers));
    assert_eq!(t.on(&t.anna, "approve", id), Err(V::WrongRole));
    t.yes(&[&t.ben], id);
    assert_eq!(t.on(&t.ben, "approve", id), Err(V::Twice));
    let done = t.run(id).unwrap();
    assert_eq!(done.get(0).unwrap().min_change, -100);
    assert_eq!((t.usd_of(&t.shop), t.usd_of(&t.at)), (100, FUNDS - 100));
    // Once.
    assert_eq!(t.run(id), Err(V::NoSuchIntent));
    // Who starts it can't approve it, whatever else they are.
    let id = t.propose(&t.ben, t.pay(&t.shop, 1)).unwrap();
    assert_eq!(t.on(&t.ben, "approve", id), Err(V::OwnIntent));
}

#[test]
fn pieces_need_what_the_whole_needs() {
    let t = T::plain();
    let ids: std::vec::Vec<u64> = (0..3)
        .map(|_| t.propose(&t.anna, t.pay(&t.shop, 60)).unwrap())
        .collect();
    ids.iter().for_each(|id| t.yes(&[&t.ben], *id));
    t.run(ids[0]).unwrap();
    // The second one brings the day to 120.
    let n = t.c().needs(&ids[1]);
    assert_eq!((n.approvals, n.have, n.reason), (2, 1, V::Signers as u32));
    assert_eq!(t.run(ids[1]), Err(V::Signers));
    t.yes(&[&t.cleo], ids[1]);
    assert_eq!(t.run(ids[1]), Err(V::TooEarly));
    t.wait(4 * HOUR);
    t.run(ids[1]).unwrap();
    // The next day it is small again.
    t.wait(DAY);
    t.run(ids[2]).unwrap();
}

#[test]
fn a_new_payee_waits_a_day_and_is_known_then() {
    let t = T::plain();
    let new = Address::generate(&t.env);
    let id = t.propose(&t.anna, t.pay(&new, 10)).unwrap();
    t.yes(&[&t.ben], id);
    let n = t.c().needs(&id);
    assert_eq!((n.flags, n.reason), (flag::NEW_PAYEE, V::TooEarly as u32));
    assert_eq!(t.run(id), Err(V::TooEarly));
    t.wait(DAY - 5);
    assert_eq!(t.run(id), Err(V::TooEarly));
    t.wait(5);
    t.run(id).unwrap();
    let id = t.propose(&t.anna, t.pay(&new, 10)).unwrap();
    t.yes(&[&t.ben], id);
    t.run(id).unwrap();
    // It counted, although it was announced.
    assert_eq!(t.c().state().spent.get(0).unwrap().amount, 20);
    let paid: Vec<Val> = (symbol_short!("Paid"), new).into_val(&t.env);
    assert_eq!(t.ttl(&paid), 180 * 17_280);
}

#[test]
fn beyond_every_level_admins_decide() {
    let t = T::plain();
    for what in [t.pay(&t.shop, 1_001), t.pay_in(&t.eur, &t.shop, 1)] {
        let id = t.propose(&t.ben, what).unwrap();
        let n = t.c().needs(&id);
        assert_eq!((n.approvals, n.admins), (2, true));
        t.yes(&[&t.cleo], id);
        assert_eq!(t.run(id), Err(V::Signers));
        t.yes(&[&t.dora], id);
        t.wait(71 * HOUR);
        assert_eq!(t.run(id), Err(V::TooEarly));
        t.wait(HOUR);
        t.run(id).unwrap();
        // It makes the rest of the day as strict.
        let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
        t.yes(&[&t.ben], id);
        let _ = t.run(id);
        t.wait(DAY);
    }
    assert_eq!(t.usd_of(&t.shop), 1_002);
}

#[test]
fn intents_run_out() {
    let t = T::plain();
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.yes(&[&t.ben], id);
    t.wait(14 * DAY - 5);
    assert_eq!(t.c().needs(&id).reason, 0);
    t.wait(5);
    assert_eq!(t.run(id), Err(V::Expired));
    assert_eq!(t.on(&t.cleo, "approve", id), Err(V::Expired));
}

#[test]
fn nobody_does_more_than_their_role() {
    let t = T::new(|t, p| p.will = vec![&t.env, t.will()]);
    let stranger = Address::generate(&t.env);
    let all = [
        (&t.anna, role::INITIATOR),
        (&t.ben, role::INITIATOR | role::APPROVER | role::ADMIN),
        (&t.cleo, role::APPROVER | role::ADMIN),
        (&t.dora, role::ADMIN),
        (&t.vera, role::VERIFIER),
        (&t.fred, role::FREEZER),
        (&stranger, 0),
        (&t.heirs[0], 0),
    ];
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    for (who, has) in all {
        let is = |r: Result<(), V>, needs: u32, f: &str| {
            let ok = r != Err(V::WrongRole);
            assert_eq!(ok, has & needs != 0, "{f} with {has}");
        };
        let start = |w| t.propose(who, w).map(|_| ());
        is(start(t.pay(&t.shop, 1)), role::INITIATOR, "pay");
        is(start(What::Run(t.swap(1, 1))), role::INITIATOR, "run");
        is(start(What::Policy(t.policy())), role::ADMIN, "policy");
        is(start(What::Thaw), role::ADMIN, "thaw");
        is(
            t.on(who, "approve", id),
            role::APPROVER | role::ADMIN,
            "approve",
        );
        let args = (who.clone(), id, 1u32).into_val(&t.env);
        is(t.by(who, "attest", args), role::VERIFIER, "attest");
        is(t.just(who, "freeze"), role::FREEZER, "freeze");
        let args = (who.clone(), vec![&t.env, t.usd.clone()]).into_val(&t.env);
        let r = t.by::<Vec<Bound>>(who, "sweep", args).map(|_| ());
        is(r, role::FREEZER, "sweep");
        let owners = role::INITIATOR | role::APPROVER | role::ADMIN;
        is(t.just(who, "check_in"), owners, "check_in");
        let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
        is(t.on(who, "reject", id), owners | role::FREEZER, "reject");
    }
    // Nothing works without the authorization.
    let c = t.c();
    assert!(c.try_approve(&t.ben, &id).is_err());
    assert!(c.try_freeze(&t.fred).is_err());
    assert!(c.try_check_in(&t.ben).is_err());
    assert!(c.try_reject(&t.ben, &id).is_err());
    assert!(c.try_attest(&t.vera, &id, &127).is_err());
    assert!(c
        .try_propose(&t.anna, &t.pay(&t.shop, 1), &t.hash(0))
        .is_err());
}

#[test]
fn an_approval_counts_only_as_long_as_the_role() {
    let t = T::plain();
    let id = t.propose(&t.anna, t.pay(&t.shop, 100)).unwrap();
    t.yes(&[&t.ben], id);
    let mut p = t.policy();
    let mut ben = p.members.get(1).unwrap();
    ben.roles = role::ADMIN;
    p.members.set(1, ben);
    p.members.push_back(Member {
        who: t.shop.clone(),
        roles: role::APPROVER | role::ADMIN,
    });
    t.set(&p);
    assert_eq!(t.run(id), Err(V::Signers));
    t.yes(&[&t.cleo], id);
    t.run(id).unwrap();
}

#[test]
fn impossible_things_are_refused_at_once() {
    let t = T::plain();
    let r = t.propose(&t.anna, t.pay(&t.shop, -1));
    assert_eq!(r, Err(V::Amount));
    // More than there is: found out when it runs, and nothing has happened.
    let id = t.propose(&t.ben, t.pay(&t.shop, FUNDS + 1)).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(72 * HOUR);
    assert!(t.c().try_run(&id).is_err());
    assert_eq!(t.c().state().spent.get(0).unwrap().amount, 0);
}

// ---- the second reader ------------------------------------------------------

#[test]
fn a_verifier_has_to_have_seen_every_danger() {
    let t = T::new(|_, p| p.verify = flag::ALL);
    // Nothing dangerous.
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.yes(&[&t.ben], id);
    t.run(id).unwrap();
    let new = Address::generate(&t.env);
    let id = t.propose(&t.ben, t.pay(&new, 2_000)).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(72 * HOUR);
    assert_eq!(t.run(id), Err(V::WitnessMissing));
    t.read(id, flag::NEW_PAYEE).unwrap();
    assert_eq!(t.run(id), Err(V::WitnessBlind));
    t.read(id, flag::NEW_PAYEE | flag::LARGE).unwrap();
    t.run(id).unwrap();
    // The policy too.
    let id = t.propose(&t.ben, What::Policy(t.policy())).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(72 * HOUR);
    assert_eq!(t.run(id), Err(V::WitnessMissing));
    t.read(id, flag::CONTROL).unwrap();
    t.run(id).unwrap();
}

#[test]
fn one_verifier_has_to_have_seen_all_of_it() {
    let verifier = |who: &Address| Member {
        who: who.clone(),
        roles: role::VERIFIER,
    };
    let t = T::new(|t, p| {
        p.verify = flag::ALL;
        p.members.push_back(verifier(&t.heirs[0]));
    });
    let (vera, gus) = (&t.vera, &t.heirs[0]);
    let read = |who: &Address, id: u64, flags: u32| {
        t.by::<()>(who, "attest", (who.clone(), id, flags).into_val(&t.env))
            .unwrap()
    };
    let start = || {
        let new = Address::generate(&t.env);
        let id = t.propose(&t.ben, t.pay(&new, 2_000)).unwrap();
        t.yes(&[&t.cleo, &t.dora], id);
        t.wait(72 * HOUR);
        id
    };
    let both = flag::NEW_PAYEE | flag::LARGE;
    // Half and half isn't a whole.
    let id = start();
    read(vera, id, flag::NEW_PAYEE);
    read(gus, id, flag::LARGE);
    assert_eq!(t.run(id), Err(V::WitnessBlind));
    // Reading again replaces only what the same verifier said.
    read(vera, id, both);
    assert_eq!(t.c().intent(&id).unwrap().readings.len(), 2);
    assert_eq!(t.c().needs(&id).reason, 0);
    read(vera, id, 0);
    assert_eq!(t.run(id), Err(V::WitnessBlind));
    read(gus, id, both);
    t.run(id).unwrap();
    // Whoever comes first or last, one who saw it all is enough.
    let (first, last) = (start(), start());
    read(vera, first, both);
    read(gus, first, 0);
    t.run(first).unwrap();
    read(gus, last, 0);
    read(vera, last, both);
    assert_eq!(t.c().needs(&last).reason, 0);
    // Not from somebody who is no verifier any more.
    let mut p = t.c().policy();
    let at = p.members.iter().position(|m| m.who == *vera).unwrap();
    p.members.remove(at as u32);
    let id = t.propose(&t.ben, What::Policy(p)).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    read(gus, id, flag::CONTROL);
    t.wait(72 * HOUR);
    t.run(id).unwrap();
    assert_eq!(t.run(last), Err(V::WitnessBlind));
}

// ---- emergencies ------------------------------------------------------------

#[test]
fn one_freezer_stops_everything_and_brings_it_home() {
    let t = T::plain();
    let e = &t.env;
    let id = t.propose(&t.anna, t.pay(&t.shop, 100)).unwrap();
    t.yes(&[&t.ben], id);
    let sweep = |list: Vec<Address>| {
        t.by::<Vec<Bound>>(&t.fred, "sweep", (t.fred.clone(), list).into_val(e))
    };
    assert_eq!(sweep(vec![e, t.usd.clone()]), Err(V::NotFrozen));
    t.just(&t.fred, "freeze").unwrap();
    assert_eq!(t.run(id), Err(V::Frozen));
    let taken = sweep(vec![e, t.usd.clone(), t.eur.clone(), t.usd.clone()]).unwrap();
    assert_eq!(taken.len(), 2);
    assert_eq!((t.usd_of(&t.haven), t.usd_of(&t.at)), (FUNDS, 0));
    assert_eq!(t.just(&t.fred, "freeze"), Err(V::TooSoon));
    t.wait(DAY);
    assert_eq!(t.c().needs(&id).reason, 0);
    t.wait(2 * DAY - 5);
    assert_eq!(t.just(&t.fred, "freeze"), Err(V::TooSoon));
    t.wait(5);
    t.just(&t.fred, "freeze").unwrap();

    let t = T::new(|_, p| p.haven = None);
    t.just(&t.fred, "freeze").unwrap();
    let args = (t.fred.clone(), vec![&t.env, t.usd.clone()]).into_val(&t.env);
    let r = t.by::<Vec<Bound>>(&t.fred, "sweep", args);
    assert_eq!(r, Err(V::NoHaven));
}

#[test]
fn admins_end_a_freeze_and_pay_the_haven_in_one() {
    let t = T::plain();
    t.just(&t.fred, "freeze").unwrap();
    let id = t.propose(&t.anna, t.pay(&t.haven, 50)).unwrap();
    t.yes(&[&t.ben], id);
    t.run(id).unwrap();
    let id = t.propose(&t.ben, What::Thaw).unwrap();
    t.yes(&[&t.cleo], id);
    assert_eq!(t.run(id), Err(V::Signers));
    t.yes(&[&t.dora], id);
    t.run(id).unwrap();
    let id = t.propose(&t.anna, t.pay(&t.shop, 10)).unwrap();
    t.yes(&[&t.ben], id);
    t.run(id).unwrap();
}

#[test]
fn the_breaker_stops_a_burst() {
    let t = T::new(|_, p| p.trip_count = 3);
    let ids: std::vec::Vec<u64> = (0..4)
        .map(|_| t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap())
        .collect();
    ids.iter().for_each(|id| t.yes(&[&t.ben], *id));
    ids[..3]
        .iter()
        .for_each(|id| t.run(*id).map(|_| ()).unwrap());
    assert_eq!(t.run(ids[3]), Err(V::Frozen));
    t.wait(DAY);
    t.run(ids[3]).unwrap();

    let t = T::new(|_, p| p.trip_percent = 50);
    let id = t.propose(&t.anna, t.pay(&t.shop, 500)).unwrap();
    t.yes(&[&t.ben, &t.cleo], id);
    t.wait(4 * HOUR);
    t.run(id).unwrap();
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.yes(&[&t.ben, &t.cleo], id);
    t.wait(4 * HOUR);
    assert_eq!(t.run(id), Err(V::Frozen));
}

/// Two tokens don't make two thefts.
#[test]
fn the_line_counts_all_tokens_together() {
    let t = T::new(|t, p| {
        p.trip_percent = 50;
        p.tiers.push_back(Tier {
            token: t.eur.clone(),
            levels: p.tiers.get(0).unwrap().levels,
        });
    });
    let admins = |token: &Address, amount| {
        let id = t.propose(&t.anna, t.pay_in(token, &t.shop, amount));
        t.c().needs(&id.unwrap()).admins
    };
    assert!(!admins(&t.eur, 500));
    assert!(admins(&t.eur, 501));
    let id = t.propose(&t.anna, t.pay(&t.shop, 400)).unwrap();
    t.yes(&[&t.ben, &t.cleo], id);
    t.wait(4 * HOUR);
    t.run(id).unwrap();
    // Four of ten parts are gone, so one is left, whatever the token.
    for token in [&t.usd, &t.eur] {
        assert!(!admins(token, 100));
        assert!(admins(token, 101));
    }
}

// ---- the policy -------------------------------------------------------------

#[test]
fn a_member_cannot_veto_their_own_removal() {
    let t = T::plain();
    let mut p = t.policy();
    // Cleo's key is stolen.
    p.members.remove(2);
    p.members.push_back(Member {
        who: t.shop.clone(),
        roles: role::APPROVER | role::ADMIN,
    });
    let id = t.propose(&t.ben, What::Policy(p.clone())).unwrap();
    assert_eq!(t.on(&t.cleo, "reject", id), Err(V::NoSay));
    // Ben and Dora are only two of three, and the policy needs two approvals
    // besides the one who starts it. So it takes a policy with more admins. Here
    // it stays open, and nothing worse happens.
    t.yes(&[&t.dora], id);
    t.wait(72 * HOUR);
    assert_eq!(t.run(id), Err(V::Signers));
    // The others can still say no.
    t.on(&t.fred, "reject", id).unwrap();
    assert_eq!(t.run(id), Err(V::NoSuchIntent));
}

#[test]
fn a_new_policy_keeps_what_was_spent() {
    let t = T::plain();
    let mut p = t.policy();
    p.tiers.insert(
        0,
        Tier {
            token: t.eur.clone(),
            levels: p.tiers.get(0).unwrap().levels,
        },
    );
    let id = t.propose(&t.ben, What::Policy(p)).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(71 * HOUR);
    let a = t.propose(&t.anna, t.pay(&t.shop, 90)).unwrap();
    t.yes(&[&t.ben], a);
    t.run(a).unwrap();
    t.wait(HOUR);
    t.run(id).unwrap();
    let spent = t.c().state().spent;
    assert_eq!(
        (spent.get(0).unwrap().amount, spent.get(1).unwrap().amount),
        (0, 90)
    );
}

type Bad<'a> = (&'a str, &'a dyn Fn(&mut Policy));

#[test]
fn unsound_policies_never_come_into_being() {
    let t = T::new(|t, p| p.will = vec![&t.env, t.will()]);
    let e = &t.env;
    let who = || Address::generate(e);
    let member = |n: u32, roles: u32| {
        move |p: &mut Policy| {
            let mut m = p.members.get(n).unwrap();
            m.roles = roles;
            p.members.set(n, m)
        }
    };
    let level = |upto, approvals, hours| Level {
        upto,
        approvals,
        hours,
    };
    let levels = |list: Vec<Level>| {
        move |p: &mut Policy| {
            let token = p.tiers.get(0).unwrap().token;
            p.tiers = vec![
                &p.tiers.env().clone(),
                Tier {
                    token,
                    levels: list.clone(),
                },
            ]
        }
    };
    let will = |f: fn(&mut Will)| {
        move |p: &mut Policy| {
            let mut w = p.will.get(0).unwrap();
            f(&mut w);
            p.will.set(0, w)
        }
    };
    let bad: [Bad; 47] = [
        ("nobody starts", &|p| {
            member(0, role::APPROVER)(p);
            member(1, role::APPROVER | role::ADMIN)(p)
        }),
        ("no role", &member(0, 0)),
        ("unknown role", &member(0, 32)),
        (
            "a verifier who pays",
            &member(4, role::VERIFIER | role::INITIATOR),
        ),
        (
            "a verifier who freezes",
            &member(4, role::VERIFIER | role::FREEZER),
        ),
        ("twice a member", &|p| {
            p.members.push_back(p.members.get(0).unwrap())
        }),
        ("the vault itself", &|p| {
            p.members.push_back(Member {
                who: t.at.clone(),
                roles: 1,
            })
        }),
        ("a crowd", &|p| {
            (0..11).for_each(|_| {
                p.members.push_back(Member {
                    who: who(),
                    roles: 1,
                })
            })
        }),
        ("too few approvers", &member(2, role::ADMIN)),
        ("too few admins", &member(3, role::INITIATOR)),
        ("no admin approval", &|p| p.admin_approvals = 0),
        ("three of two others", &|p| p.admin_approvals = 3),
        ("admins easier than approvers", &|p| p.admin_approvals = 1),
        ("admins faster than a level", &|p| {
            p.admin_hours = 3;
            p.first_hours = 0
        }),
        ("admins faster than a first payment", &|p| {
            p.first_hours = 73
        }),
        ("no admin wait", &|p| {
            p.admin_hours = 0;
            p.first_hours = 0;
            levels(vec![e, level(1, 1, 0)])(p)
        }),
        ("a month and more", &|p| p.admin_hours = 721),
        ("no levels", &levels(vec![e])),
        ("free of approval", &levels(vec![e, level(1, 0, 0)])),
        (
            "falling levels",
            &levels(vec![e, level(9, 1, 0), level(5, 1, 0)]),
        ),
        (
            "more for fewer",
            &levels(vec![e, level(1, 2, 0), level(5, 1, 0)]),
        ),
        (
            "more sooner",
            &levels(vec![e, level(1, 1, 5), level(5, 1, 0)]),
        ),
        ("many levels", &|p| {
            levels(Vec::from_iter(e, (1..6).map(|n| level(n, 1, 0))))(p)
        }),
        ("a token twice", &|p| {
            p.tiers.push_back(p.tiers.get(0).unwrap())
        }),
        ("many tokens", &|p| {
            let levels = p.tiers.get(0).unwrap().levels;
            (0..8).for_each(|_| {
                p.tiers.push_back(Tier {
                    token: who(),
                    levels: levels.clone(),
                })
            })
        }),
        ("many payees", &|p| {
            (0..24).for_each(|_| p.payees.push_back(who()))
        }),
        ("many contracts", &|p| {
            (0..12).for_each(|_| p.callable.push_back(who()))
        }),
        ("calls itself", &|p| p.callable.push_back(t.at.clone())),
        ("calls its money", &|p| p.callable.push_back(t.usd.clone())),
        ("its own haven", &|p| p.haven = Some(t.at.clone())),
        ("unknown danger", &|p| p.verify = 128),
        ("nobody reads", &|p| {
            p.verify = 1;
            p.members.remove(4);
        }),
        ("9 percent", &|p| p.trip_percent = 9),
        ("2 payments", &|p| p.trip_count = 2),
        ("verified by whom", &|p| p.verified_only = true),
        ("a day of 23 seconds", &|p| p.day_secs = 23),
        ("two wills", &|p| p.will.push_back(p.will.get(0).unwrap())),
        (
            "99 percent",
            &will(|w| {
                let mut h = w.heirs.get(0).unwrap();
                h.bps -= 1;
                w.heirs.set(0, h)
            }),
        ),
        ("no heirs", &will(|w| w.heirs = Vec::new(w.heirs.env()))),
        (
            "stages that end early",
            &will(|w| {
                w.stages.pop_back();
            }),
        ),
        (
            "stages in one moment",
            &will(|w| {
                let mut s = w.stages.get(1).unwrap();
                s.after_days = 0;
                w.stages.set(1, s)
            }),
        ),
        ("no silence", &will(|w| w.silent_days = 0)),
        ("more yes than people", &will(|w| w.confirms = 5)),
        ("a freezer who is an heir says yes twice", &|p| {
            let mut w = p.will.get(0).unwrap();
            let mut h = w.heirs.get(2).unwrap();
            h.who = t.fred.clone();
            w.heirs.set(2, h);
            w.confirms = 4;
            p.will.set(0, w)
        }),
        ("the approver who starts it counts", &|p| {
            // Two approvals, two approvers, and nobody else to start it.
            member(0, role::VERIFIER)(p)
        }),
        (
            "a stage that adds nothing",
            &will(|w| {
                let e = w.stages.env().clone();
                let s = |after_days, bps| Stage { after_days, bps };
                w.stages = vec![&e, s(0, 2_500), s(9, 2_500), s(365, 10_000)]
            }),
        ),
        (
            "an heir of nothing",
            &will(|w| {
                let mut h = w.heirs.get(0).unwrap();
                h.bps = 0;
                w.heirs.set(0, h);
                let mut h = w.heirs.get(1).unwrap();
                h.bps = 8_333;
                w.heirs.set(1, h)
            }),
        ),
    ];
    let good = t.c().policy();
    for (name, f) in bad {
        let mut p = good.clone();
        f(&mut p);
        let r = t.propose(&t.ben, What::Policy(p));
        assert_eq!(r, Err(V::InvalidPolicy), "{name}");
    }
    // Three heirs and a freezer are four people.
    let mut p = good.clone();
    will(|w| w.confirms = 4)(&mut p);
    t.propose(&t.ben, What::Policy(p)).unwrap();
    // The clock never changes.
    let mut p = good;
    p.day_secs = 100;
    let r = t.propose(&t.ben, What::Policy(p));
    assert_eq!(r, Err(V::InvalidPolicy));
}

#[test]
#[should_panic(expected = "Error(Contract, #20)")]
fn not_even_at_birth() {
    T::new(|_, p| p.admin_approvals = 0);
}

#[test]
fn one_person_can_have_a_vault_too() {
    let t = T::new(|t, p| {
        let e = &t.env;
        let me = role::INITIATOR | role::APPROVER | role::ADMIN;
        p.members = vec![
            e,
            Member {
                who: t.anna.clone(),
                roles: me,
            },
            Member {
                who: t.fred.clone(),
                roles: role::FREEZER,
            },
        ];
        p.separate = false;
        p.admin_approvals = 1;
        let mut tier = p.tiers.get(0).unwrap();
        tier.levels = vec![
            e,
            Level {
                upto: 100,
                approvals: 1,
                hours: 24,
            },
        ];
        p.tiers.set(0, tier);
    });
    // Whoever has the key still has to wait in public, and Fred can say no.
    let id = t.propose(&t.anna, t.pay(&t.shop, 100)).unwrap();
    assert_eq!(t.run(id), Err(V::TooEarly));
    t.wait(DAY);
    t.run(id).unwrap();
    let id = t.propose(&t.anna, t.pay(&t.shop, 9_000)).unwrap();
    t.on(&t.fred, "reject", id).unwrap();
    t.wait(72 * HOUR);
    assert_eq!(t.run(id), Err(V::NoSuchIntent));
}

// ---- plans ------------------------------------------------------------------

#[test]
fn a_plan_is_held_to_its_balances() {
    let t = T::plain();
    t.met();
    let start = |plan| {
        let id = t.propose(&t.anna, What::Run(plan)).unwrap();
        t.yes(&[&t.ben, &t.cleo], id);
        id
    };
    let id = start(t.swap(90, 90));
    let n = t.c().needs(&id);
    assert_eq!((n.approvals, n.admins, n.flags), (1, false, 0));
    let changes = t.run(id).unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (t.usd_of(&t.at), t.holds(&t.eur, &t.at)),
        (FUNDS - 90, FUNDS + 90)
    );
    assert_eq!(t.c().state().spent.get(0).unwrap().amount, 90);
    // The market turns bad after everybody has looked.
    let id = start(t.swap(9, 9));
    for mode in [Mode::Keeps, Mode::Greedy] {
        DrillMarketClient::new(&t.env, &t.market).turn(&mode);
        assert!(t.c().try_run(&id).is_err());
    }
    assert_eq!(t.usd_of(&t.at), FUNDS - 90);
    DrillMarketClient::new(&t.env, &t.market).turn(&Mode::Honest);
    t.run(id).unwrap();
}

#[test]
fn a_plan_cannot_hide_a_payment() {
    let t = T::plain();
    t.met();
    let e = &t.env;
    let me = t.at.clone();
    let grant = |c: &Address, f: &str, args: Vec<Val>, grants: Vec<Grant>| Grant {
        contract: c.clone(),
        func: Symbol::new(e, f),
        args,
        grants,
    };
    let plan = |g: Grant| Plan {
        calls: vec![e, g],
        bounds: vec![e],
    };
    let pay: Vec<Val> = (me.clone(), t.shop.clone(), 5i128).into_val(e);
    let theirs: Vec<Val> = (t.shop.clone(), t.ben.clone(), 5i128).into_val(e);
    let unweighed = Address::generate(e);
    let bad = [
        plan(grant(&t.usd, "transfer", pay.clone(), vec![e])),
        plan(grant(&t.usd, "burn", pay.clone(), vec![e])),
        plan(grant(&t.usd, "transfer_from", pay.clone(), vec![e])),
        plan(grant(&t.at, "check_in", vec![e], vec![e])),
        plan(grant(
            &t.market,
            "x",
            vec![e],
            vec![e, grant(&t.at, "x", vec![e], vec![e])],
        )),
        plan(grant(
            &t.market,
            "x",
            vec![e],
            vec![e, grant(&t.usd, "transfer", theirs, vec![e])],
        )),
        plan(grant(
            &t.market,
            "x",
            vec![e],
            vec![e, grant(&unweighed, "transfer", pay.clone(), vec![e])],
        )),
        plan(grant(
            &t.market,
            "x",
            vec![e],
            Vec::from_iter(e, (0..17).map(|_| grant(&t.market, "y", vec![e], vec![e]))),
        )),
        Plan {
            calls: vec![e],
            bounds: vec![e],
        },
        Plan {
            calls: Vec::from_iter(e, (0..9).map(|_| grant(&t.market, "x", vec![e], vec![e]))),
            bounds: vec![e],
        },
        {
            let mut p = t.swap(1, 1);
            p.bounds.push_back(p.bounds.get(0).unwrap());
            p
        },
    ];
    for (n, p) in bad.into_iter().enumerate() {
        let r = t.propose(&t.anna, What::Run(p));
        assert_eq!(r, Err(V::InvalidPlan), "{n}");
    }
    // A payment that the plan's bounds don't mention is found when it runs.
    let mut p = t.swap(50, 50);
    p.bounds.remove(0);
    let id = t.propose(&t.anna, What::Run(p)).unwrap();
    t.yes(&[&t.ben], id);
    assert_eq!(t.run(id), Err(V::Broken));
}

#[test]
fn rights_and_strangers_need_admins() {
    let t = T::plain();
    t.met();
    let e = &t.env;
    let needs = |plan: Plan| {
        let id = t.propose(&t.ben, What::Run(plan)).unwrap();
        let n = t.c().needs(&id);
        (id, n.admins, n.flags)
    };
    let until = e.ledger().sequence() + 100_000;
    let approve = Plan {
        calls: vec![
            e,
            Grant {
                contract: t.usd.clone(),
                func: symbol_short!("approve"),
                args: (t.at.clone(), t.shop.clone(), 5i128, until).into_val(e),
                grants: vec![e],
            },
        ],
        bounds: vec![e],
    };
    let (id, admins, flags) = needs(approve);
    assert_eq!((admins, flags), (true, flag::CALLS));
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(72 * HOUR);
    t.run(id).unwrap();
    // A contract that isn't listed.
    let other = e.register(Outcome, ());
    let mut p = t.swap(1, 1);
    let mut g = p.calls.get(0).unwrap();
    g.contract = other;
    p.calls.set(0, g);
    assert!(needs(p).1);
    // More than any level allows.
    let (_, admins, flags) = needs(t.swap(1_001, 1_001));
    assert_eq!((admins, flags), (true, flag::CALLS));
    assert!(!needs(t.swap(1_000, 1_000)).1);
    // A token without levels leaves. That none of it may leave is fine.
    for (min_change, admins) in [(-1, true), (0, false)] {
        let mut p = t.swap(1, 1);
        let asset = t.eur.clone();
        p.bounds.set(1, Bound { asset, min_change });
        assert_eq!(needs(p).1, admins);
    }
    // The money goes to somebody else than the market.
    let to = |who: &Address| {
        let mut p = t.swap(1, 1);
        let mut call = p.calls.get(0).unwrap();
        let mut pay = call.grants.get(0).unwrap();
        pay.args.set(1, who.into_val(e));
        call.grants.set(0, pay);
        p.calls.set(0, call);
        needs(p).1
    };
    assert!(!to(&t.shop));
    assert!(to(&Address::generate(e)));
    // Rights that outlast the plan, given directly or on the way.
    for f in ["approve", "set_admin", "increase_allowance"] {
        for nested in [false, true] {
            let mut p = t.swap(1, 1);
            let give = Grant {
                contract: t.usd.clone(),
                func: Symbol::new(e, f),
                args: vec![e],
                grants: vec![e],
            };
            if nested {
                let mut call = p.calls.get(0).unwrap();
                call.grants.push_back(give);
                p.calls.set(0, call);
            } else {
                p.calls.push_back(give);
            }
            assert!(needs(p).1, "{f}");
        }
    }
}

#[test]
fn eight_calls_and_eight_bounds_fit() {
    let t = T::plain();
    t.met();
    let mut p = t.swap(1, 1);
    let call = p.calls.get(0).unwrap();
    (0..7).for_each(|_| p.calls.push_back(call.clone()));
    let bound = |asset: &Address, min_change| Bound {
        asset: asset.clone(),
        min_change,
    };
    p.bounds = vec![&t.env, bound(&t.usd, -8), bound(&t.eur, 8)];
    for _ in 0..6 {
        let other = t
            .env
            .register_stellar_asset_contract_v2(Address::generate(&t.env));
        p.bounds.push_back(bound(&other.address(), 0));
    }
    let id = t.propose(&t.anna, What::Run(p.clone())).unwrap();
    t.yes(&[&t.ben], id);
    // Whether so much fits into one transaction is up to the network.
    t.env.cost_estimate().budget().reset_unlimited();
    t.run(id).unwrap();
    assert_eq!(t.usd_of(&t.at), FUNDS - 8);
    p.bounds.push_back(bound(&Address::generate(&t.env), 0));
    let r = t.propose(&t.anna, What::Run(p));
    assert_eq!(r, Err(V::InvalidPlan));
}

#[test]
fn a_vault_deals_with_real_assets_only() {
    let t = T::new(|t, p| {
        let e = &t.env;
        let list = vec![e, t.anna.clone()];
        p.passport = Some(e.register(AssetPassport, (list, 1u32, 100u64)));
        p.verified_only = true;
    });
    t.met();
    let e = &t.env;
    let passport = AssetPassportClient::new(e, &t.c().policy().passport.unwrap());
    let vouch = |code: &str| {
        e.mock_all_auths();
        let a = passport.attest(
            &t.anna,
            &asset(e, code, &[1; 32]),
            &soroban_sdk::String::from_str(e, ""),
            &Opinion::Vouch,
            &t.hash(0),
        );
        e.set_auths(&[]);
        a
    };
    vouch("USDC");
    let fake = sac(e, &asset(e, "USDC", &[2; 32]));
    let with = |a: &Address| {
        let mut p = t.swap(1, 1);
        p.bounds.set(
            1,
            Bound {
                asset: a.clone(),
                min_change: 1,
            },
        );
        t.propose(&t.anna, What::Run(p))
    };
    assert_eq!(with(&fake), Err(V::FakeAsset));
    let id = with(&t.eur).unwrap();
    let n = t.c().needs(&id);
    assert_eq!((n.admins, n.flags), (true, flag::ASSET));
    // Among verified assets a trade is everyday business.
    let real = |code| vouch(code);
    let mut p = t.c().policy();
    let mut tier = p.tiers.get(0).unwrap();
    let (gold, usdc) = (real("GOLD"), real("USDC"));
    tier.token = usdc.clone();
    p.tiers = vec![e, tier];
    t.set(&p);
    let trade = |sell: &Address, buy: &Address| {
        let mut p = t.swap(1, 1);
        let mut call = p.calls.get(0).unwrap();
        let mut pay = call.grants.get(0).unwrap();
        pay.contract = sell.clone();
        call.grants.set(0, pay);
        p.calls.set(0, call);
        let bound = |asset: &Address, min_change| Bound {
            asset: asset.clone(),
            min_change,
        };
        p.bounds = vec![e, bound(sell, -1), bound(buy, 1)];
        let id = t.propose(&t.anna, What::Run(p)).unwrap();
        let n = t.c().needs(&id);
        (n.admins, n.flags)
    };
    assert_eq!(trade(&usdc, &gold), (false, 0));
    assert_eq!(trade(&usdc, &t.eur), (true, flag::ASSET));
    // Without that rule an unknown asset is named, and the levels decide.
    p.verified_only = false;
    t.set(&p);
    assert_eq!(trade(&usdc, &t.eur), (false, flag::ASSET));
}

// ---- heirs ------------------------------------------------------------------

fn family() -> T {
    let t = T::new(|t, p| p.will = vec![&t.env, t.will()]);
    t.env.mock_all_auths();
    t.env.set_auths(&[]);
    t
}

impl T {
    fn settle(&self) -> Result<i128, V> {
        self.by(
            &self.shop,
            "settle",
            (self.usd.clone(),).into_val(&self.env),
        )
    }
    fn open(&self) {
        self.just(&self.heirs[0], "estate_open").unwrap();
        self.just(&self.heirs[1], "estate_confirm").unwrap();
    }
    fn got(&self) -> [i128; 3] {
        [0, 1, 2].map(|n| self.usd_of(&self.heirs[n]))
    }
}

#[test]
fn the_family_gets_it_in_stages_after_a_long_silence() {
    let t = family();
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::StillAlive));
    t.wait(100 * DAY - 5);
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::StillAlive));
    t.wait(5);
    assert_eq!(t.just(&t.anna, "estate_open"), Err(V::NotAnHeir));
    assert_eq!(t.just(&t.heirs[1], "estate_confirm"), Err(V::NoEstate));
    assert_eq!(t.settle(), Err(V::NoEstate));
    t.just(&t.heirs[0], "estate_open").unwrap();
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::Twice));
    assert_eq!(t.just(&t.heirs[0], "estate_confirm"), Err(V::Twice));
    t.wait(30 * DAY);
    assert_eq!(t.settle(), Err(V::Signers));
    assert_eq!(t.just(&t.ben, "estate_confirm"), Err(V::NotAnHeir));
    t.just(&t.fred, "estate_confirm").unwrap();
    // A quarter, split 50, 33.33 and 16.67 percent.
    assert_eq!(t.settle(), Ok(2_500));
    assert_eq!(t.got(), [1_250, 833, 417]);
    assert_eq!(t.settle(), Err(V::NothingDue));
    // Something arrives late: a quarter of that is due too.
    t.env.mock_all_auths();
    StellarAssetClient::new(&t.env, &t.usd).mint(&t.at, &4_000);
    t.env.set_auths(&[]);
    assert_eq!(t.settle(), Ok(1_000));
    t.wait(365 * DAY - 5);
    assert_eq!(t.settle(), Err(V::NothingDue));
    t.wait(5);
    assert_eq!(t.settle(), Ok(10_500));
    assert_eq!(t.got().iter().sum::<i128>(), 14_000);
    assert_eq!(t.usd_of(&t.at), 0);
    assert_eq!(t.c().released(&t.usd).unwrap().total, 14_000);
}

#[test]
fn one_sign_of_life_ends_it_at_any_time() {
    for act in 0..4 {
        let t = family();
        t.wait(100 * DAY);
        t.open();
        t.wait(30 * DAY);
        assert_eq!(t.settle(), Ok(2_500));
        match act {
            0 => t.just(&t.dora, "check_in").unwrap(),
            1 => {
                t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
            }
            2 => {
                let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
                t.on(&t.ben, "approve", id).unwrap();
            }
            _ => {
                let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
                t.on(&t.ben, "reject", id).unwrap();
            }
        }
        t.wait(365 * DAY);
        assert_eq!(t.settle(), Err(V::NoEstate));
        // Years later it starts again, with what is there then.
        t.open();
        t.wait(30 * DAY);
        assert_eq!(t.settle(), Ok(1_875));
    }
}

#[test]
fn a_freezer_or_a_verifier_is_no_sign_of_life() {
    let t = family();
    t.wait(99 * DAY);
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.wait(DAY);
    t.read(id, 0).unwrap();
    t.just(&t.fred, "freeze").unwrap();
    let before = t.env.ledger().timestamp() - DAY;
    assert_eq!(t.c().last_seen(), before);
    t.on(&t.fred, "reject", id).unwrap();
    assert_eq!(t.c().last_seen(), before);
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.wait(DAY);
    t.on(&t.cleo, "reject", id).unwrap();
    assert_eq!(t.c().last_seen(), t.env.ledger().timestamp());
}

/// Stands for a guard with an everyday account.
#[contract]
struct Watch;
#[contractimpl]
impl Watch {
    pub fn saw(env: Env, at: u64) {
        env.storage().instance().set(&symbol_short!("at"), &at);
    }
    pub fn last_seen(env: Env, _account: Address) -> Option<u64> {
        env.storage().instance().get(&symbol_short!("at"))
    }
}

#[test]
fn using_the_everyday_account_is_a_sign_of_life() {
    let env = quanta_tests::env();
    let _ = env;
    let mut guard = None;
    let t = T::new(|t, p| {
        let at = t.env.register(Watch, ());
        let mut w = t.will();
        w.pulse = vec![
            &t.env,
            Pulse {
                guard: at.clone(),
                account: t.anna.clone(),
            },
        ];
        p.will = vec![&t.env, w];
        guard = Some(at);
    });
    let watch = WatchClient::new(&t.env, guard.as_ref().unwrap());
    let now = || t.env.ledger().timestamp();
    t.wait(99 * DAY);
    watch.saw(&now());
    t.wait(50 * DAY);
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::StillAlive));
    t.wait(50 * DAY);
    t.open();
    watch.saw(&now());
    t.wait(30 * DAY);
    assert_eq!(t.settle(), Err(V::StillAlive));
    t.wait(70 * DAY);
    t.open();
    t.wait(20 * DAY);
    // A coffee with the phone during the last call.
    watch.saw(&now());
    t.wait(10 * DAY);
    assert_eq!(t.settle(), Err(V::StillAlive));
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::StillAlive));
    // Later it can start again, without anybody having to end the old one.
    t.wait(90 * DAY);
    t.open();
    t.wait(30 * DAY);
    assert_eq!(t.settle(), Ok(2_500));
}

#[test]
fn an_heir_who_cannot_receive_keeps_nobody_waiting() {
    let t = T::new(|t, p| {
        let mut w = t.will();
        w.stages.remove(0);
        p.will = vec![&t.env, w];
    });
    let e = &t.env;
    let usd = StellarAssetClient::new(e, &t.usd);
    // A second token whose issuer has to allow every holder.
    let strict = e.register_stellar_asset_contract_v2(Address::generate(e));
    let (at, admin) = (
        strict.address(),
        StellarAssetClient::new(e, &strict.address()),
    );
    strict.issuer().set_flag(IssuerFlags::RevocableFlag);
    e.mock_all_auths();
    admin.mint(&t.at, &1_000);
    admin.set_authorized(&t.heirs[1], &false);
    let _ = usd;
    e.set_auths(&[]);
    t.wait(100 * DAY);
    t.open();
    t.wait((30 + 365) * DAY);
    let settle = || t.by::<i128>(&t.shop, "settle", (at.clone(),).into_val(e));
    assert_eq!(settle(), Ok(1_000));
    let got = |n: usize| TokenClient::new(e, &at).balance(&t.heirs[n]);
    assert_eq!([got(0), got(1), got(2)], [500, 0, 167]);
    let owed = t.c().released(&at).unwrap().owed;
    assert_eq!((owed.len(), owed.get(0).unwrap().amount), (1, 333));
    // Trying again gives nobody anything twice.
    assert_eq!(settle(), Ok(0));
    assert_eq!([got(0), got(1), got(2)], [500, 0, 167]);
    e.mock_all_auths();
    admin.set_authorized(&t.heirs[1], &true);
    e.set_auths(&[]);
    assert_eq!(settle(), Ok(0));
    assert_eq!([got(0), got(1), got(2)], [500, 333, 167]);
    assert_eq!(settle(), Err(V::NothingDue));
}

#[test]
fn without_a_will_there_is_no_estate() {
    let t = T::plain();
    t.wait(900 * DAY);
    assert_eq!(t.just(&t.heirs[0], "estate_open"), Err(V::NoEstate));
    assert_eq!(t.just(&t.heirs[0], "estate_confirm"), Err(V::NoEstate));
    assert_eq!(t.settle(), Err(V::NoEstate));
}

// ---- the rest ---------------------------------------------------------------

#[test]
fn intents_stay_readable_for_auditors() {
    let t = T::plain();
    let id = t.propose(&t.anna, t.pay(&t.shop, 1)).unwrap();
    t.yes(&[&t.ben], id);
    t.run(id).unwrap();
    let i = t.c().intent(&id).unwrap();
    assert_eq!(i.by, t.anna);
    assert_eq!(i.approvals, vec![&t.env, t.ben.clone()]);
    assert!(i.closed > 0 && i.note == t.hash(0));
    let key: Vec<Val> = (Symbol::new(&t.env, "Intent"), id).into_val(&t.env);
    assert_eq!(t.ttl(&key), 180 * 17_280);
    // The vault itself lives as long as somebody uses it.
    let own = || {
        t.env.as_contract(&t.at, || {
            soroban_sdk::testutils::storage::Instance::get_ttl(&t.env.storage().instance())
        })
    };
    assert_eq!(own(), 180 * 17_280);
    t.wait(130 * DAY);
    t.just(&t.ben, "check_in").unwrap();
    assert_eq!(own(), 180 * 17_280);
}

#[test]
fn a_slow_policy_leaves_its_intents_open_longer() {
    let t = T::new(|_, p| p.admin_hours = 720);
    let id = t.propose(&t.ben, t.pay(&t.shop, 5_000)).unwrap();
    t.yes(&[&t.cleo, &t.dora], id);
    t.wait(37 * DAY - 5);
    t.run(id).unwrap();
    let id = t.propose(&t.ben, t.pay(&t.shop, 1_001)).unwrap();
    t.wait(37 * DAY);
    assert_eq!(t.on(&t.cleo, "approve", id), Err(V::Expired));
}

#[derive(Clone, Debug)]
enum Move {
    Propose(usize, i128, bool),
    Approve(usize, u64),
    Reject(usize, u64),
    Freeze,
    Wait(u64),
    Run(u64),
}

fn moves() -> impl Strategy<Value = std::vec::Vec<Move>> {
    let one = prop_oneof![
        3 => (0usize..4, 1i128..1_500, any::<bool>()).prop_map(|(w, n, new)| Move::Propose(w, n, new)),
        5 => (0usize..5, 0u64..8).prop_map(|(w, i)| Move::Approve(w, i)),
        1 => (0usize..6, 0u64..8).prop_map(|(w, i)| Move::Reject(w, i)),
        1 => Just(Move::Freeze),
        3 => prop_oneof![Just(5u64), Just(4 * HOUR), Just(DAY), Just(3 * DAY)].prop_map(Move::Wait),
        6 => (0u64..8).prop_map(Move::Run),
    ];
    proptest::collection::vec(one, 10..60)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(if cfg!(debug_assertions) { 96 } else { 2_000 }))]

    /// Whatever its members do, every payment had the people, the time and the
    /// day that the policy asks for. Judged here from a diary, and not by asking
    /// the contract.
    #[test]
    fn no_payment_without_what_it_needs(moves in moves()) {
        let t = T::plain();
        let new = Address::generate(&t.env);
        let who = [&t.anna, &t.ben, &t.cleo, &t.dora, &t.fred, &t.vera];
        let now = || t.env.ledger().timestamp();
        struct Diary { by: usize, amount: i128, new: bool, at: u64, yes: std::vec::Vec<usize> }
        let mut book: std::vec::Vec<Diary> = std::vec![];
        let (mut paid, mut frozen, mut known) = (0i128, 0u64, false);
        let (mut spent, mut resets) = (0i128, 0u64);
        for m in moves {
            match m {
                Move::Propose(by, amount, stranger) => {
                    let to = if stranger { &new } else { &t.shop };
                    if t.propose(who[by], t.pay(to, amount)).is_ok() {
                        book.push(Diary { by, amount, new: stranger, at: now(), yes: std::vec![] });
                    }
                }
                Move::Approve(w, id) => if t.on(who[w], "approve", id).is_ok() {
                    book[id as usize].yes.push(w);
                },
                Move::Reject(w, id) => { let _ = t.on(who[w], "reject", id); }
                Move::Freeze => if t.just(&t.fred, "freeze").is_ok() { frozen = now() + DAY },
                Move::Wait(s) => t.wait(s),
                Move::Run(id) => if t.run(id).is_ok() {
                    let d = &book[id as usize];
                    if now() >= resets { (spent, resets) = (0, now() + DAY); }
                    let total = spent + d.amount;
                    // Ben and Cleo approve. Ben, Cleo and Dora are admins.
                    let (people, hours, among): (usize, u64, &[usize]) = match total {
                        ..=100 => (1, 0, &[1, 2]),
                        101..=1_000 => (2, 4, &[1, 2]),
                        _ => (2, 72, &[1, 2, 3]),
                    };
                    let hours = if d.new && !known { hours.max(24) } else { hours };
                    let yes = d.yes.iter().filter(|w| among.contains(w) && **w != d.by).count();
                    prop_assert!(yes >= people, "{total} with {yes}");
                    prop_assert!(now() >= d.at + hours * HOUR);
                    prop_assert!(now() >= frozen);
                    known |= d.new;
                    (spent, paid) = (total, paid + d.amount);
                },
            }
            prop_assert_eq!(t.usd_of(&t.at), FUNDS - paid);
        }
    }
}

// ---- for `value.rs` ----------------------------------------------------------

/// A vault that has listed other contracts, and knows the people it pays.
pub struct Banked(T, std::vec::Vec<Address>);

/// `make` deploys them. It gets the token, and later the vault's address.
pub fn banked(make: impl Fn(&Env, &Address, &Address) -> std::vec::Vec<Address>) -> Banked {
    let t = T::plain();
    let list = make(&t.env, &t.usd, &t.at);
    let mut p = t.c().policy();
    list.iter().for_each(|c| p.callable.push_back(c.clone()));
    t.set(&p);
    t.env.set_auths(&[]);
    t.wait(DAY);
    Banked(t, list)
}

impl Banked {
    pub fn env(&self) -> &Env {
        &self.0.env
    }
    pub fn at(&self) -> Address {
        self.0.at.clone()
    }
    pub fn listed(&self) -> &[Address] {
        &self.1
    }
    fn start(&self, plan: &Plan) -> u64 {
        let id = self.0.propose(&self.0.anna, What::Run(plan.clone()));
        id.unwrap()
    }
    /// Does it take the admins?
    pub fn admins(&self, plan: &Plan) -> bool {
        let id = self.start(plan);
        let yes = self.0.c().needs(&id).admins;
        self.0.on(&self.0.fred, "reject", id).unwrap();
        yes
    }
    pub fn in_public(&self, plan: &Plan) {
        let id = self.start(plan);
        self.0.yes(&[&self.0.ben, &self.0.cleo], id);
        self.0.wait(72 * HOUR);
        self.0.run(id).unwrap();
    }
    pub fn try_run(&self, plan: &Plan) -> Result<Vec<Bound>, V> {
        let id = self.start(plan);
        self.0.yes(&[&self.0.ben], id);
        self.0.run(id)
    }
}
