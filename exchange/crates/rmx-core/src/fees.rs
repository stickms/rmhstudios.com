//! Fee schedule (config) and the rolling 30-day volume that picks an account's tier.

use serde::{Deserialize, Serialize};

use crate::instruments::{Instrument, Kind};
use crate::{Cents, Price, Qty, Ts};

/// One volume tier. Stock rates are in 1/10,000 cent per whole share; crypto rates are in 1/100 bp
/// (1e-6) of notional. Rates are non-negative (no rebates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeTier {
    /// Minimum 30-day notional volume, in cents, to reach this tier.
    pub min_volume: Cents,
    pub stock_maker: i64,
    pub stock_taker: i64,
    pub crypto_maker: i64,
    pub crypto_taker: i64,
}

/// Tiers in ascending `min_volume`; the first tier must have `min_volume == 0`.
/// Bot accounts always use the last tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeSchedule {
    pub tiers: Vec<FeeTier>,
    /// Daily borrow fee on a short's market value, in 1/100 bp (200 = 0.02% a day).
    #[serde(default = "default_borrow_rate")]
    pub borrow_rate: i64,
}

fn default_borrow_rate() -> i64 {
    200
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Liquidity {
    Maker,
    Taker,
}

impl Default for FeeSchedule {
    /// The v1 schedule from the design spec.
    fn default() -> Self {
        const M: Cents = 1_000_000 * 100; // 1M RMHUSD in cents
        let t = |min_volume, stock_maker, stock_taker, crypto_maker, crypto_taker| FeeTier {
            min_volume,
            stock_maker,
            stock_taker,
            crypto_maker,
            crypto_taker,
        };
        FeeSchedule {
            tiers: vec![
                t(0, 1_000, 4_000, 500, 1_500),
                t(M, 500, 3_000, 300, 1_200),
                t(10 * M, 0, 2_000, 100, 800),
                t(50 * M, 0, 1_000, 0, 500),
            ],
            borrow_rate: default_borrow_rate(),
        }
    }
}

impl FeeSchedule {
    /// Index of the tier for a 30-day volume (cents).
    pub fn tier_for(&self, volume: Cents) -> usize {
        self.tiers
            .iter()
            .rposition(|t| volume >= t.min_volume)
            .unwrap_or(0)
    }

    /// Volume (cents) at which the next tier starts, if any.
    pub fn next_tier_at(&self, tier: usize) -> Option<Cents> {
        self.tiers.get(tier + 1).map(|t| t.min_volume)
    }

    fn rate(&self, tier: usize, kind: Kind, liq: Liquidity) -> i64 {
        let t = &self.tiers[tier];
        match (kind, liq) {
            (Kind::Stock, Liquidity::Maker) => t.stock_maker,
            (Kind::Stock, Liquidity::Taker) => t.stock_taker,
            (Kind::Crypto, Liquidity::Maker) => t.crypto_maker,
            (Kind::Crypto, Liquidity::Taker) => t.crypto_taker,
        }
    }

    /// Fee in cents for one fill, rounded up to a whole cent (0 only when the rate is 0).
    pub fn fee(
        &self,
        tier: usize,
        inst: &Instrument,
        liq: Liquidity,
        price: Price,
        qty: Qty,
    ) -> Cents {
        let rate = i128::from(self.rate(tier, inst.kind, liq));
        let scale = 10i128.pow(inst.qty_decimals);
        let (num, den) = match inst.kind {
            // shares = qty / scale; fee_cents = shares * rate / 10_000
            Kind::Stock => (i128::from(qty) * rate, scale * 10_000),
            // notional_cents = price * qty / scale; fee_cents = notional * rate / 1_000_000
            Kind::Crypto => (
                i128::from(price) * i128::from(qty) * rate,
                scale * 1_000_000,
            ),
        };
        to_cents(ceil_div(num, den))
    }

    /// One day's borrow fee on a short of `qty` marked at `price`, rounded up to a whole cent.
    pub fn borrow_fee(&self, inst: &Instrument, price: Price, qty: Qty) -> Cents {
        let num = i128::from(price) * i128::from(qty) * i128::from(self.borrow_rate.max(0));
        to_cents(ceil_div(num, 10i128.pow(inst.qty_decimals) * 1_000_000))
    }

    /// The larger of the maker and taker fee for a fill, used to size a buy's cash reservation.
    pub(crate) fn max_fee(&self, tier: usize, inst: &Instrument, price: Price, qty: Qty) -> i128 {
        let m = self.fee(tier, inst, Liquidity::Maker, price, qty);
        let t = self.fee(tier, inst, Liquidity::Taker, price, qty);
        i128::from(m.max(t))
    }
}

pub(crate) fn ceil_div(a: i128, b: i128) -> i128 {
    debug_assert!(a >= 0 && b > 0);
    (a + b - 1) / b
}

/// Saturating i128 -> i64 (values this large are rejected as unaffordable anyway).
pub(crate) fn to_cents(v: i128) -> Cents {
    v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as Cents
}

/// Rolling 30-day notional volume in daily (UTC) buckets, so the server can persist and restore it.
///
/// shortcut: day-granular window (a fill drops out between 29 and 30 days after it happened); move to
/// hourly buckets if tier changes need to be exact to the hour.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeWindow {
    /// Latest UTC day number the window has rolled to; the bucket for day `d` is `buckets[d % 30]`.
    pub last_day: i64,
    pub buckets: [Cents; 30],
    /// Sum of the buckets inside the window.
    pub total: Cents,
}

