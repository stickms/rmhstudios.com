//! Scenario tests for the matching, money and session rules.

mod common;

use common::*;
use rmx_core::*;
use Side::{Buy, Sell};

fn engine() -> Engine {
    Engine::new(FeeSchedule::default(), T0)
}

/// Engine with accounts 1..=n holding `cash` and `pos` PEAR each.
fn setup(n: u64, cash: Cents, pear: Qty) -> Engine {
    let mut e = engine();
    for a in 1..=n {
        e.open_account(a, cash, false);
        e.set_position(a, sym("PEAR"), pear).unwrap();
    }
    e.drain_events();
    e
}

#[test]
fn partial_fills_across_levels_then_rest() {
    let mut e = setup(4, 0, 10);
    e.set_cash(4, 1_000_000).unwrap();
    let s1 = e.submit(lim(1, "PEAR", Sell, 10_000, 5), T0).unwrap();
    let s2 = e.submit(lim(2, "PEAR", Sell, 10_100, 5), T0).unwrap();
    e.submit(lim(3, "PEAR", Sell, 10_200, 5), T0).unwrap();
    e.drain_events();
    let b = e.submit(lim(4, "PEAR", Buy, 10_100, 12), T0).unwrap();
    let ev = e.drain_events();
    // Taker fee 0.4c/share: 5 shares = 2c. Maker fee 0.1c/share: 5 shares = 0.5c -> 1c.
    assert_eq!(
        trades(&ev),
        vec![(10_000, 5, s1, b, 1, 2), (10_100, 5, s2, b, 1, 2)]
    );
    assert_eq!(e.top(sym("PEAR")), (Some((10_100, 2)), Some((10_200, 5))));
    let buyer = e.account(4).unwrap();
    assert_eq!(buyer.cash, 1_000_000 - 50_000 - 2 - 50_500 - 2);
    // Hold left: 12 x 101.00 minus 1,005.00 paid (keeps the 5.00 price improvement until the order
    // ends), fee hold 5c (12 shares x 0.4c) minus 4c paid.
    assert_eq!(buyer.reserved, 20_700 + 1);
    assert_eq!(buyer.position(sym("PEAR")).qty, 10 + 10);
    assert_eq!(e.account(1).unwrap().cash, 49_999);
    assert_eq!(e.account(2).unwrap().cash, 50_499);
    assert_eq!(e.fees_collected(), 6);
    e.check_invariants().unwrap();
}

#[test]
fn fifo_within_a_level() {
    let mut e = setup(4, 1_000_000, 10);
    let o1 = e.submit(lim(1, "PEAR", Sell, 10_000, 3), T0).unwrap();
    let o2 = e.submit(lim(2, "PEAR", Sell, 10_000, 3), T0).unwrap();
    let _o3 = e.submit(lim(3, "PEAR", Sell, 10_000, 3), T0).unwrap();
    e.drain_events();
    let b = e.submit(lim(4, "PEAR", Buy, 10_000, 4), T0).unwrap();
    let t: Vec<_> = trades(&e.drain_events())
        .iter()
        .map(|t| (t.1, t.2, t.3))
        .collect();
    assert_eq!(t, vec![(3, o1, b), (1, o2, b)]);
    assert_eq!(e.order(o2).unwrap().remaining, 2);
    assert_eq!(e.top(sym("PEAR")).1, Some((10_000, 5)));
    e.check_invariants().unwrap();
}

#[test]
fn better_price_first_then_time() {
    let mut e = setup(3, 1_000_000, 10);
    let worse = e.submit(lim(1, "PEAR", Sell, 10_001, 1), T0).unwrap();
    let better = e.submit(lim(2, "PEAR", Sell, 10_000, 1), T0).unwrap();
    e.drain_events();
    let b = e.submit(lim(3, "PEAR", Buy, 10_001, 2), T0).unwrap();
    let t: Vec<_> = trades(&e.drain_events())
        .iter()
        .map(|t| (t.0, t.2, t.3))
        .collect();
    assert_eq!(t, vec![(10_000, better, b), (10_001, worse, b)]);
}

