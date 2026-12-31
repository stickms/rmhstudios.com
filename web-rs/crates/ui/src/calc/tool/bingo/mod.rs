//! Bingo cards (`lib/toolbox/bingo.ts`): word cards, American 75-ball cards and British 90-ball tickets.
//!
//! A set of cards is a pure function of its setup and seed, so nothing stores the cards. The dealing here is the same
//! sums as the TypeScript (`dealt.json` holds what it deals), so a set made before this page keeps its cards. The order
//! of calls is never derived from the seed: every draw comes from the browser's `crypto`.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod files;
pub mod sync;
pub mod view;

pub const MAX_CARDS: u32 = 200;
pub const MAX_ITEMS: usize = 500;
pub const TITLE_MAX: usize = 80;
pub const HEADER_MAX: usize = 24;
pub const FREE_MAX: usize = 40;
pub const TEXT_MAX: usize = 40_000;
pub const DEFAULT_ACCENT: &str = "#b33507";
/// `BINGO_AI_LIMITS` (`lib/toolbox/bingo-ai.ts`): the server holds the answer to them.
pub const AI_TOPIC_MAX: usize = 300;
pub const AI_ITEM_MAX: usize = 60;
pub const AI_MIN_COUNT: usize = 8;
pub const AI_MAX_COUNT: usize = 75;
pub const AI_EXISTING_MAX: usize = 150;
pub const ID_ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
pub const ID_LENGTH: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    #[serde(rename = "words")]
    Words,
    #[serde(rename = "balls75")]
    Balls75,
    #[serde(rename = "balls90")]
    Balls90,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Goal {
    #[default]
    #[serde(rename = "line")]
    Line,
    #[serde(rename = "two-lines")]
    TwoLines,
    #[serde(rename = "corners")]
    Corners,
    #[serde(rename = "full")]
    Full,
}

impl Goal {
    pub const ALL: [Goal; 4] = [Goal::Line, Goal::TwoLines, Goal::Corners, Goal::Full];

    pub fn id(self) -> &'static str {
        match self {
            Goal::Line => "line",
            Goal::TwoLines => "two-lines",
            Goal::Corners => "corners",
            Goal::Full => "full",
        }
    }

    pub fn of(id: &str) -> Option<Goal> {
        Goal::ALL.into_iter().find(|goal| goal.id() == id)
    }
}

/// A set as it is written. The order of the fields is the order React writes them, which old drafts are compared by.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub kind: Kind,
    pub title: String,
    pub header: String,
    pub text: String,
    pub size: u8,
    pub free: bool,
    pub free_text: String,
    pub cards: u32,
    pub accent: String,
    pub goal: Goal,
    pub seed: String,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            kind: Kind::Words,
            title: String::new(),
            header: "BINGO".into(),
            text: String::new(),
            size: 5,
            free: true,
            free_text: String::new(),
            cards: 10,
            accent: DEFAULT_ACCENT.into(),
            goal: Goal::Line,
            seed: "start".into(),
        }
    }
}

impl<'de> Deserialize<'de> for Setup {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(parse_setup(&Value::deserialize(from)?))
    }
}

