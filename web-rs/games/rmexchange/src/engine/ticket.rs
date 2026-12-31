//! What the order ticket makes of what is in it (`ui/OrderTicket.tsx`): the checks, the estimate, the short's preview,
//! and the one order it may send. The screen draws from [`Ticket`] and sends what [`Ticket::order`] says, nothing else.

use super::decimal::{PRICE_DECIMALS, check_price, check_qty, to_units};
use super::fees::{estimate_fee, tier};
use super::margin::{Funds, ShortPreview, short_preview};
use super::types::{Market, NewOrder, OrderKind, Side, Tif};

/// What stands in the form.
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub side: Side,
    pub kind: OrderKind,
    pub tif: Tif,
    pub post_only: bool,
    pub price: String,
    pub qty: String,
}

/// What the screen knows around it.
#[derive(Clone, Copy, Debug)]
pub struct Around<'a> {
    pub symbol: &'a str,
    pub market: Option<&'a Market>,
    pub bid: Option<&'a str>,
    pub ask: Option<&'a str>,
    pub tier: i64,
    /// At live prices.
    pub funds: Option<Funds<'a>>,
    /// The position in the symbol, `"0"` without one.
    pub held: &'a str,
}

#[derive(Clone, Debug)]
pub struct Ticket<'a> {
    pub qty_decimals: u32,
    pub tick: &'a str,
    pub touch: Option<&'a str>,
    /// None while no quantity is typed.
    pub qty_ok: Option<bool>,
    /// None for a market order, or with no price to check.
    pub price_ok: Option<bool>,
    pub limit_px: &'a str,
    pub crosses: bool,
    pub fee: Option<String>,
    /// The tier's rate for this liquidity, in micro-units, and whether it is a share's.
    pub rate: Option<(bool, i64)>,
    pub held_units: i64,
    pub short: Option<ShortPreview>,
    pub opens_short: bool,
    pub no_margin: bool,
    pub covers: bool,
    pub valid: bool,
    symbol: &'a str,
    has_market: bool,
}

impl<'a> Ticket<'a> {
    pub fn of(form: &'a Form, around: Around<'a>) -> Self {
        let market = around.market;
        let qd = market.map_or(0, |m| m.qty_decimals);
        let tick = market.map_or("0.01", |m| &m.tick_size);
        let qty = (!form.qty.is_empty()).then(|| check_qty(&form.qty, qd));
        let touch = if form.side == Side::Buy { around.ask } else { around.bid };
        // An empty limit price means the touch shown as its placeholder.
        let limit_px = if form.price.is_empty() { touch.unwrap_or("") } else { &form.price };
        let limit = form.kind == OrderKind::Limit;
        let price_ok = (limit && !limit_px.is_empty()).then(|| check_price(limit_px, tick).is_some());
        let effective = if limit { limit_px } else { touch.unwrap_or("") };
        let px_units = to_units(if effective.is_empty() { "0" } else { effective }, PRICE_DECIMALS).unwrap_or(0);
        let touch_units = touch.filter(|t| !t.is_empty()).map(|t| to_units(t, PRICE_DECIMALS).unwrap_or(0));
        let crosses =
            !limit || touch_units.is_some_and(|t| if form.side == Side::Buy { px_units >= t } else { px_units <= t });
        let maker = !crosses;
        let stock = market.map(|m| m.kind == "stock");
        let fee = match (stock, qty) {
            (Some(stock), Some(Some(_))) if !effective.is_empty() => {
                estimate_fee(stock, around.tier, maker, effective, &form.qty, qd)
            }
            _ => None,
        };
        let rate = stock.map(|stock| {
            let rates = if stock { tier(around.tier).stock } else { tier(around.tier).crypto };
            (stock, if maker { rates.maker } else { rates.taker })
        });
        let held_units = to_units(around.held, qd).unwrap_or(0);
        let qty_units = qty.flatten().unwrap_or(0);
        // The short part fills no higher than the better of the limit and the bid; size the preview there.
        let bid_units = around.bid.filter(|b| !b.is_empty()).map_or(0, |b| to_units(b, PRICE_DECIMALS).unwrap_or(0));
        let margin_px = if limit { px_units.max(bid_units) } else { bid_units };
        let short = (form.side == Side::Sell && qty_units > 0)
            .then(|| short_preview(qty_units, margin_px as f64, held_units, qd, around.funds));
        let opens_short = short.is_some_and(|s| s.short_units > 0);
        let no_margin = opens_short && short.is_some_and(|s| !s.enough);
        let covers = form.side == Side::Buy && held_units < 0;
        let qty_ok = qty.map(|q| q.is_some());
        let valid =
            qty_ok == Some(true) && (!limit || price_ok == Some(true)) && !(form.post_only && crosses) && !no_margin;
        Self {
            qty_decimals: qd,
            tick,
            touch,
            qty_ok,
            price_ok,
            limit_px,
            crosses,
            fee,
            rate,
            held_units,
            short,
            opens_short,
            no_margin,
            covers,
            valid,
            symbol: around.symbol,
            has_market: market.is_some(),
        }
    }

    /// The order a press may send: None unless every check passed and the market is known.
    pub fn order(&self, form: &Form) -> Option<NewOrder> {
        if !self.valid || !self.has_market {
            return None;
        }
        let limit = form.kind == OrderKind::Limit;
        Some(NewOrder {
            symbol: self.symbol.to_owned(),
            side: form.side,
            kind: form.kind,
            qty: form.qty.clone(),
            price: limit.then(|| self.limit_px.to_owned()),
            tif: if limit { form.tif } else { Tif::Ioc },
            post_only: (limit && form.post_only).then_some(true),
        })
    }
}
