//! How the temple writes numbers down (`numbers.ts`).

/// `String(n)`.
pub fn js_num(n: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        String::from(js_sys::Number::from(n).to_string_with_radix(10).unwrap_or_default())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        script::to_string(n)
    }
}

/// `n.toFixed(decimals)`.
pub fn to_fixed(n: f64, decimals: u8) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Number::from(n).to_fixed(decimals).map(String::from).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        script::to_fixed(n, usize::from(decimals))
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod script {
    pub fn to_string(n: f64) -> String {
        if n.is_nan() {
            return "NaN".into();
        }
        if n.is_infinite() {
            return if n > 0.0 { "Infinity".into() } else { "-Infinity".into() };
        }
        if n == 0.0 {
            return "0".into();
        }
        let exact = format!("{:e}", n.abs());
        let (mantissa, exponent) = exact.split_once('e').unwrap_or((&exact, "0"));
        let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
        let point = exponent.parse::<i32>().unwrap_or(0) + 1;
        if digits.len() >= 16 {
            even_of_a_tie(n.abs(), point, &mut digits);
        }
        let k = digits.len() as i32;
        let sign = if n < 0.0 { "-" } else { "" };
        let body = if k <= point && point <= 21 {
            format!("{digits}{}", "0".repeat((point - k) as usize))
        } else if 0 < point && point <= 21 {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        } else if -6 < point && point <= 0 {
            format!("0.{}{digits}", "0".repeat((-point) as usize))
        } else {
            let e = point - 1;
            let dot = if k > 1 { "." } else { "" };
            format!("{}{dot}{}e{}{}", &digits[..1], &digits[1..], if e < 0 { "-" } else { "+" }, e.abs())
        };
        format!("{sign}{body}")
    }

    /// Of two shortest writings as near as each other, script takes the even one and Rust the greater.
    fn even_of_a_tie(n: f64, point: i32, digits: &mut String) {
        let exact = format!("{n:.800e}");
        let all: String = exact.split('e').next().unwrap_or("").chars().filter(|c| *c != '.').collect();
        let (below, rest) = all.split_at(digits.len());
        let halfway = rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0');
        let odd = digits.bytes().last().is_some_and(|d| d % 2 == 1);
        if !halfway || !odd {
            return;
        }
        let Ok(below) = below.parse::<u64>() else { return };
        let other = if digits.parse() == Ok(below) { below + 1 } else { below };
        let other = other.to_string();
        let scale = point - digits.len() as i32;
        if other.len() == digits.len() && format!("{other}e{scale}").parse() == Ok(n) {
            *digits = other;
        }
    }

    /// A half goes up, where Rust's own goes to the even digit.
    pub fn to_fixed(n: f64, decimals: usize) -> String {
        if !n.is_finite() || n.abs() >= 1e21 {
            return to_string(n);
        }
        // Every digit a number has is within 1100 places.
        let exact = format!("{:.1100}", n.abs());
        let point = exact.find('.').unwrap_or(exact.len());
        let cut = point + if decimals > 0 { decimals + 1 } else { 0 };
        let mut out = exact.as_bytes()[..cut].to_vec();
        let next = exact.as_bytes()[cut..].iter().find(|b| **b != b'.').copied().unwrap_or(b'0');
        if next >= b'5' {
            let mut at = out.len();
            loop {
                if at == 0 {
                    out.insert(0, b'1');
                    break;
                }
                at -= 1;
                match out[at] {
                    b'.' => {}
                    b'9' => out[at] = b'0',
                    _ => {
                        out[at] += 1;
                        break;
                    }
                }
            }
        }
        let text = String::from_utf8(out).unwrap_or_default();
        if n < 0.0 { format!("-{text}") } else { text }
    }
}

const ONES: [&str; 10] = ["", "Un", "Do", "Tre", "Qua", "Qui", "Sex", "Sep", "Oct", "Non"];
const TENS: [&str; 10] = ["", "Dec", "Vig", "Tri", "Qua", "Qui", "Sex", "Sep", "Oct", "Non"];
const SMALL: [&str; 11] = ["K", "M", "B", "T", "Qa", "Qi", "Sx", "Sp", "Oc", "No", "Dc"];

