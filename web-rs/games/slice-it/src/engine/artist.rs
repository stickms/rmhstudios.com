//! L15: artist identity (`artist.ts`), what the screens need: the key of a display name, the artist page's address.
//!
//! Script makes the key with `normalize('NFKD')`, which Rust has not. The letters that are likely in a name are folded
//! by the tables here: Latin (with Vietnamese), Greek, Cyrillic, Japanese kana, Korean and full-width forms. A name in
//! another script, or with rare compatibility signs, can get another key than the server's: where a row carries
//! `artistKey`, use that one.

pub const ARTIST_KEY_MAX: usize = 200;

/// For each run of characters from the first: what each is without its marks, or itself.
static FOLDS: &[(u32, &str)] = &[
    (
        0xc0,
        "AAAAAAÆCEEEEIIIIÐNOOOOO\u{d7}ØUUUUYÞßaaaaaaæceeeeiiiiðnooooo\u{f7}øuuuuyþyAaAaAaCcCcCcCcDdĐđEeEeEeEeEeGgGgGgGgHhĦħIiIiIiIiIıĲĳJjKkĸLlLlLlĿŀŁłNnNnNnŉŊŋOoOoOoŒœRrRrRrSsSsSsSsTtTtŦŧUuUuUuUuUuUuWwYyYZzZzZzs",
    ),
    (0x1a0, "OoƢƣƤƥƦƧƨƩƪƫƬƭƮUu"),
    (0x386, "Α\u{b7}ΕΗΙ\u{38b}Ο\u{38d}ΥΩιΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡ\u{3a2}ΣΤΥΦΧΨΩΙΥαεηιυαβγδεζηθικλμνξοπρςστυφχψωιυουω"),
    (0x400, "ЕЕЂГЄЅІІЈЉЊЋКИУЏАБВГДЕЖЗИИКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзииклмнопрстуфхцчшщъыьэюяееђгєѕііјљњћкиуџ"),
    (
        0x1e00,
        "AaBbBbBbCcDdDdDdDdDdEeEeEeEeEeFfGgHhHhHhHhHhIiIiKkKkKkLlLlLlLlMmMmMmNnNnNnNnOoOoOoOoPpPpRrRrRrRrSsSsSsSsSsTtTtTtTtUuUuUuUuUuVvVvWwWwWwWwWwXxXxYyZzZzZzhtwyẚsẜẝẞẟAaAaAaAaAaAaAaAaAaAaAaAaEeEeEeEeEeEeEeEeIiIiOoOoOoOoOoOoOoOoOoOoOoOoUuUuUuUuUuUuUuYyYyYyYy",
    ),
    (
        0x3041,
        "ぁあぃいぅうぇえぉおかかききくくけけここささししすすせせそそたたちちっつつててととなにぬねのはははひひひふふふへへへほほほまみむめもゃやゅゆょよらりるれろゎわゐゑをんうゕゖ\u{3097}\u{3098}\u{3099}\u{309a}  ゝゝゟ\u{30a0}ァアィイゥウェエォオカカキキククケケココササシシススセセソソタタチチッツツテテトトナニヌネノハハハヒヒヒフフフヘヘヘホホホマミムメモャヤュユョヨラリルレロヮワヰヱヲンウヵヶワヰヱヲ\u{30fb}ーヽヽヿ",
    ),
];

