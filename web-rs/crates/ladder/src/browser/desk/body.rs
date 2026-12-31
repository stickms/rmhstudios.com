//! Request bodies from what was typed. The server holds each to its schema; this is what the React forms did before
//! sending. Tested natively (`pages/desk.rs`).

use serde_json::{Value, json};

/// `MAX_MINOR_UNITS`.
const MAX_MINOR: i64 = 1_000_000_000_000;
/// `Number.MAX_SAFE_INTEGER`.
const SAFE: i64 = 9_007_199_254_740_991;

/// `decimalToMinor`: "85,000.5" in a currency of `digits` places.
pub fn to_minor(text: &str, digits: u32) -> Option<i64> {
    let cleaned: String = text.trim().chars().filter(|c| !c.is_whitespace() && !matches!(c, ',' | '_')).collect();
    let (whole, fraction) = cleaned.split_once('.').map_or((cleaned.as_str(), None), |(w, f)| (w, Some(f)));
    let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !number(whole) || fraction.is_some_and(|f| !number(f)) {
        return None;
    }
    let fraction = fraction.unwrap_or_default();
    if fraction.len() > digits as usize {
        return None;
    }
    let part = format!("{fraction:0<width$}", width = digits as usize).parse::<i64>().unwrap_or(0);
    whole.parse::<i64>().ok()?.checked_mul(10_i64.pow(digits))?.checked_add(part).filter(|n| *n <= SAFE)
}

/// `minorToDecimal`: minor units as a plain figure in the currency's own.
pub fn to_decimal(minor: i64, digits: u32) -> String {
    if digits == 0 {
        return minor.to_string();
    }
    let scale = 10_i64.pow(digits);
    format!("{}.{:0width$}", minor / scale, minor % scale, width = digits as usize)
}

/// The offer form's body, or the field that is wrong. `field` reads a field of the form, `digits` is the currency's.
pub fn offer(field: impl Fn(&str) -> String, digits: u32) -> Result<Value, &'static str> {
    // None: empty. Err: not an amount.
    let money = |name: &'static str| {
        let text = field(name);
        if text.trim().is_empty() {
            return Ok(None);
        }
        to_minor(&text, digits).filter(|n| *n <= MAX_MINOR).map(Some).ok_or(name)
    };
    let whole = |name: &'static str, least: i64, most: i64| {
        let text = field(name);
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let digits = text.len() <= 4 && text.bytes().all(|b| b.is_ascii_digit());
        text.parse::<i64>().ok().filter(|n| digits && *n >= least && *n <= most).map(Some).ok_or(name)
    };
    let base = money("basePay")?.ok_or("basePay")?;
    let hours = whole("hoursPerWeek", 1, 168)?;
    let kind = field("bonusKind");
    let amount = if kind == "amount" { Some(money("bonusValue")?.ok_or("bonusValue")?) } else { None };
    let percent = if kind == "percent" { Some(whole("bonusValue", 0, 1000)?.ok_or("bonusValue")?) } else { None };
    let sign_on = money("signOn")?;
    let grant = money("equityGrant")?;
    let years = whole("equityYears", 1, 20)?;
    let pto = whole("ptoDays", 0, 365)?;
    let period = field("payPeriod");
    let hours = hours.filter(|_| period == "hour");
    if period == "hour" && hours.is_none() {
        return Err("hoursPerWeek");
    }
    if grant.is_none() != years.is_none() {
        return Err("equityGrant");
    }
    let text = |name: &str| Some(field(name).trim().to_owned()).filter(|t| !t.is_empty());
    let digit_string = |n: Option<i64>| n.map(|n| n.to_string());
    Ok(json!({
        "currency": field("currency"),
        "basePay": base.to_string(),
        "payPeriod": period,
        "hoursPerWeek": hours,
        "bonusAmount": digit_string(amount),
        "bonusPercent": percent,
        "equityGrant": digit_string(grant),
        "equityYears": years,
        "signOn": digit_string(sign_on),
        "equityNote": text("equityNote"),
        "location": text("location"),
        "remote": text("remote"),
        "ptoDays": pto,
        "startDate": text("startDate"),
        "deadline": text("deadline"),
        "notes": text("notes"),
    }))
}

/// `candidateOf` of the own-job form: blank fields are `null`, pay a number. A figure that is none goes as typed, so
/// that the server's schema refuses it by its field.
pub fn own_job(field: impl Fn(&str) -> String) -> Value {
    let or_null = |name: &str| Some(field(name).trim().to_owned()).filter(|t| !t.is_empty());
    let pay = |name: &str| match or_null(name) {
        None => Value::Null,
        Some(text) => text.parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| json!(text), |n| json!(n)),
    };
    let deadline = Some(field("deadline")).filter(|d| !d.is_empty());
    json!({
        "title": field("title"),
        "company": field("company"),
        "link": or_null("link"),
        "location": or_null("location"),
        "remoteStatus": field("remoteStatus"),
        "employmentType": field("employmentType"),
        "deadline": deadline,
        "payMin": pay("payMin"),
        "payMax": pay("payMax"),
        "payPeriod": field("payPeriod"),
        "payCurrency": field("payCurrency"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases of `decimalToMinor` and `minorToDecimal`.
    #[test]
    fn amounts() {
        assert_eq!(to_minor("85,000.5", 2), Some(8_500_050));
        assert_eq!(to_minor(" 85000 ", 0), Some(85_000));
        assert_eq!(to_minor("1.234", 2), None);
        assert_eq!(to_minor("-1", 2), None);
        assert_eq!(to_minor("1.", 2), None);
        assert_eq!(to_decimal(8_500_050, 2), "85000.50");
        assert_eq!(to_decimal(500, 0), "500");
    }

    fn typed<'a>(of: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> String + 'a {
        move |name| of.iter().find(|(n, _)| *n == name).map_or_else(String::new, |(_, v)| (*v).to_owned())
    }

    #[test]
    fn an_offer() {
        let body = offer(
            typed(&[
                ("currency", "USD"),
                ("basePay", "50"),
                ("payPeriod", "hour"),
                ("hoursPerWeek", "40"),
                ("bonusKind", "none"),
            ]),
            2,
        )
        .unwrap();
        assert_eq!(body["basePay"], "5000");
        assert_eq!(body["hoursPerWeek"], 40);
        assert_eq!(body["bonusAmount"], Value::Null);
        assert_eq!(offer(typed(&[("basePay", "")]), 2), Err("basePay"));
        assert_eq!(offer(typed(&[("basePay", "1"), ("payPeriod", "hour")]), 2), Err("hoursPerWeek"));
        assert_eq!(offer(typed(&[("basePay", "1"), ("equityYears", "4")]), 2), Err("equityGrant"));
    }

    #[test]
    fn an_own_job() {
        let body = own_job(typed(&[("title", "Intern"), ("link", "  "), ("payMin", "25"), ("payMax", "lots")]));
        assert_eq!(body["link"], Value::Null);
        assert_eq!(body["payMin"].as_f64(), Some(25.0));
        assert_eq!(body["payMax"], "lots");
        assert_eq!(body["deadline"], Value::Null);
    }
}
