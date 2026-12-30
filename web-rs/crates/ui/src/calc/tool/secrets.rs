//! The logic of the secrets tools (`lib/toolbox/{hash,password,svg-optimize,qr}.ts` and the data addresses of
//! `DataUriTool.tsx`), apart from the browser, with its tests. The SHA digests are Web Crypto's
//! (`browser/toolbox/secrets.rs`); MD5 is not there, so it is here.

use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};

use crate::calc::js_space;
use crate::calc::toolbox::random::{self, Words};

// Hashes.

pub const ALGORITHMS: [&str; 5] = ["MD5", "SHA-1", "SHA-256", "SHA-384", "SHA-512"];

/// Broken for collision resistance: fine for a checksum, not for signatures.
pub fn weak(algorithm: &str) -> bool {
    matches!(algorithm, "MD5" | "SHA-1")
}

/// The digests of no bytes at all, in the order of [`ALGORITHMS`]: what the page shows before anything is typed.
pub const EMPTY_DIGESTS: [&str; 5] = [
    "d41d8cd98f00b204e9800998ecf8427e",
    "da39a3ee5e6b4b0d3255bfef95601890afd80709",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b",
    "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
];

/// RFC 1321. For checking a download, never for security.
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let k: [u32; 64] = std::array::from_fn(|i| (((i + 1) as f64).sin().abs() * 4_294_967_296.0) as u32);
    let mut tail = data[data.len() / 64 * 64..].to_vec();
    tail.push(0x80);
    tail.resize(if tail.len() > 56 { 120 } else { 56 }, 0);
    tail.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_le_bytes());
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in data.as_chunks::<64>().0.iter().chain(tail.as_chunks::<64>().0) {
        let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes(std::array::from_fn(|j| block[i * 4 + j])));
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let sum = a.wrapping_add(f).wrapping_add(k[i]).wrapping_add(m[g]);
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(S[i / 16][i % 4]));
        }
        for (held, now) in state.iter_mut().zip([a, b, c, d]) {
            *held = held.wrapping_add(now);
        }
    }
    std::array::from_fn(|i| state[i / 4].to_le_bytes()[i % 4])
}

/// Lower-case hex with spaces, colons and a leading `0x` removed, or None when it is not hex.
pub fn normalise_hash(input: &str) -> Option<String> {
    let lower = input.trim_matches(js_space).to_lowercase();
    let clean: String =
        lower.strip_prefix("0x").unwrap_or(&lower).chars().filter(|&c| !js_space(c) && c != ':').collect();
    (!clean.is_empty() && clean.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(clean)
}

/// Which of `digests` (in the order of [`ALGORITHMS`]) is `expected`.
pub fn match_digest(expected: &str, digests: &[String]) -> Option<usize> {
    let want = normalise_hash(expected)?;
    digests.iter().position(|digest| *digest == want)
}

/// The digest to hold against `expected` character by character: the one it is, else the one it is so far, else the
/// one of its length, else SHA-256.
pub fn compared(expected: &str, digests: &[String]) -> usize {
    let Some(want) = normalise_hash(expected) else { return 2 };
    match_digest(expected, digests)
        .or_else(|| (want.len() >= 8).then(|| digests.iter().position(|d| d.starts_with(&want))).flatten())
        .or_else(|| digests.iter().position(|d| d.len() == want.len()))
        .unwrap_or(2)
}

// Passwords.

pub const SETS: [(&str, &str); 4] = [
    ("lower", "abcdefghijklmnopqrstuvwxyz"),
    ("upper", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    ("digits", "0123456789"),
    ("symbols", "!#$%&*+-=?@^_~.,:;"),
];

/// Characters easily misread for each other in many fonts.
pub const AMBIGUOUS: &str = "Il1O0o";

pub const MIN_LENGTH: usize = 4;
pub const MAX_LENGTH: usize = 128;
pub const MIN_WORDS: usize = 3;
pub const MAX_WORDS: usize = 12;
/// How many words `lib/toolbox/password-words.ts` holds: the page says it before the list has been asked for.
pub const WORD_COUNT: usize = 738;

#[derive(Clone, Copy)]
pub struct Password {
    pub length: usize,
    /// Which of [`SETS`].
    pub sets: [bool; 4],
    pub exclude_ambiguous: bool,
}

fn pools(o: &Password) -> Vec<Vec<char>> {
    SETS.iter()
        .zip(o.sets)
        .filter(|(_, on)| *on)
        .map(|((_, set), _)| set.chars().filter(|c| !o.exclude_ambiguous || !AMBIGUOUS.contains(*c)).collect())
        .collect()
}

fn pick<'a, T>(from: &'a [T], words: Words) -> &'a T {
    &from[random::int(from.len() as u64, words) as usize]
}

