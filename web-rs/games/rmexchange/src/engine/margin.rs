//! Short-sale margin, as the engine applies it, for the ticket's preview (`engine/margin.ts`). The sums are floats, as
//! the TypeScript's are.

use super::decimal::{PRICE_DECIMALS, to_units};

/// Initial margin on a short, % of its value; the proceeds are 100 of it.
pub const INITIAL_MARGIN_PCT: f64 = 150.0;
/// Equity must stay at or above this % of the shorts' market value.
pub const MAINTENANCE_PCT: f64 = 30.0;

pub fn cents(d: Option<&str>) -> f64 {
    d.filter(|d| !d.is_empty()).and_then(|d| to_units(d, PRICE_DECIMALS)).unwrap_or(0) as f64
}

/// The parts of the account the preview reads.
#[derive(Clone, Copy, Debug)]
pub struct Funds<'a> {
    pub equity: &'a str,
    pub short_value: Option<&'a str>,
    pub available: Option<&'a str>,
    pub cash: &'a str,
    pub reserved: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShortPreview {
    /// Quantity (units) of the sell that opens a short; 0 when the long covers it.
    pub short_units: i64,
    /// Free cash the short needs: 50% of its value (cents).
    pub required: f64,
    pub available: f64,
    /// Collateral the short will lock: its proceeds plus `required`.
    pub locked: f64,
    /// Estimated buy-in price of the whole short in this symbol after the order (cents).
    pub buy_in_px: Option<f64>,
    pub enough: bool,
}

/// What a sell of `qty` units at `price` cents would do to margin. `held` is negative when short.
pub fn short_preview(qty: i64, price: f64, held: i64, decimals: u32, account: Option<Funds>) -> ShortPreview {
    let scale = 10f64.powi(decimals as i32);
    let short_units = 0.max(qty - 0.max(held));
    let value = ((price * short_units as f64) / scale).ceil();
    let required = ((value * (INITIAL_MARGIN_PCT - 100.0)) / 100.0).ceil();
    let available = account.map_or(0.0, |a| match a.available {
        Some(available) => cents(Some(available)),
        None => cents(Some(a.cash)) - cents(Some(a.reserved)),
    });
    let mut buy_in_px = None;
    if let Some(account) = account
        && short_units > 0
    {
        // After the order the symbol's short is Q; other shorts are held at their value.
        let held_short = 0.max(-held) as f64;
        let q = short_units as f64 + held_short;
        let equity = cents(Some(account.equity));
        let other = 0f64.max(cents(account.short_value) - ((price * held_short) / scale).ceil());
        let num = (equity + (price * q) / scale - (MAINTENANCE_PCT / 100.0) * other) * scale;
        buy_in_px = Some((num / (((100.0 + MAINTENANCE_PCT) / 100.0) * q)).floor());
    }
    ShortPreview {
        short_units,
        required,
        available,
        locked: value + required,
        buy_in_px,
        enough: required <= available,
    }
}
