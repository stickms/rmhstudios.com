//! `lib/kaikai-debt/debt.ts`: what a cent becomes, what the log is made of, and how money and time are written.

use kit::js::short;
use serde::Deserialize;

pub const EPOCH_MS: f64 = 1_767_225_600_000.0; // Date.UTC(2026, 0, 1)
pub const ANNUAL_INTEREST_RATE: f64 = 1.25;
pub const SECONDS_PER_YEAR: f64 = 365.2425 * 24.0 * 60.0 * 60.0;
pub const YEAR_MS: f64 = SECONDS_PER_YEAR * 1000.0;
pub const DAY_MS: f64 = 86_400_000.0;
pub const MAX_CLAIM_CHARS: usize = 500;
pub const MAX_QUESTION_CHARS: usize = 300;

/// The eight kinds, in the palette's order.
pub const CATEGORIES: [&str; 8] = ["food", "transit", "rent", "gear", "gambling", "emotional", "temporal", "other"];
pub const GLYPHS: [&str; 8] = ["🍔", "🚌", "🏠", "🔌", "🎲", "💔", "⏳", "🧾"];

pub fn category_index(category: &str) -> usize {
    CATEGORIES.iter().position(|one| *one == category).unwrap_or(7)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub source: String,
    pub item: String,
    pub note: String,
    pub category: String,
    pub amount_cents: f64,
    pub created_at_ms: f64,
    pub added_by: Option<Person>,
    pub creditor: Option<Person>,
}

pub fn accrual_factor(at_ms: f64) -> f64 {
    (ANNUAL_INTEREST_RATE * ((at_ms - EPOCH_MS) / 1000.0).max(0.0) / SECONDS_PER_YEAR).exp()
}

pub fn entry_value_cents(amount: f64, created_ms: f64, at_ms: f64) -> f64 {
    amount / accrual_factor(created_ms) * accrual_factor(at_ms)
}

pub fn project_cents(basis: f64, at_ms: f64) -> f64 {
    basis * accrual_factor(at_ms)
}

/// How fast it climbs, over the window that makes a readable number: cents, and `second` to `day`.
pub fn velocity(basis: f64, at_ms: f64) -> (f64, &'static str) {
    let per_second = project_cents(basis, at_ms) * ANNUAL_INTEREST_RATE / SECONDS_PER_YEAR;
    if !per_second.is_finite() || per_second <= 0.0 {
        return (0.0, "second");
    }
    for (unit, seconds) in [("second", 1.0), ("minute", 60.0), ("hour", 3_600.0), ("day", 86_400.0)] {
        let scaled = per_second * seconds;
        if scaled >= 1.0 || unit == "day" {
            return (scaled, unit);
        }
    }
    (per_second, "second")
}

/// The sub-cent digits the odometer shows.
pub fn odometer_decimals(total: f64) -> u32 {
    let velocity = total * ANNUAL_INTEREST_RATE / SECONDS_PER_YEAR;
    if !velocity.is_finite() || velocity <= 0.0 {
        return 0;
    }
    (4.0 / velocity).log10().ceil().clamp(0.0, 4.0) as u32
}

pub fn micro_digits(cents: f64, digits: u32) -> String {
    if digits == 0 {
        return String::new();
    }
    let part = ((cents - cents.floor()) * f64::from(10_u32.pow(digits))).floor() as u64;
    padded(part, digits as usize)
}

pub fn padded(value: u64, width: usize) -> String {
    let mut out = value.to_string();
    while out.len() < width {
        out.insert(0, '0');
    }
    out
}

/// Digits in threes, as `en-US` writes them.
pub fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `toFixed`, without the 20 KB that `{}` of an `f64` costs.
pub fn fixed(value: f64, places: u32) -> String {
    let scale = 10_u64.pow(places);
    let all = (value.abs() * scale as f64).round() as u64;
    let mut out = String::from(if value < 0.0 && all > 0 { "-" } else { "" });
    out.push_str(&(all / scale).to_string());
    if places > 0 {
        out.push('.');
        out.push_str(&padded(all % scale, places as usize));
    }
    out
}

/// `formatDebt`: cents as `$1,234.56`, the same for every reader.
pub fn format_debt(cents: f64) -> String {
    if !cents.is_finite() {
        return "$0.00".into();
    }
    let all = cents.abs().round() as u64;
    let sign = if cents < 0.0 && all > 0 { "-" } else { "" };
    [sign, "$", &grouped(all / 100), ".", &padded(all % 100, 2)].concat()
}

/// `formatCompactDebt`: `$1.2M` from a thousand dollars up.
pub fn format_compact(cents: f64) -> String {
    let dollars = cents / 100.0;
    if !dollars.is_finite() {
        return "—".into();
    }
    if dollars.abs() < 1000.0 {
        return format_debt(cents);
    }
    let mut unit = 0;
    let mut scaled = dollars.abs() / 1000.0;
    while unit < 3 && (scaled * 10.0).round() / 10.0 >= 1000.0 {
        scaled /= 1000.0;
        unit += 1;
    }
    let tenths = (scaled * 10.0).round() as u64;
    let mut out = ["$", if dollars < 0.0 { "-" } else { "" }, &grouped(tenths / 10)].concat();
    if !tenths.is_multiple_of(10) {
        out.push('.');
        out.push_str(&(tenths % 10).to_string());
    }
    out.push_str(["K", "M", "B", "T"][unit]);
    out
}

pub fn format_share(fraction: f64) -> String {
    if !fraction.is_finite() {
        return "—".into();
    }
    [fixed(fraction * 100.0, 1).as_str(), "%"].concat()
}

/// The year, month (1 to 12) and day of a count of days since 1970 (Howard Hinnant's sum).
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// The count of days since 1970 of a year, month and day.
pub fn days_from(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `Jun 2024`, in UTC.
pub fn format_month(at_ms: f64) -> String {
    let (year, month, _) = civil((at_ms / DAY_MS).floor() as i64);
    [MONTHS[(month - 1) as usize], " ", &year.to_string()].concat()
}

/// `toISOString`.
pub fn iso(at_ms: f64) -> String {
    let ms = at_ms as i64;
    let (year, month, day) = civil(ms.div_euclid(86_400_000));
    let left = ms.rem_euclid(86_400_000) as u64;
    let two = |n: u64| padded(n, 2);
    [
        &padded(year.max(0) as u64, 4),
        "-",
        &two(month as u64),
        "-",
        &two(day as u64),
        "T",
        &two(left / 3_600_000),
        ":",
        &two(left / 60_000 % 60),
        ":",
        &two(left / 1000 % 60),
        ".",
        &padded(left % 1000, 3),
        "Z",
    ]
    .concat()
}

/// A number in a style or a drawing.
pub fn n(value: f64) -> String {
    short(value)
}
