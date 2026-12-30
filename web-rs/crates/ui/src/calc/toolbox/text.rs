//! The text tools' counting and recoding (`lib/toolbox/{readability,escape,encode}.ts`). What rests on the browser's own
//! Unicode (words, letters, `JSON`, `encodeURIComponent`) is done there, in `browser/tool_text.rs`.

pub fn syllables(word: &str) -> usize {
    let w: String = word.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
    if w.len() <= 3 {
        return usize::from(!w.is_empty());
    }
    let b = w.as_bytes();
    let n = b.len();
    let vowel = |c: u8| matches!(c, b'a' | b'e' | b'i' | b'o' | b'u' | b'y');
    // `(?:[^laeiouy]es|ed|[^laeiouy]e)$`, the leftmost that reaches the end.
    let other = |c: u8| c != b'l' && !vowel(c);
    let cut = if other(b[n - 3]) && b.ends_with(b"es") {
        3
    } else if b.ends_with(b"ed") || (other(b[n - 2]) && b[n - 1] == b'e') {
        2
    } else {
        0
    };
    let mut rest = &b[..n - cut];
    rest = rest.strip_prefix(b"y").unwrap_or(rest);
    // `[aeiouy]{1,2}`: a run of vowels counts one for each two or part of two.
    let (mut groups, mut run) = (0, 0);
    for &c in rest {
        if vowel(c) {
            run += 1;
            if run % 2 == 1 {
                groups += 1;
            }
        } else {
            run = 0;
        }
    }
    groups.max(1)
}

#[derive(Default)]
pub struct Counts {
    pub sentences: usize,
    pub words: usize,
    pub syllables: usize,
    pub letters: usize,
    pub complex: usize,
}

/// `[A-Za-z]+(?:['’][A-Za-z]+)*`.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_ascii_alphabetic() {
            continue;
        }
        let mut end = start + 1;
        while let Some(&(at, c)) = chars.peek() {
            let joins =
                matches!(c, '\'' | '’') && text[at + c.len_utf8()..].starts_with(|c: char| c.is_ascii_alphabetic());
            if !c.is_ascii_alphabetic() && !joins {
                break;
            }
            chars.next();
            end = at + c.len_utf8();
        }
        out.push(&text[start..end]);
    }
    out
}

/// Runs ending in a stop before a space or the end, and a last one with no stop, that have a letter in them.
fn sentences(text: &str) -> usize {
    let stop = |c: char| matches!(c, '.' | '!' | '?' | '…');
    let mut count = 0;
    // Whether the run being read has a letter; and whether the last character was a stop.
    let (mut letter, mut stopped) = (false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if stop(c) {
            stopped = true;
            let next = chars.peek().copied();
            if next.is_none_or(crate::calc::js_space) {
                count += usize::from(letter);
                (letter, stopped) = (false, false);
            }
        } else {
            // A stop inside a word or a number (3.5) ends nothing: the run before it is not a sentence of its own.
            if stopped {
                (letter, stopped) = (false, false);
            }
            letter |= c.is_ascii_alphabetic();
        }
    }
    count + usize::from(letter)
}

pub fn count(text: &str) -> Counts {
    let words = words(text);
    let mut out = Counts { words: words.len(), ..Counts::default() };
    out.sentences = if words.is_empty() { 0 } else { sentences(text).max(1) };
    for word in words {
        let s = syllables(word);
        out.syllables += s;
        out.letters += word.chars().filter(char::is_ascii_alphabetic).count();
        out.complex += usize::from(s >= 3);
    }
    out
}

/// Reading ease, then the five grades: Flesch–Kincaid, Gunning fog, SMOG, Coleman–Liau, automated; then their mean.
pub fn readability(c: &Counts) -> Option<[f64; 7]> {
    if c.words == 0 || c.sentences == 0 {
        return None;
    }
    let (words, sentences) = (c.words as f64, c.sentences as f64);
    let per_sentence = words / sentences;
    let per_word = c.syllables as f64 / words;
    let letters = c.letters as f64 / words;
    let grades = [
        0.39 * per_sentence + 11.8 * per_word - 15.59,
        0.4 * (per_sentence + (100.0 * c.complex as f64) / words),
        1.043 * (c.complex as f64 * (30.0 / sentences)).sqrt() + 3.1291,
        0.0588 * (letters * 100.0) - 0.296 * ((sentences / words) * 100.0) - 15.8,
        4.71 * letters + 0.5 * per_sentence - 21.43,
    ];
    let ease = 206.835 - 1.015 * per_sentence - 84.6 * per_word;
    let mean = grades.iter().sum::<f64>() / 5.0;
    let [a, b, c, d, e] = grades;
    Some([ease, a, b, c, d, e, mean])
}

