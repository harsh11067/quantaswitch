//! Is it really that asset?

use asset_passport::{
    fold, AssetPassport, AssetPassportClient, Class, Opinion, PassportError as P,
};
use quanta_tests::guarded::{asset, sac, DAY};
use soroban_sdk::{
    testutils::{storage::Persistent as _, Address as _, Ledger as _},
    vec, Address, Bytes, BytesN, Env, String, Vec,
};

struct T {
    env: Env,
    at: Address,
    who: std::vec::Vec<Address>,
}

impl T {
    fn new(min: u32) -> Self {
        let env = quanta_tests::env();
        env.ledger().with_mut(|l| {
            l.timestamp = 1_800_000_000;
            l.max_entry_ttl = 20_000_000;
        });
        let who: std::vec::Vec<Address> = (0..3).map(|_| Address::generate(&env)).collect();
        let list = Vec::from_iter(&env, who.iter().cloned());
        let at = env.register(AssetPassport, (list, min, 100u64));
        env.mock_all_auths();
        T { env, at, who }
    }
    fn c(&self) -> AssetPassportClient<'_> {
        AssetPassportClient::new(&self.env, &self.at)
    }
    fn say(&self, n: usize, a: &Bytes, o: Opinion) -> Address {
        self.name(n, a, o, "example.org")
    }
    fn name(&self, n: usize, a: &Bytes, o: Opinion, domain: &str) -> Address {
        let e = &self.env;
        let d = String::from_str(e, domain);
        let h = BytesN::from_array(e, &[7; 32]);
        self.c().attest(&self.who[n], a, &d, &o, &h)
    }
    fn wait(&self, secs: u64) {
        self.env.ledger().with_mut(|l| l.timestamp += secs);
    }
}

#[test]
fn an_asset_is_verified_by_several_and_suspended_by_one() {
    let t = T::new(2);
    let usdc = asset(&t.env, "USDC", &[1; 32]);
    let token = sac(&t.env, &usdc);
    assert_eq!(t.c().look(&token), Class::Unknown);
    assert_eq!(t.say(0, &usdc, Opinion::Vouch), token);
    assert_eq!(t.c().look(&token), Class::Unknown);
    // Saying it twice isn't two people.
    t.say(0, &usdc, Opinion::Vouch);
    assert_eq!(t.c().look(&token), Class::Unknown);
    t.say(1, &usdc, Opinion::Vouch);
    assert_eq!(t.c().look(&token), Class::Verified);
    t.say(2, &usdc, Opinion::Warn);
    assert_eq!(t.c().look(&token), Class::Unknown);
    t.say(1, &usdc, Opinion::Warn);
    assert_eq!(t.c().look(&token), Class::Flagged);
    t.c().withdraw(&t.who[1], &token);
    t.c().withdraw(&t.who[2], &token);
    t.say(1, &usdc, Opinion::Vouch);
    assert_eq!(t.c().look(&token), Class::Verified);
    let r = t.c().record(&token).unwrap();
    assert_eq!(r.code, String::from_str(&t.env, "USDC"));
    assert_eq!(r.votes.len(), 2);
}

#[test]
fn attesters_have_to_mean_the_same_issuer() {
    let t = T::new(2);
    let usdc = asset(&t.env, "USDC", &[1; 32]);
    let token = sac(&t.env, &usdc);
    let vouch = |n, domain| t.name(n, &usdc, Opinion::Vouch, domain);
    vouch(0, "circle.com");
    vouch(1, "circle.example");
    assert_eq!(t.c().look(&token), Class::Unknown);
    // That didn't protect the name either.
    let fake = sac(&t.env, &asset(&t.env, "USDC", &[2; 32]));
    assert_eq!(t.c().look(&fake), Class::Unknown);
    vouch(1, "circle.com");
    assert_eq!(t.c().look(&token), Class::Verified);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    // A third one can raise a doubt, and can't put another name on the asset.
    vouch(2, "circle.example");
    assert_eq!(t.c().look(&token), Class::Unknown);
    let r = t.c().record(&token).unwrap();
    let named = |n: u32| r.votes.get_unchecked(n).domain;
    assert_eq!(named(0), named(1));
    assert_eq!(named(0), String::from_str(&t.env, "circle.com"));
    // The domain in a warning is nobody's agreement.
    t.name(2, &usdc, Opinion::Warn, "circle.com");
    assert_eq!(t.c().look(&token), Class::Unknown);
}

#[test]
fn one_attester_cannot_cover_for_a_fake() {
    let t = T::new(2);
    let e = &t.env;
    let usdc = asset(e, "USDC", &[1; 32]);
    let token = sac(e, &usdc);
    t.say(0, &usdc, Opinion::Vouch);
    t.say(1, &usdc, Opinion::Vouch);
    let copy = asset(e, "USDC", &[2; 32]);
    let fake = sac(e, &copy);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    // Neither a single good word nor a record without any vote changes that.
    t.say(2, &copy, Opinion::Vouch);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    t.say(2, &copy, Opinion::Warn);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    t.c().withdraw(&t.who[2], &fake);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    // What was verified once becomes unknown and never a fake by neglect.
    t.wait(180 * DAY);
    assert_eq!(t.c().look(&token), Class::Unknown);
    assert_eq!(t.c().look(&fake), Class::Lookalike);
    // A contract of its own has no ticker that could be judged.
    let (d, h) = (String::from_str(e, ""), BytesN::from_array(e, &[7; 32]));
    let own = t.at.clone();
    t.c()
        .attest_contract(&t.who[0], &own, &d, &Opinion::Vouch, &h);
    assert_eq!(t.c().look(&own), Class::Unknown);
}

