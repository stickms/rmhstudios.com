//! Numbers and text as script writes them, where the calculator shows them: `String(n)`, `toFixed`, `toPrecision`,
//! `toExponential`, `toLocaleString('en-US')`, `Number(text)` and `trim()`.

/// The exact decimal digits of a finite, non-zero magnitude, and the power of ten of the first.
fn exact(x: f64) -> (Vec<u8>, i32) {
    digits(&format!("{:.*e}", 780, x.abs()))
}

/// The fewest digits that read back as the same number. Of two that are as near, script takes the even one.
fn shortest(x: f64) -> (Vec<u8>, i32) {
    let (out, power) = digits(&format!("{:e}", x.abs()));
    let (all, at) = exact(x);
    let count = out.len();
    let tie = at == power && all.get(count) == Some(&5) && all[count + 1..].iter().all(|d| *d == 0);
    if tie && out[count - 1] % 2 == 1 {
        let mut even = all[..count].to_vec();
        if even[count - 1] % 2 == 1 {
            (even, _) = rounded((all, at), count);
        }
        return (even, power);
    }
    (out, power)
}

fn digits(written: &str) -> (Vec<u8>, i32) {
    let (mantissa, power) = written.split_once('e').unwrap_or((written, "0"));
    let digits = mantissa.bytes().filter(u8::is_ascii_digit).map(|d| d - b'0').collect();
    (digits, power.parse().unwrap_or_default())
}

/// Keeps `keep` digits, a half going up. The power grows when all were nines.
fn rounded((mut digits, mut power): (Vec<u8>, i32), keep: usize) -> (Vec<u8>, i32) {
    let up = digits.get(keep).is_some_and(|d| *d >= 5);
    digits.resize(keep, 0);
    if up {
        let mut at = keep;
        loop {
            if at == 0 {
                digits.insert(0, 1);
                digits.pop();
                power += 1;
                break;
            }
            at -= 1;
            if digits[at] == 9 {
                digits[at] = 0;
            } else {
                digits[at] += 1;
                break;
            }
        }
    }
    (digits, power)
}

fn text(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}

/// `d.ddd` of `digits`, then `e+n`.
fn scientific(digits: &[u8], power: i32) -> String {
    let all = text(digits);
    let (first, rest) = all.split_at(1);
    let dot = if rest.is_empty() { "" } else { "." };
    format!("{first}{dot}{rest}e{}{power}", if power < 0 { "" } else { "+" })
}

/// The digits laid out without an exponent, the first at `10^power`.
fn plain(digits: &[u8], power: i32) -> String {
    let all = text(digits);
    if power < 0 {
        format!("0.{}{all}", "0".repeat((-power - 1) as usize))
    } else if power as usize + 1 >= all.len() {
        format!("{all}{}", "0".repeat(power as usize + 1 - all.len()))
    } else {
        let (whole, part) = all.split_at(power as usize + 1);
        format!("{whole}.{part}")
    }
}

fn signed(x: f64, magnitude: String) -> String {
    if x < 0.0 { format!("-{magnitude}") } else { magnitude }
}

/// `String(n)`, of a finite number.
pub fn number(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let (digits, power) = shortest(x);
    let out = if !(-6..21).contains(&power) { scientific(&digits, power) } else { plain(&digits, power) };
    signed(x, out)
}

/// `n.toFixed(places)`, of a finite number.
pub fn fixed(x: f64, places: usize) -> String {
    if x.abs() >= 1e21 {
        return number(x);
    }
    if x == 0.0 {
        return plain_places(&[0], 0, places);
    }
    let (digits, power) = exact(x);
    let keep = power + 1 + places as i32;
    let out = if keep < 0 {
        plain_places(&[0], 0, places)
    } else if keep == 0 {
        // Less than a unit in the last place: it rounds to one or to nothing.
        plain_places(&[u8::from(digits[0] >= 5)], -(places as i32), places)
    } else {
        let (digits, power) = rounded((digits, power), keep as usize);
        plain_places(&digits, power, places)
    };
    signed(x, out)
}

/// The digits with exactly `places` after the point.
fn plain_places(digits: &[u8], power: i32, places: usize) -> String {
    let mut out = plain(digits, power);
    let had = out.split_once('.').map_or(0, |(_, part)| part.len());
    if had == 0 && places > 0 {
        out.push('.');
    }
    if had < places {
        out.push_str(&"0".repeat(places - had));
    } else {
        out.truncate(out.len() - (had - places));
    }
    out.trim_end_matches('.').to_owned()
}

/// `n.toPrecision(p)`.
pub fn precision(x: f64, p: usize) -> String {
    let (digits, power) = if x == 0.0 { (vec![0; p], 0) } else { rounded(exact(x), p) };
    let out = if power < -6 || power >= p as i32 { scientific(&digits, power) } else { plain(&digits, power) };
    signed(x, out)
}

/// `n.toExponential(places)`.
pub fn exponential(x: f64, places: usize) -> String {
    let (digits, power) = if x == 0.0 { (vec![0; places + 1], 0) } else { rounded(exact(x), places + 1) };
    signed(x, scientific(&digits, power))
}

/// `n.toLocaleString('en-US', { minimumFractionDigits: least, maximumFractionDigits: most })`, of a finite number. It
/// rounds the fewest digits that read back as `n`, a half going away from zero.
pub fn locale(x: f64, least: usize, most: usize) -> String {
    let (mut digits, mut power) = if x == 0.0 { (vec![0], 0) } else { shortest(x) };
    let keep = power + 1 + most as i32;
    if keep < 0 || (keep == 0 && digits[0] < 5) {
        (digits, power) = (vec![0], 0);
    } else if keep == 0 {
        (digits, power) = (vec![1], -(most as i32));
    } else if (keep as usize) < digits.len() {
        (digits, power) = rounded((digits, power), keep as usize);
    }
    let out = plain(&digits, power);
    let (whole, part) = out.split_once('.').unwrap_or((&out, ""));
    let mut part = part.trim_end_matches('0').to_owned();
    while part.len() < least {
        part.push('0');
    }
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if !part.is_empty() {
        grouped.push('.');
        grouped.push_str(&part);
    }
    // `-0` keeps its sign, as script's does.
    if x.is_sign_negative() { format!("-{grouped}") } else { grouped }
}

/// What script calls white space.
pub fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}')
        || matches!(c, '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(space)
}

/// `text.length`.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `Number(text)`, of what a field holds: a decimal, with or without an exponent, or `0x`, `0o`, `0b`. None for what
/// would not be a finite number.
pub fn read(text: &str) -> Option<f64> {
    let text = trim(text);
    if text.is_empty() {
        return Some(0.0);
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(rest) = text.get(..2).filter(|head| head.eq_ignore_ascii_case(prefix)).and_then(|_| text.get(2..)) {
            if rest.is_empty() {
                return None;
            }
            return rest.chars().try_fold(0.0, |sum, c| Some(sum * f64::from(radix) + f64::from(c.to_digit(radix)?)));
        }
    }
    // Rust also reads `inf` and `nan`, which are no number here.
    if !text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    text.parse().ok().filter(|x: &f64| x.is_finite())
}
