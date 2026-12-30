//! The money and number tools (`lib/toolbox/{percent,discount,savings,loan,split-bill,trip}.ts`), operation for
//! operation: `cases.json` holds what the TypeScript answers. Rounding for display is the browser's.

pub fn percent_of(percent: f64, of: f64) -> f64 {
    (percent / 100.0) * of
}

pub fn what_percent(part: f64, whole: f64) -> f64 {
    if whole == 0.0 { f64::NAN } else { (part / whole) * 100.0 }
}

pub fn percent_change(from: f64, to: f64) -> f64 {
    if from == 0.0 { f64::NAN } else { ((to - from) / from.abs()) * 100.0 }
}

/// Adds a percentage, or takes it off when it is negative.
pub fn add_percent(value: f64, percent: f64) -> f64 {
    if percent >= 0.0 { value * (1.0 + percent / 100.0) } else { value * (1.0 - -percent / 100.0) }
}

pub fn before_percent_added(total: f64, percent: f64) -> f64 {
    if percent == -100.0 { f64::NAN } else { total / (1.0 + percent / 100.0) }
}

/// `Math.round`: halves go up, also below zero.
pub fn round(n: f64) -> f64 {
    let down = n.floor();
    if n - down >= 0.5 { down + 1.0 } else { down }
}

pub struct Sale {
    pub after: f64,
    pub savings: f64,
    pub savings_percent: f64,
    pub tax: f64,
    pub total: f64,
}

/// Which number of a sale is wrong, if one is: 0 the price, 1 the discount, 2 the extra, 3 the tax.
pub fn sale_fault(original: f64, discount: f64, extra: f64, tax: f64) -> Option<usize> {
    if !original.is_finite() || original < 0.0 {
        return Some(0);
    }
    [discount, extra, tax].iter().position(|n| !n.is_finite() || *n < 0.0 || *n > 100.0).map(|at| at + 1)
}

pub fn sale(original: f64, discount: f64, extra: f64, tax: f64) -> Sale {
    let after = original * (1.0 - discount / 100.0) * (1.0 - extra / 100.0);
    let paid_tax = after * (tax / 100.0);
    Sale {
        after,
        savings: original - after,
        savings_percent: if original == 0.0 { 0.0 } else { ((original - after) / original) * 100.0 },
        tax: paid_tax,
        total: after + paid_tax,
    }
}

pub const MAX_SAVINGS_YEARS: f64 = 80.0;

/// `per_year`: 1, 4, 12 or 365.
pub fn monthly_rate(annual_percent: f64, per_year: f64) -> f64 {
    (1.0 + annual_percent / 100.0 / per_year).powf(per_year / 12.0) - 1.0
}

pub struct Year {
    pub year: u32,
    pub put_in: f64,
    pub interest: f64,
    pub balance: f64,
    pub real: f64,
}

pub fn project_savings(initial: f64, monthly: f64, rate: f64, years: u32, per_year: f64, inflation: f64) -> Vec<Year> {
    let r = monthly_rate(rate, per_year);
    let (mut balance, mut put_in) = (initial, initial);
    (1..=years)
        .map(|year| {
            for _ in 0..12 {
                balance = balance * (1.0 + r) + monthly;
                put_in += monthly;
            }
            let real = balance / (1.0 + inflation / 100.0).powf(f64::from(year));
            Year { year, put_in, interest: balance - put_in, balance, real }
        })
        .collect()
}

pub fn required_contribution(target: f64, initial: f64, rate: f64, years: f64, per_year: f64) -> f64 {
    let months = years * 12.0;
    let r = monthly_rate(rate, per_year);
    if months <= 0.0 {
        return f64::NAN;
    }
    if r == 0.0 {
        return (target - initial) / months;
    }
    let growth = (1.0 + r).powf(months);
    ((target - initial * growth) * r) / (growth - 1.0)
}

pub const MAX_LOAN_MONTHS: f64 = 1200.0;

