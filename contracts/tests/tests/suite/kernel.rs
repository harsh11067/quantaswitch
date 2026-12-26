//! The policy kernel: against its second implementation, and against what it
//! promises.

use policy_kernel::*;
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::fmt::Write;

// ---- the same 400,000 requests as in packages/guard/src/traffic.ts ----------

struct Dice(u32);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.roll(list.len())]
    }
    fn yes(&mut self) -> bool {
        self.roll(2) == 1
    }
}

const NOW: Clock = Clock {
    secs: 1_800_000_000,
    ledger: 5_000_000,
};
const AMOUNTS: [i128; 12] = [-1, 0, 1, 9, 10, 11, 50, 99, 100, 101, 1 << 100, i128::MAX];
const SPENT: [i128; 7] = [0, 1, 50, 90, 99, 100, 150];

fn moment(d: &mut Dice) -> Moment {
    let secs = NOW.secs + d.roll(5) as u64 * 50 - 100;
    Moment {
        secs,
        ledger: NOW.ledger + d.roll(5) as u32 * 5 - 10,
    }
}

fn request(d: &mut Dice) -> Input {
    let act = match d.pick(&[0, 0, 0, 0, 1, 2, 2, 3, 4, 5]) {
        0 => Act::Pay {
            amount: d.pick(&AMOUNTS),
            payee: d.pick(&[Payee::Haven, Payee::Known, Payee::New]),
        },
        1 => Act::Allow {
            amount: d.pick(&AMOUNTS),
            ledgers: d.pick(&[0, 1, 120_960, 120_961]),
        },
        2 => Act::Call {
            listed: d.yes(),
            asset: d.pick(&[Asset::Fine, Asset::Unknown, Asset::Fake]),
        },
        3 => Act::Settings {
            stricter: d.yes(),
            code: d.yes(),
            attested: d.yes(),
        },
        4 => Act::Protect,
        _ => Act::Opaque,
    };
    let rules = Rules {
        known_only: d.yes(),
        verified_only: d.yes(),
        trip_percent: d.pick(&[0, 50, 100]),
        trip_count: d.pick(&[0, 3]),
        witness: d.pick(&[0, 1, 18, 127]),
        day: d.pick(&[10, 25, 86_400]),
    };
    let signed = Signed {
        owners: d.roll(4) as u32,
        needed: d.pick(&[0, 1, 1, 1, 2]),
        witness: d.pick(&[None, Some(0), Some(1), Some(3), Some(127)]),
    };
    let window = (d.roll(5) != 0).then(|| Window {
        limit: d.pick(&[1, 100, 100, 1 << 126]),
        spent: d.pick(&SPENT),
        resets: moment(d),
    });
    let breaker = Breaker {
        payments: d.roll(4) as u32,
        resets: moment(d),
        until: if d.roll(3) == 0 {
            moment(d)
        } else {
            Moment::PAST
        },
    };
    Input {
        now: NOW,
        rules,
        signed,
        act,
        window,
        breaker,
        announced: d.roll(3) == 0,
    }
}

fn line(v: Verdict) -> String {
    let m = |m: Moment| format!("{}:{}", m.secs, m.ledger);
    match v {
        Verdict::No(r) => format!("no {}", r as u32),
        Verdict::Wait(r, Notice::Payment) => format!("wait {} payment", r as u32),
        Verdict::Wait(r, Notice::Control) => format!("wait {} control", r as u32),
        Verdict::Yes(e) => {
            let w = e.window.map_or("-".into(), |w| {
                format!("{}/{}@{}", w.limit, w.spent, m(w.resets))
            });
            let b = e.breaker;
            format!(
                "yes {} {w} {}@{}~{} {}{}{}",
                e.flags,
                b.payments,
                m(b.resets),
                m(b.until),
                e.uses_notice as u8,
                e.learns_payee as u8,
                e.trips as u8
            )
        }
    }
}