fn suffix(n: usize) -> String {
    if let Some(small) = SMALL.get(n) {
        return (*small).to_owned();
    }
    let index = n - 1;
    let (ones, tens) = (index % 10, index / 10);
    let named = if tens >= TENS.len() { String::new() } else { [ONES[ones], TENS[tens]].concat() };
    if named.is_empty() { format!("e{}", (n + 1) * 3) } else { named }
}

pub fn format_number(n: f64) -> String {
    if !n.is_finite() {
        return "∞".into();
    }
    if n < 0.0 {
        return format!("−{}", format_number(-n));
    }
    if n < 1.0 {
        return if n == 0.0 { "0".into() } else { to_fixed(n, 3) };
    }
    if n < 1000.0 {
        return if n.fract() == 0.0 { js_num(n) } else { to_fixed(n, if n < 10.0 { 2 } else { 1 }) };
    }
    let power = (super::math::log10(n) / 3.0).floor();
    let scaled = n / super::math::pow(1000.0, power);
    let decimals = if scaled >= 100.0 {
        1
    } else if scaled >= 10.0 {
        2
    } else {
        3
    };
    format!("{} {}", to_fixed(scaled, decimals), suffix((power - 1.0).max(0.0) as usize))
}

pub fn format_scientific(n: f64) -> String {
    if !n.is_finite() {
        return "∞".into();
    }
    if n < 0.0 {
        return format!("−{}", format_scientific(-n));
    }
    if n < 1000.0 {
        return format_number(n);
    }
    let exponent = super::math::log10(n).floor();
    format!("{}e{}", to_fixed(n / super::math::pow(10.0, exponent), 3), js_num(exponent))
}

/// `format` is the save's `numberFormat`.
pub fn fmt(n: f64, format: &str) -> String {
    if format == "scientific" { format_scientific(n) } else { format_number(n) }
}

pub fn fmt_rate(n: f64, format: &str) -> String {
    format!("{}/s", fmt(n, format))
}

/// A number of things owned: with commas below a million.
pub fn fmt_count(n: f64) -> String {
    if n >= 1e6 || !n.is_finite() {
        return format_number(n);
    }
    let fixed = to_fixed(n.abs(), 3);
    let (whole, part) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let mut out = String::from(if n < 0.0 { "-" } else { "" });
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    let part = part.trim_end_matches('0');
    if !part.is_empty() {
        out.push('.');
        out.push_str(part);
    }
    out
}

pub fn format_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "—".into();
    }
    let round = |x: f64| js_num((x + 0.5).floor());
    let whole = |x: f64| js_num(x.floor());
    if seconds < 60.0 {
        return format!("{}s", round(seconds));
    }
    let two = |a: String, unit: &str, b: String, small: &str| {
        if b == "0" { format!("{a}{unit}") } else { format!("{a}{unit} {b}{small}") }
    };
    if seconds < 3600.0 {
        two(whole(seconds / 60.0), "m", round(seconds % 60.0), "s")
    } else if seconds < 86_400.0 {
        two(whole(seconds / 3600.0), "h", whole((seconds % 3600.0) / 60.0), "m")
    } else {
        two(whole(seconds / 86_400.0), "d", whole((seconds % 86_400.0) / 3600.0), "h")
    }
}

/// How long until `cost` is held, or nothing when it already is.
pub fn format_time_to(cost: f64, held: f64, rate: f64) -> String {
    if held >= cost {
        String::new()
    } else if rate <= 0.0 {
        "—".into()
    } else {
        format_duration((cost - held) / rate)
    }
}

pub fn share_percent(part: f64, total: f64) -> Option<String> {
    if !part.is_finite() || !total.is_finite() || total <= 0.0 {
        return None;
    }
    let share = (part / total) * 100.0;
    Some(if share > 0.0 && share < 0.05 { "<0.1".into() } else { to_fixed(share, 1) })
}