/// At least one character from every chosen set, the rest from all of them, then shuffled. None with no set.
pub fn password(o: &Password, words: Words) -> Option<String> {
    let sets = pools(o);
    if sets.is_empty() {
        return None;
    }
    let length = o.length.clamp(MIN_LENGTH, MAX_LENGTH).max(sets.len());
    let all = sets.concat();
    let mut chars: Vec<char> = sets.iter().map(|set| *pick(set, words)).collect();
    while chars.len() < length {
        chars.push(*pick(&all, words));
    }
    random::shuffle(&mut chars, words);
    Some(chars.into_iter().collect())
}

pub fn password_bits(o: &Password) -> f64 {
    let size = pools(o).concat().len();
    if size > 1 { o.length as f64 * (size as f64).log2() } else { 0.0 }
}

#[derive(Clone, Copy)]
pub struct Phrase<'a> {
    pub words: usize,
    pub separator: &'a str,
    pub capitalize: bool,
    /// One random digit after one word, for sites that ask for a number.
    pub add_digit: bool,
}

/// None with an empty list.
pub fn passphrase(o: &Phrase, list: &[String], words: Words) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let n = o.words.clamp(MIN_WORDS, MAX_WORDS);
    let mut out: Vec<String> = (0..n).map(|_| pick(list, words).clone()).collect();
    if o.capitalize {
        for word in &mut out {
            if let Some(first) = word.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
        }
    }
    if o.add_digit {
        let i = random::int(n as u64, words) as usize;
        let digit = random::int(10, words);
        out[i].push_str(&digit.to_string());
    }
    Some(out.join(o.separator))
}

pub fn passphrase_bits(o: &Phrase, list_size: usize) -> f64 {
    let n = o.words.clamp(MIN_WORDS, MAX_WORDS) as f64;
    n * (list_size as f64).log2() + if o.add_digit { (n * 10.0).log2() } else { 0.0 }
}

/// Bits to rating: 0 very weak (under 28), weak, fair, strong (60), 4 very strong (80).
pub fn rate(bits: f64) -> usize {
    [28.0, 40.0, 60.0, 80.0].iter().filter(|&&at| bits >= at).count()
}

const COMMON: [&str; 20] = [
    "password", "123456", "12345678", "qwerty", "abc123", "letmein", "welcome", "monkey", "dragon", "football",
    "iloveyou", "admin", "login", "master", "sunshine", "princess", "shadow", "passw0rd", "trustno1", "baseball",
];

const ROWS: [&str; 5] = ["qwertyuiop", "asdfghjkl", "zxcvbnm", "1234567890", "abcdefghijklmnopqrstuvwxyz"];

pub struct Estimate {
    pub bits: f64,
    pub rating: usize,
    /// `common`, `repeats`, `sequence` and `short`.
    pub warnings: Vec<&'static str>,
}

/// A rough estimate for a password someone typed: the classes used, less the patterns cracking tools try first.
pub fn estimate(password: &str) -> Estimate {
    let mut warnings = Vec::new();
    if password.is_empty() {
        return Estimate { bits: 0.0, rating: 0, warnings };
    }
    let has = |test: fn(char) -> bool| password.chars().any(test);
    let pool: u32 = [
        (has(|c| c.is_ascii_lowercase()), 26),
        (has(|c| c.is_ascii_uppercase()), 26),
        (has(|c| c.is_ascii_digit()), 10),
        (has(|c| !c.is_ascii_alphanumeric()), 33),
    ]
    .iter()
    .filter_map(|&(on, n)| on.then_some(n))
    .sum();
    let chars: Vec<char> = password.chars().collect();
    let lower = password.to_lowercase();
    let low: Vec<char> = lower.chars().collect();
    let (mut repeats, mut sequences) = (0usize, 0usize);
    for i in 2..chars.len() {
        if chars[i] == chars[i - 1] && chars[i] == chars[i - 2] {
            repeats += 1;
        }
        let Some(tri) = low.get(i - 2..=i) else { continue };
        let tri: String = tri.iter().collect();
        let back: String = tri.chars().rev().collect();
        if ROWS.iter().any(|row| row.contains(&tri) || row.contains(&back)) {
            sequences += 1;
        }
    }
    let effective = chars.len().saturating_sub(repeats + sequences) as f64;
    if repeats > 0 {
        warnings.push("repeats");
    }
    if sequences > 0 {
        warnings.push("sequence");
    }
    let kept: String = lower.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    let stripped = kept.trim_end_matches(|c: char| c.is_ascii_digit());
    if COMMON.contains(&lower.as_str()) || COMMON.contains(&stripped) {
        warnings.push("common");
        return Estimate { bits: effective.min(10.0), rating: 0, warnings };
    }
    if chars.len() < 8 {
        warnings.push("short");
    }
    let bits = effective * f64::from(pool.max(2)).log2();
    Estimate { bits, rating: rate(bits), warnings }
}