#[test]
fn post_only_rejects_when_it_would_cross() {
    let mut e = setup(2, 1_000_000, 10);
    e.submit(lim(1, "PEAR", Sell, 10_000, 1), T0).unwrap();
    let mut o = lim(2, "PEAR", Buy, 10_000, 1);
    o.post_only = true;
    assert_eq!(e.submit(o.clone(), T0), Err(Reject::PostOnlyWouldCross));
    assert!(matches!(
        e.drain_events().last().unwrap().1,
        Event::OrderRejected {
            reason: Reject::PostOnlyWouldCross,
            ..
        }
    ));
    o.ty = OrderType::Limit { price: 9_999 };
    let id = e.submit(o, T0).unwrap();
    assert!(e.order(id).is_some());
    let mut m = mkt(2, "PEAR", Buy, 1);
    m.post_only = true;
    assert_eq!(e.submit(m, T0), Err(Reject::PostOnlyWouldCross));
    assert_eq!(e.account(2).unwrap().reserved, 9_999 + 1);
    e.check_invariants().unwrap();
}

#[test]
fn market_orders_never_rest() {
    let mut e = setup(2, 1_000_000, 10);
    e.submit(lim(1, "PEAR", Sell, 10_000, 3), T0).unwrap();
    e.drain_events();
    let m = e.submit(mkt(2, "PEAR", Buy, 10), T0).unwrap();
    let ev = e.drain_events();
    assert_eq!(trades(&ev).len(), 1);
    assert_eq!(cancels(&ev), vec![(m, 7, CancelReason::Unfilled)]);
    assert!(e.order(m).is_none());
    assert_eq!(e.account(2).unwrap().reserved, 0);
    assert_eq!(e.top(sym("PEAR")), (None, None));
    // Market sell into an empty book: accepted, nothing fills, cancelled.
    let m2 = e.submit(mkt(1, "PEAR", Sell, 2), T0).unwrap();
    assert_eq!(
        cancels(&e.drain_events()),
        vec![(m2, 2, CancelReason::Unfilled)]
    );
    assert_eq!(e.account(1).unwrap().position(sym("PEAR")).reserved, 0);
    e.check_invariants().unwrap();
}

#[test]
fn market_buy_is_capped_by_available_cash() {
    let mut e = setup(2, 0, 0);
    e.set_position(1, sym("PEAR"), 100).unwrap();
    e.set_cash(2, 100_000).unwrap(); // 1,000.00
    e.submit(lim(1, "PEAR", Sell, 10_000, 100), T0).unwrap();
    let m = e.submit(mkt(2, "PEAR", Buy, 100), T0).unwrap();
    let ev = e.drain_events();
    // 9 shares = 900.00 + 4c fee fits; 10 shares = 1,000.00 + 4c does not.
    assert_eq!(trades(&ev).iter().map(|t| t.1).sum::<Qty>(), 9);
    assert_eq!(cancels(&ev), vec![(m, 91, CancelReason::Unfilled)]);
    let a = e.account(2).unwrap();
    assert_eq!((a.cash, a.reserved), (100_000 - 90_000 - 4, 0));
    // No cash left for even one share: insufficient funds? Still has 99.96, so one share is too dear
    // and nothing fills, but the order is accepted.
    e.submit(mkt(2, "PEAR", Buy, 1), T0).unwrap();
    assert!(trades(&e.drain_events()).is_empty());
    e.set_cash(2, 0).unwrap();
    assert_eq!(
        e.submit(mkt(2, "PEAR", Buy, 1), T0),
        Err(Reject::InsufficientFunds)
    );
    e.check_invariants().unwrap();
}

#[test]
fn market_order_respects_5pct_collar() {
    let mut e = setup(3, 10_000_000, 10);
    e.submit(lim(1, "PEAR", Sell, 10_000, 2), T0).unwrap();
    e.submit(lim(2, "PEAR", Sell, 10_600, 5), T0).unwrap();
    let m = e.submit(mkt(3, "PEAR", Buy, 5), T0).unwrap();
    let ev = e.drain_events();
    assert_eq!(
        trades(&ev).iter().map(|t| (t.0, t.1)).collect::<Vec<_>>(),
        vec![(10_000, 2)]
    );
    assert_eq!(cancels(&ev), vec![(m, 3, CancelReason::Unfilled)]);
    // Sell collar: floor(bid * 0.95).
    e.submit(lim(1, "PEAR", Buy, 10_000, 1), T0).unwrap();
    e.submit(lim(2, "PEAR", Buy, 9_499, 1), T0).unwrap();
    e.drain_events();
    e.submit(mkt(3, "PEAR", Sell, 2), T0).unwrap();
    assert_eq!(trades(&e.drain_events()).len(), 1);
    e.check_invariants().unwrap();
}

