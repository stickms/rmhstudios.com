//! What a redemption costs and what a tier may ask (`lib/creator/redemption.ts`, `TierEditor.tsx`). The server has the
//! last word on all of it.

pub const MIN_REDEMPTION_COINS: i64 = 500;
pub const MIN_PAYOUT_COINS: i64 = 50_000;
pub const MAX_TIERS: usize = 3;
pub const TIER_PRICE_MIN: i64 = 100;
pub const TIER_PRICE_MAX: i64 = 10_000;

/// Coins a month of a subscription costs, by the tier's key.
fn month(tier: &str) -> i64 {
    if tier == "pro" { 12_000 } else { 5_000 }
}

/// What is asked for: months of a subscription, or an amount of coins.
pub fn cost(kind: &str, tier: &str, months: i64, amount: i64) -> i64 {
    if kind == "SUB_CREDIT" { month(tier) * months.clamp(1, 12) } else { amount.max(0) }
}

/// A whole number as typed: what is not one counts as `empty`.
pub fn whole(typed: &str, empty: i64) -> i64 {
    typed.trim().parse::<i64>().ok().filter(|n| *n >= 0).unwrap_or(empty)
}

/// How long until a capsule opens, as `formatCountdown` writes it: `3d 4h`, `2h 5m`, `1m`.
pub fn countdown(ms: i64) -> String {
    let ms = ms.max(0);
    let (days, hours, minutes) = (ms / 86_400_000, ms % 86_400_000 / 3_600_000, ms % 3_600_000 / 60_000);
    if days > 0 {
        [days.to_string(), "d ".to_owned(), hours.to_string(), "h".to_owned()].concat()
    } else if hours > 0 {
        [hours.to_string(), "h ".to_owned(), minutes.to_string(), "m".to_owned()].concat()
    } else {
        [minutes.max(i64::from(ms > 0)).to_string(), "m".to_owned()].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redemption_costs_what_the_server_says() {
        assert_eq!(cost("SUB_CREDIT", "starter", 2, 0), 10_000);
        assert_eq!(cost("SUB_CREDIT", "pro", 99, 0), 144_000);
        assert_eq!(cost("MERCH", "pro", 3, 750), 750);
        assert_eq!(whole("12", 1), 12);
        assert_eq!(whole("-4", 1), 1);
        assert_eq!(whole("", 0), 0);
    }
}