/// Appends what `c` decomposes to, its combining marks left out.
fn decompose(c: char, out: &mut String) {
    let n = u32::from(c);
    match n {
        // Combining marks: Latin's and kana's.
        0x300..=0x36f | 0x3099..=0x309a => return,
        // A Korean syllable is its two or three letters.
        0xac00..=0xd7a3 => {
            let at = n - 0xac00;
            out.extend(char::from_u32(0x1100 + at / 588));
            out.extend(char::from_u32(0x1161 + at % 588 / 28));
            if at % 28 > 0 {
                out.extend(char::from_u32(0x11a7 + at % 28));
            }
            return;
        }
        0xff01..=0xff5e => return out.extend(char::from_u32(n - 0xfee0)),
        0x3000 | 0xa0 => return out.push(' '),
        _ => {}
    }
    let plain = match c {
        'ª' => "a",
        'º' => "o",
        '²' => "2",
        '³' => "3",
        '¹' => "1",
        'µ' => "μ",
        '¼' => "14",
        '½' => "12",
        '¾' => "34",
        'Ĳ' => "IJ",
        'ĳ' => "ij",
        'Ŀ' => "L",
        'ŀ' => "l",
        'ŉ' => "ʼn",
        _ => "",
    };
    if !plain.is_empty() {
        return out.push_str(plain);
    }
    let folded = FOLDS.iter().find_map(|(from, run)| n.checked_sub(*from).and_then(|at| run.chars().nth(at as usize)));
    out.push(folded.unwrap_or(c));
}

/// `\s` of a script's regular expression.
fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// Where a collaboration starts: a space, a bracket or none, "feat.", "with", "x" and the like, and a space.
fn featuring(name: &str) -> Option<usize> {
    const WORDS: [&str; 10] = ["feat.", "feat", "ft.", "ft", "featuring", "with", "w/", "vs.", "vs", "x"];
    for (at, c) in name.char_indices() {
        if !space(c) {
            continue;
        }
        let mut rest = &name[at + c.len_utf8()..];
        rest = rest.strip_prefix(['(', '[']).unwrap_or(rest).trim_start_matches(space);
        for word in WORDS {
            let Some(head) = rest.get(..word.len()) else { continue };
            if !head.eq_ignore_ascii_case(word) {
                continue;
            }
            let after = &rest[word.len()..];
            let tail = after.trim_start_matches(space);
            // Nothing after it may break the line, as `.*$` cannot pass one.
            if tail.len() < after.len() && !tail.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                return Some(at);
            }
        }
    }
    None
}

/// The vowel signs and points that Rust counts as letters and `\p{L}` does not.
fn mark(c: char) -> bool {
    let n = u32::from(c);
    match n {
        0x591..=0x5c7 | 0x610..=0x61a | 0x64b..=0x65f | 0x670 | 0x6d6..=0x6dc => true,
        // The Indic blocks are laid out alike.
        0x900..=0xd7f => matches!(n % 0x80, 0x00..=0x03 | 0x3a..=0x3c | 0x3e..=0x4f | 0x51..=0x57 | 0x62..=0x63),
        0xe31 | 0xe34..=0xe3a | 0xe47..=0xe4e => true,
        _ => false,
    }
}

/// The grouping key of a display artist, or None when nothing is left to group on.
pub fn artist_key_of(artist: &str) -> Option<String> {
    let mut plain = String::with_capacity(artist.len());
    for c in artist.chars() {
        decompose(c, &mut plain);
    }
    let end = featuring(&plain).unwrap_or(plain.len());
    let mut units = 0;
    let key: String = plain[..end]
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() && !mark(*c))
        .take_while(|c| {
            units += c.len_utf16();
            units <= ARTIST_KEY_MAX
        })
        .collect();
    (!key.is_empty()).then_some(key)
}

/// `encodeURIComponent`.
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 15] {
                out.push(char::from(b"0123456789ABCDEF"[usize::from(half)]));
            }
        }
    }
    out
}

/// The in-game artist page for a key.
pub fn artist_path(key: &str) -> String {
    ["/slice-it/artist/", &encode_uri_component(key)].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_those_of_script() {
        assert_eq!(artist_key_of("Mother 3").as_deref(), Some("mother3"));
        assert_eq!(artist_key_of("Björk feat. Thom").as_deref(), Some("bjork"));
        assert_eq!(artist_key_of("  ***  "), None);
        assert_eq!(artist_key_of("Feature").as_deref(), Some("feature"));
    }
}