// Pictures as data addresses.

/// JavaScript's `n.toFixed(places)`: a tie goes away from zero, where Rust's own formatting takes the even digit.
pub fn to_fixed(n: f64, places: usize) -> String {
    let exact = format!("{:.60}", n.abs());
    let Some(dot) = exact.find('.') else { return n.to_string() };
    let cut = dot + 1 + places;
    let up = exact.as_bytes()[cut] >= b'5';
    let mut out: Vec<u8> = exact.as_bytes()[..if places == 0 { dot } else { cut }].to_vec();
    if up {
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
    let sign = if n.is_sign_negative() && n != 0.0 { "-" } else { "" };
    format!("{sign}{}", String::from_utf8_lossy(&out))
}

/// `formatBytes` (`lib/toolbox/image-resize.ts`).
pub fn format_bytes(bytes: usize) -> String {
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", (b / 1024.0).round())
    } else {
        format!("{} MB", to_fixed(b / 1024.0 / 1024.0, 1))
    }
}

/// The ending a picture's data address is saved under, or None where `uri` is not one of a picture: only picture
/// types are ever put in an `<img>`.
pub fn picture_ending(uri: &str) -> Option<&'static str> {
    let comma = uri.find(',')?;
    let head = uri[..comma].to_ascii_lowercase();
    let kind = head.strip_prefix("data:image/")?;
    let name = kind.split_once(';').map_or(kind, |(name, _)| name);
    Some(match name {
        "png" => "png",
        "jpeg" | "jpg" => "jpg",
        "gif" => "gif",
        "webp" => "webp",
        "avif" => "avif",
        "bmp" => "bmp",
        "svg+xml" => "svg",
        _ => return None,
    })
}

// SVG.

/// `s` without each stretch from `open` to the next `close` after it, whatever the case of either.
fn without(s: &str, open: &str, close: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(start) = lower[at..].find(open).map(|i| at + i) {
        let Some(end) = lower[start + open.len()..].find(close).map(|i| start + open.len() + i + close.len()) else {
            break;
        };
        out.push_str(&s[at..start]);
        at = end;
    }
    out.push_str(&s[at..]);
    out
}

/// Elements of an editor's own namespace: `<prefix… />`, then `<prefix… </prefix…>`.
fn without_editor(s: &str, prefix: &str, empty: bool) -> String {
    let open = format!("<{prefix}:");
    let close = format!("</{prefix}:");
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let (mut at, mut from) = (0, 0);
    while let Some(start) = lower[from..].find(&open).map(|i| from + i) {
        let body = start + open.len();
        let end = if empty {
            lower[body..].find('>').map(|i| body + i + 1).filter(|&end| lower[body..end].ends_with("/>"))
        } else {
            lower[body..].find(&close).and_then(|i| {
                let after = body + i + close.len();
                lower[after..].find('>').map(|j| after + j + 1)
            })
        };
        match end {
            Some(end) => {
                out.push_str(&s[at..start]);
                (at, from) = (end, end);
            }
            None => from = body,
        }
    }
    out.push_str(&s[at..]);
    out
}

fn editor_attribute(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let word =
        |rest: &str| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    matches!(name.as_str(), "xmlns:inkscape" | "xmlns:sodipodi" | "xmlns:dc" | "xmlns:cc" | "xmlns:rdf")
        || name.strip_prefix("inkscape:").is_some_and(word)
        || name.strip_prefix("sodipodi:").is_some_and(word)
}

const NUMERIC: [&str; 15] =
    ["d", "points", "transform", "viewBox", "x", "y", "x1", "x2", "y1", "y2", "cx", "cy", "r", "rx", "ry"];

