//! The fee schedule for the ticket's estimate (`engine/fees.ts`). Display only: the real fee is what the fill says.

use super::TABLES;
use super::decimal::{PRICE_DECIMALS, fixed, from_units, to_units};
use super::tables::FeeTier;

fn ceil_div(a: i128, b: i128) -> i128 {
    (a + b - 1) / b
}

/// The tier's row, the ends standing for what lies past them.
pub fn tier(at: i64) -> &'static FeeTier {
    let last = TABLES.fee_tiers.len() as i64 - 1;
    &TABLES.fee_tiers.0[at.clamp(0, last) as usize]
}

/// Notional in cents, rounded up.
fn notional_cents(price: i64, qty: i64, decimals: u32) -> i128 {
    ceil_div(i128::from(price) * i128::from(qty), 10i128.pow(decimals))
}

/// The fee, in cents, of one fill. None where the sum would not fit.
pub fn fee_cents(stock: bool, at: i64, maker: bool, price: i64, qty: i64, decimals: u32) -> Option<i64> {
    let t = tier(at);
    let rates = if stock { t.stock } else { t.crypto };
    let rate = i128::from(if maker { rates.maker } else { rates.taker });
    let fee = if stock {
        ceil_div(rate.checked_mul(i128::from(qty))?, 10_000 * 10i128.pow(decimals))
    } else {
        ceil_div(notional_cents(price, qty, decimals).checked_mul(rate)?, 1_000_000)
    };
    i64::try_from(fee).ok()
}

/// What the ticket shows, or None when price or quantity do not parse.
pub fn estimate_fee(stock: bool, at: i64, maker: bool, price: &str, qty: &str, decimals: u32) -> Option<String> {
    let px = to_units(price, PRICE_DECIMALS).filter(|n| *n > 0)?;
    let q = to_units(qty, decimals).filter(|n| *n > 0)?;
    Some(from_units(fee_cents(stock, at, maker, px, q, decimals)?, PRICE_DECIMALS))
}

/// Stocks "$0.0040" (a share), crypto "0.15%".
pub fn format_rate(stock: bool, micro: i64) -> String {
    if stock {
        ["$", &fixed(micro as f64 / 1_000_000.0, 4)].concat()
    } else {
        [&fixed(micro as f64 / 10_000.0, 2), "%"].concat()
    }
}
