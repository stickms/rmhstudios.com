//! `lib/toolbox/{ciphers,diff,typing}.ts`. The text cleaner and the keyword counter are the browser's own regular
//! expressions and collation, and are not here.

use super::super::js_space;

const MORSE: [(char, &str); 54] = [
    ('A', ".-"),
    ('B', "-..."),
    ('C', "-.-."),
    ('D', "-.."),
    ('E', "."),
    ('F', "..-."),
    ('G', "--."),
    ('H', "...."),
    ('I', ".."),
    ('J', ".---"),
    ('K', "-.-"),
    ('L', ".-.."),
    ('M', "--"),
    ('N', "-."),
    ('O', "---"),
    ('P', ".--."),
    ('Q', "--.-"),
    ('R', ".-."),
    ('S', "..."),
    ('T', "-"),
    ('U', "..-"),
    ('V', "...-"),
    ('W', ".--"),
    ('X', "-..-"),
    ('Y', "-.--"),
    ('Z', "--.."),
    ('0', "-----"),
    ('1', ".----"),
    ('2', "..---"),
    ('3', "...--"),
    ('4', "....-"),
    ('5', "....."),
    ('6', "-...."),
    ('7', "--..."),
    ('8', "---.."),
    ('9', "----."),
    ('.', ".-.-.-"),
    (',', "--..--"),
    ('?', "..--.."),
    ('\'', ".----."),
    ('!', "-.-.--"),
    ('/', "-..-."),
    ('(', "-.--."),
    (')', "-.--.-"),
    ('&', ".-..."),
    (':', "---..."),
    (';', "-.-.-."),
    ('=', "-...-"),
    ('+', ".-.-."),
    ('-', "-....-"),
    ('_', "..--.-"),
    ('"', ".-..-."),
    ('$', "...-..-"),
    ('@', ".--.-."),
];

const NATO: [&str; 36] = [
    "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima",
    "Mike", "November", "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango", "Uniform", "Victor", "Whiskey", "X-ray",
    "Yankee", "Zulu", "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
];

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(js_space).filter(|word| !word.is_empty())
}

/// Each word's letters that `of` knows, the words joined by `between`.
fn spell(text: &str, between: &str, of: impl Fn(char) -> Option<&'static str>) -> String {
    let upper = text.to_uppercase();
    let spelled: Vec<String> = words(&upper)
        .map(|word| word.chars().filter_map(&of).collect::<Vec<_>>().join(" "))
        .filter(|word| !word.is_empty())
        .collect();
    spelled.join(between)
}

pub fn to_morse(text: &str) -> String {
    spell(text, " / ", |c| MORSE.iter().find(|(m, _)| *m == c).map(|(_, code)| *code))
}

pub fn to_nato(text: &str) -> String {
    spell(text, "\n", |c| {
        let at = match c {
            'A'..='Z' => c as usize - 'A' as usize,
            '0'..='9' => 26 + c as usize - '0' as usize,
            _ => return None,
        };
        Some(NATO[at])
    })
}

/// None when some of it is not Morse.
pub fn from_morse(code: &str) -> Option<String> {
    let clean: String = code
        .chars()
        .map(|c| match c {
            '·' | '•' => '.',
            '−' | '–' | '—' | '_' => '-',
            c => c,
        })
        .collect();
    // Words are parted by a slash, or by three spaces or more.
    let mut groups: Vec<Vec<&str>> = vec![Vec::new()];
    let trimmed = clean.trim_matches(js_space);
    let mut rest = trimmed;
    while !rest.is_empty() {
        let gap = rest.len() - rest.trim_start_matches(|c| js_space(c) || c == '/').len();
        let (between, after) = rest.split_at(gap);
        if between.contains('/') {
            for _ in between.matches('/') {
                groups.push(Vec::new());
            }
        } else if between.chars().count() >= 3 {
            groups.push(Vec::new());
        }
        let end = after.find(|c| js_space(c) || c == '/').unwrap_or(after.len());
        let (letter, next) = after.split_at(end);
        if !letter.is_empty() {
            groups.last_mut()?.push(letter);
        }
        rest = next;
    }
    let out: Option<Vec<String>> = groups
        .iter()
        .map(|letters| {
            letters.iter().map(|letter| MORSE.iter().find(|(_, code)| code == letter).map(|(c, _)| *c)).collect()
        })
        .collect();
    Some(out?.join(" "))
}