#[test]
fn a_protected_ticker_exposes_every_other_one() {
    let t = T::new(1);
    let e = &t.env;
    let fake = |code: &str| {
        let a = asset(e, code, &[2; 32]);
        let at = e
            .deployer()
            .with_stellar_asset(a.clone())
            .deployed_address();
        if !at.exists() {
            sac(e, &a);
        }
        t.c().look(&at)
    };
    assert_eq!(fake("USDC"), Class::Unknown);
    // An asset whose contract nobody has deployed has no name yet.
    let real = t.say(0, &asset(e, "USDC", &[1; 32]), Opinion::Vouch);
    assert_eq!(t.c().look(&real), Class::Verified);
    for code in ["USDC", "usdc", "U5DC", "u5dC"] {
        assert_eq!(fake(code), Class::Lookalike, "{code}");
    }
    for code in ["USDT", "USDCX", "USD", "AUSDC", "yUSDC"] {
        assert_eq!(fake(code), Class::Unknown, "{code}");
    }
    // XLM isn't issued by anybody.
    for code in ["XLM", "xlm", "XIM", "X1M", "native", "NAT1VE"] {
        assert_eq!(fake(code), Class::Lookalike, "{code}");
    }
    // An issuer whom somebody vouches for isn't a lookalike of the first one.
    let bridge = asset(e, "USDC", &[3; 32]);
    let bridged = t.say(1, &bridge, Opinion::Vouch);
    assert_eq!(t.c().look(&bridged), Class::Verified);
    // Doubts about the real one don't make its imitations better.
    t.say(0, &asset(e, "USDC", &[1; 32]), Opinion::Warn);
    assert_eq!(fake("USDC"), Class::Lookalike);
}

#[test]
fn only_assets_have_a_class() {
    let t = T::new(1);
    let e = &t.env;
    for a in [Address::generate(e), t.at.clone(), t.who[0].clone()] {
        assert_eq!(t.c().look(&a), Class::Other);
    }
    let xlm = Bytes::from_array(e, &[0; 4]);
    assert_eq!(t.c().look(&sac(e, &xlm)), Class::Verified);
    // A token contract can call itself anything, so its name counts for
    // nothing. Attesters can still speak about it.
    let own = t.at.clone();
    let d = String::from_str(e, "example.org");
    let h = BytesN::from_array(e, &[7; 32]);
    t.c()
        .attest_contract(&t.who[0], &own, &d, &Opinion::Vouch, &h);
    assert_eq!(t.c().look(&own), Class::Verified);
}

#[test]
fn only_attesters_vote_and_only_about_assets() {
    let t = T::new(1);
    let e = &t.env;
    let d = String::from_str(e, "");
    let h = BytesN::from_array(e, &[0; 32]);
    let good = asset(e, "USDC", &[1; 32]);
    let vote = |by: &Address, a: &Bytes| t.c().try_attest(by, a, &d, &Opinion::Vouch, &h);
    let stranger = Address::generate(e);
    assert_eq!(vote(&stranger, &good), Err(Ok(P::NotAnAttester)));
    let mut wrong_type = good.clone();
    wrong_type.set(3, 2);
    let mut odd = good.clone();
    odd.set(0, 1);
    for bad in [
        Bytes::new(e),
        Bytes::from_array(e, &[0; 4]),
        good.slice(..43),
        wrong_type,
        odd,
    ] {
        assert_eq!(vote(&t.who[0], &bad), Err(Ok(P::BadAsset)));
    }
    let token = vote(&t.who[0], &good).unwrap().unwrap();
    assert_eq!(
        t.c().try_withdraw(&t.who[1], &token),
        Err(Ok(P::NotAnAttester))
    );
    e.set_auths(&[]);
    assert!(vote(&t.who[1], &good).is_err());
    assert!(t.c().try_withdraw(&t.who[0], &token).is_err());
    assert!(t.c().try_object(&stranger, &token, &h).is_err());
}

#[test]
fn votes_run_out() {
    let t = T::new(1);
    let usdc = asset(&t.env, "USDC", &[1; 32]);
    let token = t.say(0, &usdc, Opinion::Vouch);
    t.wait(180 * DAY - 1);
    assert_eq!(t.c().look(&token), Class::Verified);
    t.wait(1);
    assert_eq!(t.c().look(&token), Class::Unknown);
    t.say(0, &usdc, Opinion::Vouch);
    assert_eq!(t.c().look(&token), Class::Verified);
}

