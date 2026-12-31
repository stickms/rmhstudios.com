//! The Deadlock tracker's sums that need no browser: numbers as `Intl` writes them in the reader's language
//! (`features/deadlock/ui/format.ts`), every spelling of a Steam account (`lib/steam/ids.ts`), and the patch notes cut
//! to a term (`features/deadlock/ui/PatchesPage.tsx`).

use serde::Deserialize;

/// How one language writes numbers, taken from `Intl` by the build (`scripts/web-rs/deadlock.ts`).
#[derive(Deserialize, Clone)]
pub struct Numbers {
    pub group: String,
    pub decimal: String,
    /// The digits before the first group a number needs: 2 where 1000 is written whole.
    pub min: usize,
    pub indian: bool,
    pub minus: String,
    /// `{n}%`.
    pub percent: String,
    /// Compact notation: from this value, divided by this, written so.
    pub units: Vec<(f64, f64, String)>,
}

impl Default for Numbers {
    fn default() -> Self {
        let unit = |at: f64, suffix: &str| (at, at, ["{n}", suffix].concat());
        Numbers {
            group: ",".into(),
            decimal: ".".into(),
            min: 1,
            indian: false,
            minus: "-".into(),
            percent: "{n}%".into(),
            units: vec![unit(1e3, "K"), unit(1e6, "M"), unit(1e9, "B"), unit(1e12, "T")],
        }
    }
}

