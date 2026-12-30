//! The course (`lib/rmhtype/lessons.ts`, `layouts.ts`). The lessons of every layout are a table.

use super::{COURSES, Lesson, PLACES, ROWS, WORDS, of};

pub const PRACTICE_ID: &str = "practice";

pub fn course(layout: &str) -> &'static [Lesson] {
    of(&COURSES, layout).0
}

/// `layoutOfLessonId`.
pub fn layout_of(id: &str) -> &'static str {
    [("az-", "azerty"), ("dv-", "dvorak"), ("cm-", "colemak")]
        .iter()
        .find(|(prefix, _)| id.starts_with(prefix))
        .map_or("qwerty", |(_, layout)| layout)
}

pub fn by_id(id: &str) -> Option<&'static Lesson> {
    course(layout_of(id)).iter().find(|lesson| &*lesson.id == id)
}

/// `unitsNotInCourse`.
pub fn missing_units(layout: &str) -> &'static [u32] {
    if layout == "azerty" { &[5, 6] } else { &[] }
}

pub fn stars_for(wpm: f64, accuracy: f64, lesson: &Lesson) -> u32 {
    if !wpm.is_finite() || !accuracy.is_finite() || accuracy < f64::from(lesson.targets.accuracy) {
        return 0;
    }
    let (one, two, three) = lesson.targets.wpm;
    [one, two, three].iter().filter(|&&target| wpm >= f64::from(target)).count() as u32
}

/// `recommendedNext`: the first lesson with no star, then the first without all three.
pub fn recommended(stars: impl Fn(&str) -> u32, layout: &str) -> Option<&'static str> {
    let lessons = course(layout);
    let first = lessons.iter().find(|l| stars(&l.id) < 1);
    first.or_else(|| lessons.iter().find(|l| stars(&l.id) < 3)).map(|l| &*l.id)
}

/// `locate`: row, column and whether Shift is held.
pub fn locate(layout: &str, c: char) -> Option<(u8, u8, bool)> {
    let mut buffer = [0; 4];
    let c: &str = c.encode_utf8(&mut buffer);
    of(&PLACES, layout).iter().find(|place| &*place.0 == c).map(|place| (place.1, place.2, place.3))
}

pub fn rows(layout: &str) -> &'static [kit::data::Text] {
    of(&ROWS, layout).0
}

/// `baseKeyOn`: the unshifted key a character is struck on.
pub fn base_key(layout: &str, c: char) -> Option<char> {
    let (row, col, _) = locate(layout, c)?;
    rows(layout).get(usize::from(row))?.chars().nth(usize::from(col))
}

pub const FINGERS: [&str; 9] = [
    "left-pinky",
    "left-ring",
    "left-middle",
    "left-index",
    "right-index",
    "right-middle",
    "right-ring",
    "right-pinky",
    "thumb",
];
const BY_COLUMN: [usize; 10] = [0, 1, 2, 3, 3, 4, 4, 5, 6, 7];

/// `fingerForOn`, as a place in [`FINGERS`].
pub fn finger(layout: &str, c: char) -> Option<usize> {
    if c == ' ' {
        return Some(8);
    }
    let (_, col, _) = locate(layout, c)?;
    Some(BY_COLUMN.get(usize::from(col)).copied().unwrap_or(7))
}

pub fn needs_shift(layout: &str, c: char) -> bool {
    locate(layout, c).is_some_and(|place| place.2)
}

/// `shiftFingerForOn`: the other hand's little finger.
pub fn shift_finger(layout: &str, c: char) -> Option<usize> {
    let finger = finger(layout, c).filter(|_| needs_shift(layout, c))?;
    Some(if finger < 4 { 7 } else { 0 })
}

struct Dice(i32);

impl Dice {
    fn next(&mut self) -> f64 {
        kit::js::mulberry32(&mut self.0)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64).floor() as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    fn shuffle<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut out = items.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.below(i + 1);
            out.swap(i, j);
        }
        out
    }
}

