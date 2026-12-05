//! Shorting under Reg-T-style margin: open, increase, cover, flip, margin refusals, buy-in (on a robust
//! mark, after 2 samples), borrow fee, replay determinism.

mod common;

use common::*;
use rmx_core::*;
use Side::{Buy, Sell};

const SHORTER: AccountId = 1;
const BUYER: AccountId = 2;
const SELLER: AccountId = 3;

/// Shorting on; the shorter holds `cash`, the others plenty of cash and PEAR.
fn setup(cash: Cents) -> Engine {
    let mut e = Engine::new(FeeSchedule::default(), T0);
    e.set_shorting(true);
    e.open_account(SHORTER, cash, false);
    e.open_account(BUYER, 100_000_000, false);
    e.open_account(SELLER, 100_000_000, false);
    e.set_position(SELLER, sym("PEAR"), 1_000).unwrap();
    e.drain_events();
    e
}

fn pear(e: &Engine, a: AccountId) -> PositionState {
    e.account(a).unwrap().position(sym("PEAR"))
}

/// The shorter sells `qty` PEAR into a resting bid at `px`.
fn short(e: &mut Engine, px: Price, qty: Qty) {
    e.submit(lim(BUYER, "PEAR", Buy, px, qty), T0).unwrap();
    e.submit(lim(SHORTER, "PEAR", Sell, px, qty), T0).unwrap();
}

/// The shorter buys `qty` PEAR from a resting offer at `px`.
fn cover(e: &mut Engine, px: Price, qty: Qty) -> Result<OrderId, Reject> {
    e.submit(lim(SELLER, "PEAR", Sell, px, qty), T0).unwrap();
    e.submit(lim(SHORTER, "PEAR", Buy, px, qty), T0)
}

#[test]
fn open_locks_proceeds_plus_half() {
    let mut e = setup(1_000_000);
    short(&mut e, 10_000, 10);
    let a = e.account(SHORTER).unwrap();
    assert_eq!(pear(&e, SHORTER).qty, -10);
    // Proceeds 1,000.00 plus 500.00 from free cash, locked. Taker fee 10 x 0.4c = 4c.
    assert_eq!(pear(&e, SHORTER).locked, 150_000);
    assert_eq!(a.margin, 150_000);
    assert_eq!(a.cash, 1_000_000 + 100_000 - 4);
    assert_eq!(a.available_cash(), 1_000_000 - 50_000 - 4);
    let m = e.margin(SHORTER).unwrap();
    assert_eq!(m.short_value, 100_000);
    assert_eq!(m.equity, 1_000_000 - 4);
    assert_eq!(m.maintenance, 30_000);
    e.check_invariants().unwrap();
}

#[test]
fn resting_short_reserves_its_extra_margin() {
    let mut e = setup(1_000_000);
    let id = e
        .submit(lim(SHORTER, "PEAR", Sell, 10_000, 10), T0)
        .unwrap();
    assert_eq!(e.order(id).unwrap().margin_reserved, 50_000);
    assert_eq!(e.account(SHORTER).unwrap().reserved, 50_000);
    e.cancel(SHORTER, id, T0).unwrap();
    assert_eq!(e.account(SHORTER).unwrap().reserved, 0);
    assert_eq!(e.account(SHORTER).unwrap().available_cash(), 1_000_000);
    e.check_invariants().unwrap();
}

#[test]
fn increase_adds_collateral() {
    let mut e = setup(1_000_000);
    short(&mut e, 10_000, 10);
    short(&mut e, 11_000, 10);
    assert_eq!(pear(&e, SHORTER).qty, -20);
    assert_eq!(pear(&e, SHORTER).locked, 150_000 + 165_000);
    e.check_invariants().unwrap();
}