#[test]
fn self_trade_prevention_cancels_resting_at_same_level() {
    let mut e = setup(2, 1_000_000, 10);
    let mine = e.submit(lim(1, "PEAR", Sell, 10_000, 5), T0).unwrap();
    let theirs = e.submit(lim(2, "PEAR", Sell, 10_000, 5), T0).unwrap();
    e.drain_events();
    let b = e.submit(lim(1, "PEAR", Buy, 10_000, 7), T0).unwrap();
    let ev = e.drain_events();
    assert_eq!(cancels(&ev), vec![(mine, 5, CancelReason::SelfTrade)]);
    assert_eq!(
        trades(&ev).iter().map(|t| (t.1, t.2)).collect::<Vec<_>>(),
        vec![(5, theirs)]
    );
    assert_eq!(e.order(b).unwrap().remaining, 2);
    assert_eq!(e.top(sym("PEAR")), (Some((10_000, 2)), None));
    assert_eq!(e.account(1).unwrap().position(sym("PEAR")).reserved, 0);
    e.check_invariants().unwrap();
}

#[test]
fn cancel_partially_filled_order_releases_the_rest() {
    let mut e = setup(2, 0, 0);
    e.set_cash(1, 1_000_000).unwrap();
    e.set_position(2, sym("PEAR"), 4).unwrap();
    let bid = e.submit(lim(1, "PEAR", Buy, 10_000, 10), T0).unwrap();
    assert_eq!(e.account(1).unwrap().reserved, 100_000 + 4);
    e.submit(lim(2, "PEAR", Sell, 10_000, 4), T0).unwrap();
    // Buyer is maker: 4 shares x 0.1c = 0.4c -> 1c. Seller taker: 1.6c -> 2c, paid from proceeds.
    let a = e.account(1).unwrap();
    assert_eq!((a.cash, a.reserved), (1_000_000 - 40_000 - 1, 60_000 + 3));
    assert_eq!(e.account(2).unwrap().cash, 40_000 - 2);
    e.drain_events();
    e.cancel(1, bid, T0).unwrap();
    assert_eq!(
        cancels(&e.drain_events()),
        vec![(bid, 6, CancelReason::User)]
    );
    let a = e.account(1).unwrap();
    assert_eq!((a.cash, a.reserved), (1_000_000 - 40_000 - 1, 0));
    assert_eq!(e.cancel(1, bid, T0), Err(Reject::NotFound));
    e.check_invariants().unwrap();
}

#[test]
fn sell_reserves_position_and_cancel_releases_it() {
    let mut e = setup(2, 1_000_000, 10);
    let s = e.submit(lim(1, "PEAR", Sell, 11_000, 6), T0).unwrap();
    assert_eq!(e.account(1).unwrap().position(sym("PEAR")).reserved, 6);
    assert_eq!(
        e.submit(lim(1, "PEAR", Sell, 11_000, 5), T0),
        Err(Reject::InsufficientPosition)
    );
    assert_eq!(
        e.cancel(2, s, T0),
        Err(Reject::NotFound),
        "other account cannot cancel"
    );
    e.cancel(1, s, T0).unwrap();
    assert_eq!(e.account(1).unwrap().position(sym("PEAR")).reserved, 0);
    e.check_invariants().unwrap();
}

#[test]
fn cancel_all_by_symbol() {
    let mut e = setup(1, 10_000_000, 10);
    e.set_position(1, sym("RMHC"), 100_000).unwrap();
    e.submit(lim(1, "PEAR", Buy, 9_000, 1), T0).unwrap();
    e.submit(lim(1, "PEAR", Sell, 11_000, 1), T0).unwrap();
    let c = e.submit(lim(1, "RMHC", Sell, 500, 10_000), T0).unwrap();
    e.cancel_all(1, Some(sym("PEAR")), T0);
    assert_eq!(
        e.account(1).unwrap().open_orders().collect::<Vec<_>>(),
        vec![c]
    );
    e.cancel_all(1, None, T0);
    assert_eq!(e.account(1).unwrap().open_orders().count(), 0);
    assert_eq!(e.account(1).unwrap().reserved, 0);
    e.check_invariants().unwrap();
}