/// 0 very easy to 6 very hard.
pub fn ease_band(score: f64) -> usize {
    [90.0, 80.0, 70.0, 60.0, 50.0, 30.0].iter().position(|&at| score >= at).unwrap_or(6)
}

/// The kinds of escaping, in the order listed. `json` is the browser's own.
pub const ESCAPES: [&str; 7] = ["json", "javascript", "regex", "sql", "shell", "csv", "xml"];

pub fn escape(text: &str, kind: &str) -> String {
    match kind {
        "javascript" => each(text, |c, out| match c {
            '\\' | '\'' | '"' | '`' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(c),
        }),
        "regex" => each(text, |c, out| {
            if ".*+?^${}()|[]\\/-".contains(c) {
                out.push('\\');
            }
            out.push(c);
        }),
        "sql" => text.replace('\'', "''"),
        "shell" => ["'", &text.replace('\'', "'\\''"), "'"].concat(),
        "csv" if text.contains(['"', ',', '\r', '\n']) => ["\"", &text.replace('"', "\"\""), "\""].concat(),
        "xml" => each(text, |c, out| match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }),
        _ => text.to_owned(),
    }
}

fn each(text: &str, mut put: impl FnMut(char, &mut String)) -> String {
    let mut out = String::with_capacity(text.len());
    text.chars().for_each(|c| put(c, &mut out));
    out
}

fn take_hex(s: &str, len: usize) -> Option<u32> {
    let digits = s.get(..len).filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
    u32::from_str_radix(digits, 16).ok()
}

/// What `\n`, `\x41`, `\u0041` and `\u{1F600}` stand for. A surrogate pair is put back together.
fn unescape_javascript(text: &str) -> Option<String> {
    let mut units: Vec<u16> = Vec::new();
    let mut rest = text;
    let push = |units: &mut Vec<u16>, c: char| units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    while let Some(at) = rest.find('\\') {
        units.extend(rest[..at].encode_utf16());
        let after = &rest[at + 1..];
        let Some(c) = after.chars().next() else {
            rest = &rest[at..];
            break;
        };
        rest = &after[c.len_utf8()..];
        let coded = match c {
            'u' => after[1..]
                .strip_prefix('{')
                .and_then(|braced| {
                    let end = braced.find('}')?;
                    let digits = braced[..end].trim_start_matches('0');
                    let code = match digits.len() {
                        0 if end > 0 => 0,
                        1..=8 => take_hex(digits, digits.len())?,
                        _ if braced[..end].bytes().all(|b| b.is_ascii_hexdigit()) => u32::MAX,
                        _ => return None,
                    };
                    Some((code, end + 3))
                })
                .or_else(|| take_hex(&after[1..], 4).map(|code| (code, 5))),
            'x' => take_hex(&after[1..], 2).map(|code| (code, 3)),
            _ => None,
        };
        if let Some((code, used)) = coded {
            if code > 0x10_ffff {
                return None;
            }
            match u16::try_from(code) {
                Ok(unit) => units.push(unit),
                Err(_) => push(&mut units, char::from_u32(code)?),
            }
            rest = &after[used..];
        } else {
            let meant = match c {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'v' => '\u{b}',
                '0' => '\0',
                other => other,
            };
            push(&mut units, meant);
        }
    }
    units.extend(rest.encode_utf16());
    Some(String::from_utf16_lossy(&units))
}

/// `&name;`, `&#12;` and `&#x1F;` replaced by what `named` says, or left as they are.
pub fn entities(text: &str, named: impl Fn(&str) -> Option<char>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let body = after.find(';').map(|end| &after[..end]);
        let found = body.and_then(|body| {
            let code = |digits: &str, radix: u32| {
                (!digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)))
                    .then(|| u32::from_str_radix(digits, radix).ok())?
                    .and_then(char::from_u32)
            };
            match body.strip_prefix('#') {
                Some(number) => match number.strip_prefix(['x', 'X']) {
                    Some(hex) => code(hex, 16),
                    None => code(number, 10),
                },
                None => named(body),
            }
        });
        match (found, body) {
            (Some(c), Some(body)) => {
                out.push(c);
                rest = &after[body.len() + 1..];
            }
            _ => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn without_backslashes(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        match (c, c == '\\') {
            (_, true) => out.push(chars.next().unwrap_or('\\')),
            _ => out.push(c),
        }
    }
    out
}

/// The text an escaped one stands for. `json` is the browser's own.
pub fn unescape(text: &str, kind: &str) -> Option<String> {
    let quoted = |text: &str, q: char| text.strip_prefix(q).and_then(|t| t.strip_suffix(q)).map(str::to_owned);
    Some(match kind {
        "javascript" => return unescape_javascript(text),
        "regex" => without_backslashes(text),
        "sql" => text.replace("''", "'"),
        "shell" => match quoted(text.trim_matches(crate::calc::js_space), '\'') {
            Some(inner) => inner.replace("'\\''", "'"),
            None => without_backslashes(text),
        },
        "csv" => quoted(text, '"').map_or_else(|| text.to_owned(), |inner| inner.replace("\"\"", "\"")),
        "xml" => entities(text, |name| match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        }),
        _ => text.to_owned(),
    })
}

