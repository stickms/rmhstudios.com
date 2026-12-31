//! What JavaScript does to text, numbers and ids, where the hub's rules depend on it.

use std::time::{SystemTime, UNIX_EPOCH};

/// `Date.now()`.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// What `\s` and `trim()` take for space.
pub fn is_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `text.length`.
pub fn len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `text.slice(0, most)`. Half a surrogate pair, which Rust cannot hold, becomes U+FFFD, as the database would have it.
pub fn head(text: &str, most: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in text.chars() {
        if units + c.len_utf16() > most {
            if units < most {
                out.push('\u{fffd}');
            }
            break;
        }
        units += c.len_utf16();
        out.push(c);
    }
    out
}

/// A number as `String(number)` writes it.
pub fn number(value: f64) -> String {
    ryu_js::Buffer::new().format(value).to_owned()
}

/// `JSON.parse` takes half a surrogate pair written as an escape, which `serde_json` refuses: it becomes U+FFFD.
pub fn parse(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text).ok().or_else(|| serde_json::from_str(&without_lone_surrogates(text)).ok())
}

fn without_lone_surrogates(text: &str) -> String {
    fn unit(bytes: &[u8]) -> Option<u32> {
        let hex = bytes.strip_prefix(b"\\u")?.get(..4)?;
        u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut at, mut kept) = (0, 0);
    while at < bytes.len() {
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        match unit(&bytes[at..]) {
            Some(0xd800..=0xdbff) if matches!(unit(&bytes[at + 6..]), Some(0xdc00..=0xdfff)) => at += 12,
            Some(0xd800..=0xdfff) => {
                out.push_str(&text[kept..at]);
                out.push_str("\\ufffd");
                at += 6;
                kept = at;
            }
            _ => at += 2,
        }
    }
    out.push_str(&text[kept..]);
    out
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    // Without randomness there are no ids, and no hub.
    getrandom::fill(&mut bytes).expect("the system gives no randomness");
    bytes
}

const NANOID: &[u8] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";

/// `nanoid(size)` of `lib/toolbox/ids.ts`.
pub fn nanoid(size: usize) -> String {
    let mut id = String::with_capacity(size);
    while id.len() < size {
        for byte in random::<32>() {
            id.push(char::from(NANOID[usize::from(byte & 63)]));
            if id.len() == size {
                break;
            }
        }
    }
    id
}

/// A room's code: six of `ROOM_CODE_ALPHABET`, which has 32 letters.
pub fn room_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    random::<6>().iter().map(|byte| char::from(ALPHABET[usize::from(byte & 31)])).collect()
}

/// A whole number from nothing to `below`, each as likely.
pub fn below(below: usize) -> usize {
    let most = u64::MAX - u64::MAX % below as u64;
    loop {
        let value = u64::from_le_bytes(random::<8>());
        if value < most {
            return (value % below as u64) as usize;
        }
    }
}

/// `cuid()` of `lib/db/schema/columns.ts`.
pub fn cuid() -> String {
    use std::sync::LazyLock;
    use std::sync::atomic::{AtomicU32, Ordering};
    const BASE36_4: u32 = 36 * 36 * 36 * 36;
    fn pad(mut value: u64, length: usize) -> String {
        let mut out = vec![b'0'; length];
        for place in out.iter_mut().rev() {
            *place = b"0123456789abcdefghijklmnopqrstuvwxyz"[(value % 36) as usize];
            value /= 36;
        }
        String::from_utf8(out).unwrap_or_default()
    }
    fn block() -> String {
        pad(u64::from(u32::from_le_bytes(random::<4>()) % BASE36_4), 4)
    }
    static FINGERPRINT: LazyLock<String> = LazyLock::new(block);
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let count = (COUNTER.fetch_add(1, Ordering::Relaxed) + 1) % BASE36_4;
    let mut time = now().max(0) as u64;
    let mut stamp = String::new();
    while time > 0 {
        stamp.insert(0, char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(time % 36) as usize]));
        time /= 36;
    }
    format!("c{stamp}{}{}{}{}", pad(u64::from(count), 4), *FINGERPRINT, block(), block())
}

/// The day of an instant in UTC, `YYYY-MM-DD`.
pub fn utc_day(ms: i64) -> String {
    day_of(ms.div_euclid(86_400_000))
}

/// The date of a day counted from 1970-01-01 (Howard Hinnant's `civil_from_days`).
pub fn day_of(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_cuts_as_javascript_does() {
        assert_eq!(len("a😂"), 3);
        assert_eq!(head("a😂b", 2), "a\u{fffd}");
        assert_eq!(head("a😂b", 3), "a😂");
        assert_eq!(parse(r#""x\ud800y 😂 \\ud800""#).unwrap(), "x\u{fffd}y 😂 \\ud800");
        assert_eq!(utc_day(0), "1970-01-01");
        assert_eq!(utc_day(1_798_761_599_999), "2026-12-31");
        assert_eq!(nanoid(12).len(), 12);
        assert_eq!(cuid().len(), 25);
    }
}