#[test]
fn insufficient_margin_is_refused() {
    // 10 x 100.00 short needs 500.00 of free cash.
    let mut e = setup(49_999);
    e.submit(lim(BUYER, "PEAR", Buy, 10_000, 10), T0).unwrap();
    let r = e.submit(lim(SHORTER, "PEAR", Sell, 10_000, 10), T0);
    assert_eq!(r, Err(Reject::InsufficientMargin));
    assert_eq!(Reject::InsufficientMargin.code(), "insufficient_margin");
    // Sized at the best bid when the limit is lower (the fill would be at the bid).
    let mut e = setup(50_000);
    e.submit(lim(BUYER, "PEAR", Buy, 10_000, 10), T0).unwrap();
    assert_eq!(
        e.submit(lim(SHORTER, "PEAR", Sell, 5_000, 10), T0)
            .map(|_| ()),
        Ok(())
    );
    assert_eq!(pear(&e, SHORTER).qty, -10);
    e.check_invariants().unwrap();
}

#[test]
fn shorting_off_bots_and_v1_keep_the_old_rule() {
    let mut e = setup(1_000_000);
    e.set_shorting(false);
    let r = e.submit(lim(SHORTER, "PEAR", Sell, 10_000, 1), T0);
    assert_eq!(r, Err(Reject::InsufficientPosition));
    let mut e = setup(1_000_000);
    e.open_account(9, 1_000_000, true);
    let r = e.submit(lim(9, "PEAR", Sell, 10_000, 1), T0);
    assert_eq!(r, Err(Reject::InsufficientPosition));
}

#[test]
fn partial_then_full_cover_releases_collateral() {
    let mut e = setup(1_000_000);
    short(&mut e, 10_000, 10);
    let cash0 = e.account(SHORTER).unwrap().cash;
    // Cover half at 90.00 (taker fee 5 x 0.4c = 2c): half the collateral stays with the 5 still short,
    // and the 50.00 gain is free cash.
    cover(&mut e, 9_000, 5).unwrap();
    assert_eq!(pear(&e, SHORTER).qty, -5);
    assert_eq!(pear(&e, SHORTER).locked, 75_000);
    assert_eq!(pear(&e, SHORTER).cover_pending, 0);
    let a = e.account(SHORTER).unwrap();
    assert_eq!(a.cash, cash0 - 45_000 - 2);
    assert_eq!(a.reserved, 0);
    assert_eq!(a.available_cash(), cash0 - 45_000 - 2 - 75_000);
    e.check_invariants().unwrap();
    // Cover the rest at 110.00: a loss, paid from the collateral; flat releases everything.
    cover(&mut e, 11_000, 5).unwrap();
    let a = e.account(SHORTER).unwrap();
    assert_eq!(pear(&e, SHORTER), PositionState::default());
    assert_eq!(a.margin, 0);
    // Net: +1,000.00 proceeds -450.00 -550.00, fees 4c + 2c + 2c.
    assert_eq!(a.cash, 1_000_000 - 8);
    e.check_invariants().unwrap();
}

#[test]
fn cancelled_cover_returns_its_collateral() {
    let mut e = setup(1_000_000);
    short(&mut e, 10_000, 10);
    let free0 = e.account(SHORTER).unwrap().available_cash();
    // A resting cover far below the market borrows the collateral of the 10 shares it pledges.
    let id = e.submit(lim(SHORTER, "PEAR", Buy, 5_000, 10), T0).unwrap();
    assert_eq!(pear(&e, SHORTER).locked, 0);
    assert_eq!(pear(&e, SHORTER).cover_pending, 10);
    assert_eq!(e.account(SHORTER).unwrap().available_cash(), free0);
    e.cancel(SHORTER, id, T0).unwrap();
    assert_eq!(pear(&e, SHORTER).locked, 150_000);
    assert_eq!(pear(&e, SHORTER).cover_pending, 0);
    assert_eq!(e.account(SHORTER).unwrap().available_cash(), free0);
    e.check_invariants().unwrap();
}