impl VolumeWindow {
    /// Drop buckets older than 30 days relative to `now`.
    pub fn roll(&mut self, now: Ts) {
        let day = crate::session::utc_day(now);
        if day <= self.last_day {
            return;
        }
        let gap = (day - self.last_day).min(30);
        for d in self.last_day + 1..=self.last_day + gap {
            let b = &mut self.buckets[d.rem_euclid(30) as usize];
            self.total -= *b;
            *b = 0;
        }
        self.last_day = day;
    }

    pub(crate) fn add(&mut self, now: Ts, notional: Cents) {
        self.roll(now);
        let day = crate::session::utc_day(now);
        // A clock behind `last_day` (never happens: the engine clock is monotone) books into today.
        let d = day.max(self.last_day);
        self.buckets[d.rem_euclid(30) as usize] += notional;
        self.total += notional;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instruments::{symbol_id, INSTRUMENTS};

    #[test]
    fn default_rates_match_spec() {
        let s = FeeSchedule::default();
        let pear = &INSTRUMENTS[symbol_id("PEAR").unwrap().0 as usize];
        let rmhc = &INSTRUMENTS[symbol_id("RMHC").unwrap().0 as usize];
        // 100 shares, tier 0 taker: $0.0040 * 100 = 40 cents.
        assert_eq!(s.fee(0, pear, Liquidity::Taker, 18_244, 100), 40);
        // 100 shares, tier 0 maker: $0.0010 * 100 = 10 cents.
        assert_eq!(s.fee(0, pear, Liquidity::Maker, 18_244, 100), 10);
        // 1 share, tier 0 taker: 0.4 cents -> rounds up to 1 cent.
        assert_eq!(s.fee(0, pear, Liquidity::Taker, 18_244, 1), 1);
        // Tier 2/3 stock maker is zero.
        assert_eq!(s.fee(2, pear, Liquidity::Maker, 18_244, 1_000), 0);
        // Crypto tier 0 taker 0.15% of 1000.00 notional (10 RMHC at 100.00) = 150 cents.
        assert_eq!(s.fee(0, rmhc, Liquidity::Taker, 10_000, 100_000), 150);
        // Crypto tiny fill: 0.0001 RMHC at 3.21 -> notional 0.0321 cents -> fee rounds up to 1 cent.
        assert_eq!(s.fee(0, rmhc, Liquidity::Taker, 321, 1), 1);
        assert_eq!(s.fee(3, rmhc, Liquidity::Maker, 321, 1_000_000), 0);
    }

    #[test]
    fn tiers_by_volume() {
        let s = FeeSchedule::default();
        assert_eq!(s.tier_for(0), 0);
        assert_eq!(s.tier_for(99_999_999), 0);
        assert_eq!(s.tier_for(100_000_000), 1);
        assert_eq!(s.tier_for(1_000_000_000), 2);
        assert_eq!(s.tier_for(5_000_000_000), 3);
        assert_eq!(s.next_tier_at(0), Some(100_000_000));
        assert_eq!(s.next_tier_at(3), None);
    }

    #[test]
    fn volume_window_rolls_off_after_30_days() {
        const DAY: Ts = 86_400_000;
        let mut w = VolumeWindow::default();
        w.add(10 * DAY, 500);
        w.add(11 * DAY, 300);
        w.roll(39 * DAY);
        assert_eq!(w.total, 800);
        w.roll(40 * DAY);
        assert_eq!(w.total, 300);
        w.roll(400 * DAY);
        assert_eq!(w.total, 0);
    }
}