#[test]
fn rejections() {
    let mut e = setup(1, 1_000, 1);
    let r = |e: &mut Engine, o| e.submit(o, T0).unwrap_err();
    assert_eq!(
        r(&mut e, lim(9, "PEAR", Buy, 100, 1)),
        Reject::UnknownAccount
    );
    let mut bad = lim(1, "PEAR", Buy, 100, 1);
    bad.symbol = SymbolId(99);
    assert_eq!(r(&mut e, bad), Reject::UnknownSymbol);
    assert_eq!(r(&mut e, lim(1, "PEAR", Buy, 100, 0)), Reject::InvalidQty);
    assert_eq!(r(&mut e, lim(1, "PEAR", Buy, 0, 1)), Reject::InvalidPrice);
    assert_eq!(
        r(&mut e, lim(1, "PEAR", Buy, 1_000, 1)),
        Reject::InsufficientFunds
    ); // 10.00 + 1c fee
    assert!(e.submit(lim(1, "PEAR", Buy, 999, 1), T0).is_ok());
    assert_eq!(
        r(&mut e, lim(1, "PEAR", Sell, 100, 2)),
        Reject::InsufficientPosition
    );
    assert_eq!(e.account(1).unwrap().reserved, 1_000);
    e.check_invariants().unwrap();
}

#[test]
fn stocks_suspend_out_of_hours_crypto_matches_24_7_and_open_uncrosses() {
    let mut e = setup(2, 10_000_000, 10);
    e.set_position(1, sym("RMHC"), 100_000).unwrap();
    let closed = T0 + 7 * H; // 17:00 New York
    e.advance(closed);
    let ev = e.drain_events();
    let closes = ev
        .iter()
        .filter(|(_, x)| matches!(x, Event::SessionChanged { open: false, ts, .. } if *ts == T0 + 6 * H))
        .count();
    assert_eq!(closes, 20);
    assert!(!e.session_open(sym("PEAR")) && e.session_open(sym("RMHC")));

    let ask = e.submit(lim(1, "PEAR", Sell, 10_000, 5), closed).unwrap();
    let bid = e.submit(lim(2, "PEAR", Buy, 10_100, 5), closed).unwrap();
    assert_eq!(
        e.submit(mkt(2, "PEAR", Buy, 1), closed),
        Err(Reject::MarketClosed)
    );
    let mut ioc = lim(2, "PEAR", Buy, 10_100, 1);
    ioc.tif = TimeInForce::Ioc;
    let ioc = e.submit(ioc, closed).unwrap();
    e.submit(lim(1, "RMHC", Sell, 300, 10_000), closed).unwrap();
    e.submit(lim(2, "RMHC", Buy, 300, 10_000), closed).unwrap();
    let ev = e.drain_events();
    let t = trades(&ev);
    assert_eq!(t.len(), 1, "only crypto matched");
    assert_eq!(t[0].0, 300);
    assert_eq!(cancels(&ev), vec![(ioc, 1, CancelReason::Unfilled)]);
    assert_eq!(
        e.top(sym("PEAR")),
        (Some((10_100, 5)), Some((10_000, 5))),
        "rests crossed"
    );
    e.check_invariants().unwrap();

    // Friday 09:30 New York: the newer bid takes the older ask at the ask's price.
    let open = T0 + 23 * H + 30 * MIN;
    e.advance(open);
    let ev = e.drain_events();
    assert!(matches!(ev[0].1, Event::SessionChanged { open: true, ts, .. } if ts == open));
    let t: Vec<_> = trades(&ev).into_iter().filter(|t| t.2 == ask).collect();
    assert_eq!(t, vec![(10_000, 5, ask, bid, 1, 2)]);
    assert_eq!(e.top(sym("PEAR")), (None, None));
    e.check_invariants().unwrap();
}

