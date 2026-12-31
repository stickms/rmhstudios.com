//! What the schemas of `/api/v1` take and the words they refuse with (`lib/api/v1/*-schema.ts`). A route that says
//! the schema's own message must say the very one Zod writes.

use base64::Engine;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};

use crate::developer::Dev;
use crate::js;

pub type Refused = String;

/// A value of `Object.fromEntries(searchParams)`: the last of several.
pub fn last<'a>(dev: &'a Dev, name: &str) -> Option<&'a str> {
    dev.query().last(name)
}

/// The same where a schema reads a blank parameter as an absent one.
pub fn filled<'a>(dev: &'a Dev, name: &str) -> Option<&'a str> {
    last(dev, name).filter(|value| !value.is_empty())
}

/// `z.coerce.number().int().min(least).max(most)`, absent being no number at all.
pub fn whole(value: Option<&str>, least: i64, most: i64) -> Result<Option<i64>, Refused> {
    let Some(value) = value else { return Ok(None) };
    let number = js::number(value);
    if number.is_nan() {
        return Err("Invalid input: expected number, received NaN".to_owned());
    }
    if number.is_infinite() {
        let sign = if number < 0.0 { "-" } else { "" };
        return Err(format!("Invalid input: expected number, received {sign}Infinity"));
    }
    if number.fract() != 0.0 {
        return Err("Invalid input: expected int, received number".to_owned());
    }
    let safe = js::MAX_SAFE_INTEGER as f64;
    if number > safe {
        return Err(format!("Too big: expected int to be <={}", js::MAX_SAFE_INTEGER));
    }
    if number < -safe {
        return Err(format!("Too small: expected int to be >=-{}", js::MAX_SAFE_INTEGER));
    }
    if number < least as f64 {
        return Err(format!("Too small: expected number to be >={least}"));
    }
    if number > most as f64 {
        return Err(format!("Too big: expected number to be <={most}"));
    }
    Ok(Some(number as i64))
}

/// `z.string().min(least).max(most)` of a parameter that is there.
pub fn text(value: Option<&str>, least: usize, most: usize) -> Result<Option<&str>, Refused> {
    let Some(value) = value else { return Ok(None) };
    let length = js::points(value);
    if length < least {
        return Err(format!("Too small: expected string to have >={least} characters"));
    }
    if length > most {
        return Err(format!("Too big: expected string to have <={most} characters"));
    }
    Ok(Some(value))
}

/// `z.enum(names)`.
pub fn one_of(value: Option<&str>, names: &[&'static str]) -> Result<Option<&'static str>, Refused> {
    let Some(value) = value else { return Ok(None) };
    match names.iter().find(|name| **name == value) {
        Some(name) => Ok(Some(name)),
        None => Err(no_option(names)),
    }
}

pub fn no_option(names: &[&str]) -> Refused {
    let all: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    format!("Invalid option: expected one of {}", all.join("|"))
}

/// Whether `text` is `YYYY-MM-DD` of a day there is.
pub fn is_day(text: &str) -> bool {
    let shape = text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { b == b'-' } else { b.is_ascii_digit() });
    // `At::parse` takes the 31st of any month, which is no day of a short one.
    shape && js::At::parse(text).is_some_and(|at| at.to_string().starts_with(text))
}

/// `z.string().datetime({ offset })`: a day, `T`, a time to the second or finer, and `Z` or, where offsets are
/// taken, `±HH:MM`.
pub fn is_datetime(text: &str, offset: bool) -> bool {
    let Some((day, time)) = text.split_once('T') else { return false };
    let clock = match time.strip_suffix('Z') {
        Some(clock) => clock,
        None => {
            let Some(at) = time.len().checked_sub(6).filter(|at| offset && time.is_char_boundary(*at)) else {
                return false;
            };
            let zone = &time[at..];
            if !(zone.starts_with(['+', '-']) && is_time(&zone[1..])) {
                return false;
            }
            &time[..at]
        }
    };
    let (clock, fraction) = clock.split_once('.').map_or((clock, None), |(c, f)| (c, Some(f)));
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    is_day(day)
        && clock.len() == 8
        && clock.is_char_boundary(5)
        && is_time(&clock[..5])
        && clock.as_bytes()[5] == b':'
        && digits(&clock[6..])
        && clock.as_bytes()[6] < b'6'
        && fraction.is_none_or(digits)
}

/// `HH:MM`.
fn is_time(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [0, 1, 3, 4].iter().all(|i| b[*i].is_ascii_digit())
        && &text[..2] < "24"
        && &text[3..] < "60"
}

const LENIENT: GeneralPurposeConfig = GeneralPurposeConfig::new()
    .with_decode_allow_trailing_bits(true)
    .with_decode_padding_mode(DecodePaddingMode::Indifferent);
const STANDARD: GeneralPurpose = GeneralPurpose::new(&base64::alphabet::STANDARD, LENIENT);

/// The sites' `unb64`: `atob` of a base64url text, each byte a character. None where `atob` throws.
pub fn unb64(text: &str) -> Option<String> {
    let mut plain: String = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}'))
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    if plain.len().is_multiple_of(4) {
        for _ in 0..2 {
            if plain.ends_with('=') {
                plain.pop();
            }
        }
    }
    if plain.len() % 4 == 1 || !plain.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') {
        return None;
    }
    Some(STANDARD.decode(plain).ok()?.into_iter().map(char::from).collect())
}

/// `btoa` made safe for an address, of a text whose characters are all bytes.
pub fn b64(text: &str) -> String {
    let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// `Buffer.from(text, 'base64url').toString()`: what is no base64 is passed over.
pub fn buffer(text: &str) -> String {
    let mut plain: String = text
        .split('=')
        .next()
        .unwrap_or_default()
        .chars()
        .filter_map(|c| match c {
            '-' => Some('+'),
            '_' => Some('/'),
            c => Some(c).filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '/'),
        })
        .collect();
    if plain.len() % 4 == 1 {
        plain.pop();
    }
    String::from_utf8_lossy(&STANDARD.decode(plain).unwrap_or_default()).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Zod 4 answers them (`lib/api/v1/*-schema.ts`).
    #[test]
    fn refusals_are_zods() {
        let of = |value| whole(Some(value), 1, 100);
        assert_eq!(of(" 5 "), Ok(Some(5)));
        assert_eq!(of("0x10"), Ok(Some(16)));
        assert_eq!(of(""), Err("Too small: expected number to be >=1".into()));
        assert_eq!(of("abc"), Err("Invalid input: expected number, received NaN".into()));
        assert_eq!(of("200.5"), Err("Invalid input: expected int, received number".into()));
        assert_eq!(one_of(Some("c"), &["a", "b"]), Err("Invalid option: expected one of \"a\"|\"b\"".into()));
        assert!(is_datetime("2026-01-01T00:00:00+02:00", true) && is_datetime("2026-01-01T00:00:00.5Z", false));
        for wrong in ["2026-01-01T00:00Z", "2026-02-30T00:00:00Z", "2026-01-01T00:00:00", "2026-01-01T00:00:00+0200"] {
            assert!(!is_datetime(wrong, true), "{wrong}");
        }
        assert!(!is_datetime("2026-01-01T00:00:00+02:00", false));
        assert_eq!(unb64(&b64("a|b")).as_deref(), Some("a|b"));
        assert_eq!(unb64("!!!"), None);
    }
}
