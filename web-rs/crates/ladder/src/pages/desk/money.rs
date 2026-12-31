//! Money and figures as drawn by the server, in English. The browser writes each again with `Intl` in the reader's
//! language (`browser/desk/words.rs`): the `data-*` beside each holds what it writes from.

use leptos::prelude::*;

/// Fraction digits of a currency, for the common ones; the browser asks `Intl`.
fn digits(currency: &str) -> u32 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "VND" | "VUV"
        | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

fn grouped(whole: u64) -> String {
    site_ui::calc::store::coins("en", whole as i64)
}

/// `formatMinor` in English: "$85,000.00".
pub fn english(minor: i64, currency: &str) -> String {
    let places = digits(currency);
    let scale = 10_u64.pow(places);
    let amount = minor.unsigned_abs();
    let mut figure = grouped(amount / scale);
    if places > 0 {
        figure += &format!(".{:0width$}", amount % scale, width = places as usize);
    }
    let mark = match currency {
        "USD" => "$",
        "CAD" => "CA$",
        "AUD" => "A$",
        "NZD" => "NZ$",
        "HKD" => "HK$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        "CNY" => "CN¥",
        "INR" => "₹",
        _ => "",
    };
    let sign = if minor < 0 { "-" } else { "" };
    if mark.is_empty() { format!("{sign}{currency}\u{a0}{figure}") } else { format!("{sign}{mark}{figure}") }
}

/// An amount in minor units, as html.
pub fn minor(amount: i64, currency: &str) -> String {
    let currency = site_ui::calc::html::esc(currency);
    format!(r#"<span data-money="{amount}" data-currency="{currency}">{}</span>"#, english(amount, &currency))
}

/// An amount in whole units of the currency (a posting's advertised pay).
pub fn major(amount: i64, currency: &str) -> String {
    let scaled = amount.saturating_mul(10_i64.pow(digits(currency)));
    let currency = site_ui::calc::html::esc(currency);
    format!(
        r#"<span data-money="{amount}" data-units="major" data-currency="{currency}">{}</span>"#,
        english(scaled, &currency)
    )
}

/// A whole number, as html.
pub fn whole(n: i64) -> String {
    format!(r#"<span data-number="{n}">{}</span>"#, site_ui::calc::store::coins("en", n))
}

/// A share of one (`0.45`) as a percent with no fraction.
pub fn percent(share: f64) -> String {
    format!(r#"<span data-percent="{share}">{}%</span>"#, (share * 100.0).round() as i64)
}

/// At most one fraction digit.
pub fn decimal(n: f64) -> String {
    let tenths = (n * 10.0).round() / 10.0;
    format!(r#"<span data-decimal="{n}">{tenths}</span>"#)
}

pub fn html(text: String) -> AnyView {
    view! { <span inner_html=text></span> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `formatMinor(value, currency, 'en')` writes them.
    #[test]
    fn money_as_intl_writes_it() {
        assert_eq!(english(8_500_000, "USD"), "$85,000.00");
        assert_eq!(english(5_000_000, "JPY"), "¥5,000,000");
        assert_eq!(english(123_456, "EUR"), "€1,234.56");
        assert_eq!(english(8_500_000, "CHF"), "CHF\u{a0}85,000.00");
    }
}