/// Which number of a loan is wrong: 0 the amount, 1 the rate, 2 the term, 3 the extra payment.
pub fn loan_fault(principal: f64, rate: f64, months: f64, extra: f64) -> Option<usize> {
    if !principal.is_finite() || principal <= 0.0 || principal > 1e12 {
        Some(0)
    } else if !rate.is_finite() || !(0.0..=100.0).contains(&rate) {
        Some(1)
    } else if months.fract() != 0.0 || !(1.0..=MAX_LOAN_MONTHS).contains(&months) {
        Some(2)
    } else if !extra.is_finite() || extra < 0.0 {
        Some(3)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub struct Payment {
    pub period: u32,
    pub principal: f64,
    pub interest: f64,
    pub balance: f64,
}

pub struct Loan {
    pub monthly: f64,
    pub paid: f64,
    pub interest: f64,
    pub schedule: Vec<Payment>,
}

/// In whole cents, so that the schedule ends at exactly nothing.
pub fn amortize(principal: f64, rate: f64, months: f64, extra: f64) -> Loan {
    let r = rate / 100.0 / 12.0;
    let level = if r == 0.0 { principal / months } else { (principal * r) / (1.0 - (1.0 + r).powf(-months)) };
    let payment_cents = round(level * 100.0);
    let extra_cents = round(extra * 100.0);
    let mut balance = round(principal * 100.0);
    let mut schedule = Vec::new();
    let (mut paid, mut total_interest) = (0.0, 0.0);
    let mut period = 1;
    while balance > 0.0 && f64::from(period) <= months {
        let interest = round(balance * r);
        let mut payment = payment_cents + extra_cents;
        if payment > balance + interest || f64::from(period) == months {
            payment = balance + interest;
        }
        let taken = payment - interest;
        balance -= taken;
        paid += payment;
        total_interest += interest;
        schedule.push(Payment {
            period,
            principal: taken / 100.0,
            interest: interest / 100.0,
            balance: balance / 100.0,
        });
        period += 1;
    }
    Loan { monthly: payment_cents / 100.0, paid: paid / 100.0, interest: total_interest / 100.0, schedule }
}

/// The schedule by year: `period` is the year.
pub fn yearly(schedule: &[Payment]) -> Vec<Payment> {
    let mut out: Vec<Payment> = Vec::new();
    for row in schedule {
        let year = row.period.div_ceil(12);
        if out.last().is_none_or(|last| last.period != year) {
            out.push(Payment { period: year, principal: 0.0, interest: 0.0, balance: row.balance });
        }
        if let Some(entry) = out.last_mut() {
            entry.principal = round((entry.principal + row.principal) * 100.0) / 100.0;
            entry.interest = round((entry.interest + row.interest) * 100.0) / 100.0;
            entry.balance = row.balance;
        }
    }
    out
}

/// Splits whole cents by weight; the cents left over go to the largest remainders.
pub fn split_cents(total: f64, weights: &[f64]) -> Vec<f64> {
    let sum: f64 = weights.iter().sum();
    if sum <= 0.0 {
        return vec![0.0; weights.len()];
    }
    let exact: Vec<f64> = weights.iter().map(|w| (total * w) / sum).collect();
    let mut floors: Vec<f64> = exact.iter().map(|x| x.floor()).collect();
    let mut left = total - floors.iter().sum::<f64>();
    let mut order: Vec<usize> = (0..exact.len()).collect();
    // Stable, so that equal remainders keep their order.
    order.sort_by(|&a, &b| (exact[b] - floors[b]).total_cmp(&(exact[a] - floors[a])));
    for i in order {
        if left <= 0.0 {
            break;
        }
        floors[i] += 1.0;
        left -= 1.0;
    }
    floors
}

pub struct Bill {
    pub tax: f64,
    pub tip: f64,
    pub total: f64,
    pub shares: Vec<f64>,
    pub surplus: f64,
}

/// `round_up` is in cents, 0 for exact.
pub fn split_bill(subtotal: f64, tax: f64, tip: f64, tip_on_tax: bool, weights: &[f64], round_up: f64) -> Bill {
    let subtotal = round(subtotal * 100.0);
    let tax = round((subtotal * tax) / 100.0);
    let tip = round(((if tip_on_tax { subtotal + tax } else { subtotal }) * tip) / 100.0);
    let total = subtotal + tax + tip;
    let weights: Vec<f64> = weights.iter().map(|w| w.max(0.0)).collect();
    let mut shares = split_cents(total, &weights);
    if round_up > 0.0 {
        shares.iter_mut().for_each(|c| *c = (*c / round_up).ceil() * round_up);
    }
    let paid: f64 = shares.iter().sum();
    Bill {
        tax: tax / 100.0,
        tip: tip / 100.0,
        total: total / 100.0,
        shares: shares.iter().map(|c| c / 100.0).collect(),
        surplus: (paid - total).max(0.0) / 100.0,
    }
}

const LITRES_PER_GALLON: f64 = 3.785411784;
const KM_PER_MILE: f64 = 1.609344;

pub struct Trip {
    pub litres: f64,
    pub gallons: f64,
    pub cost: f64,
    pub per_person: f64,
    pub per_km: f64,
    pub per_mile: f64,
}

/// `unit` is `mpg`, `kml` or `l100`.
pub fn trip(distance: f64, miles: bool, economy: f64, unit: &str, price: f64, round_trip: bool, people: f64) -> Trip {
    let km = (if miles { distance * KM_PER_MILE } else { distance }) * if round_trip { 2.0 } else { 1.0 };
    let per_100 = match unit {
        _ if economy.is_nan() || economy <= 0.0 => f64::NAN,
        "mpg" => (100.0 * LITRES_PER_GALLON) / (economy * KM_PER_MILE),
        "kml" => 100.0 / economy,
        _ => economy,
    };
    let litres = (km * per_100) / 100.0;
    let cost = litres * if unit == "mpg" { price / LITRES_PER_GALLON } else { price };
    Trip {
        litres,
        gallons: litres / LITRES_PER_GALLON,
        cost,
        per_person: cost / round(people).max(1.0),
        per_km: if km == 0.0 { 0.0 } else { cost / km },
        per_mile: if km == 0.0 { 0.0 } else { cost / (km / KM_PER_MILE) },
    }
}