fn several(d: &mut Dice) -> String {
    let steps: Vec<Step> = (0..d.roll(4))
        .map(|_| Step {
            upto: d.roll(5) as i128 * 50,
            approvals: d.roll(3) as u32,
            hours: d.roll(3) as u32,
        })
        .collect();
    let s = step(steps.clone(), d.pick(&SPENT), d.pick(&[1, 50, 99]));
    let s = s.map_or("-".into(), |s| {
        format!("{},{},{}", s.upto, s.approvals, s.hours)
    });
    let part = share(
        d.pick(&[0, 1, 9_999, 10_001, 1 << 100]),
        d.pick(&[1, 3_333, 9_999, 10_000]),
        d.pick(&[0, 5_000]),
        d.yes(),
    );
    format!("{} {s} {part}", steps_ok(steps) as u8)
}

#[test]
fn both_kernels_give_the_same_answers() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/kernel.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let per_block = v["perBlock"].as_u64().unwrap();
    let blocks = v["blocks"].as_array().unwrap();
    assert_eq!((per_block, blocks.len()), (10_000, 40));
    for (b, want) in blocks.iter().enumerate() {
        let mut d = Dice(0x9e37_79b9 + b as u32);
        let mut all = String::new();
        for n in 0..per_block as usize {
            let i = request(&mut d);
            let l = format!(
                "{} | {} | {}",
                line(decide(&i)),
                line(announce(&i)),
                several(&mut d)
            );
            if b == 0 {
                if let Some(want) = v["first"].get(n) {
                    assert_eq!(l, want.as_str().unwrap(), "request {n}: {i:?}");
                }
            }
            writeln!(all, "{l}").unwrap();
        }
        let got: String = Sha256::digest(all)
            .iter()
            .fold(String::new(), |s, b| s + &format!("{b:02x}"));
        assert_eq!(got, want.as_str().unwrap(), "block {b}");
    }
}

// ---- what it promises -------------------------------------------------------