/// Each `space name="value"` of `s`, handed to `change`: None keeps it, else what takes its place.
fn attributes(s: &str, change: impl Fn(char, &str, &str) -> Option<String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(js_space) {
        let space = rest[at..].chars().next().unwrap_or(' ');
        let after = &rest[at + space.len_utf8()..];
        let name =
            after.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':'))).unwrap_or(after.len());
        let found = after[name..].strip_prefix("=\"").and_then(|value| value.find('"').map(|end| &value[..end]));
        out.push_str(&rest[..at]);
        match found.and_then(|value| change(space, &after[..name], value).map(|new| (value, new))) {
            Some((value, new)) => {
                out.push_str(&new);
                rest = &after[name + 2 + value.len() + 1..];
            }
            None => {
                out.push(space);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// How long the run of ASCII digits at the start of `bytes` is.
fn digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_digit()).count()
}

/// The length of the decimal (`-?\d*\.\d+(e[-+]?\d+)?`) at the start of `bytes`.
fn decimal(bytes: &[u8]) -> Option<usize> {
    let mut at = usize::from(bytes.first() == Some(&b'-'));
    at += digits(&bytes[at..]);
    if bytes.get(at) != Some(&b'.') || digits(&bytes[at + 1..]) == 0 {
        return None;
    }
    at += 1 + digits(&bytes[at + 1..]);
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'-' | b'+')));
        let n = digits(bytes.get(at + 1 + sign..).unwrap_or_default());
        if n > 0 {
            at += 1 + sign + n;
        }
    }
    Some(at)
}

fn round_numbers(value: &str, places: usize) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let (mut at, mut kept) = (0, 0);
    while at < bytes.len() {
        let Some(n) = decimal(&bytes[at..]) else {
            at += 1;
            continue;
        };
        out.push_str(&value[kept..at]);
        let number: f64 = value[at..at + n].parse().unwrap_or(0.0);
        let rounded: f64 = to_fixed(number, places).parse().unwrap_or(number);
        // `-0` is written `0`, as JavaScript writes it.
        let text = if rounded == 0.0 { "0".to_owned() } else { rounded.to_string() };
        match (text.strip_prefix("0."), text.strip_prefix("-0.")) {
            (Some(rest), _) => out.extend([".", rest]),
            (_, Some(rest)) => out.extend(["-.", rest]),
            _ => out.push_str(&text),
        }
        at += n;
        kept = at;
    }
    out.push_str(&value[kept..]);
    out
}