fn letter_groups(lesson: &Lesson, dice: &mut Dice, count: usize) -> Vec<String> {
    let focus: Vec<&str> = lesson.focus_keys.iter().map(|k| &**k).collect();
    let spread: Vec<&str> = lesson.allowed_keys.iter().map(|k| &**k).collect();
    let mut deck: Vec<&str> = Vec::new();
    let guaranteed = focus.len().div_ceil(3);
    let mut draw = |dice: &mut Dice| {
        if deck.is_empty() {
            deck = dice.shuffle(&focus);
        }
        deck.pop().unwrap_or_default()
    };
    (0..count)
        .map(|i| {
            if i < guaranteed {
                return (0..3).map(|_| draw(dice)).collect();
            }
            let length = 2 + dice.below(3);
            (0..length).map(|_| if dice.next() < 0.75 { draw(dice) } else { *dice.pick(&spread) }).collect()
        })
        .collect()
}

fn usable_words(allowed: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in WORDS.iter().filter(|word| !word.is_empty()) {
        let lower = word.to_lowercase();
        let mut letters = lower.chars();
        let capital: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
        for form in [lower, capital] {
            let mut buffer = [0; 4];
            if form.chars().all(|c| allowed.contains(&&*c.encode_utf8(&mut buffer))) && !out.contains(&form) {
                out.push(form);
            }
        }
    }
    out
}

fn number_token(lesson: &Lesson, dice: &mut Dice) -> String {
    let digit = |key: &&str| key.len() == 1 && key.as_bytes()[0].is_ascii_digit();
    let digits: Vec<&str> = lesson.allowed_keys.iter().map(|k| &**k).filter(digit).collect();
    let focus: Vec<&str> = lesson.focus_keys.iter().map(|k| &**k).filter(digit).collect();
    let length = 2 + dice.below(2);
    (0..length).map(|i| *dice.pick(if i == 0 && !focus.is_empty() { &focus } else { &digits })).collect()
}

fn decorate(words: Vec<String>, lesson: &Lesson, index: usize, dice: &mut Dice) -> String {
    let has = |key: &str| lesson.focus_keys.iter().any(|k| &**k == key);
    let mut parts = words;
    if has("-") && parts.len() >= 2 {
        let joined = [&parts[0], "-", &parts[1]].concat();
        parts.splice(0..2, [joined]);
    }
    if has("/") && parts.len() >= 2 {
        let n = parts.len();
        let joined = [&parts[n - 2], "/", &parts[n - 1]].concat();
        parts.splice(n - 2.., [joined]);
    }
    if parts.is_empty() {
        parts.push("undefined".into());
    }
    if has("'") {
        parts[0] = ["'", &parts[0], "'"].concat();
    }
    if has("\"") && parts.len() >= 2 {
        parts[1] = ["\"", &parts[1], "\""].concat();
    }
    if has("(") && has(")") {
        let last = parts.len() - 1;
        parts[last] = ["(", &parts[last], ")"].concat();
    }
    if has(",") {
        parts[0].push(',');
    } else if has(":") {
        parts[0].push(':');
    }
    if lesson.focus_keys.iter().any(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_digit()) {
        parts.push(number_token(lesson, dice));
    }
    let ends: Vec<&str> = [".", "?", "!"].into_iter().filter(|mark| has(mark)).collect();
    let mut text = parts.join(" ");
    if !ends.is_empty() {
        text.push_str(ends[index % ends.len()]);
    }
    text
}

/// `drillFor`: the same lesson and seed give the same drill.
pub fn drill(lesson: &Lesson, seed: f64) -> String {
    let dice = &mut Dice(seed as u32 as i32);
    let allowed: Vec<&str> = lesson.allowed_keys.iter().map(|k| &**k).collect();
    let words = usable_words(&allowed);
    let focused = |word: &&String| {
        word.chars().any(|c| lesson.focus_keys.iter().any(|k| k.chars().eq([c])))
    };
    let focus_words: Vec<String> = words.iter().filter(focused).cloned().collect();
    let have_words = words.len() >= 3;
    let groups = 14.min(lesson.focus_keys.len().div_ceil(2) + 4);
    let mut sections = vec![letter_groups(lesson, dice, if have_words { groups } else { groups * 2 }).join(" ")];
    if have_words {
        let preferred = if focus_words.len() >= 3 { &focus_words } else { &words };
        let draw = |dice: &mut Dice, count: usize| {
            let mut out = dice.shuffle(preferred);
            out.extend(dice.shuffle(&words));
            out.truncate(count);
            out
        };
        sections.push(draw(dice, 8).join(" "));
        let phrases: Vec<String> = (0..3)
            .map(|i| {
                let drawn = draw(dice, 3 + i % 2);
                decorate(drawn, lesson, i, dice)
            })
            .collect();
        sections.push(phrases.join(" "));
    }
    sections.join(" ")
}
