//! `referee/score.ts`: scores travel as `%.17g` strings and are compared and summed as doubles. NaN is +inf.

use crate::mp::schema::js_space;
use crate::mp::types::ScoreStr;

/// `Number(t)` for a trimmed, non-empty `t`; None where script says NaN.
fn script_number(t: &str) -> Option<f64> {
    let radix = match t.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => 10,
    };
    if radix != 10 {
        let digits = t.get(2..).filter(|d| !d.is_empty())?;
        return digits.chars().try_fold(0.0, |n, c| Some(n * f64::from(radix) + f64::from(c.to_digit(radix)?)));
    }
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    if unsigned == "Infinity" {
        return Some(if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e)),
        None => (unsigned, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if !digits(whole) || !digits(part) || (whole.is_empty() && part.is_empty()) {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !digits(e) {
            return None;
        }
    }
    #[cfg(target_arch = "wasm32")]
    return Some(js_sys::Number::parse_float(t));
    #[cfg(not(target_arch = "wasm32"))]
    t.parse().ok()
}

pub fn parse_score(s: &str) -> f64 {
    let t = s.trim_matches(js_space);
    match t {
        "inf" | "+inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        "" => 0.0,
        _ => script_number(t).filter(|n| !n.is_nan()).unwrap_or(f64::INFINITY),
    }
}

/// `n.toFixed(decimals)`, for a finite `n` below 1e21.
pub(crate) fn to_fixed(n: f64, decimals: u8) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Number::from(n).to_fixed(decimals).map(String::from).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Every digit of the double, then halves up, as script rounds (Rust rounds them to even).
        let all = format!("{:.1100}", n.abs());
        let point = all.find('.').unwrap_or(all.len());
        let mut digits: Vec<u8> = all.bytes().filter(u8::is_ascii_digit).collect();
        let keep = point + usize::from(decimals);
        let up = digits.get(keep).is_some_and(|d| *d >= b'5');
        digits.truncate(keep);
        let point = point + usize::from(up && increment(&mut digits));
        let mut out = String::from(if n < 0.0 { "-" } else { "" });
        for (i, d) in digits.iter().enumerate() {
            if i == point {
                out.push('.');
            }
            out.push(char::from(*d));
        }
        out
    }
}

/// `String(n)` for a finite whole or large number.
pub(crate) fn script_string(n: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Number::from(n).to_string_with_radix(10).map(String::from).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    if n.abs() < 1e21 {
        // The shortest digits, padded with zeros.
        format!("{n}")
    } else {
        format!("{n:e}").replace('e', "e+")
    }
}

/// Adds one to a decimal number; true when it grew a digit.
#[cfg(not(target_arch = "wasm32"))]
fn increment(digits: &mut Vec<u8>) -> bool {
    for d in digits.iter_mut().rev() {
        if *d < b'9' {
            *d += 1;
            return false;
        }
        *d = b'0';
    }
    digits.insert(0, b'1');
    true
}

/// `n.toExponential(16)` as its mantissa and exponent, for a finite `n` that is not 0.
fn exponential(n: f64) -> (String, i32) {
    #[cfg(target_arch = "wasm32")]
    {
        let text = js_sys::Number::from(n).to_exponential(16).map(String::from).unwrap_or_default();
        let (mantissa, e) = text.split_once('e').unwrap_or((&text, "0"));
        (mantissa.to_owned(), e.parse().unwrap_or(0))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let all = format!("{:.1100e}", n.abs());
        let (mantissa, e) = all.split_once('e').unwrap_or((&all, "0"));
        let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
        let up = digits.get(17).is_some_and(|d| *d >= b'5');
        digits.truncate(17);
        let mut e: i32 = e.parse().unwrap_or(0);
        if up && increment(&mut digits) {
            digits.pop();
            e += 1;
        }
        let mut out = String::from(if n < 0.0 { "-" } else { "" });
        for (i, d) in digits.iter().enumerate() {
            if i == 1 {
                out.push('.');
            }
            out.push(char::from(*d));
        }
        (out, e)
    }
}

fn strip_zeros(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}

/// As C and Lua write `%.17g`.
pub fn format_score(n: f64) -> ScoreStr {
    if n.is_nan() || n == f64::INFINITY {
        return "inf".into();
    }
    if n == f64::NEG_INFINITY {
        return "-inf".into();
    }
    if n == 0.0 {
        return if n.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let (mantissa, exp) = exponential(n);
    if !(-4..17).contains(&exp) {
        let size = exp.unsigned_abs().to_string();
        let pad = if size.len() < 2 { "0" } else { "" };
        return [strip_zeros(&mantissa), "e", if exp < 0 { "-" } else { "+" }, pad, &size].concat();
    }
    strip_zeros(&to_fixed(n, (16 - exp).max(0) as u8)).to_owned()
}

/// -1, 0 or 1.
pub fn compare_scores(a: &str, b: &str) -> i8 {
    let (x, y) = (parse_score(a), parse_score(b));
    if x == y {
        0
    } else if x < y {
        -1
    } else {
        1
    }
}

/// The larger, the first on a tie.
pub fn max_score<'a>(a: &'a str, b: &'a str) -> &'a str {
    if compare_scores(b, a) > 0 { b } else { a }
}

pub fn sum_scores<S: AsRef<str>>(scores: &[S]) -> ScoreStr {
    // From +0, as script's total: the sum of nothing is not -0.
    format_score(scores.iter().fold(0.0, |total, s| total + parse_score(s.as_ref())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_up_as_in_script() {
        assert_eq!(format_score(1.0 + 2f64.powi(-17)), "1.0000076293945313");
        assert_eq!(to_fixed(0.25, 1), "0.3");
        assert_eq!(to_fixed(9.95, 1), "9.9");
        assert_eq!(format_score(1e308), "1e+308");
        assert_eq!(format_score(0.00001), "1.0000000000000001e-05");
        assert_eq!(format_score(100.0), "100");
        assert_eq!(format_score(sum_scores::<&str>(&[]).parse().unwrap()), "0");
        assert_eq!(parse_score("nan"), f64::INFINITY);
        assert_eq!(parse_score(" -inf "), f64::NEG_INFINITY);
        assert_eq!(parse_score("0x10"), 16.0);
    }
}
