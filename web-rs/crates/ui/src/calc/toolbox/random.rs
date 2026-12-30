//! The tools that draw (`lib/toolbox/{random,dice,coin,picker,ids}.ts`). Randomness comes from a source of 32-bit
//! words: the browser's `crypto` in the page, a seeded one in the tests.

pub type Words<'a> = &'a mut dyn FnMut() -> u32;

/// Uniform in `0..max`, by rejection. `max` is 1 to 2^32.
pub fn int(max: u64, words: Words) -> u64 {
    const RANGE: u64 = 1 << 32;
    let limit = RANGE - RANGE % max.max(1);
    loop {
        let word = u64::from(words());
        if word < limit {
            return word % max.max(1);
        }
    }
}

pub fn shuffle<T>(items: &mut [T], words: Words) {
    for i in (1..items.len()).rev() {
        let j = int(i as u64 + 1, words) as usize;
        items.swap(i, j);
    }
}

pub const MAX_DICE: u64 = 1000;
pub const MAX_SIDES: u64 = 10_000;
const MAX_TERMS: usize = 20;
const MAX_EXPLOSIONS: usize = 100;

/// `sides` 0 is a constant, whose value is `count`.
#[derive(Clone, Copy, Debug)]
pub struct Term {
    pub minus: bool,
    pub count: u64,
    pub sides: u64,
    /// `kh`, `kl`, `dh` or `dl` and how many.
    pub keep: Option<(&'static str, u64)>,
    pub explode: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    Empty,
    Syntax,
    TooManyDice,
    TooManySides,
    TooManyTerms,
    BadKeep,
}

/// Every character a digit, and at least one. More than fits counts as the most there is.
fn whole(s: &str) -> Option<u64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().unwrap_or(u64::MAX))
}

fn term(body: &str, minus: bool) -> Result<Term, Fault> {
    let Some((count, rest)) = body.split_once('d') else {
        let count = whole(body).ok_or(Fault::Syntax)?;
        return Ok(Term { minus, count, sides: 0, keep: None, explode: false });
    };
    let count = if count.is_empty() { 1 } else { whole(count).ok_or(Fault::Syntax)? };
    let (mut rest, explode) = match rest.strip_suffix('!') {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    let mut keep = None;
    for mode in ["kh", "kl", "dh", "dl"] {
        if let Some((sides, n)) = rest.split_once(mode) {
            (rest, keep) = (sides, Some((mode, whole(n).ok_or(Fault::Syntax)?)));
            break;
        }
    }
    let sides = if rest == "%" { 100 } else { whole(rest).ok_or(Fault::Syntax)? };
    if !(1..=MAX_DICE).contains(&count) {
        return Err(Fault::TooManyDice);
    }
    if !(2..=MAX_SIDES).contains(&sides) {
        return Err(Fault::TooManySides);
    }
    if keep.is_some_and(|(mode, n)| n < 1 || n > count || (mode.starts_with('d') && n >= count)) {
        return Err(Fault::BadKeep);
    }
    Ok(Term { minus, count, sides, keep, explode })
}

pub fn parse_dice(input: &str) -> Result<Vec<Term>, Fault> {
    let s: String = input.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return Err(Fault::Empty);
    }
    // Each part is an optional sign and what follows it up to the next one.
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, c) in s.char_indices().skip(1) {
        if c == '+' || c == '-' {
            parts.push(&s[start..at]);
            start = at;
        }
    }
    parts.push(&s[start..]);
    if parts.iter().any(|p| p.trim_start_matches(['+', '-']).is_empty()) {
        return Err(Fault::Syntax);
    }
    if parts.len() > MAX_TERMS {
        return Err(Fault::TooManyTerms);
    }
    parts.iter().map(|p| term(p.strip_prefix(['+', '-']).unwrap_or(p), p.starts_with('-'))).collect()
}

pub struct Die {
    pub faces: Vec<u64>,
    pub value: u64,
    pub kept: bool,
}

pub struct Rolled {
    pub dice: Vec<Die>,
    pub subtotal: i64,
}

fn signed(minus: bool, n: u64) -> i64 {
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    if minus { -n } else { n }
}

pub fn roll(terms: &[Term], words: Words) -> (i64, Vec<Rolled>) {
    let mut total: i64 = 0;
    let rolled = terms
        .iter()
        .map(|t| {
            let mut dice = Vec::new();
            for _ in 0..if t.sides == 0 { 0 } else { t.count } {
                let mut faces = vec![int(t.sides, words) + 1];
                while t.explode && faces.last() == Some(&t.sides) && faces.len() <= MAX_EXPLOSIONS {
                    faces.push(int(t.sides, words) + 1);
                }
                dice.push(Die { value: faces.iter().sum(), faces, kept: true });
            }
            if let Some((mode, n)) = t.keep {
                let mut order: Vec<usize> = (0..dice.len()).collect();
                order.sort_by_key(|&i| (dice[i].value, i));
                let n = n as usize;
                let len = order.len();
                let kept = match mode {
                    "kh" => &order[len - n..],
                    "kl" => &order[..n],
                    "dh" => &order[..len - n],
                    _ => &order[n..],
                };
                dice.iter_mut().for_each(|d| d.kept = false);
                for &i in kept {
                    dice[i].kept = true;
                }
            }
            let sum = if t.sides == 0 { t.count } else { dice.iter().filter(|d| d.kept).map(|d| d.value).sum() };
            let subtotal = signed(t.minus, sum);
            total = total.saturating_add(subtotal);
            Rolled { dice, subtotal }
        })
        .collect();
    (total, rolled)
}

