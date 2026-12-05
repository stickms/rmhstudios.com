//! Integer units <-> the API's decimal strings (spec "Internal HTTP API": prices and cash as "123.45",
//! quantities with the instrument's `qtyDecimals`).

/// `v / 10^d` as a decimal string with exactly `d` decimals ("-12.30", "5").
pub fn dec(v: i128, d: u32) -> String {
    if d == 0 {
        return v.to_string();
    }
    let scale = 10i128.pow(d);
    let sign = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    let s = scale as u128;
    format!("{sign}{}.{:0width$}", a / s, a % s, width = d as usize)
}

/// Cents as "123.45".
pub fn cents(c: i64) -> String {
    dec(c as i128, 2)
}

/// A non-negative decimal string in units of `10^-d`. `None` when malformed, negative, finer than `d`
/// decimals, or past `i64`.
pub fn parse_units(s: &str, d: u32) -> Option<i64> {
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i, f),
        None => (s, ""),
    };
    if int.is_empty() || int.len() > 18 || !int.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) || (s.contains('.') && frac.is_empty()) {
        return None;
    }
    // Trailing zeros past `d` are harmless ("1.500" for 2 decimals).
    let frac = frac.trim_end_matches('0');
    if frac.len() > d as usize {
        return None;
    }
    let mut v: i128 = int.parse::<i128>().ok()? * 10i128.pow(d);
    if !frac.is_empty() {
        v += frac.parse::<i128>().ok()? * 10i128.pow(d - frac.len() as u32);
    }
    i64::try_from(v).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(cents(12345), "123.45");
        assert_eq!(cents(-5), "-0.05");
        assert_eq!(cents(0), "0.00");
        assert_eq!(dec(12500, 4), "1.2500");
        assert_eq!(dec(50, 0), "50");
    }

    #[test]
    fn parses() {
        assert_eq!(parse_units("1.25", 4), Some(12500));
        assert_eq!(parse_units("182.44", 2), Some(18244));
        assert_eq!(parse_units("182.440", 2), Some(18244));
        assert_eq!(parse_units("7", 0), Some(7));
        assert_eq!(parse_units("1.5", 0), None);
        assert_eq!(parse_units("1.001", 2), None);
        assert_eq!(parse_units("-1", 2), None);
        assert_eq!(parse_units("1.", 2), None);
        assert_eq!(parse_units(".5", 2), None);
        assert_eq!(parse_units("1e3", 2), None);
        assert_eq!(parse_units("99999999999999999999", 0), None);
    }
}
