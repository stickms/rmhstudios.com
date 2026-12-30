//! What an offer is worth in a year, and which is highest (`offerTotals` and `highestPerCurrency` of
//! `lib/rmhladder/offers.ts`). Shown only: nothing is saved from it.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Amounts {
    pub currency: String,
    pub base_pay: String,
    pub pay_period: String,
    pub hours_per_week: Option<i64>,
    pub bonus_amount: Option<String>,
    pub bonus_percent: Option<f64>,
    pub sign_on: Option<String>,
    pub equity_grant: Option<String>,
    pub equity_years: Option<i64>,
}

pub struct Totals {
    pub annual_base: i64,
    pub bonus: i64,
    pub equity_per_year: i64,
    pub first_year: i64,
    pub yearly: i64,
}

pub fn minor(value: Option<&str>) -> i64 {
    value.and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// `Math.round`, which takes a half upwards.
fn round(n: f64) -> i64 {
    (n + 0.5).floor() as i64
}

pub fn totals(offer: &Amounts) -> Totals {
    let base = minor(Some(&offer.base_pay));
    let annual_base = match offer.pay_period.as_str() {
        "month" => base * 12,
        "hour" => base * offer.hours_per_week.unwrap_or(0) * 52,
        _ => base,
    };
    let bonus = match (&offer.bonus_amount, offer.bonus_percent) {
        (Some(amount), _) => minor(Some(amount)),
        (None, Some(percent)) => round(annual_base as f64 * percent / 100.0),
        (None, None) => 0,
    };
    let sign_on = minor(offer.sign_on.as_deref());
    let equity_per_year = match (&offer.equity_grant, offer.equity_years) {
        (Some(grant), Some(years)) if !grant.is_empty() && years != 0 => {
            round(minor(Some(grant)) as f64 / years as f64)
        }
        _ => 0,
    };
    Totals {
        annual_base,
        bonus,
        equity_per_year,
        first_year: annual_base + bonus + sign_on + equity_per_year,
        yearly: annual_base + bonus + equity_per_year,
    }
}

#[derive(Default)]
pub struct Highest {
    pub first_year: HashSet<String>,
    pub yearly: HashSet<String>,
}

/// Each offer as `(id, state, amounts)`. Declined ones are out, and a currency needs two to have a highest.
pub fn highest(offers: &[(&str, &str, &Amounts)]) -> Highest {
    let mut by_currency: HashMap<&str, Vec<(&str, Totals)>> = HashMap::new();
    for (id, state, amounts) in offers {
        if *state != "declined" {
            by_currency.entry(&amounts.currency).or_default().push((id, totals(amounts)));
        }
    }
    let mut marks = Highest::default();
    for list in by_currency.values().filter(|list| list.len() >= 2) {
        let first = list.iter().map(|(_, t)| t.first_year).max().unwrap_or(0);
        let yearly = list.iter().map(|(_, t)| t.yearly).max().unwrap_or(0);
        for (id, t) in list {
            if t.first_year == first {
                marks.first_year.insert((*id).to_owned());
            }
            if t.yearly == yearly {
                marks.yearly.insert((*id).to_owned());
            }
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(base: &str, period: &str) -> Amounts {
        Amounts {
            currency: "USD".to_owned(),
            base_pay: base.to_owned(),
            pay_period: period.to_owned(),
            ..Amounts::default()
        }
    }

    /// The arithmetic of `offerTotals`.
    #[test]
    fn totals_as_the_typescript_counts_them() {
        let mut hourly = offer("5000", "hour");
        hourly.hours_per_week = Some(40);
        hourly.bonus_percent = Some(10.0);
        hourly.sign_on = Some("500000".to_owned());
        hourly.equity_grant = Some("10000000".to_owned());
        hourly.equity_years = Some(3);
        let t = totals(&hourly);
        assert_eq!(t.annual_base, 10_400_000);
        assert_eq!(t.bonus, 1_040_000);
        assert_eq!(t.equity_per_year, 3_333_333);
        assert_eq!(t.first_year, 15_273_333);
        assert_eq!(t.yearly, 14_773_333);
        assert_eq!(totals(&offer("700000", "month")).first_year, 8_400_000);
    }

    #[test]
    fn highest_within_a_currency() {
        let (a, b) = (offer("100", "year"), offer("200", "year"));
        let marks = highest(&[("a", "open", &a), ("b", "open", &b)]);
        assert!(marks.first_year.contains("b") && !marks.first_year.contains("a"));
        assert!(highest(&[("a", "open", &a), ("b", "declined", &b)]).first_year.is_empty());
    }
}