/// The least and most it can come to; no most when a die can roll again.
pub fn range(terms: &[Term]) -> (f64, f64) {
    let (mut min, mut max) = (0.0, 0.0);
    for t in terms {
        let (lo, hi) = if t.sides == 0 {
            (t.count as f64, t.count as f64)
        } else {
            let kept = match t.keep {
                None => t.count,
                Some(("kh" | "kl", n)) => n,
                Some((_, n)) => t.count - n,
            };
            (kept as f64, if t.explode { f64::INFINITY } else { (kept * t.sides) as f64 })
        };
        if t.minus {
            min -= hi;
            max -= lo;
        } else {
            min += lo;
            max += hi;
        }
    }
    (min, max)
}

/// None when dice are kept or roll again.
pub fn average(terms: &[Term]) -> Option<f64> {
    terms.iter().try_fold(0.0, |sum, t| {
        let sign = if t.minus { -1.0 } else { 1.0 };
        if t.sides == 0 {
            Some(sum + sign * t.count as f64)
        } else {
            (t.keep.is_none() && !t.explode).then(|| sum + (sign * t.count as f64 * (t.sides + 1) as f64) / 2.0)
        }
    })
}

/// The expression written out in full.
pub fn format_term(t: &Term, first: bool) -> String {
    let sign = if t.minus {
        "-"
    } else if first {
        ""
    } else {
        "+"
    };
    let mut out = [sign, &t.count.to_string()].concat();
    if t.sides > 0 {
        out.push('d');
        out.push_str(&t.sides.to_string());
        if let Some((mode, n)) = t.keep {
            out.push_str(mode);
            out.push_str(&n.to_string());
        }
        if t.explode {
            out.push('!');
        }
    }
    out
}

pub fn format_dice(terms: &[Term]) -> String {
    terms.iter().enumerate().map(|(i, t)| format_term(t, i == 0)).collect()
}

/// `true` is heads. 1 to 1000 flips.
pub fn flips(count: f64, words: Words) -> Vec<bool> {
    let n = count.floor().clamp(1.0, 1000.0) as usize;
    (0..n).map(|_| int(2, words) == 0).collect()
}

/// Heads, tails and the longest run of one side.
pub fn tally(flips: &[bool]) -> (usize, usize, usize) {
    let heads = flips.iter().filter(|&&f| f).count();
    let (mut longest, mut run) = (0, 0);
    for (i, f) in flips.iter().enumerate() {
        run = if i > 0 && flips[i - 1] == *f { run + 1 } else { 1 };
        longest = longest.max(run);
    }
    (heads, flips.len() - heads, longest)
}

/// Why numbers cannot be drawn: 0 the range, 1 how many, 2 no repeats.
pub fn numbers(min: f64, max: f64, count: f64, unique: bool, words: Words) -> Result<Vec<f64>, usize> {
    let integer = |n: f64| n.is_finite() && n.fract() == 0.0;
    if !integer(min) || !integer(max) || max < min || max - min + 1.0 > 4_294_967_296.0 {
        return Err(0);
    }
    if !integer(count) || !(1.0..=1000.0).contains(&count) {
        return Err(1);
    }
    let size = (max - min) as u64 + 1;
    let count = count as u64;
    if unique && count > size {
        return Err(2);
    }
    if !unique {
        return Ok((0..count).map(|_| min + int(size, words) as f64).collect());
    }
    // Floyd's: distinct, in the order chosen.
    let mut chosen: Vec<u64> = Vec::new();
    for j in size - count..size {
        let t = int(j + 1, words);
        chosen.push(if chosen.contains(&t) { j } else { t });
    }
    Ok(chosen.into_iter().map(|v| min + v as f64).collect())
}

/// How many teams of at most `size` hold `entries`.
pub fn teams_of(entries: usize, size: usize) -> usize {
    entries.div_ceil(size.max(1))
}

/// Deals shuffled entries round `teams` teams.
pub fn deal<T>(mut entries: Vec<T>, teams: usize, words: Words) -> Vec<Vec<T>> {
    let k = teams.clamp(1, entries.len().max(1));
    shuffle(&mut entries, words);
    let mut out: Vec<Vec<T>> = (0..k).map(|_| Vec::new()).collect();
    for (i, entry) in entries.into_iter().enumerate() {
        out[i % k].push(entry);
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes.iter().flat_map(|b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]]).map(char::from).collect()
}