fn shift_letter(c: char, shift: i64) -> char {
    let turn = |base: u8| char::from(base + (i64::from(c as u8 - base) + shift).rem_euclid(26) as u8);
    match c {
        'A'..='Z' => turn(b'A'),
        'a'..='z' => turn(b'a'),
        c => c,
    }
}

pub fn caesar(text: &str, shift: f64) -> String {
    let shift = if shift.is_finite() { (shift % 26.0) as i64 } else { 0 };
    text.chars().map(|c| shift_letter(c, shift)).collect()
}

pub fn atbash(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'A'..='Z' => char::from(b'Z' - (c as u8 - b'A')),
            'a'..='z' => char::from(b'z' - (c as u8 - b'a')),
            c => c,
        })
        .collect()
}

/// None when the key has no letter.
pub fn vigenere(text: &str, key: &str, decrypt: bool) -> Option<String> {
    let shifts: Vec<i64> =
        key.to_uppercase().chars().filter(char::is_ascii_uppercase).map(|c| i64::from(c as u8 - b'A')).collect();
    let mut i = 0;
    (!shifts.is_empty()).then(|| {
        text.chars()
            .map(|c| {
                if !c.is_ascii_alphabetic() {
                    return c;
                }
                let s = shifts[i % shifts.len()];
                i += 1;
                shift_letter(c, if decrypt { -s } else { s })
            })
            .collect()
    })
}

pub fn split_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.strip_suffix('\n').unwrap_or(&text).split('\n').map(str::to_owned).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Equal,
    Insert,
    Delete,
}

pub struct Line {
    pub op: Op,
    pub text: String,
    pub old: Option<usize>,
    pub new: Option<usize>,
}

fn normalise(line: &str, spaces: bool, case: bool) -> String {
    let out = if spaces { words(line).collect::<Vec<_>>().join(" ") } else { line.to_owned() };
    if case { out.to_lowercase() } else { out }
}

/// Myers' shortest edit script.
pub fn diff_lines(a: &[String], b: &[String], spaces: bool, case: bool) -> Vec<Line> {
    let na: Vec<String> = a.iter().map(|l| normalise(l, spaces, case)).collect();
    let nb: Vec<String> = b.iter().map(|l| normalise(l, spaces, case)).collect();
    let (n, m) = (na.len() as isize, nb.len() as isize);
    // Only the diagonals in reach are kept of each round, -d..=d.
    let at = |row: &[isize], reach: isize, k: isize| {
        if k < -reach || k > reach { 0 } else { row[(k + reach) as usize] }
    };
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut v: Vec<isize> = vec![0];
    'outer: for d in 0..=n + m {
        trace.push(v.clone());
        let reach = d - 1;
        let mut next = vec![0; (2 * d + 1) as usize];
        for k in (-d..=d).step_by(2) {
            let down = k == -d || (k != d && at(&v, reach, k - 1) < at(&v, reach, k + 1));
            let mut x = if down { at(&v, reach, k + 1) } else { at(&v, reach, k - 1) + 1 };
            let mut y = x - k;
            while x < n && y < m && y >= 0 && na[x as usize] == nb[y as usize] {
                x += 1;
                y += 1;
            }
            next[(k + d) as usize] = x;
            if x >= n && y >= m {
                trace.push(next);
                break 'outer;
            }
        }
        v = next;
    }

    let mut out = Vec::new();
    let (mut x, mut y) = (n, m);
    let text = |list: &[String], at: isize| usize::try_from(at).ok().and_then(|i| list.get(i)).cloned();
    for d in (0..trace.len() as isize - 1).rev() {
        let row = &trace[d as usize];
        let reach = (row.len() as isize - 1) / 2;
        let k = x - y;
        let down = k == -d || (k != d && at(row, reach, k - 1) < at(row, reach, k + 1));
        let prev_k = if down { k + 1 } else { k - 1 };
        let prev_x = at(row, reach, prev_k);
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            out.push(Line {
                op: Op::Equal,
                text: text(b, y - 1).unwrap_or_default(),
                old: Some(x as usize),
                new: Some(y as usize),
            });
            x -= 1;
            y -= 1;
        }
        if d > 0 {
            out.push(if down {
                Line { op: Op::Insert, text: text(b, y - 1).unwrap_or_default(), old: None, new: Some(y as usize) }
            } else {
                Line { op: Op::Delete, text: text(a, x - 1).unwrap_or_default(), old: Some(x as usize), new: None }
            });
        }
        x = prev_x;
        y = prev_y;
    }
    out.reverse();
    out
}