#[test]
fn day_orders_expire_at_close() {
    let mut e = setup(1, 10_000_000, 0);
    let mut day = lim(1, "PEAR", Buy, 9_000, 5);
    day.tif = TimeInForce::Day;
    let d = e.submit(day.clone(), T0).unwrap();
    let g = e.submit(lim(1, "PEAR", Buy, 8_900, 5), T0).unwrap();
    let mut cday = lim(1, "RMHC", Buy, 300, 10_000);
    cday.tif = TimeInForce::Day;
    let c = e.submit(cday, T0).unwrap();
    e.drain_events();

    e.advance(T0 + 6 * H - 1);
    assert!(cancels(&e.drain_events()).is_empty());
    e.advance(T0 + 6 * H); // 16:00 New York
    assert_eq!(
        cancels(&e.drain_events()),
        vec![(d, 5, CancelReason::Expired)]
    );
    assert!(e.order(g).is_some() && e.order(c).is_some());

    // A Day order placed after the close lives until the next close.
    let d2 = e.submit(day, T0 + 7 * H).unwrap();
    e.advance(T0 + 14 * H); // midnight New York: the crypto Day order expires
    assert_eq!(
        cancels(&e.drain_events()),
        vec![(c, 10_000, CancelReason::Expired)]
    );
    e.advance(T0 + 24 * H); // Friday 10:00, open
    assert!(e.order(d2).is_some());
    e.advance(T0 + 30 * H); // Friday close
    assert_eq!(
        cancels(&e.drain_events()),
        vec![(d2, 5, CancelReason::Expired)]
    );
    let a = e.account(1).unwrap();
    assert_eq!(a.reserved, 8_900 * 5 + 2);
    e.check_invariants().unwrap();
}

#[test]
fn clock_never_moves_backwards() {
    let mut e = setup(1, 10_000_000, 0);
    e.advance(T0 + 7 * H);
    e.drain_events();
    e.submit(lim(1, "PEAR", Buy, 9_000, 1), T0).unwrap(); // stale timestamp
    assert!(!e.session_open(sym("PEAR")));
    assert_eq!(e.clock(), T0 + 7 * H);
}

#[test]
fn rounding_buyer_up_seller_down_cumulative_per_order() {
    // RMHC has 4 qty decimals: 1 unit = 0.0001 RMHC. At 3.33, 30 units = 0.999 cents of notional.
    let mut e = engine();
    e.open_account(1, 100, false);
    e.open_account(2, 1_000, false);
    e.set_position(1, sym("RMHC"), 40).unwrap();
    let accts = [1, 2];
    let before = total_cash(&e, &accts);
    let ask = e.submit(lim(1, "RMHC", Sell, 333, 40), T0).unwrap();
    let b1 = e.submit(lim(2, "RMHC", Buy, 333, 30), T0).unwrap();
    let ev = e.drain_events();
    // Fees: taker 0.15% of 0.999c and maker 0.05% of it are fractions of a cent -> 1c each.
    assert_eq!(trades(&ev), vec![(333, 30, ask, b1, 1, 1)]);
    // Buyer pays ceil(0.999) = 1c + 1c fee; seller gets floor(0.999) = 0c - 1c fee.
    assert_eq!(e.account(2).unwrap().cash, 1_000 - 2);
    assert_eq!(e.account(1).unwrap().cash, 100 - 1);
    // Second buyer order of 10 units (0.333c): buyer pays 1c; seller's order is now at 1.332c
    // cumulative, so it is credited floor(1.332) - floor(0.999) = 1c.
    e.submit(lim(2, "RMHC", Buy, 333, 10), T0).unwrap();
    assert_eq!(e.account(2).unwrap().cash, 1_000 - 2 - 2);
    assert_eq!(e.account(1).unwrap().cash, 100 - 1 + 1 - 1);
    assert_eq!(e.rounding_collected(), 1);
    assert_eq!(e.fees_collected(), 4);
    assert_eq!(total_cash(&e, &accts), before);
    assert_eq!(total_pos(&e, &accts, sym("RMHC")), 40);
    e.check_invariants().unwrap();
}