#[test]
fn sell_beyond_long_flips_atomically() {
    let mut e = setup(1_000_000);
    e.set_position(SHORTER, sym("PEAR"), 10).unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 10_000, 15), T0).unwrap();
    let id = e
        .submit(lim(SHORTER, "PEAR", Sell, 10_000, 15), T0)
        .unwrap();
    assert!(e.order(id).is_none(), "filled");
    // The 10 long sell for free cash; the 5 short lock 500.00 + 250.00.
    assert_eq!(pear(&e, SHORTER).qty, -5);
    assert_eq!(pear(&e, SHORTER).locked, 75_000);
    let a = e.account(SHORTER).unwrap();
    assert_eq!(a.cash, 1_000_000 + 150_000 - 6);
    assert_eq!(a.available_cash(), 1_000_000 + 100_000 - 25_000 - 6);
    e.check_invariants().unwrap();
    // Buying 8 covers the 5 and leaves 3 long.
    cover(&mut e, 10_000, 8).unwrap();
    assert_eq!(pear(&e, SHORTER).qty, 3);
    assert_eq!(e.account(SHORTER).unwrap().margin, 0);
    e.check_invariants().unwrap();
}

#[test]
fn flip_needs_margin_only_for_the_short_part() {
    let mut e = setup(24_999);
    e.set_position(SHORTER, sym("PEAR"), 10).unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 10_000, 15), T0).unwrap();
    let r = e.submit(lim(SHORTER, "PEAR", Sell, 10_000, 15), T0);
    assert_eq!(r, Err(Reject::InsufficientMargin));
    assert_eq!(pear(&e, SHORTER).qty, 10, "nothing sold on a refusal");
}

/// Short 10 at 100.00 with 600.00: equity 1,599.96 - 10 x mark, below 30% of 10 x mark above 123.07.
fn breach_setup() -> Engine {
    let mut e = setup(60_000);
    short(&mut e, 10_000, 10);
    e.submit(lim(SELLER, "PEAR", Sell, 12_500, 10), T0).unwrap();
    e.drain_events();
    e
}

fn buy_ins(ev: &[(Seq, Event)]) -> Vec<(AccountId, Qty, Price)> {
    ev.iter()
        .filter_map(|(_, x)| match x {
            Event::BuyIn {
                account, qty, mark, ..
            } => Some((*account, *qty, *mark)),
            _ => None,
        })
        .collect()
}

/// The market really moves: bid 129.00 / ask 131.00 and 100 trade at 130.00.
fn move_to_130(e: &mut Engine) {
    e.cancel_all(SELLER, None, T0);
    e.submit(lim(BUYER, "PEAR", Buy, 12_900, 50), T0).unwrap();
    e.submit(lim(SELLER, "PEAR", Sell, 13_000, 100), T0)
        .unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 13_000, 100), T0).unwrap();
    e.submit(lim(SELLER, "PEAR", Sell, 13_100, 50), T0).unwrap();
}

#[test]
fn colluding_off_market_print_does_not_buy_in() {
    let mut e = breach_setup();
    e.submit(lim(BUYER, "PEAR", Buy, 9_900, 50), T0).unwrap();
    e.cancel_all(SELLER, None, T0); // no offers: a print can happen at any price
                                    // Two colluding accounts print 1 PEAR at 200.00 between themselves.
    e.open_account(4, 0, false);
    e.open_account(5, 1_000_000, false);
    e.set_position(4, sym("PEAR"), 1).unwrap();
    e.submit(lim(4, "PEAR", Sell, 20_000, 1), T0).unwrap();
    e.submit(lim(5, "PEAR", Buy, 20_000, 1), T0).unwrap();
    assert_eq!(e.mark(sym("PEAR")), Some(20_000));
    // At the last trade the shorter would be far under maintenance (1,599.96 - 2,000.00 < 0). The risk mark
    // keeps the print within 5% of the window's VWAP: (10 x 100 + 200) / 11 = 109.09 -> 114.54.
    assert_eq!(e.risk_mark(sym("PEAR")), Some(11_454));
    let m = e.margin(SHORTER).unwrap();
    assert!(m.equity >= m.maintenance, "{m:?}");
    e.drain_events();
    for t in 1..=5 {
        e.advance(T0 + t * 250);
    }
    assert!(buy_ins(&e.drain_events()).is_empty());
    assert_eq!(pear(&e, SHORTER).qty, -10);
    e.check_invariants().unwrap();
}

