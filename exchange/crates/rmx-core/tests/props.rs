//! Property tests over random order / cancel / time streams across several accounts.

mod common;

use common::*;
use proptest::prelude::*;
use rmx_core::*;

#[derive(Debug, Clone)]
enum Op {
    Submit {
        acct: u64,
        crypto: bool,
        buy: bool,
        market: bool,
        px: i64,
        qty: i64,
        tif: u8,
        post_only: bool,
    },
    Cancel {
        acct: u64,
        nth: usize,
    },
    CancelAll {
        acct: u64,
        sym: Option<bool>,
    },
    Advance {
        mins: i64,
    },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (1..=4u64, any::<bool>(), any::<bool>(), prop::bool::weighted(0.15), 95..=106i64, 1..=20i64, 0..3u8, prop::bool::weighted(0.2))
            .prop_map(|(acct, crypto, buy, market, px, qty, tif, post_only)| Op::Submit {
                acct, crypto, buy, market, px, qty, tif, post_only
            }),
        3 => (1..=4u64, 0..8usize).prop_map(|(acct, nth)| Op::Cancel { acct, nth }),
        1 => (1..=4u64, prop::option::of(any::<bool>())).prop_map(|(acct, sym)| Op::CancelAll { acct, sym }),
        1 => (0..300i64).prop_map(|mins| Op::Advance { mins }),
    ]
}

#[derive(Debug, Clone)]
struct Setup {
    start: Ts,
    cash: [Cents; 4],
    pear: [Qty; 4],
    rmhc: [Qty; 4],
    bot: usize,
    /// Members may short (sells beyond holdings open shorts under margin).
    shorting: bool,
}

fn setup() -> impl Strategy<Value = Setup> {
    (
        prop_oneof![Just(T0), Just(T0 + 5 * H + 50 * MIN), Just(T0 + 7 * H)],
        prop::array::uniform4(prop_oneof![Just(0i64), 0..20_000i64]),
        prop::array::uniform4(0..60i64),
        prop::array::uniform4(0..400_000i64),
        0..5usize,
        prop::bool::weighted(0.6),
    )
        .prop_map(|(start, cash, pear, rmhc, bot, shorting)| Setup {
            start,
            cash,
            pear,
            rmhc,
            bot,
            shorting,
        })
}

const ACCTS: [AccountId; 4] = [1, 2, 3, 4];

fn build(s: &Setup) -> Engine {
    let mut e = Engine::new(FeeSchedule::default(), s.start);
    e.set_shorting(s.shorting);
    for (i, a) in ACCTS.iter().enumerate() {
        e.open_account(*a, s.cash[i], i == s.bot);
        e.set_position(*a, sym("PEAR"), s.pear[i]).unwrap();
        e.set_position(*a, sym("RMHC"), s.rmhc[i]).unwrap();
    }
    e
}

/// Applies one op; returns the id of a market order it submitted, if any.
fn apply(e: &mut Engine, now: &mut Ts, op: &Op) -> Option<OrderId> {
    match *op {
        Op::Submit {
            acct,
            crypto,
            buy,
            market,
            px,
            qty,
            tif,
            post_only,
        } => {
            // RMHC: 1 unit = 0.0001. Odd sizes make fractional-cent notionals; every third size is
            // a few units, i.e. a sub-cent notional whose fee still rounds up to 1 cent.
            let q = if qty % 3 == 0 { qty } else { qty * 3_333 };
            let (s, q) = if crypto { ("RMHC", q) } else { ("PEAR", qty) };
            let side = if buy { Side::Buy } else { Side::Sell };
            let mut o = if market {
                mkt(acct, s, side, q)
            } else {
                lim(acct, s, side, px, q)
            };
            o.tif = [TimeInForce::Gtc, TimeInForce::Ioc, TimeInForce::Day][tif as usize];
            o.post_only = post_only;
            let r = e.submit(o, *now);
            if market {
                return r.ok();
            }
        }
        Op::Cancel { acct, nth } => {
            let id = e.account(acct).unwrap().open_orders().nth(nth);
            if let Some(id) = id {
                e.cancel(acct, id, *now).unwrap();
            } else {
                assert_eq!(e.cancel(acct, 0, *now), Err(Reject::NotFound));
            }
        }
        Op::CancelAll { acct, sym: s } => {
            let s = s.map(|c| sym(if c { "RMHC" } else { "PEAR" }));
            e.cancel_all(acct, s, *now);
        }
        Op::Advance { mins } => {
            *now += mins * MIN;
            e.advance(*now);
        }
    }
    None
}

fn run(s: &Setup, ops: &[Op]) -> Vec<(Seq, Event)> {
    let mut e = build(s);
    let mut now = s.start;
    let mut all = e.drain_events();
    for op in ops {
        apply(&mut e, &mut now, op);
        all.extend(e.drain_events());
    }
    all
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn invariants_hold_after_every_operation(s in setup(), ops in prop::collection::vec(op(), 1..120)) {
        let mut e = build(&s);
        let cash0 = total_cash(&e, &ACCTS);
        let pear0 = total_pos(&e, &ACCTS, sym("PEAR"));
        let rmhc0 = total_pos(&e, &ACCTS, sym("RMHC"));
        let mut now = s.start;
        let mut fees_prev = 0;
        for op in &ops {
            let market = apply(&mut e, &mut now, op);
            let ev = e.drain_events();
            // Book state, reservations, non-negative balances, FIFO order in every level,
            // uncrossed while open, no market order resting.
            if let Err(msg) = e.check_invariants() {
                prop_assert!(false, "after {:?}: {}", op, msg);
            }
            if let Some(id) = market {
                prop_assert!(e.order(id).is_none(), "market order rests");
            }
            // Conservation: cash only moves between accounts and to the house (fees, rounding).
            prop_assert_eq!(total_cash(&e, &ACCTS), cash0);
            prop_assert!(e.rounding_collected() >= 0);
            prop_assert!(e.fees_collected() >= fees_prev);
            fees_prev = e.fees_collected();
            prop_assert_eq!(total_pos(&e, &ACCTS, sym("PEAR")), pear0);
            prop_assert_eq!(total_pos(&e, &ACCTS, sym("RMHC")), rmhc0);
            for (_, x) in &ev {
                if let Event::Trade { symbol, maker_account, taker_account, maker_fee, taker_fee, .. } = x {
                    prop_assert_ne!(maker_account, taker_account, "self trade");
                    prop_assert!(*maker_fee >= 0 && *taker_fee >= 0);
                    if *symbol == sym("PEAR") {
                        prop_assert!(e.session_open(*symbol), "stock matched while closed");
                    }
                }
            }
        }
        // Day orders never outlive the next close.
        e.advance(now + 3 * 24 * H);
        for a in ACCTS {
            for id in e.account(a).unwrap().open_orders() {
                prop_assert_ne!(e.order(id).unwrap().tif, TimeInForce::Day);
            }
        }
        e.check_invariants().unwrap();
        prop_assert_eq!(total_cash(&e, &ACCTS), cash0);
    }

    #[test]
    fn same_inputs_same_events(s in setup(), ops in prop::collection::vec(op(), 1..120)) {
        prop_assert_eq!(run(&s, &ops), run(&s, &ops));
    }
}