#[test]
fn stock_fee_rounds_a_fraction_of_a_cent_up_to_one_cent() {
    let mut e = setup(2, 1_000_000, 5);
    let accts = [1, 2];
    let before = total_cash(&e, &accts);
    let s = e.submit(lim(1, "PEAR", Sell, 18_244, 1), T0).unwrap();
    let b = e.submit(lim(2, "PEAR", Buy, 18_244, 1), T0).unwrap();
    // 1 share: taker 0.4c -> 1c, maker 0.1c -> 1c.
    assert_eq!(trades(&e.drain_events()), vec![(18_244, 1, s, b, 1, 1)]);
    assert_eq!(e.account(1).unwrap().cash, 1_000_000 + 18_244 - 1);
    assert_eq!(e.account(2).unwrap().cash, 1_000_000 - 18_244 - 1);
    assert_eq!(total_cash(&e, &accts), before);
}

#[test]
fn seller_fee_never_drives_cash_negative() {
    // Seller with no cash sells 1 unit of RMHC at 0.01: credit floor(0.0001c) = 0, fee 1c is waived.
    let mut e = engine();
    e.open_account(1, 0, false);
    e.open_account(2, 1_000, false);
    e.set_position(1, sym("RMHC"), 1).unwrap();
    e.submit(lim(1, "RMHC", Sell, 1, 1), T0).unwrap();
    e.submit(lim(2, "RMHC", Buy, 1, 1), T0).unwrap();
    let t = trades(&e.drain_events());
    assert_eq!(
        (t[0].4, t[0].5),
        (0, 1),
        "maker fee waived, taker fee charged"
    );
    assert_eq!(e.account(1).unwrap().cash, 0);
    assert_eq!(total_cash(&e, &[1, 2]), 1_000);
    e.check_invariants().unwrap();
}

#[test]
fn fee_tiers_from_volume_and_bots() {
    let mut e = engine();
    e.open_account(1, 100_000_000, false);
    e.open_account(2, 0, true);
    e.set_position(2, sym("PEAR"), 1_000).unwrap();
    let day = T0.div_euclid(86_400_000);
    let mut v = VolumeWindow {
        last_day: day,
        ..Default::default()
    };
    v.buckets[day.rem_euclid(30) as usize] = 100_000_000; // 1M RMHUSD
    v.total = 100_000_000;
    e.set_volume(1, v).unwrap();
    assert_eq!(e.fee_tier(1), Some((1, 100_000_000)));
    assert_eq!(e.fee_tier(2).unwrap().0, 3);
    let s = e.submit(lim(2, "PEAR", Sell, 10_000, 100), T0).unwrap();
    let b = e.submit(lim(1, "PEAR", Buy, 10_000, 100), T0).unwrap();
    // Tier 1 taker $0.0030 x 100 = 30c; bot (tier 3) maker 0.
    assert_eq!(trades(&e.drain_events()), vec![(10_000, 100, s, b, 0, 30)]);
    // Volume counts and rolls off after 30 days.
    assert_eq!(e.fee_tier(1), Some((1, 100_000_000 + 1_000_000)));
    e.advance(T0 + 30 * 86_400_000);
    assert_eq!(e.fee_tier(1), Some((0, 0)));
}

#[test]
fn custom_schedule_is_config() {
    let zero = FeeSchedule {
        tiers: vec![FeeTier {
            min_volume: 0,
            stock_maker: 0,
            stock_taker: 0,
            crypto_maker: 0,
            crypto_taker: 0,
        }],
        borrow_rate: 0,
    };
    let mut e = Engine::new(zero, T0);
    e.open_account(1, 0, false);
    e.open_account(2, 10_000, false);
    e.set_position(1, sym("PEAR"), 1).unwrap();
    e.submit(lim(1, "PEAR", Sell, 10_000, 1), T0).unwrap();
    e.submit(lim(2, "PEAR", Buy, 10_000, 1), T0).unwrap();
    assert_eq!(e.account(1).unwrap().cash, 10_000);
    assert_eq!(e.account(2).unwrap().cash, 0);
    assert_eq!(e.fees_collected(), 0);
}

#[test]
fn events_have_gap_free_sequence_numbers() {
    let mut e = setup(2, 1_000_000, 10);
    e.submit(lim(1, "PEAR", Sell, 10_000, 3), T0).unwrap();
    e.submit(lim(2, "PEAR", Buy, 10_000, 5), T0).unwrap();
    let ev = e.drain_events();
    assert!(ev.windows(2).all(|w| w[1].0 == w[0].0 + 1));
}
