//! Decimal strings <-> integer units (`engine/decimal.ts`).

/// Prices and cash are whole cents.
pub const PRICE_DECIMALS: u32 = 2;
/// `Number.MAX_SAFE_INTEGER`.
const SAFE: i64 = 9_007_199_254_740_991;

/// Sign, whole part and fraction of `^(-)?(\d+)(?:\.(\d+))?$`, of the text trimmed.
fn split(s: &str) -> Option<(bool, &str, &str)> {
    let s = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let (negative, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, fraction) = match s.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return None,
        None => (s, ""),
    };
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    (!whole.is_empty() && digits(whole) && digits(fraction)).then_some((negative, whole, fraction))
}

/// `whole` and the first `decimals` of `fraction` as one number. None past what a number holds exactly.
fn units(whole: &str, fraction: &str, decimals: u32) -> Option<i64> {
    let mut n: i64 = 0;
    let padded = fraction.bytes().chain(std::iter::repeat(b'0')).take(decimals as usize);
    for b in whole.bytes().chain(padded) {
        n = n.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
        if n > SAFE {
            return None;
        }
    }
    Some(n)
}

/// None when malformed or too precise.
pub fn to_units(s: &str, decimals: u32) -> Option<i64> {
    let (negative, whole, fraction) = split(s)?;
    if fraction.len() > decimals as usize && fraction[decimals as usize..].bytes().any(|b| b != b'0') {
        return None;
    }
    let n = units(whole, fraction, decimals)?;
    Some(if negative { -n } else { n })
}

/// Integer units back to a decimal string with exactly `decimals` places.
pub fn from_units(n: i64, decimals: u32) -> String {
    let d = decimals as usize;
    let mut s = n.unsigned_abs().to_string();
    if s.len() < d + 1 {
        s = ["0".repeat(d + 1 - s.len()), s].concat();
    }
    if d > 0 {
        s.insert(s.len() - d, '.');
    }
    if n < 0 { ["-", &s].concat() } else { s }
}

/// Like [`to_units`], but rounds half away from zero instead of refusing extra places (display only).
pub fn to_units_rounded(s: &str, decimals: u32) -> Option<i64> {
    let (negative, whole, fraction) = split(s)?;
    let kept = units(whole, fraction, decimals)?;
    let up = fraction.as_bytes().get(decimals as usize).is_some_and(|b| *b >= b'5');
    let n = kept + i64::from(up);
    Some(if negative { -n } else { n })
}

/// Thousands separators in a run of digits.
pub fn group(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A decimal string with thousands separators and exactly `decimals` places, without passing through a float.
pub fn format_dec(s: Option<&str>, decimals: u32, signed: bool) -> String {
    let Some(n) = s.and_then(|s| to_units_rounded(s, decimals)) else { return "–".into() };
    let plain = from_units(n.abs(), decimals);
    let (whole, fraction) = match plain.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (plain.as_str(), None),
    };
    let sign = if n < 0 {
        "−"
    } else if signed && n > 0 {
        "+"
    } else {
        ""
    };
    match fraction {
        Some(fraction) => [sign, &group(whole), ".", fraction].concat(),
        None => [sign, &group(whole)].concat(),
    }
}

/// `Number(s)` of a decimal string. NaN for what is none.
#[cfg(target_arch = "wasm32")]
pub fn number(s: &str) -> f64 {
    if s.trim().is_empty() { 0.0 } else { js_sys::parse_float(s.trim()) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn number(s: &str) -> f64 {
    if s.trim().is_empty() { 0.0 } else { s.trim().parse().unwrap_or(f64::NAN) }
}

/// `String(x)`.
#[cfg(target_arch = "wasm32")]
pub fn number_text(x: f64) -> String {
    String::from(js_sys::Number::from(x).to_string_with_radix(10).unwrap_or_default())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn number_text(x: f64) -> String {
    x.to_string()
}

/// `x.toFixed(d)`.
#[cfg(target_arch = "wasm32")]
pub fn fixed(x: f64, d: usize) -> String {
    String::from(js_sys::Number::from(x).to_fixed(d as u8).unwrap_or_default())
}

/// Script rounds a half up where Rust rounds it to even, so the digits are taken whole and rounded here.
#[cfg(not(target_arch = "wasm32"))]
pub fn fixed(x: f64, d: usize) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "NaN".into()
        } else if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    // 80 places hold the whole of any number that is not vanishingly small.
    let exact = format!("{:.80}", x.abs());
    let dot = exact.find('.').unwrap_or(exact.len());
    let mut digits: Vec<u8> = exact.bytes().filter(u8::is_ascii_digit).take(dot + d).collect();
    let up = exact.as_bytes().get(dot + 1 + d).is_some_and(|b| *b >= b'5');
    if up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let mut out = String::from_utf8(digits).unwrap_or_default();
    if d > 0 {
        out.insert(out.len() - d, '.');
    }
    if x < 0.0 { ["-", &out].concat() } else { out }
}

/// Compact volume: 1.2M, 34.5K. Display only.
pub fn format_compact(s: Option<&str>) -> String {
    let n = s.map(number).filter(|n| n.is_finite());
    let Some(n) = n else { return "–".into() };
    let abs = n.abs();
    if abs >= 1e9 {
        [&fixed(n / 1e9, 1), "B"].concat()
    } else if abs >= 1e6 {
        [&fixed(n / 1e6, 1), "M"].concat()
    } else if abs >= 1e3 {
        [&fixed(n / 1e3, 1), "K"].concat()
    } else {
        number_text((n + 0.5).floor() + 0.0)
    }
}

/// A limit price in units, when it is positive, has at most cent precision and sits on the tick.
pub fn check_price(price: &str, tick_size: &str) -> Option<i64> {
    let units = to_units(price, PRICE_DECIMALS)?;
    let tick = to_units(tick_size, PRICE_DECIMALS)?;
    (tick > 0 && units > 0 && units % tick == 0).then_some(units)
}

/// A quantity in units, when it is positive and has no more places than the instrument's.
pub fn check_qty(qty: &str, decimals: u32) -> Option<i64> {
    to_units(qty, decimals).filter(|units| *units > 0)
}