fn uuid(mut b: [u8; 16], version: u8) -> String {
    b[6] = (b[6] & 0x0f) | (version << 4);
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]].join("-")
}

pub fn uuid_v4(bytes: [u8; 16]) -> String {
    uuid(bytes, 4)
}

pub fn uuid_v7(now: u64, mut bytes: [u8; 16]) -> String {
    bytes[..6].copy_from_slice(&now.to_be_bytes()[2..]);
    uuid(bytes, 7)
}

pub const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn ulid(now: u64, random: [u8; 10]) -> String {
    let mut time = now;
    let mut head = [0u8; 10];
    for slot in head.iter_mut().rev() {
        *slot = CROCKFORD[(time % 32) as usize];
        time /= 32;
    }
    let mut out: String = head.iter().map(|&c| char::from(c)).collect();
    let (mut bits, mut value) = (0u32, 0u32);
    for byte in random {
        value = (value << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            out.push(char::from(CROCKFORD[((value >> (bits - 5)) & 31) as usize]));
            bits -= 5;
        }
        value &= (1 << bits) - 1;
    }
    out
}

pub const NANOID: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";

/// `fill` puts random bytes in the slice. The alphabet has 64 symbols, so no byte is ever refused.
pub fn nanoid(size: usize, mut fill: impl FnMut(&mut [u8])) -> String {
    // The TypeScript's step for this alphabet: it decides which bytes make the ID.
    let mut bytes = vec![0; (1.6 * 63.0 * size as f64 / 64.0).ceil() as usize];
    let mut id = String::with_capacity(size);
    loop {
        fill(&mut bytes);
        for &byte in &bytes {
            id.push(char::from(NANOID[usize::from(byte & 63)]));
            if id.len() == size {
                return id;
            }
        }
    }
}

pub enum Inspected {
    /// Version, variant (0 NCS, 1 RFC, 2 Microsoft, 3 reserved), when it was made, nil (1) or max (2).
    Uuid {
        version: u32,
        variant: usize,
        time: Option<f64>,
        special: u8,
    },
    Ulid(f64),
    Unknown,
}

/// Milliseconds between 15 October 1582 and 1970.
const GREGORIAN_MS: i64 = 12_219_292_800_000;

pub fn inspect(input: &str) -> Inspected {
    let s = input.trim();
    // `8-4-4-4-12`, each dash and each brace there or not.
    let body = s.strip_prefix('{').unwrap_or(s);
    let body = body.strip_suffix('}').unwrap_or(body);
    let mut h = String::new();
    let mut rest = body;
    for (i, len) in [8, 4, 4, 4, 12].into_iter().enumerate() {
        if i > 0 {
            rest = rest.strip_prefix('-').unwrap_or(rest);
        }
        match rest.get(..len).filter(|p| p.bytes().all(|b| b.is_ascii_hexdigit())) {
            Some(part) => h.push_str(&part.to_ascii_lowercase()),
            None => break,
        }
        rest = &rest[len..];
    }
    if h.len() == 32 && rest.is_empty() {
        if h.bytes().all(|b| b == b'0') {
            return Inspected::Uuid { version: 0, variant: 0, time: None, special: 1 };
        }
        if h.bytes().all(|b| b == b'f') {
            return Inspected::Uuid { version: 15, variant: 3, time: None, special: 2 };
        }
        let at = |i: usize| u32::from_str_radix(&h[i..=i], 16).unwrap_or(0);
        let (version, v) = (at(12), at(16));
        let variant = match v {
            0..=7 => 0,
            8..=11 => 1,
            12 | 13 => 2,
            _ => 3,
        };
        let ticks = |a: &str, b: &str, c: &str| {
            let n = u64::from_str_radix(&[a, b, c].concat(), 16).unwrap_or(0);
            (n as i64 / 10_000 - GREGORIAN_MS) as f64
        };
        let time = match version {
            7 => u64::from_str_radix(&h[..12], 16).ok().map(|ms| ms as f64),
            1 => Some(ticks(&h[13..16], &h[8..12], &h[..8])),
            6 => Some(ticks(&h[..12], &h[13..16], "")),
            _ => None,
        };
        return Inspected::Uuid { version, variant, time, special: 0 };
    }
    let upper = s.to_ascii_uppercase();
    if upper.len() == 26 && upper.bytes().all(|c| CROCKFORD.contains(&c)) && upper.as_bytes()[0] <= b'7' {
        let ms = upper
            .bytes()
            .take(10)
            .fold(0u64, |ms, c| ms * 32 + CROCKFORD.iter().position(|&d| d == c).unwrap_or(0) as u64);
        return Inspected::Ulid(ms as f64);
    }
    Inspected::Unknown
}