#[test]
fn sustained_move_buys_in_on_the_second_sample() {
    let mut e = breach_setup();
    // A resting order of the shorter's is cancelled first.
    let open = e.submit(lim(SHORTER, "PEAR", Buy, 5_000, 1), T0).unwrap();
    move_to_130(&mut e);
    // VWAP (1,000 + 13,000) / 110 = 127.27, band to 133.63: the mid 130.00 stands.
    assert_eq!(e.risk_mark(sym("PEAR")), Some(13_000));
    // Equity 1,599.96 - 1,300.00 = 299.96 < 30% x 1,300.00 = 390.00.
    let m = e.margin(SHORTER).unwrap();
    assert!(m.equity < m.maintenance, "{m:?}");
    assert_eq!(pear(&e, SHORTER).qty, -10, "trades alone never buy in");
    e.drain_events();
    e.advance(T0 + 250);
    assert!(buy_ins(&e.drain_events()).is_empty(), "first sample only");
    e.advance(T0 + 500);
    let ev = e.drain_events();
    assert_eq!(buy_ins(&ev), vec![(SHORTER, 10, 13_000)]);
    assert!(cancels(&ev).contains(&(open, 1, CancelReason::BuyIn)));
    assert!(ev.iter().any(|(_, x)| matches!(x,
        Event::OrderAccepted { account: SHORTER, client_order_id: Some(c), .. } if c == BUY_IN_CLIENT_ID)));
    assert_eq!(pear(&e, SHORTER), PositionState::default());
    let a = e.account(SHORTER).unwrap();
    assert_eq!(a.margin, 0);
    // 1,599.96 - 10 x 131.00 - 4c taker fee.
    assert_eq!(a.cash, 159_996 - 131_000 - 4);
    e.check_invariants().unwrap();
}

#[test]
fn buy_in_does_not_take_an_offer_far_above_the_risk_mark() {
    let mut e = breach_setup();
    move_to_130(&mut e);
    // The real offers go; a colluder's lone offer sits at 200.00.
    e.cancel_all(SELLER, None, T0);
    e.open_account(4, 0, false);
    e.set_position(4, sym("PEAR"), 10).unwrap();
    e.submit(lim(4, "PEAR", Sell, 20_000, 10), T0).unwrap();
    e.drain_events();
    e.advance(T0 + 250);
    e.advance(T0 + 500);
    assert!(
        buy_ins(&e.drain_events()).is_empty(),
        "nothing within 5% of 130.00"
    );
    assert_eq!(pear(&e, SHORTER).qty, -10);
    // A real offer at 132.00 comes back (mid 130.50): bought in there two samples later.
    e.submit(lim(SELLER, "PEAR", Sell, 13_200, 10), T0 + 500)
        .unwrap();
    e.advance(T0 + 750);
    e.advance(T0 + 1_000);
    assert_eq!(buy_ins(&e.drain_events()), vec![(SHORTER, 10, 13_050)]);
    assert_eq!(pear(&e, SHORTER).qty, 0);
    assert_eq!(
        e.account(4).unwrap().position(sym("PEAR")).qty,
        10,
        "the colluder sold nothing"
    );
    e.check_invariants().unwrap();
}