fn requests() -> impl Strategy<Value = Input> {
    any::<u32>().prop_map(|seed| request(&mut Dice(seed | 1)))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20_000))]

    /// Money leaves only within the budget, to the haven, or after a public wait.
    #[test]
    fn money_has_three_ways_out(i in requests()) {
        if let (Verdict::Yes(e), Act::Pay { amount, payee }) = (decide(&i), i.act) {
            prop_assert!(amount >= 0 && i.signed.needed > 0 && i.signed.owners >= i.signed.needed);
            if payee != Payee::Haven && amount > 0 {
                prop_assert!(!i.breaker.frozen(i.now));
                match e.window {
                    Some(w) => {
                        prop_assert!(!i.announced && w.spent <= w.limit);
                        prop_assert!(payee == Payee::Known || !i.rules.known_only);
                    }
                    None => prop_assert!(i.announced && e.uses_notice),
                }
            }
        }
    }

    /// More signatures of owners never turn a yes into a no, and a witness that
    /// saw everything never does either.
    #[test]
    fn more_signatures_never_hurt(i in requests()) {
        let better = Input {
            signed: Signed { owners: i.signed.owners + 1, needed: i.signed.needed, witness: Some(flag::ALL) },
            ..i
        };
        if matches!(decide(&i), Verdict::Yes(_)) {
            prop_assert!(matches!(decide(&better), Verdict::Yes(_)));
        }
    }

    /// With a stricter rule nothing becomes possible that wasn't.
    #[test]
    fn stricter_rules_never_allow_more(i in requests()) {
        let strict = Input {
            rules: Rules { known_only: true, verified_only: true, witness: flag::ALL, ..i.rules },
            window: i.window.map(|w| Window { limit: w.limit / 2, ..w }),
            ..i
        };
        if matches!(decide(&strict), Verdict::Yes(_)) {
            prop_assert!(matches!(decide(&i), Verdict::Yes(_)));
        }
    }

    /// Whatever has to wait can be announced by the same people, and after the
    /// announcement it is possible. Nothing is a dead end.
    #[test]
    fn a_wait_is_never_a_dead_end(i in requests()) {
        let i = Input { signed: Signed { witness: Some(flag::ALL), ..i.signed }, announced: false, ..i };
        if let Verdict::Wait(r, n) = decide(&i) {
            prop_assert_eq!(announce(&i), Verdict::Wait(r, n));
            let done = matches!(decide(&Input { announced: true, ..i }), Verdict::Yes(e) if e.uses_notice);
            prop_assert!(done);
        }
    }

    /// Whatever isn't Protect and passes has shown its dangers to the witness.
    #[test]
    fn the_witness_has_seen_every_danger(i in requests()) {
        let i = Input { rules: Rules { witness: flag::ALL, ..i.rules }, ..i };
        if let Verdict::Yes(e) = decide(&i) {
            prop_assert_eq!(e.flags & !i.signed.witness.unwrap_or(0), 0);
        }
    }

    /// A thief with the key for a long time: any payments at any moment. No day
    /// lets more out than the budget.
    #[test]
    fn no_day_lets_out_more_than_the_budget(
        moves in proptest::collection::vec((0u64..70, 1i128..80), 1..80),
        percent in prop_oneof![Just(0u32), Just(50), Just(100)],
    ) {
        const DAY: u64 = 100;
        let mut now = NOW;
        let mut w = Window { limit: 100, spent: 0, resets: Moment::PAST };
        let mut b = Breaker::NEW;
        let mut out: Vec<(u64, i128)> = Vec::new();
        for (dt, amount) in moves {
            now.secs += dt;
            now.ledger += dt as u32 / 5;
            let i = Input {
                now,
                rules: Rules { known_only: false, verified_only: false, trip_percent: percent, trip_count: 0, witness: 0, day: DAY },
                signed: Signed { owners: 1, needed: 1, witness: None },
                act: Act::Pay { amount, payee: Payee::New },
                window: Some(w), breaker: b, announced: false,
            };
            if let Verdict::Yes(e) = decide(&i) {
                (w, b) = (e.window.unwrap(), e.breaker);
                out.push((now.secs, amount));
                prop_assert_eq!(e.trips, percent > 0 && w.spent >= percent as i128);
            }
        }
        // Windows start with a payment, so any stretch of a day touches two at
        // most.
        for (at, _) in &out {
            let sum: i128 = out.iter().filter(|(t, _)| (*at..at + DAY).contains(t)).map(|x| x.1).sum();
            prop_assert!(sum <= 200, "{sum} in a day");
        }
    }

    /// Cutting a payment into pieces never needs fewer people.
    #[test]
    fn pieces_need_as_many_people(cuts in proptest::collection::vec(1i128..60, 1..8)) {
        let steps = [
            Step { upto: 50, approvals: 1, hours: 0 },
            Step { upto: 150, approvals: 2, hours: 4 },
            Step { upto: 300, approvals: 3, hours: 24 },
        ];
        prop_assert!(steps_ok(steps));
        let total: i128 = cuts.iter().sum();
        let whole = step(steps, 0, total);
        let mut spent = 0;
        let mut worst = Some(steps[0]);
        for c in cuts {
            worst = step(steps, spent, c);
            spent += c;
        }
        prop_assert_eq!(whole, worst);
    }

    /// Heirs get everything, and nobody more than their share.
    #[test]
    fn shares_add_up(total in 0i128..i128::MAX, a in 1u32..5_000, b in 1u32..5_000) {
        let bps = [a, b, 10_000 - a - b];
        let mut given = 0;
        for (n, x) in bps.into_iter().enumerate() {
            let part = share(total, x, given, n == 2);
            let fair = total / 10_000 * x as i128;
            prop_assert!(part >= fair && part <= fair + 10_002);
            given += part;
        }
        prop_assert_eq!(given, total);
    }
}

#[test]
fn a_day_ends_only_on_both_clocks() {
    let end = Moment::after(NOW, 86_400);
    let at = |secs, ledger| {
        end.reached(Clock {
            secs: NOW.secs + secs,
            ledger: NOW.ledger + ledger,
        })
    };
    assert!(at(86_400, 8_640));
    assert!(!at(86_399, 9_000));
    assert!(!at(90_000, 8_639));
    let far = Moment::after(
        Clock {
            secs: u64::MAX,
            ledger: u32::MAX,
        },
        u64::MAX,
    );
    assert_eq!((far.secs, far.ledger), (u64::MAX, u32::MAX));
}