/// The first `max` UTF-16 units, as JavaScript's `slice` counts them.
pub fn cut(text: &str, max: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

/// A setup from storage or a link. Nothing in it is trusted: each field is checked and falls back on its own.
pub fn parse_setup(value: &Value) -> Setup {
    let base = Setup::default();
    let text = |name: &str, max: usize, fallback: &str| {
        value[name].as_str().map_or_else(|| fallback.to_owned(), |s| cut(s, max))
    };
    let cards = value["cards"].as_f64().filter(|n| n.is_finite()).map_or(f64::from(base.cards), f64::floor);
    let accent = value["accent"]
        .as_str()
        .filter(|a| a.len() == 7 && a.starts_with('#') && a[1..].bytes().all(|b| b.is_ascii_hexdigit()));
    let seed = value["seed"]
        .as_str()
        .filter(|s| (1..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
    Setup {
        kind: serde_json::from_value(value["kind"].clone()).unwrap_or(base.kind),
        title: text("title", TITLE_MAX, ""),
        header: text("header", HEADER_MAX, &base.header),
        text: text("text", TEXT_MAX, ""),
        size: value["size"].as_u64().filter(|n| (3..=5).contains(n)).map_or(base.size, |n| n as u8),
        free: value["free"].as_bool().unwrap_or(base.free),
        free_text: text("freeText", FREE_MAX, ""),
        cards: cards.clamp(1.0, f64::from(MAX_CARDS)) as u32,
        accent: accent.unwrap_or(DEFAULT_ACCENT).to_owned(),
        goal: value["goal"].as_str().and_then(Goal::of).unwrap_or_default(),
        seed: seed.map_or(base.seed, str::to_owned),
    }
}

/// JavaScript's `trim`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// The squares in a typed list: one per line, repeats dropped whatever their case. A list pasted as a single line with
/// commas or semicolons is split on those instead.
pub fn parse_items(text: &str) -> Vec<String> {
    let mut filled = text.split('\n').filter(|line| !trim(line).is_empty());
    let single = match (filled.next(), filled.next()) {
        (Some(line), None) if line.contains([',', ';']) => Some(line),
        _ => None,
    };
    let parts: Box<dyn Iterator<Item = &str>> = match single {
        Some(line) => Box::new(line.split([',', ';'])),
        None => Box::new(text.split('\n')),
    };
    let mut seen = HashSet::new();
    parts
        .map(trim)
        .filter(|line| !line.is_empty() && seen.insert(line.to_lowercase()))
        .take(MAX_ITEMS)
        .map(str::to_owned)
        .collect()
}

pub fn has_free(setup: &Setup) -> bool {
    setup.kind != Kind::Balls90 && setup.free && (setup.kind == Kind::Balls75 || setup.size % 2 == 1)
}

/// How many different squares a word card needs.
pub fn items_needed(setup: &Setup) -> usize {
    usize::from(setup.size) * usize::from(setup.size) - usize::from(has_free(setup))
}

/// Everything that can be called: the word list, or the numbers of the game.
pub fn call_pool(setup: &Setup) -> Vec<String> {
    match setup.kind {
        Kind::Words => parse_items(&setup.text),
        Kind::Balls75 => (1..=75).map(|n| n.to_string()).collect(),
        Kind::Balls90 => (1..=90).map(|n| n.to_string()).collect(),
    }
}

/// The letter a 75-ball number is called with. Empty for the other games.
pub fn call_letter(kind: Kind, value: &str) -> &'static str {
    if kind != Kind::Balls75 {
        return "";
    }
    match value.parse::<u32>() {
        Ok(1..=15) => "B",
        Ok(16..=30) => "I",
        Ok(31..=45) => "N",
        Ok(46..=60) => "G",
        Ok(61..=75) => "O",
        _ => "",
    }
}

/* ── Dealing ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

/// A uniform number below `max` from 32-bit words, by rejection (`randomInt`).
pub fn random_int(max: usize, words: &mut impl FnMut() -> u32) -> usize {
    let max = max.max(1) as u64;
    let limit = (1u64 << 32) - (1u64 << 32) % max;
    loop {
        let word = u64::from(words());
        if word < limit {
            return (word % max) as usize;
        }
    }
}

/// Fisher-Yates.
pub fn shuffled<T: Clone>(items: &[T], words: &mut impl FnMut() -> u32) -> Vec<T> {
    let mut out = items.to_vec();
    for i in (1..out.len()).rev() {
        let j = random_int(i + 1, words);
        out.swap(i, j);
    }
    out
}

/// A repeatable word source for one card: the site's mulberry32, started from an FNV-1a hash of the key.
fn words_for(key: &str) -> impl FnMut() -> u32 + use<> {
    let mut s = key.encode_utf16().fold(2_166_136_261u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    move || {
        s = s.wrapping_add(0x6d2b_79f5);
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        t ^ (t >> 14)
    }
}

/// A new seed: eight characters without look-alikes.
pub fn new_seed(words: &mut impl FnMut() -> u32) -> String {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    (0..8).map(|_| ALPHABET[random_int(ALPHABET.len(), words)] as char).collect()
}

/// A square: something to call, the free centre, or a ticket's empty space.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Cell {
    Item { value: String },
    Free,
    Blank,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub rows: usize,
    pub cols: usize,
    /// Row by row.
    pub cells: Vec<Cell>,
}

fn item(value: impl ToString) -> Cell {
    Cell::Item { value: value.to_string() }
}

fn word_card(pool: &[String], size: usize, free: bool, words: &mut impl FnMut() -> u32) -> Card {
    let picks = shuffled(pool, words);
    let mut cells: Vec<Cell> = picks.iter().take(size * size - usize::from(free)).map(item).collect();
    if free {
        cells.insert((size * size / 2).min(cells.len()), Cell::Free);
    }
    Card { rows: size, cols: size, cells }
}

fn card75(free: bool, words: &mut impl FnMut() -> u32) -> Card {
    let columns: Vec<Vec<usize>> =
        (0..5).map(|c| shuffled(&(0..15).map(|i| c * 15 + i + 1).collect::<Vec<_>>(), words)[..5].to_vec()).collect();
    let cells =
        (0..25).map(|i| if free && i == 12 { Cell::Free } else { item(columns[i % 5][i / 5]) }).collect::<Vec<_>>();
    Card { rows: 5, cols: 5, cells }
}

/// Three rows of nine: five numbers in every row, one to three in every column, rising down the column.
fn ticket90(words: &mut impl FnMut() -> u32) -> Card {
    let mut counts = [1usize; 9];
    let mut left = 6;
    while left > 0 {
        let c = random_int(9, words);
        if counts[c] >= 3 {
            continue;
        }
        counts[c] += 1;
        left -= 1;
    }
    let mut cells = vec![Cell::Blank; 27];
    let mut room = [5usize; 3];
    // Fullest columns first, each into the rows with the most room left: that always ends at five a row.
    let mut order = shuffled(&[0usize, 1, 2, 3, 4, 5, 6, 7, 8], words);
    order.sort_by(|a, b| counts[*b].cmp(&counts[*a]));
    for c in order {
        let mut rows = shuffled(&[0usize, 1, 2], words);
        rows.sort_by(|a, b| room[*b].cmp(&room[*a]));
        rows.truncate(counts[c]);
        rows.sort_unstable();
        let from = if c == 0 { 1 } else { c * 10 };
        let to = if c == 8 { 90 } else { c * 10 + 9 };
        let mut numbers = shuffled(&(from..=to).collect::<Vec<_>>(), words);
        numbers.truncate(rows.len());
        numbers.sort_unstable();
        for (r, number) in rows.into_iter().zip(numbers) {
            room[r] = room[r].saturating_sub(1);
            cells[r * 9 + c] = item(number);
        }
    }
    Card { rows: 3, cols: 9, cells }
}

/// The first `count` of the setup's cards, no two alike while the list allows it. Empty when a word list is too short.
pub fn deal(setup: &Setup, count: u32) -> Vec<Card> {
    let pool = if setup.kind == Kind::Words { parse_items(&setup.text) } else { Vec::new() };
    if setup.kind == Kind::Words && pool.len() < items_needed(setup) {
        return Vec::new();
    }
    let free = has_free(setup);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for i in 0..count.min(MAX_CARDS) {
        let mut words = words_for(&format!("{}:{i}", setup.seed));
        for attempt in 0.. {
            let card = match setup.kind {
                Kind::Words => word_card(&pool, usize::from(setup.size), free, &mut words),
                Kind::Balls75 => card75(free, &mut words),
                Kind::Balls90 => ticket90(&mut words),
            };
            if seen.contains(&card.cells) && attempt < 50 {
                continue;
            }
            seen.insert(card.cells.clone());
            out.push(card);
            break;
        }
    }
    out
}

pub fn deal_cards(setup: &Setup) -> Vec<Card> {
    deal(setup, setup.cards)
}

/// Changes when, and only when, a change of setup deals different cards. Written as React writes it, so that a game
/// kept by either is the other's.
pub fn deal_key(setup: &Setup) -> String {
    match setup.kind {
        Kind::Balls90 => json!([setup.kind, setup.seed]),
        Kind::Balls75 => json!([setup.kind, setup.seed, setup.free]),
        Kind::Words => json!([setup.kind, setup.seed, setup.size, has_free(setup), parse_items(&setup.text)]),
    }
    .to_string()
}

/// One letter per column, or None when the header is a banner (or empty).
pub fn header_letters(header: &str, cols: usize) -> Option<Vec<char>> {
    let letters: Vec<char> = trim(header).chars().collect();
    (letters.len() == cols && !letters.iter().any(|c| c.is_whitespace())).then_some(letters)
}

/* ── Winning ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

/// Every line of a card as cell indexes: rows, and on a square card its columns and diagonals too.
pub fn card_lines(card: &Card) -> Vec<Vec<usize>> {
    let (rows, cols) = (card.rows, card.cols);
    let mut lines: Vec<Vec<usize>> = (0..rows).map(|r| (0..cols).map(|c| r * cols + c).collect()).collect();
    if rows == cols {
        lines.extend((0..cols).map(|c| (0..rows).map(|r| r * cols + c).collect()));
        lines.push((0..rows).map(|i| i * cols + i).collect());
        lines.push((0..rows).map(|i| i * cols + (cols - 1 - i)).collect());
    }
    for line in &mut lines {
        line.retain(|i| card.cells.get(*i).is_some_and(|c| *c != Cell::Blank));
    }
    lines
}

pub fn goals_for(kind: Kind) -> &'static [Goal] {
    match kind {
        Kind::Balls90 => &[Goal::Line, Goal::TwoLines, Goal::Full],
        _ => &Goal::ALL,
    }
}

/// The goal in force: one the card cannot be played to falls back to a line.
pub fn goal_of(kind: Kind, goal: Goal) -> Goal {
    if goals_for(kind).contains(&goal) { goal } else { Goal::Line }
}

/// How many squares a card still needs for `goal` (0 when it has won), and the squares of the win. `marked` is asked
/// about item squares only: the free square always counts.
pub fn progress(card: &Card, goal: Goal, marked: impl Fn(usize, &str) -> bool) -> (usize, Vec<usize>) {
    let open = |i: usize| matches!(card.cells.get(i), Some(Cell::Item { value }) if !marked(i, value));
    let missing = |cells: &[usize]| cells.iter().filter(|i| open(**i)).count();
    let best = |candidates: Vec<Vec<usize>>| {
        let least = candidates.iter().map(|c| missing(c)).min().unwrap_or(usize::MAX);
        // Several can be complete at once (a row and a column); all of them light up.
        let mut won: Vec<usize> = if least == 0 {
            candidates.iter().filter(|c| missing(c) == 0).flatten().copied().collect()
        } else {
            Vec::new()
        };
        won.sort_unstable();
        won.dedup();
        (least, won)
    };
    let filled = |i: &usize| card.cells.get(*i).is_some_and(|c| *c != Cell::Blank);
    match goal {
        Goal::Line => best(card_lines(card)),
        Goal::TwoLines => {
            let lines = card_lines(card);
            let mut pairs = Vec::new();
            for (i, a) in lines.iter().enumerate() {
                for b in &lines[i + 1..] {
                    let mut both = a.clone();
                    both.extend(b.iter().filter(|n| !a.contains(n)));
                    pairs.push(both);
                }
            }
            best(pairs)
        }
        Goal::Corners => {
            let (cols, rows) = (card.cols, card.rows);
            let corners = [0, cols - 1, (rows - 1) * cols, rows * cols - 1];
            best(vec![corners.into_iter().filter(filled).collect()])
        }
        Goal::Full => best(vec![(0..card.cells.len()).filter(filled).collect()]),
    }
}

/// The next call, or None when everything has been called.
pub fn draw_call(pool: &[String], called: &[String], words: &mut impl FnMut() -> u32) -> Option<String> {
    let done: HashSet<&String> = called.iter().collect();
    let left: Vec<&String> = pool.iter().filter(|value| !done.contains(value)).collect();
    (!left.is_empty()).then(|| left[random_int(left.len(), words)].clone())
}

/* ── Fitting text in a square ─────────────────────────────────────────────────────────────────────────────────────── */

/// Text width in ems without a canvas: wide scripts take a full em, capitals and digits more than small letters.
pub fn estimate_width(text: &str) -> f64 {
    let mut ems = 0.0;
    for c in text.chars() {
        let code = u32::from(c);
        ems += if code >= 0x1100 && !(0x1e00..=0x2bff).contains(&code) {
            1.05
        } else if (0x0590..0x0e00).contains(&code) {
            0.82
        } else if c.is_whitespace() || "il.,'|!:;ijtfI()".contains(c) {
            0.34
        } else if "mwMW@%".contains(c) {
            0.95
        } else if c.is_uppercase() || c.is_numeric() {
            0.7
        } else {
            0.58
        };
    }
    ems
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Fitted {
    /// Font size as a share of the square's width.
    pub size: f64,
    pub lines: Vec<String>,
}

const LINE_HEIGHT: f64 = 1.15;
const FIT_STEPS: [f64; 13] = [0.44, 0.38, 0.32, 0.27, 0.23, 0.2, 0.175, 0.155, 0.138, 0.122, 0.108, 0.096, 0.085];

/// Lines no wider than `width` ems, splitting a word only when it is wider than a line itself; and whether one was.
pub fn wrap_text(text: &str, width: f64, measure: &dyn Fn(&str) -> f64) -> (Vec<String>, bool) {
    let (mut lines, mut split, mut line) = (Vec::new(), false, String::new());
    for word in text.split_whitespace() {
        let joined = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if measure(&joined) <= width {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in word.chars() {
            if !line.is_empty() && measure(&format!("{line}{c}")) > width {
                lines.push(std::mem::take(&mut line));
                // Chinese and Japanese break between any two characters; anything else is a word cut in half.
                if u32::from(c) < 0x2e80 {
                    split = true;
                }
            }
            line.push(c);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    (lines, split)
}

/// The largest type that fits `text` in a square `height` times as tall as it is wide, and its lines. Text too long even
/// for the smallest step is cut with an ellipsis.
pub fn fit_text(text: &str, max: f64, height: f64, measure: &dyn Fn(&str) -> f64) -> Fitted {
    let fits: Vec<f64> = FIT_STEPS.into_iter().filter(|size| *size <= max).collect();
    // First without cutting any word, then allowing it.
    for allow_split in [false, true] {
        for &size in &fits {
            let (lines, split) = wrap_text(text, 0.88 / size, measure);
            if (allow_split || !split) && lines.len() as f64 * size * LINE_HEIGHT <= height * 0.9 {
                return Fitted { size, lines };
            }
        }
    }
    let size = fits.last().copied().unwrap_or(0.085);
    let mut lines = wrap_text(text, 0.88 / size, measure).0;
    lines.truncate((height * 0.9 / (size * LINE_HEIGHT)).floor() as usize);
    if let Some(last) = lines.last_mut() {
        last.pop();
        last.push('…');
    }
    Fitted { size, lines }
}

/// A ticket's squares are a little taller than wide, as on a printed 90-ball ticket.
pub fn cell_ratio(cols: usize) -> f64 {
    if cols == 9 { 1.15 } else { 1.0 }
}

/// The largest type a square takes: numbers fill it, words leave room.
pub fn max_fit(value: &str) -> f64 {
    if (1..=2).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()) { 0.44 } else { 0.23 }
}

/// The title's size in cqw: 6, and smaller for one that would run past two lines.
pub fn title_size(title: &str) -> f64 {
    (160.0 / estimate_width(title).max(1.0)).min(6.0)
}

/// The card's palette off the screen: a printed sheet and a picture are white with dark ink in every theme.
pub const PAPER: &str = "#fff";
pub const INK: &str = "#111";
pub const QUIET: &str = "#4a4d53";
pub const RULE: &str = "#6b6e76";

fn rgb(accent: &str) -> [u8; 3] {
    let n = u32::from_str_radix(accent.trim_start_matches('#'), 16).unwrap_or(0x00ff_ffff);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// Black or white, whichever reads better on `accent`. One of the two always holds 4.5:1.
pub fn ink_on(accent: &str) -> &'static str {
    let luminance = |colour: [u8; 3]| {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(colour[0]) + 0.7152 * channel(colour[1]) + 0.0722 * channel(colour[2])
    };
    let against = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    let on = luminance(rgb(accent));
    if against(on, 1.0) >= against(on, luminance([17, 17, 17])) { PAPER } else { INK }
}

/// `accent` at `share` over white, as `color-mix` gives.
pub fn tint(accent: &str, share: f64) -> String {
    let [r, g, b] = rgb(accent).map(|c| (f64::from(c) * share + 255.0 * (1.0 - share)).round() as u8);
    format!("rgb({r} {g} {b})")
}

/* ── Saved and shared setups ──────────────────────────────────────────────────────────────────────────────────────── */

/// A setup as it comes back once saved: what its kind does not use is at its default, the list is its squares and the
/// title is trimmed.
pub fn saved(setup: &Setup) -> Setup {
    let base = Setup::default();
    let mut out = setup.clone();
    out.title = cut(trim(&setup.title), TITLE_MAX);
    if setup.kind == Kind::Words {
        out.text = cut(&parse_items(&setup.text).join("\n"), TEXT_MAX);
    } else {
        out.size = base.size;
        out.text = base.text;
    }
    if !has_free(&Setup { free: true, ..setup.clone() }) {
        out.free = base.free;
    }
    if !has_free(setup) {
        out.free_text = base.free_text;
    }
    out
}

/// Whether two setups are the same set once saved.
pub fn same(a: &Setup, b: &Setup) -> bool {
    saved(a) == saved(b)
}

/// What a set is drawn by where sets are listed: its first card, and what that card looks like.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Face {
    pub header: String,
    pub free_text: String,
    pub accent: String,
    pub seed: String,
    /// None while the list is too short for a card.
    pub card: Option<Card>,
}

impl Face {
    pub fn of(setup: &Setup) -> Face {
        Face {
            header: setup.header.clone(),
            free_text: setup.free_text.clone(),
            accent: setup.accent.clone(),
            seed: setup.seed.clone(),
            card: deal(setup, 1).pop(),
        }
    }
}

/* ── Two people on one set ────────────────────────────────────────────────────────────────────────────────────────── */

fn lines_of(text: &str) -> Vec<String> {
    let lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_owned()).collect();
    if lines.len() == 1 && text.contains([',', ';']) { parse_items(text) } else { lines }
}

/// What I typed, put on top of what someone else saved: their list, less the squares I took out, with the squares I added
/// after the ones I put them after. Blank lines are mine too, so a line being started is not taken away.
fn merge_text(base: &str, mine: &str, theirs: &str) -> String {
    if theirs == base || theirs == mine {
        return mine.to_owned();
    }
    let had: HashSet<String> = lines_of(base).iter().map(|l| trim(l).to_owned()).collect();
    let lines = lines_of(mine);
    let kept: HashSet<&str> = lines.iter().map(|l| trim(l)).collect();
    let mut out: Vec<String> =
        lines_of(theirs).into_iter().filter(|line| !had.contains(trim(line)) || kept.contains(trim(line))).collect();
    let mut at = 0;
    for line in &lines {
        let found = (!trim(line).is_empty()).then(|| out.iter().position(|other| trim(other) == trim(line))).flatten();
        if let Some(found) = found {
            at = found + 1;
        } else if trim(line).is_empty() || !had.contains(trim(line)) {
            out.insert(at.min(out.len()), line.clone());
            at += 1;
        }
    }
    cut(&out.join("\n"), TEXT_MAX)
}

/// Two people's changes to the set they both started from. Where both changed the same setting, mine stands.
pub fn merge(base: &Setup, mine: &Setup, theirs: &Setup) -> Setup {
    let mut out = theirs.clone();
    macro_rules! keep {
        ($($field:ident)*) => {$(
            if mine.$field != base.$field {
                out.$field = mine.$field.clone();
            }
        )*};
    }
    keep!(kind title header size free free_text cards accent goal seed);
    out.text = merge_text(&base.text, &mine.text, &theirs.text);
    out
}

/// Where the caret belongs once `before` became `after` under it: on the same line, as far along. Counted in UTF-16
/// units, as a text field counts.
pub fn keep_caret(before: &str, after: &str, caret: usize) -> usize {
    let units = |s: &str| s.encode_utf16().count();
    let typed = cut(before, caret);
    let lines: Vec<&str> = typed.split('\n').collect();
    let column = lines.last().map_or(0, |l| units(l));
    let row = lines.len() - 1;
    let all: Vec<&str> = before.split('\n').collect();
    let line = all.get(row).copied().unwrap_or_default();
    let mut nth = all.iter().take(row).filter(|other| **other == line).count();
    let mut start = 0;
    for other in after.split('\n') {
        if other == line {
            if nth == 0 {
                return start + column;
            }
            nth -= 1;
        }
        start += units(other) + 1;
    }
    caret.min(units(after))
}

/* ── Games ────────────────────────────────────────────────────────────────────────────────────────────────────────── */

/// A game in progress: the calls so far and the squares marked on each card, for one [`deal_key`].
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Play {
    pub key: String,
    pub called: Vec<String>,
    pub marks: BTreeMap<u32, Vec<usize>>,
}

impl Play {
    pub fn empty(key: &str) -> Play {
        Play { key: key.to_owned(), ..Play::default() }
    }
}

pub fn parse_play(value: &Value) -> Play {
    let mut marks = BTreeMap::new();
    for (card, cells) in value["marks"].as_object().into_iter().flatten() {
        let named = (1..=3).contains(&card.len()) && card.bytes().all(|b| b.is_ascii_digit());
        let (Some(card), Some(cells)) = (card.parse::<u32>().ok().filter(|_| named), cells.as_array()) else {
            continue;
        };
        let cells = cells.iter().filter_map(Value::as_u64).filter(|c| *c < 27).map(|c| c as usize).collect();
        marks.insert(card, cells);
    }
    Play {
        key: value["key"].as_str().unwrap_or_default().to_owned(),
        called: value["called"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        marks,
    }
}

/* ── Links ────────────────────────────────────────────────────────────────────────────────────────────────────────── */

/// A set's page, or one card of it (counted from 0) when it is for a player.
pub fn path(id: &str, card: Option<usize>) -> String {
    match card {
        Some(card) => format!("/tools/bingo/{id}?card={}", card + 1),
        None => format!("/tools/bingo/{id}"),
    }
}

/// A set on this device has an address too, which no other device can open.
pub fn is_device(id: &str) -> bool {
    id.starts_with("device-")
}

#[derive(Debug, PartialEq)]
pub struct Link {
    pub id: String,
    pub packed: bool,
    /// Counted from 0.
    pub card: Option<usize>,
}

/// Links from before a set had its own page: `#<id>-<card>`, and before that the whole set packed into the hash.
pub fn read_hash(hash: &str) -> Option<Link> {
    let card_of = |value: &str| {
        let plain = (1..=3).contains(&value.len()) && !value.starts_with('0');
        let number = value.parse::<usize>().ok().filter(|_| plain && value.bytes().all(|b| b.is_ascii_digit()));
        number.map(|n| n - 1)
    };
    if let Some(rest) = hash.strip_prefix('#') {
        let (id, card) = rest.split_once('-').map_or((rest, None), |(id, card)| (id, Some(card)));
        let digits = card.is_none_or(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit()));
        if id.len() == ID_LENGTH && id.bytes().all(|b| ID_ALPHABET.contains(&b)) && digits {
            return Some(Link { id: id.to_owned(), packed: false, card: card.and_then(card_of) });
        }
    }
    let value = |name: &str| {
        let mut pairs = hash.strip_prefix('#').unwrap_or(hash).split('&');
        pairs.find_map(|pair| pair.split_once('=').filter(|(n, _)| *n == name).map(|(_, v)| v))
    };
    let packed = value("set").filter(|v| !v.is_empty())?;
    Some(Link { id: packed.to_owned(), packed: true, card: value("card").and_then(card_of) })
}

#[cfg(test)]
mod tests;
