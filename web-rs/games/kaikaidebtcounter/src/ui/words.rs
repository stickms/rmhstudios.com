//! The words that need a sum, and the small things of text.

use kit::{T, use_t};

use crate::engine::debt::{self, ANNUAL_INTEREST_RATE, format_debt, project_cents};

/// `slice(0, max)`, which counts as `maxlength` does.
pub fn cut(text: &str, max: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect()
}

/// A key in the shape of `crypto.randomUUID()`, for `Idempotency-Key`.
pub fn key(clock: f64, throws: [f64; 3]) -> String {
    let mut hex = format!("{:012x}", clock.max(0.0) as u64 & 0xffff_ffff_ffff);
    for throw in throws {
        hex.push_str(&format!("{:08x}", (throw * 4_294_967_296.0) as u32));
    }
    [&hex[..8], "-", &hex[8..12], "-4", &hex[13..16], "-8", &hex[17..20], "-", &hex[20..32]].concat()
}

pub fn unit(t: T, unit: &str) -> &'static str {
    match unit {
        "minute" => t.s("counter.unit.minute", "minute"),
        "hour" => t.s("counter.unit.hour", "hour"),
        "day" => t.s("counter.unit.day", "day"),
        _ => t.s("counter.unit.second", "second"),
    }
}

/// The line under the counter and the sentence a screen reader has. `seen` is the total the first paint had.
pub fn counter(basis: f64, seen: f64, at_ms: f64) -> (String, String) {
    let t = use_t("c-kaikai-debt");
    let percent = (ANNUAL_INTEREST_RATE * 100.0).round() as u32;
    let (rate, window) = debt::velocity(basis, at_ms);
    let window = unit(t, window);
    let rate = format_debt(rate);
    if seen <= 0.0 {
        return (
            t.with(
                "counter.clean",
                "He owes nothing yet. Interest compounds at {{percent}}% a year on whatever gets logged.",
                &[("percent", &percent)],
            )
            .into_owned(),
            t.s("counter.screenReaderClean", "Kaikai owes nothing yet. Nothing is accruing.").to_owned(),
        );
    }
    (
        t.with("counter.velocityRate", "+{{rate}} every {{unit}} — {{percent}}% a year, compounded continuously", &[("rate", &rate), ("unit", &window), ("percent", &percent)]).into_owned(),
        t.with("counter.screenReaderRate", "Kaikai owes approximately {{amount}}, growing by {{rate}} every {{unit}}. The figure updates continuously.", &[("amount", &format_debt(seen)), ("rate", &rate), ("unit", &window)]).into_owned(),
    )
}

/// The total now, as the odometer splits it: whole cents, and the digits after.
pub fn odometer(basis: f64, at_ms: f64) -> (String, String) {
    let cents = project_cents(basis, at_ms);
    (format_debt(cents.floor()), debt::micro_digits(cents, debt::odometer_decimals(cents)))
}

pub fn category(t: T, category: usize) -> &'static str {
    match category {
        0 => t.s("stats.category.food", "Food"),
        1 => t.s("stats.category.transit", "Transit"),
        2 => t.s("stats.category.rent", "Rent"),
        3 => t.s("stats.category.gear", "Gear"),
        4 => t.s("stats.category.gambling", "Gambling"),
        5 => t.s("stats.category.emotional", "Emotional"),
        6 => t.s("stats.category.temporal", "Temporal"),
        _ => t.s("stats.category.other", "Other"),
    }
}

pub fn weekday(t: T, day: u32) -> &'static str {
    match day {
        0 => t.s("stats.weekday.sun", "Sun"),
        1 => t.s("stats.weekday.mon", "Mon"),
        2 => t.s("stats.weekday.tue", "Tue"),
        3 => t.s("stats.weekday.wed", "Wed"),
        4 => t.s("stats.weekday.thu", "Thu"),
        5 => t.s("stats.weekday.fri", "Fri"),
        _ => t.s("stats.weekday.sat", "Sat"),
    }
}

pub fn band(t: T, band: &str) -> &'static str {
    match band {
        "exceptional" => t.s("credit.band.exceptional", "Exceptional"),
        "good" => t.s("credit.band.good", "Good"),
        "fair" => t.s("credit.band.fair", "Fair"),
        "poor" => t.s("credit.band.poor", "Poor"),
        _ => t.s("credit.band.ruinous", "Ruinous"),
    }
}

/// A day as the reader's language writes it, in UTC (`Jun 1, 2030`).
pub fn day(at_ms: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        for (name, value) in [("month", "short"), ("day", "numeric"), ("year", "numeric"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        }
        js_sys::Date::new(&at_ms.into()).to_locale_date_string(kit::words::language(), &options).into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (year, month, day) = debt::civil((at_ms / debt::DAY_MS).floor() as i64);
        format!("{} {day}, {year}", debt::MONTHS[(month - 1) as usize])
    }
}