const NAMED: &str = "amp&lt<gt>quot\"apos'nbsp\u{a0}copy©reg®trade™hellip…mdash—ndash–lsquo‘rsquo’ldquo“rdquo”euro€pound£yen¥cent¢sect§deg°plusmn±times×divide÷middot·bull•laquo«raquo»";

/// The HTML entities decoding knows by name.
pub fn named_entity(name: &str) -> Option<char> {
    let name = name.to_ascii_lowercase();
    // Each name is followed by its one character, which is not a lower-case ASCII letter.
    let mut rest = NAMED;
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_lowercase())?;
        let c = rest[end..].chars().next()?;
        if rest[..end] == name {
            return Some(c);
        }
        rest = &rest[end + c.len_utf8()..];
    }
    None
}

pub fn escape_html(text: &str) -> String {
    each(text, |c, out| match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#39;"),
        _ => out.push(c),
    })
}

/// The bytes of base64 text, padding or not, spaces aside. `url` is the URL-safe alphabet.
pub fn base64_bytes(text: &str, url: bool) -> Option<Vec<u8>> {
    if url && text.contains(['+', '/']) {
        return None;
    }
    let clean: String = text
        .chars()
        .filter(|c| !crate::calc::js_space(*c))
        .map(|c| match c {
            '-' if url => '+',
            '_' if url => '/',
            c => c,
        })
        .collect();
    let body = clean.trim_end_matches('=');
    if clean.len() - body.len() > 2 || body.len() % 4 == 1 {
        return None;
    }
    let (mut bits, mut value) = (0, 0u32);
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for c in body.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        value = (value << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    // As `atob`: padding only where it fills a group of four.
    (clean.len() == body.len() || clean.len().is_multiple_of(4)).then_some(out)
}

pub fn base64(bytes: &[u8], url: bool) -> String {
    let alphabet: &[u8; 64] = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(alphabet[((n >> (18 - 6 * i)) & 63) as usize]));
            } else if !url {
                out.push('=');
            }
        }
    }
    out
}

pub fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    let clean: String = text
        .replace("0x", "")
        .replace("0X", "")
        .chars()
        .filter(|&c| !crate::calc::js_space(c) && !matches!(c, ',' | ':' | '-'))
        .collect();
    if !clean.len().is_multiple_of(2) || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..clean.len()).step_by(2).map(|i| u8::from_str_radix(&clean[i..i + 2], 16).ok()).collect()
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (i, byte) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    out
}

/// Whether decoded text reads as text: something, with no control characters but the usual spaces, and no U+FFFD.
pub fn looks_like_text(text: &str) -> bool {
    !text.is_empty()
        && !text.chars().any(
            |c| matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{fffd}'),
        )
}

/// What an encoded text may be, the likeliest first (`detectEncoding`). `input` is trimmed.
pub fn candidates(input: &str) -> Vec<&'static str> {
    let b = input.as_bytes();
    let mut out = Vec::new();
    // `&name;` or a numbered one.
    let entity = input.split('&').skip(1).any(|rest| {
        rest.split_once(';').is_some_and(|(body, _)| {
            let number = body.strip_prefix('#').map(|n| n.strip_prefix(['x', 'X']).map_or((n, 10), |h| (h, 16)));
            match number {
                Some((digits, radix)) => !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)),
                None => !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphabetic()),
            }
        })
    });
    if entity {
        out.push("html");
    }
    if b.windows(3).any(|w| w[0] == b'%' && w[1].is_ascii_hexdigit() && w[2].is_ascii_hexdigit()) {
        out.push("url");
    }
    if hex_shaped(input) {
        out.push("hex");
    }
    if b.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        && b.iter().any(|&c| c == b'-' || c == b'_')
    {
        out.push("base64url");
    }
    out.push("base64");
    out
}

/// Pairs of hex digits, each maybe after `0x`, with separators between.
fn hex_shaped(input: &str) -> bool {
    let mut rest = input;
    loop {
        rest = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")).unwrap_or(rest);
        match rest.get(..2) {
            Some(pair) if pair.bytes().all(|b| b.is_ascii_hexdigit()) => rest = &rest[2..],
            _ => return false,
        }
        if rest.is_empty() {
            return true;
        }
        rest = rest.trim_start_matches(|c: char| crate::calc::js_space(c) || matches!(c, ',' | ':' | '-'));
    }
}