/// Runs of space: gone between two tags and before `>` and `/>`, one space where there were several.
fn tighten(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(js_space) {
        out.push_str(&rest[..at]);
        let run = &rest[at..];
        let end = run.find(|c: char| !js_space(c)).unwrap_or(run.len());
        let (run, after) = run.split_at(end);
        let between = out.ends_with('>') && after.starts_with('<');
        if !between && !after.starts_with('>') && !after.starts_with("/>") {
            if run.chars().count() > 1 {
                out.push(' ');
            } else {
                out.push_str(run);
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out.trim_matches(js_space).to_owned()
}

pub struct Svg {
    pub svg: String,
    pub before: usize,
    pub after: usize,
}

/// Removes what a renderer never uses and rounds numbers; it merges and rewrites nothing. None where `input` is no SVG.
pub fn optimize_svg(input: &str, precision: usize, keep_text: bool) -> Option<Svg> {
    let s = input.trim_matches(js_space);
    let lower = s.to_ascii_lowercase();
    if !lower.match_indices("<svg").any(|(i, _)| lower[i + 4..].chars().next().is_some_and(|c| c == '>' || js_space(c)))
    {
        return None;
    }
    let mut s = without(s, "<?xml", "?>");
    s = without(&s, "<!doctype", ">");
    s = without(&s, "<!--", "-->");
    s = without(&s, "<metadata", "</metadata>");
    s = without_editor(&s, "sodipodi", true);
    s = without_editor(&s, "sodipodi", false);
    s = without_editor(&s, "inkscape", false);
    s = attributes(&s, |_, name, _| editor_attribute(name).then(String::new));
    if !keep_text {
        s = without(&without(&s, "<title", "</title>"), "<desc", "</desc>");
    }
    s = attributes(&s, |_, name, value| {
        (NUMERIC.contains(&name) || matches!(name, "width" | "height"))
            .then(|| format!(r#" {name}="{}""#, round_numbers(value, precision)))
    });
    let svg = tighten(&s);
    Some(Svg { before: input.len(), after: svg.len(), svg })
}

/// How much smaller, in whole per cent.
pub fn saved(before: usize, after: usize) -> u32 {
    ((1.0 - after as f64 / before as f64) * 100.0).round().max(0.0) as u32
}

/// `encodeURIComponent`.
pub fn uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

// QR codes.

/// The modules of the code for `text` as UTF-8 bytes at error correction `level` (`L`, `M`, `Q` or `H`), the
/// smallest that holds it. None where no code does.
pub fn qr(text: &str, level: &str) -> Option<Vec<Vec<bool>>> {
    if text.is_empty() {
        return None;
    }
    let level = match level {
        "L" => QrCodeEcc::Low,
        "Q" => QrCodeEcc::Quartile,
        "H" => QrCodeEcc::High,
        _ => QrCodeEcc::Medium,
    };
    let segments = [QrSegment::make_bytes(text.as_bytes())];
    // `boostecl` off: the level is the one chosen.
    let code = QrCode::encode_segments_advanced(&segments, level, Version::MIN, Version::MAX, None, false).ok()?;
    let n = code.size();
    Some((0..n).map(|r| (0..n).map(|c| code.get_module(c, r)).collect()).collect())
}

/// One path of horizontal runs, and the side of the square with its border.
pub fn qr_path(matrix: &[Vec<bool>], margin: usize) -> (String, usize) {
    let mut d = String::new();
    for (r, row) in matrix.iter().enumerate() {
        let mut c = 0;
        while c < row.len() {
            let run = row[c..].iter().take_while(|&&dark| dark).count();
            if run > 0 {
                d.push_str(&format!("M{} {}h{run}v1h-{run}z", c + margin, r + margin));
            }
            c += run.max(1);
        }
    }
    (d, matrix.len() + margin * 2)
}

pub fn qr_svg(matrix: &[Vec<bool>], margin: usize, pixels: usize) -> String {
    let (d, size) = qr_path(matrix, margin);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{pixels}" height="{pixels}" shape-rendering="crispEdges"><rect width="{size}" height="{size}" fill="#ffffff"/><path d="{d}" fill="#000000"/></svg>"##
    )
}

fn escape_wifi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn escape_vcard(s: &str) -> String {
    s.replace('\\', "\\\\").replace("\r\n", "\\n").replace('\n', "\\n").replace(';', "\\;").replace(',', "\\,")
}

pub fn wifi(ssid: &str, password: &str, security: &str, hidden: bool) -> String {
    let pass = if security == "nopass" { String::new() } else { format!("P:{};", escape_wifi(password)) };
    let hidden = if hidden { "H:true;" } else { "" };
    format!("WIFI:T:{security};S:{};{pass}{hidden};", escape_wifi(ssid))
}

fn dialled(number: &str) -> String {
    number.chars().filter(|c| c.is_ascii_digit() || matches!(c, '+' | '*' | '#')).collect()
}

pub fn vcard(name: &str, phone: &str, email: &str, organization: &str, url: &str) -> String {
    let mut lines = vec!["BEGIN:VCARD".to_owned(), "VERSION:3.0".to_owned(), format!("FN:{}", escape_vcard(name))];
    if !organization.is_empty() {
        lines.push(format!("ORG:{}", escape_vcard(organization)));
    }
    if !phone.is_empty() {
        lines.push(format!("TEL:{}", dialled(phone)));
    }
    if !email.is_empty() {
        lines.push(format!("EMAIL:{}", escape_vcard(email)));
    }
    if !url.is_empty() {
        lines.push(format!("URL:{url}"));
    }
    lines.push("END:VCARD".to_owned());
    lines.join("\n")
}

pub fn mailto(to: &str, subject: &str, body: &str) -> String {
    let params: Vec<String> = [("subject", subject), ("body", body)]
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={}", uri_component(value)))
        .collect();
    let query = if params.is_empty() { String::new() } else { format!("?{}", params.join("&")) };
    format!("mailto:{to}{query}")
}

pub fn tel(number: &str) -> String {
    format!("tel:{}", dialled(number))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        crate::calc::toolbox::text::hex(bytes).replace(' ', "")
    }

    /// `seededWords` (`lib/toolbox/random.ts`).
    fn seeded(seed: u32) -> impl FnMut() -> u32 {
        let mut state = seed.max(1);
        move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        }
    }

    #[test]
    fn md5_vectors() {
        for (input, want) in [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
            (
                "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
                "57edf4a22be3c955ac49da2e2107b67a",
            ),
        ] {
            assert_eq!(hex(&md5(input.as_bytes())), want, "{input}");
        }
        assert_eq!(hex(&md5("x".repeat(55).as_bytes())), "04364420e25c512fd958a70738aa8f72");
        assert_eq!(hex(&md5("x".repeat(56).as_bytes())), "668a72d5ba17f08e62dabcafad6db14b");
        for (digest, length) in EMPTY_DIGESTS.iter().zip([32, 40, 64, 96, 128]) {
            assert_eq!(digest.len(), length);
        }
    }

    #[test]
    fn checksums() {
        let digests: Vec<String> = [
            "900150983cd24fb0d6963f7d28e17f72",
            "a9993e364706816aba3e25717850c26c9cd0d89d",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(match_digest("  0x900150983CD24FB0D6963F7D28E17F72 ", &digests), Some(0));
        assert_eq!(
            match_digest(
                "ba:78:16:bf:8f:01:cf:ea:41:41:40:de:5d:ae:22:23:b0:03:61:a3:96:17:7a:9c:b4:10:ff:61:f2:00:15:ad",
                &digests
            ),
            Some(2)
        );
        assert_eq!(match_digest("deadbeef", &digests), None);
        assert_eq!(match_digest("not hex", &digests), None);
        assert_eq!(normalise_hash("AB CD").as_deref(), Some("abcd"));
        assert_eq!(compared("a9993e36", &digests), 1);
        assert_eq!(compared(&"0".repeat(40), &digests), 1);
        assert_eq!(compared("", &digests), 2);
    }

    const ALL: Password = Password { length: 12, sets: [true; 4], exclude_ambiguous: false };

    #[test]
    fn passwords() {
        for seed in 1..50 {
            let p = password(&ALL, &mut seeded(seed)).unwrap();
            assert_eq!(p.len(), 12);
            assert!(SETS.iter().all(|(_, set)| p.chars().any(|c| set.contains(c))), "{p}");
        }
        let two = Password { length: 64, sets: [false, true, true, false], exclude_ambiguous: true };
        for seed in 1..30 {
            let p = password(&two, &mut seeded(seed)).unwrap();
            assert!(p.chars().all(|c| (c.is_ascii_uppercase() || c.is_ascii_digit()) && !AMBIGUOUS.contains(c)));
        }
        let lower = |length| Password { length, sets: [true, false, false, false], exclude_ambiguous: false };
        assert!(password(&Password { sets: [false; 4], ..ALL }, &mut seeded(1)).is_none());
        assert_eq!(password(&lower(1), &mut seeded(1)).unwrap().len(), 4);
        assert_eq!(password(&lower(1000), &mut seeded(1)).unwrap().len(), 128);
        let digits = Password { length: 10, sets: [false, false, true, false], exclude_ambiguous: false };
        assert!((password_bits(&digits) - 10.0 * 10f64.log2()).abs() < 1e-9);
        let three = Password { length: 16, sets: [true, true, true, false], exclude_ambiguous: false };
        assert!((password_bits(&three) - 16.0 * 62f64.log2()).abs() < 1e-9);
    }

    #[test]
    fn passphrases() {
        let source = include_str!("../../../../../../lib/toolbox/password-words.ts");
        let list: Vec<String> = source
            .lines()
            .filter_map(|line| line.trim().strip_prefix('\'')?.strip_suffix("',").map(str::to_owned))
            .collect();
        assert_eq!(list.len(), WORD_COUNT);
        assert_eq!(list.iter().collect::<std::collections::HashSet<_>>().len(), list.len());
        assert!(list.iter().all(|w| (2..=9).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase())));
        let o = Phrase { words: 5, separator: "-", capitalize: true, add_digit: true };
        let p = passphrase(&o, &list, &mut seeded(9)).unwrap();
        let parts: Vec<&str> = p.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert!(parts.iter().all(|part| part.starts_with(|c: char| c.is_ascii_uppercase())));
        assert_eq!(parts.iter().filter(|p| p.ends_with(|c: char| c.is_ascii_digit())).count(), 1);
        let six = Phrase { words: 6, separator: " ", capitalize: false, add_digit: false };
        assert_eq!(passphrase_bits(&six, 1024), 60.0);
    }

    #[test]
    fn estimates() {
        let common = estimate("password1");
        assert_eq!((common.rating, common.warnings), (0, vec!["common"]));
        assert!(estimate("aaaaaaaa").warnings.contains(&"repeats"));
        assert!(estimate("qwertyui").warnings.contains(&"sequence"));
        assert!(estimate("Ab1!").warnings.contains(&"short"));
        assert_eq!(estimate("").bits, 0.0);
        assert_eq!(estimate("vR7#kq2!Lm9@xZ4$").rating, 4);
        assert_eq!([rate(20.0), rate(50.0), rate(90.0)], [0, 2, 4]);
    }

    #[test]
    fn svg() {
        let input = r##"<?xml version="1.0" encoding="UTF-8"?>
<!-- made in an editor -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 24.000 24.000" width="24" height="24">
  <title>Icon</title>
  <metadata>junk</metadata>
  <path inkscape:label="x" d="M 12.123456 0.500000 L 3.000 4.250" fill="#000"/>
</svg>"##;
        let out = optimize_svg(input, 2, false).unwrap();
        assert_eq!(
            out.svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M 12.12 .5 L 3 4.25" fill="#000"/></svg>"##
        );
        assert!(out.after < out.before);
        assert!(optimize_svg(input, 3, true).unwrap().svg.contains("<title>Icon</title>"));
        assert!(optimize_svg("<div/>", 2, false).is_none());
        let editor = r#"<svg><sodipodi:namedview a="1" /><inkscape:x>y</inkscape:x><g r="-0.125" /></svg>"#;
        assert_eq!(optimize_svg(editor, 2, true).unwrap().svg, r#"<svg><g r="-.13"/></svg>"#);
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(9.996, 2), "10.00");
        assert_eq!(to_fixed(2.5, 0), "3");
    }

    #[test]
    fn pictures() {
        assert_eq!(picture_ending("data:image/JPEG;base64,AA"), Some("jpg"));
        assert_eq!(picture_ending("data:image/svg+xml,<svg/>"), Some("svg"));
        assert_eq!(picture_ending("data:text/html,x"), None);
        assert_eq!(picture_ending("data:image/png"), None);
        assert_eq!(format_bytes(96), "96 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(1_572_864), "1.5 MB");
    }

    #[test]
    fn qr_codes() {
        let hello = qr("hello", "M").unwrap();
        assert_eq!(hello.len(), 21);
        assert!(hello[0][0] && hello[0][20] && hello[20][0]);
        let size = |text: &str, level| qr(text, level).map_or(0, |m| m.len());
        assert!(size(&"x".repeat(200), "L") > size("x", "L"));
        assert!(size(&"x".repeat(100), "H") > size(&"x".repeat(100), "L"));
        assert!(qr("héllo 😀 日本語", "M").is_some());
        assert!(qr("", "M").is_none());
        assert!(qr(&"x".repeat(5000), "H").is_none());
        let (d, side) = qr_path(&hello, 4);
        assert_eq!(side, 29);
        assert!(d.starts_with("M4 4h7"));
        let svg = qr_svg(&hello, 4, 256);
        assert!(svg.contains(r#"viewBox="0 0 29 29""#) && svg.contains(r#"width="256""#));
    }

    #[test]
    fn payloads() {
        assert_eq!(wifi("My;Net", "pa:ss,word", "WPA", false), r"WIFI:T:WPA;S:My\;Net;P:pa\:ss\,word;;");
        assert_eq!(wifi(r"a\b", "x", "WPA", false), r"WIFI:T:WPA;S:a\\b;P:x;;");
        assert_eq!(wifi("Open", "", "nopass", true), "WIFI:T:nopass;S:Open;H:true;;");
        assert_eq!(
            vcard("Ada, Lovelace", "+1 (555) 010-9999", "ada@example.com", "", ""),
            "BEGIN:VCARD\nVERSION:3.0\nFN:Ada\\, Lovelace\nTEL:+15550109999\nEMAIL:ada@example.com\nEND:VCARD"
        );
        assert_eq!(mailto("a@b.c", "Hi there", "x&y"), "mailto:a@b.c?subject=Hi%20there&body=x%26y");
        assert_eq!(mailto("a@b.c", "", ""), "mailto:a@b.c");
        assert_eq!(tel("+44 20 7946 0958"), "tel:+442079460958");
    }
}
