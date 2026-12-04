#![allow(dead_code)]

use rmx_core::*;

/// Thursday 2026-12-03 10:00 New York (stock session open; closes at +6h).
pub const T0: Ts = 1_796_310_000_000;
pub const MIN: Ts = 60_000;
pub const H: Ts = 60 * MIN;

pub fn sym(s: &str) -> SymbolId {
    symbol_id(s).unwrap()
}

pub fn order(acct: AccountId, s: &str, side: Side, ty: OrderType, qty: Qty) -> NewOrder {
    NewOrder {
        account: acct,
        symbol: sym(s),
        side,
        ty,
        qty,
        tif: TimeInForce::Gtc,
        post_only: false,
        client_order_id: None,
    }
}

pub fn lim(acct: AccountId, s: &str, side: Side, px: Price, qty: Qty) -> NewOrder {
    order(acct, s, side, OrderType::Limit { price: px }, qty)
}

pub fn mkt(acct: AccountId, s: &str, side: Side, qty: Qty) -> NewOrder {
    order(acct, s, side, OrderType::Market, qty)
}

/// Sum of all account cash plus what the house took (fees + rounding).
pub fn total_cash(e: &Engine, accounts: &[AccountId]) -> Cents {
    accounts
        .iter()
        .map(|a| e.account(*a).unwrap().cash)
        .sum::<Cents>()
        + e.fees_collected()
        + e.rounding_collected()
}

pub fn total_pos(e: &Engine, accounts: &[AccountId], s: SymbolId) -> Qty {
    accounts
        .iter()
        .map(|a| e.account(*a).unwrap().position(s).qty)
        .sum()
}

/// (price, qty, maker_order, taker_order, maker_fee, taker_fee) of every trade.
pub fn trades(events: &[(Seq, Event)]) -> Vec<(Price, Qty, OrderId, OrderId, Cents, Cents)> {
    events
        .iter()
        .filter_map(|(_, e)| match e {
            Event::Trade {
                price,
                qty,
                maker_order,
                taker_order,
                maker_fee,
                taker_fee,
                ..
            } => Some((
                *price,
                *qty,
                *maker_order,
                *taker_order,
                *maker_fee,
                *taker_fee,
            )),
            _ => None,
        })
        .collect()
}

pub fn cancels(events: &[(Seq, Event)]) -> Vec<(OrderId, Qty, CancelReason)> {
    events
        .iter()
        .filter_map(|(_, e)| match e {
            Event::OrderCancelled {
                order_id,
                remaining,
                reason,
                ..
            } => Some((*order_id, *remaining, *reason)),
            _ => None,
        })
        .collect()
}