#[test]
fn attesters_change_themselves_slowly_and_together() {
    let t = T::new(2);
    let e = &t.env;
    let c = t.c();
    let usdc = asset(e, "USDC", &[1; 32]);
    let token = t.say(0, &usdc, Opinion::Vouch);
    t.say(1, &usdc, Opinion::Vouch);
    let new = Address::generate(e);
    let next = vec![e, new.clone(), t.who[1].clone()];
    assert_eq!(c.try_apply(), Err(Ok(P::NoProposal)));
    assert_eq!(c.try_propose(&new, &next, &1), Err(Ok(P::NotAnAttester)));
    for (list, min) in [
        (vec![e], 0),
        (next.clone(), 0),
        (next.clone(), 3),
        (vec![e, new.clone(), new.clone()], 1),
    ] {
        let r = c.try_propose(&t.who[0], &list, &min);
        assert_eq!(r, Err(Ok(P::InvalidSetup)));
    }
    c.propose(&t.who[0], &next, &1);
    assert_eq!(c.try_agree(&t.who[0], &next, &1), Err(Ok(P::AlreadyVoted)));
    // Agreeing to something else than what stands there.
    assert_eq!(c.try_agree(&t.who[1], &next, &2), Err(Ok(P::NoProposal)));
    assert_eq!(c.try_apply(), Err(Ok(P::TooEarly)));
    t.wait(100);
    assert_eq!(c.try_apply(), Err(Ok(P::TooFewVotes)));
    c.agree(&t.who[1], &next, &1);
    c.apply();
    assert_eq!(c.attesters(), (next, 1));
    assert_eq!(c.proposal(), None);
    // The vote of who has left counts no more, the other still does.
    assert_eq!(c.look(&token), Class::Verified);
    t.wait(1);
    let d = String::from_str(e, "");
    let h = BytesN::from_array(e, &[0; 32]);
    c.attest(&new, &usdc, &d, &Opinion::Warn, &h);
    assert_eq!(c.look(&token), Class::Flagged);
    assert_eq!(c.record(&token).unwrap().votes.len(), 2);
}

#[test]
fn records_are_kept_alive_by_votes() {
    let t = T::new(1);
    let token = t.say(0, &asset(&t.env, "USDC", &[1; 32]), Opinion::Vouch);
    let key: Vec<soroban_sdk::Val> = soroban_sdk::IntoVal::into_val(
        &(soroban_sdk::Symbol::new(&t.env, "Record"), token),
        &t.env,
    );
    let mut folded = [0u8; 12];
    folded.copy_from_slice(&fold(b"USDC"));
    let ticker: Vec<soroban_sdk::Val> = soroban_sdk::IntoVal::into_val(
        &(
            soroban_sdk::Symbol::new(&t.env, "Ticker"),
            BytesN::from_array(&t.env, &folded),
        ),
        &t.env,
    );
    let ttl = |k| {
        t.env
            .as_contract(&t.at, || t.env.storage().persistent().get_ttl(k))
    };
    let own = || {
        t.env.as_contract(&t.at, || {
            soroban_sdk::testutils::storage::Instance::get_ttl(&t.env.storage().instance())
        })
    };
    for _ in 0..2 {
        assert_eq!((ttl(&key), ttl(&ticker)), (180 * 17_280, 180 * 17_280));
        assert_eq!(own(), 120 * 17_280);
        t.env
            .ledger()
            .with_mut(|l| l.sequence_number += 100 * 17_280);
        t.say(0, &asset(&t.env, "USDC", &[1; 32]), Opinion::Vouch);
    }
}

#[test]
fn long_names_count_as_well() {
    let t = T::new(1);
    let e = &t.env;
    let real = t.say(0, &asset(e, "LONGESTNAME1", &[1; 32]), Opinion::Vouch);
    assert_eq!(t.c().look(&real), Class::Verified);
    let twin = sac(e, &asset(e, "L0NGESTNAMEl", &[2; 32]));
    assert_eq!(t.c().look(&twin), Class::Lookalike);
    let other = sac(e, &asset(e, "LONGESTNAME2", &[2; 32]));
    assert_eq!(t.c().look(&other), Class::Unknown);
}

#[test]
fn twelve_attesters_and_no_more() {
    let t = T::new(1);
    let e = &t.env;
    let list = |n| Vec::from_iter(e, (0..n).map(|_| Address::generate(e)));
    let r = t.c().try_propose(&t.who[0], &list(13), &1);
    assert_eq!(r, Err(Ok(P::InvalidSetup)));
    t.c().propose(&t.who[0], &list(12), &12);
}

#[test]
fn tickers_fold_as_documented() {
    let same = [
        ("USDC", "u5dc"),
        ("AQUA", "aqu4"),
        ("yXLM", "YX1M"),
        ("BTC", "8TC"),
        ("SOL", "5O1"),
        ("ZEUS", "23us"),
        ("GTA", "674"),
    ];
    for (a, b) in same {
        assert_eq!(fold(a.as_bytes()), fold(b.as_bytes()), "{a} {b}");
    }
    assert_ne!(fold(b"USDC"), fold(b"USDT"));
    assert_ne!(fold(b"USDC"), fold(b"USDC9"));
}
