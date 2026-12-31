//! The ways map entities read and write numbers (`sim/entities/base.ts`): atoi, atof and C's `%g`.

use source_formats::keyvalues::{js_parse_float, js_parse_int};

/// The leading integer, 0 when there is none.
pub fn atoi(v: &str) -> f64 {
    let n = js_parse_int(v);
    if n.is_finite() { n } else { 0.0 }
}

pub fn atof(v: &str) -> f64 {
    let n = js_parse_float(v);
    if n.is_finite() { n } else { 0.0 }
}

/// variant_t::ToString for a float: C's `%g`, halves rounding up as `toExponential` does.
pub fn format_float(v: f64) -> String {
    if !v.is_finite() || v == 0.0 {
        return "0".into();
    }
    // Every digit of the double, which has fewer than 800.
    let exact = format!("{:.800e}", v.abs());
    let (mantissa, exponent) = exact.split_once('e').expect("scientific");
    let mut x: i32 = exponent.parse().expect("an exponent");
    let all: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    let mut digits = all[..6].to_vec();
    if all[6] >= 5 {
        let mut i = 6;
        loop {
            if i == 0 {
                digits.insert(0, 1);
                digits.pop();
                x += 1;
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let text: String = digits.iter().map(|&d| char::from(b'0' + d)).collect();
    let trim = |s: String| {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    };
    let sign = if v < 0.0 { "-" } else { "" };
    if !(-4..6).contains(&x) {
        let m = trim(format!("{}.{}", &text[..1], &text[1..]));
        let es = if x < 0 { '-' } else { '+' };
        return format!("{sign}{m}e{es}{:02}", x.abs());
    }
    let fixed = if x >= 0 {
        let at = x as usize + 1;
        format!("{}.{}", &text[..at], &text[at..])
    } else {
        format!("0.{}{text}", "0".repeat((-x - 1) as usize))
    };
    format!("{sign}{}", trim(fixed))
}
