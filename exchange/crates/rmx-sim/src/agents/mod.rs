//! Trading agents: the five market-making firms and the background traders. Every agent trades
//! through an `rmx-core` account like a member and sees the hidden value only through
//! [`feed::ValueFeed`] (lagged, plus its own noise) or not at all.

pub(crate) mod background;
pub mod feed;
pub(crate) mod firm;

use rmx_core::{Price, Qty};

use crate::instruments::{Kind, INSTRUMENTS};

/// Relative liquidity per instrument, in [`INSTRUMENTS`] order (stocks average ~1): retail arrivals,
/// retail order sizes and firm quote sizes scale with its square root, so notional follows it.
pub(crate) const LIQUIDITY: [f64; 23] = [
    1.6, 1.5, 1.3, 1.3, 1.5, 1.1, // PEAR MHRD ABIT AMZM NVY BETA
    0.8, 0.6, 0.6, 0.7, // GSAX WCGO MSBY BOAM
    0.6, 0.6, 0.7, // PFZL MDRN JNJS
    0.8, 0.6, // XMB SHLF
    0.7, 0.8, 0.7, // KOKA WALL MCDG
    1.4, 0.9, // TSLO CHIL
    1.5, 1.2, 0.5, // RMHC RMEME HODL
];

/// Units of the instrument's quantity per whole unit (`10^qty_decimals`).
pub(crate) fn unit(sym: usize) -> f64 {
    match INSTRUMENTS[sym].kind {
        Kind::Stock => 1.0,
        Kind::Crypto => 10_000.0,
    }
}

/// Quantity worth about `usd` at `price_usd` (at least one unit of quantity).
pub(crate) fn qty_for(usd: f64, price_usd: f64, sym: usize) -> Qty {
    ((usd / price_usd.max(0.01)) * unit(sym)).floor().max(1.0) as Qty
}

/// Notional of `qty` at `price` cents, in cents (unrounded).
pub(crate) fn notional(price: Price, qty: Qty, sym: usize) -> f64 {
    price as f64 * qty as f64 / unit(sym)
}