#[test]
fn a_breach_that_recovers_between_samples_resets() {
    let mut e = breach_setup();
    move_to_130(&mut e);
    e.advance(T0 + 250); // breach 1
                         // The market comes back: mid 100.00, clamped to 95% of the VWAP = 120.91; equity 390.86 >= 362.73.
    e.cancel_all(BUYER, None, T0 + 250);
    e.cancel_all(SELLER, None, T0 + 250);
    e.submit(lim(BUYER, "PEAR", Buy, 9_900, 10), T0 + 250)
        .unwrap();
    e.submit(lim(SELLER, "PEAR", Sell, 10_100, 10), T0 + 250)
        .unwrap();
    e.advance(T0 + 500); // clear: the count resets
    e.cancel_all(BUYER, None, T0 + 500);
    e.cancel_all(SELLER, None, T0 + 500);
    e.submit(lim(BUYER, "PEAR", Buy, 12_900, 10), T0 + 500)
        .unwrap();
    e.submit(lim(SELLER, "PEAR", Sell, 13_100, 50), T0 + 500)
        .unwrap();
    e.drain_events();
    e.advance(T0 + 750); // breach 1 again
    assert!(buy_ins(&e.drain_events()).is_empty());
    e.advance(T0 + 1_000); // breach 2
    assert_eq!(buy_ins(&e.drain_events()), vec![(SHORTER, 10, 13_000)]);
    e.check_invariants().unwrap();
}

#[test]
fn buy_in_waits_while_the_stock_is_closed() {
    let mut e = breach_setup();
    e.advance(T0 + 7 * H); // after the close
    e.submit(lim(SELLER, "PEAR", Sell, 12_400, 1), T0 + 7 * H)
        .unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 12_400, 1), T0 + 7 * H)
        .unwrap();
    assert_eq!(pear(&e, SHORTER).qty, -10, "no matching while closed");
    e.check_invariants().unwrap();
}

#[test]
fn borrow_fee_is_charged_once_per_day() {
    let mut e = setup(1_000_000);
    short(&mut e, 10_000, 10);
    let cash0 = e.account(SHORTER).unwrap().cash;
    let fees0 = e.fees_collected();
    e.drain_events();
    e.advance(T0 + 5 * H); // before the close: nothing
    assert_eq!(e.account(SHORTER).unwrap().cash, cash0);
    e.advance(T0 + 7 * H); // past 16:00: 10 x 100.00 x 0.02% = 20c
    let ev = e.drain_events();
    let fees: Vec<_> = ev
        .iter()
        .filter_map(|(_, x)| match x {
            Event::BorrowFee {
                account, fee, qty, ..
            } => Some((*account, *qty, *fee)),
            _ => None,
        })
        .collect();
    assert_eq!(fees, vec![(SHORTER, 10, 20)]);
    assert_eq!(e.account(SHORTER).unwrap().cash, cash0 - 20);
    assert_eq!(e.fees_collected(), fees0 + 20);
    e.advance(T0 + 12 * H); // same trading day: no second charge
    assert_eq!(e.account(SHORTER).unwrap().cash, cash0 - 20);
    e.advance(T0 + 31 * H); // next close
    assert_eq!(e.account(SHORTER).unwrap().cash, cash0 - 40);
    e.check_invariants().unwrap();
}

#[test]
fn borrow_fee_rate_is_config() {
    let schedule = FeeSchedule {
        borrow_rate: 1_000,
        ..FeeSchedule::default()
    };
    assert_eq!(
        schedule.borrow_fee(sym("PEAR").instrument(), 10_000, 10),
        100
    );
    assert_eq!(FeeSchedule::default().borrow_rate, 200);
}