/// The decimal digits of `n` with the point moved `shift` places right, rounded half up to `places`, as `Intl` rounds:
/// from the shortest digits that read back as `n`, not from the binary value behind them.
fn rounded(n: f64, shift: i32, places: usize) -> (bool, String, String) {
    let text = format!("{:e}", n.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    // Where the point is: after this many of the digits.
    let mut point = exponent.parse::<i32>().unwrap_or(0) + 1 + shift;
    if point < 1 {
        let lead = (1 - point) as usize;
        digits.splice(0..0, std::iter::repeat_n(0, lead));
        point = 1;
    }
    let point = point as usize;
    let keep = point + places;
    if digits.len() > keep {
        let up = digits[keep] >= 5;
        digits.truncate(keep);
        if up {
            let mut at = digits.len();
            loop {
                if at == 0 {
                    digits.insert(0, 1);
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
    }
    let carried = digits.len().saturating_sub(keep);
    digits.resize(keep + carried, 0);
    let written: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let (whole, fraction) = written.split_at(point + carried);
    let negative = n < 0.0 && digits.iter().any(|d| *d != 0);
    // Zero moved two places is still one digit.
    let whole = &whole[whole.find(|c| c != '0').unwrap_or(whole.len() - 1)..];
    (negative, whole.to_owned(), fraction.to_owned())
}

impl Numbers {
    fn grouped(&self, whole: &str, min: usize) -> String {
        if whole.len() < 3 + min {
            return whole.to_owned();
        }
        let mut out = String::with_capacity(whole.len() + 8);
        for (at, digit) in whole.char_indices() {
            let left = whole.len() - at;
            let breaks = if self.indian && left > 3 { (left - 3).is_multiple_of(2) } else { left.is_multiple_of(3) };
            if at > 0 && breaks {
                out.push_str(&self.group);
            }
            out.push(digit);
        }
        out
    }

    fn written(&self, negative: bool, whole: &str, fraction: &str, min: usize) -> String {
        let mut out = String::new();
        if negative {
            out.push_str(&self.minus);
        }
        out.push_str(&self.grouped(whole, min));
        if !fraction.is_empty() {
            out.push_str(&self.decimal);
            out.push_str(fraction);
        }
        out
    }

    /// `f.int`.
    pub fn int(&self, n: f64) -> String {
        // `Math.round` rounds a half towards +∞.
        let (negative, whole, _) = rounded((n + 0.5).floor(), 0, 0);
        self.written(negative, &whole, "", self.min)
    }

    /// `f.dec`.
    pub fn dec(&self, n: f64, places: usize) -> String {
        let (negative, whole, fraction) = rounded(n, 0, places);
        self.written(negative, &whole, &fraction, self.min)
    }

    /// `f.pct`.
    pub fn pct(&self, ratio: f64, places: usize) -> String {
        let (negative, whole, fraction) = rounded(ratio, 2, places);
        self.percent.replace("{n}", &self.written(negative, &whole, &fraction, self.min))
    }

    /// `f.compact`.
    pub fn compact(&self, n: f64) -> String {
        let mut size = n.abs();
        loop {
            let unit = self.units.iter().rev().find(|(at, ..)| size >= *at);
            let divisor = unit.map_or(1.0, |u| u.1);
            let (_, whole, fraction) = rounded(n / divisor, 0, 1);
            let fraction = fraction.trim_end_matches('0');
            let value = format!("{whole}.{fraction}0").parse::<f64>().unwrap_or_default() * divisor;
            // Rounding may carry into the next unit: 999,950 is 1M, not 1000K.
            if self.units.iter().any(|(at, ..)| value >= *at && size < *at) {
                size = value;
                continue;
            }
            let negative = n < 0.0 && value != 0.0;
            let number = self.written(negative, &whole, fraction, 2);
            return match unit {
                Some((.., pattern)) => pattern.replace("{n}", &number),
                None => number,
            };
        }
    }

    /// `f.clock`: minutes and seconds.
    pub fn clock(&self, seconds: f64) -> String {
        let minutes = (seconds / 60.0).floor();
        let rest = (seconds % 60.0 + 0.5).floor() as i64;
        format!("{}:{rest:02}", self.int(minutes))
    }
}

/// What was typed into the lookup box (`parseSteamId`).
#[derive(Debug, PartialEq)]
pub enum SteamId {
    Account(u32),
    /// A custom profile link: only Steam can turn it into an id.
    Vanity(String),
    Name,
    Empty,
}

const STEAM64_BASE: u64 = 76_561_197_960_265_728;

fn account(n: Option<u64>) -> Option<SteamId> {
    n.filter(|n| *n > 0 && *n <= u64::from(u32::MAX)).map(|n| SteamId::Account(n as u32))
}

fn digits(text: &str, least: usize, most: usize) -> Option<u64> {
    let right = (least..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    right.then(|| text.parse().ok()).flatten()
}

fn steam64(text: &str) -> Option<u64> {
    digits(text, 17, 17)?.checked_sub(STEAM64_BASE)
}

/// The part of a link after `marker`, up to its next `/`, `?` or `#`, wherever the marker stands.
fn after<'a>(input: &'a str, lower: &str, marker: &str) -> impl Iterator<Item = &'a str> {
    let ends = lower.match_indices(marker).map(|(at, found)| at + found.len()).collect::<Vec<_>>();
    ends.into_iter().map(|at| input[at..].split(['/', '?', '#']).next().unwrap_or_default())
}

fn vanity_name(text: &str) -> bool {
    (2..=32).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn invite(code: &str) -> Option<u64> {
    const ALPHABET: &str = "bcdfghjkmnpqrtvw";
    let letters: String = code.to_ascii_lowercase().chars().filter(|c| *c != '-').collect();
    if !(1..=8).contains(&letters.len()) {
        return None;
    }
    letters.chars().try_fold(0_u64, |n, c| Some(n * 16 + ALPHABET.find(c)? as u64))
}

pub fn parse_steam_id(raw: &str) -> SteamId {
    let input = raw.trim();
    if input.is_empty() {
        return SteamId::Empty;
    }
    // Lowercasing ASCII alone keeps every byte where it was.
    let lower = input.to_ascii_lowercase();
    let bracketless = lower.strip_prefix('[').unwrap_or(&lower);
    let bracketless = bracketless.strip_suffix(']').unwrap_or(bracketless);
    if let Some(n) = bracketless.strip_prefix("u:1:").and_then(|n| digits(n, 1, 10)) {
        return account(Some(n)).unwrap_or(SteamId::Name);
    }
    if let Some(rest) = lower.strip_prefix("steam_") {
        let mut parts = rest.split(':');
        let (x, y, z, more) = (parts.next(), parts.next(), parts.next(), parts.next());
        if matches!(x, Some("0" | "1" | "2" | "3" | "4" | "5"))
            && more.is_none()
            && let (Some(y @ ("0" | "1")), Some(z)) = (y, z.and_then(|z| digits(z, 1, 10)))
        {
            return account(Some(z * 2 + u64::from(y == "1"))).unwrap_or(SteamId::Name);
        }
    }
    for marker in ["steamcommunity.com/profiles/", "steamidpage/"] {
        if let Some(hit) = after(input, &lower, marker).find_map(|part| account(steam64(part))) {
            return hit;
        }
    }
    if let Some(hit) =
        after(input, &lower, "steamcommunity.com/miniprofile/").find_map(|part| account(digits(part, 1, 10)))
    {
        return hit;
    }
    if let Some(hit) = after(input, &lower, "s.team/p/").find_map(|part| account(invite(part))) {
        return hit;
    }
    if let Some(name) = after(input, &lower, "steamcommunity.com/id/").find(|part| vanity_name(part)) {
        return SteamId::Vanity(name.to_owned());
    }
    // Anyone's link that ends in an id.
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let trimmed = input.strip_suffix('/').unwrap_or(input);
        if let Some((_, last)) = trimmed.rsplit_once('/')
            && !last.is_empty()
            && last.len() <= 17
            && last.bytes().all(|b| b.is_ascii_digit())
        {
            return parse_steam_id(last);
        }
    }
    account(steam64(input)).or_else(|| account(digits(input, 1, 10))).unwrap_or(SteamId::Name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steam_id_is_read_in_every_spelling() {
        for text in [
            "22202",
            "[U:1:22202]",
            "u:1:22202",
            "STEAM_1:0:11101",
            "76561197960287930",
            "https://steamcommunity.com/profiles/76561197960287930/",
            "steamcommunity.com/miniprofile/22202",
            "https://tracker.example/player/22202",
        ] {
            assert_eq!(parse_steam_id(text), SteamId::Account(22202), "{text}");
        }
        assert_eq!(parse_steam_id("steamcommunity.com/id/gabelogannewell"), SteamId::Vanity("gabelogannewell".into()));
        assert_eq!(parse_steam_id("Gabe Newell"), SteamId::Name);
        assert_eq!(parse_steam_id("  "), SteamId::Empty);
        assert_eq!(parse_steam_id("U:1:0"), SteamId::Name);
    }

    /// `deadlock_cases.json` is what `Intl` writes in every language of the site, taken from the same table the build
    /// hands over (`scripts/web-rs/deadlock.ts`).
    #[test]
    fn numbers_are_written_as_intl_writes_them() {
        #[derive(Deserialize)]
        struct Language {
            numbers: Numbers,
            cases: Vec<(String, f64, String)>,
        }
        let all: std::collections::BTreeMap<String, Language> =
            serde_json::from_str(include_str!("deadlock_cases.json")).unwrap();
        let mut wrong = Vec::new();
        for (code, language) in &all {
            let f = &language.numbers;
            for (kind, value, said) in &language.cases {
                let ours = match kind.as_str() {
                    "int" => f.int(*value),
                    "dec2" => f.dec(*value, 2),
                    "compact" => f.compact(*value),
                    "pct0" => f.pct(*value, 0),
                    _ => f.pct(*value, 1),
                };
                if ours != *said {
                    wrong.push(format!("{code} {kind} {value}: {ours:?} for {said:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