/// Added, removed and unchanged.
pub fn summarise(lines: &[Line]) -> (usize, usize, usize) {
    let of = |op| lines.iter().filter(|line| line.op == op).count();
    (of(Op::Insert), of(Op::Delete), of(Op::Equal))
}

pub fn unified_diff(lines: &[Line]) -> String {
    let context = 3;
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    for (i, _) in lines.iter().enumerate().filter(|(_, line)| line.op != Op::Equal) {
        let lo = i.saturating_sub(context);
        let hi = (lines.len() - 1).min(i + context);
        match hunks.last_mut() {
            Some(last) if lo <= last.1 + 1 => last.1 = hi,
            _ => hunks.push((lo, hi)),
        }
    }
    if hunks.is_empty() {
        return String::new();
    }
    let mut out = vec!["--- a".to_owned(), "+++ b".to_owned()];
    for (lo, hi) in hunks {
        let slice = &lines[lo..=hi];
        let (mut old_start, mut new_start) = (0, 0);
        for i in (0..=lo).rev() {
            let line = &lines[i];
            if let (0, Some(old)) = (old_start, line.old) {
                old_start = old + usize::from(i != lo);
            }
            if let (0, Some(new)) = (new_start, line.new) {
                new_start = new + usize::from(i != lo);
            }
            if old_start > 0 && new_start > 0 {
                break;
            }
        }
        let old_count = slice.iter().filter(|l| l.op != Op::Insert).count();
        let new_count = slice.iter().filter(|l| l.op != Op::Delete).count();
        if old_start == 0 && old_count > 0 {
            old_start = 1;
        }
        if new_start == 0 && new_count > 0 {
            new_start = 1;
        }
        if old_count == 0 {
            old_start = old_start.saturating_sub(1);
        }
        if new_count == 0 {
            new_start = new_start.saturating_sub(1);
        }
        out.push(format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@"));
        for line in slice {
            let mark = match line.op {
                Op::Insert => '+',
                Op::Delete => '-',
                Op::Equal => ' ',
            };
            out.push(format!("{mark}{}", line.text));
        }
    }
    out.join("\n")
}

pub const PASSAGES: [&str; 7] = [
    "The quick brown fox jumps over the lazy dog while the morning sun climbs slowly above the quiet hills.",
    "A good tool does one thing well, stays out of your way, and is simple enough that you can explain it to a friend in a sentence.",
    "Typing is mostly rhythm. Keep your eyes on the words, let your fingers find their places, and do not stop to fix every small slip.",
    "Rain tapped on the window as she wrote the last line of the letter, folded it twice, and set it beside the cold cup of tea.",
    "Every system has edges. The careful engineer finds them early, writes them down, and tests the places where two good ideas meet.",
    "The market opens at dawn: bread still warm, oranges stacked in pyramids, and a man calling out prices to no one in particular.",
    "Maps are promises about the ground. When the road and the map disagree, trust the road, then go and correct the map.",
];

pub const COMMON: &str = "the of and to in is you that it he was for on are as with his they at be this from have or by one had not but what all were we when your can said there use an each which she do how their if will up other about out many then them these so some her would make like him into time has look two more write go see number no way could people my than first water been call who oil its now find long down day did get come made may part";

pub struct Typed {
    pub errors: usize,
    pub wpm: f64,
    pub raw_wpm: f64,
    pub accuracy: f64,
}

/// What has been typed against `target`, after `ms`.
pub fn typing_result(target: &str, typed: &str, ms: f64) -> Typed {
    let target: Vec<u16> = target.encode_utf16().collect();
    let typed: Vec<u16> = typed.encode_utf16().collect();
    let correct = typed.iter().enumerate().filter(|(i, c)| target.get(*i) == Some(c)).count();
    let minutes = ms.max(1.0) / 60_000.0;
    Typed {
        errors: typed.len() - correct,
        wpm: correct as f64 / 5.0 / minutes,
        raw_wpm: typed.len() as f64 / 5.0 / minutes,
        accuracy: if typed.is_empty() { 100.0 } else { correct as f64 / typed.len() as f64 * 100.0 },
    }
}