#[test]
fn replay_reproduces_shorts_buy_ins_and_fees() {
    let mut e = Engine::new(FeeSchedule::default(), T0);
    e.record_inputs(true);
    e.set_shorting(true);
    e.open_account(SHORTER, 60_000, false);
    e.open_account(BUYER, 100_000_000, false);
    e.open_account(SELLER, 100_000_000, false);
    e.set_position(SELLER, sym("PEAR"), 1_000).unwrap();
    short(&mut e, 10_000, 10);
    e.advance(T0 + 7 * H);
    e.advance(T0 + 24 * H);
    let t = T0 + 24 * H;
    e.submit(lim(SELLER, "PEAR", Sell, 12_500, 10), t).unwrap();
    e.submit(lim(SELLER, "PEAR", Sell, 12_400, 1), t).unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 12_400, 1), t).unwrap();
    // The window holds only the 124.00 trade and the book has no bids: the risk mark is 124.00.
    e.advance(t + 250);
    assert_eq!(pear(&e, SHORTER).qty, -10, "one sample");
    e.advance(t + 500);
    assert_eq!(pear(&e, SHORTER).qty, 0, "bought in");
    let events = e.drain_events();
    let inputs = e.take_inputs();
    assert!(
        inputs.iter().all(|(_, i)| !matches!(i,
        Input::Submit { order, .. } if order.client_order_id.as_deref() == Some(BUY_IN_CLIENT_ID))),
        "a buy-in is derived, not journaled as an input"
    );

    let mut r = Engine::new(FeeSchedule::default(), T0);
    for (_, i) in inputs {
        let _ = r.apply(i);
    }
    assert_eq!(r.drain_events(), events);
    for a in [SHORTER, BUYER, SELLER] {
        let (x, y) = (r.account(a).unwrap(), e.account(a).unwrap());
        assert_eq!(
            (x.cash, x.reserved, x.margin),
            (y.cash, y.reserved, y.margin)
        );
        assert_eq!(x.positions, y.positions);
    }
    assert_eq!(r.fees_collected(), e.fees_collected());
}

#[test]
fn v1_snapshot_loads_with_shorting_off() {
    let mut e = Engine::new(FeeSchedule::default(), T0);
    e.open_account(1, 1_000, false);
    let mut v: serde_json::Value = serde_json::to_value(&e).unwrap();
    let o = v.as_object_mut().unwrap();
    for k in ["shorting", "marks", "short_accounts"] {
        o.remove(k);
    }
    o["schedule"].as_object_mut().unwrap().remove("borrow_rate");
    let mut old: Engine = serde_json::from_value(v).unwrap();
    assert!(!old.shorting());
    assert_eq!(old.schedule().borrow_rate, 200);
    let mut last = vec![None; INSTRUMENTS.len()];
    last[sym("PEAR").0 as usize] = Some(12_345);
    old.migrate_marks(&last);
    assert_eq!(old.mark(sym("PEAR")), Some(12_345));
    assert_eq!(old.mark(sym("RMHC")), None);
    old.check_invariants().unwrap();
}

#[test]
fn short_part_filling_before_another_sells_long_part() {
    let mut e = setup(1_000_000);
    e.set_position(SHORTER, sym("PEAR"), 15).unwrap();
    // A reserves 11 of the 15; B sells the other 4 and shorts 1.
    let a = e.submit(lim(SHORTER, "PEAR", Sell, 9_600, 11), T0).unwrap();
    e.submit(lim(BUYER, "PEAR", Buy, 9_500, 5), T0).unwrap();
    e.submit(lim(SHORTER, "PEAR", Sell, 9_500, 5), T0).unwrap();
    // Still 10 long: no short yet, so nothing locked; A now opens the short of 1 and holds its margin.
    assert_eq!(pear(&e, SHORTER).qty, 10);
    assert_eq!(pear(&e, SHORTER).reserved, 10);
    assert_eq!(pear(&e, SHORTER).locked, 0);
    assert_eq!(e.order(a).unwrap().short_left, 1);
    assert_eq!(e.order(a).unwrap().margin_reserved, 4_800);
    assert_eq!(e.account(SHORTER).unwrap().reserved, 4_800);
    e.check_invariants().unwrap();
    // A's fill opens the short of 1: 96.00 + 48.00 locked.
    e.submit(lim(BUYER, "PEAR", Buy, 9_600, 11), T0).unwrap();
    assert!(e.order(a).is_none());
    assert_eq!(pear(&e, SHORTER).qty, -1);
    assert_eq!(pear(&e, SHORTER).locked, 9_600 + 4_800);
    e.check_invariants().unwrap();
}
