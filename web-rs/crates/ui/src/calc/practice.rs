//! A practice test built from a deck (`lib/study/practice-test.ts`): the same cards, options and seed give the same
//! questions. How text is compared is the caller's: the browser has Unicode's rules.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::html::esc;
use super::review::{Occlusion, Picture, Segment, Sound, cloze};
use crate::i18n::use_t;

pub const KINDS: [Kind; 4] = [Kind::MultipleChoice, Kind::Written, Kind::TrueFalse, Kind::Matching];
pub const MIN_QUESTIONS: usize = 5;
pub const MAX_QUESTIONS: usize = 50;
const MAX_MATCH_PAIRS: usize = 6;
const MC_OPTIONS: usize = 4;
const DISTRACTOR_WINDOW: usize = 9;
const ALMOST_MIN_LENGTH: usize = 6;

/// How answers are compared: case, accents, punctuation and spaces put aside (`normalizeAnswer`).
pub type Norm<'a> = &'a dyn Fn(&str) -> String;

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub deck: Named,
    pub cards: Vec<Card>,
    pub signed_in: bool,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Named {
    pub id: String,
    pub title: String,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Card {
    pub id: String,
    pub front: String,
    pub back: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloze_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub occlusion: Option<Occlusion>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    MultipleChoice,
    Written,
    TrueFalse,
    Matching,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::MultipleChoice => "multiple-choice",
            Self::Written => "written",
            Self::TrueFalse => "true-false",
            Self::Matching => "matching",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    Back,
    Front,
    Mixed,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Front => "front",
            Self::Mixed => "mixed",
        }
    }
}

#[derive(Clone)]
pub struct Options {
    pub count: usize,
    pub kinds: Vec<Kind>,
    pub direction: Direction,
    /// Ask only about these cards; distractors still come from the whole deck.
    pub only: Option<Vec<String>>,
}

#[derive(Clone)]
pub struct Prompt {
    pub card: String,
    pub text: String,
    pub image: Option<Picture>,
    pub occlusion: Option<Occlusion>,
    /// The sound, and whether it is the back's.
    pub sound: Option<(Sound, bool)>,
}

#[derive(Clone)]
pub enum Question {
    Choice {
        prompt: Prompt,
        options: Vec<String>,
        answer: usize,
    },
    Written {
        prompt: Prompt,
        answer: String,
    },
    TrueFalse {
        prompt: Prompt,
        shown: String,
        answer: String,
        is_true: bool,
    },
    /// Terms in deck order, each with its card; the same cards' definitions shuffled.
    Matching {
        terms: Vec<(String, String)>,
        definitions: Vec<(String, String)>,
    },
}

impl Question {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Choice { .. } => Kind::MultipleChoice,
            Self::Written { .. } => Kind::Written,
            Self::TrueFalse { .. } => Kind::TrueFalse,
            Self::Matching { .. } => Kind::Matching,
        }
    }
}

#[derive(Clone)]
pub enum Response {
    Choice(usize),
    Written {
        text: String,
        accepted: bool,
    },
    TrueFalse(bool),
    /// Term card to definition card.
    Matching(HashMap<String, String>),
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Grade {
    Correct,
    Almost,
    Wrong,
}

/// `mulberry32` (`lib/core/rng.ts`).
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn value(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub fn shuffle<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut out = items.to_vec();
        for i in (1..out.len()).rev() {
            let j = (self.value() * (i + 1) as f64).floor() as usize;
            out.swap(i, j);
        }
        out
    }
}

/// Optimal string alignment distance, by code point.
fn distance(a: &str, b: &str) -> usize {
    let (s, t): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut two: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=t.len()).collect();
    for i in 1..=s.len() {
        let mut cur = vec![i];
        for j in 1..=t.len() {
            let cost = usize::from(s[i - 1] != t[j - 1]);
            let mut d = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && s[i - 1] == t[j - 2] && s[i - 2] == t[j - 1] {
                d = d.min(two[j - 2] + 1);
            }
            cur.push(d);
        }
        two = std::mem::replace(&mut prev, cur);
    }
    prev[t.len()]
}

/// A typed answer, forgivingly: one slip in a long answer is `Almost`.
pub fn grade(expected: &str, given: &str, norm: Norm) -> Grade {
    let (want, got) = (norm(expected), norm(given));
    if want.is_empty() && got.is_empty() {
        return if expected.trim() == given.trim() { Grade::Correct } else { Grade::Wrong };
    }
    if got.is_empty() {
        return Grade::Wrong;
    }
    if want == got {
        return Grade::Correct;
    }
    if want.chars().count() >= ALMOST_MIN_LENGTH && distance(&want, &got) <= 1 {
        return Grade::Almost;
    }
    Grade::Wrong
}

/// A cloze card is asked front to back; `true` is the back.
fn ask_side(card: &Card, ask_back: bool) -> bool {
    card.cloze_index.is_none() && ask_back
}

fn prompt_of(card: &Card, back: bool, blank: &str) -> String {
    match card.cloze_index {
        Some(active) => cloze(&card.front).map_or_else(
            || card.front.clone(),
            |segments| {
                segments
                    .iter()
                    .map(|segment| match segment {
                        Segment::Text(text) => text.clone(),
                        Segment::Deletion { index, answer, .. } if *index != active => answer.clone(),
                        Segment::Deletion { hint: Some(hint), .. } => ["[", hint, "]"].concat(),
                        Segment::Deletion { .. } => blank.to_owned(),
                    })
                    .collect()
            },
        ),
        None if back => card.back.clone(),
        None => card.front.clone(),
    }
}

fn answer_of(card: &Card, ask_back: bool) -> &str {
    if card.cloze_index.is_some() || !ask_back { &card.back } else { &card.front }
}

/// What a card offers as an answer on a side; a cloze card's front is its whole sentence, never an answer.
fn side_text(card: &Card, back: bool) -> Option<&str> {
    match back {
        true => Some(&card.back),
        false => card.cloze_index.is_none().then_some(card.front.as_str()),
    }
}

fn prompt(card: &Card, back: bool, blank: &str) -> Prompt {
    let cloze = card.cloze_index.is_some();
    let image = match (&card.occlusion, cloze, back) {
        (Some(_), _, _) => card.front_image.clone(),
        (None, true, _) => None,
        (None, false, false) => card.front_image.clone(),
        (None, false, true) => card.back_image.clone(),
    };
    let sound = if card.occlusion.is_some() || cloze {
        None
    } else {
        let kept = if back { &card.back_sound } else { &card.front_sound };
        kept.clone().map(|s| (s, back))
    };
    Prompt {
        card: card.id.clone(),
        text: prompt_of(card, back, blank),
        occlusion: card.occlusion.clone().filter(|_| image.is_some()),
        image,
        sound,
    }
}

fn note(card: &Card) -> &str {
    match (&card.occlusion, &card.note_id) {
        (None, Some(note)) => note,
        _ => &card.id,
    }
}

/// How many facts the cards hold: the most questions a test can have.
pub fn facts<'a>(cards: impl IntoIterator<Item = &'a Card>) -> usize {
    cards.into_iter().map(note).collect::<HashSet<_>>().len()
}

fn distinct(cards: &[Card], back: bool, norm: Norm) -> usize {
    cards.iter().filter_map(|c| side_text(c, back)).map(norm).collect::<HashSet<_>>().len()
}

/// Why a kind cannot be asked: none when it can.
pub fn unavailable(cards: &[Card], direction: Direction, facts: usize, kind: Kind, norm: Norm) -> Option<&'static str> {
    match kind {
        Kind::MultipleChoice => {
            let sides: &[bool] = match direction {
                Direction::Back => &[true],
                Direction::Front => &[false],
                Direction::Mixed => &[true, false],
            };
            sides.iter().any(|side| distinct(cards, *side, norm) < MC_OPTIONS).then_some("needs-four-answers")
        }
        Kind::Matching => (facts < 2).then_some("needs-two-cards"),
        _ => None,
    }
}

#[derive(Clone)]
struct Entry {
    text: String,
    norm: String,
    length: usize,
}

fn pool(cards: &[Card], back: bool, norm: Norm) -> Vec<Entry> {
    let mut seen = HashSet::new();
    cards
        .iter()
        .filter_map(|c| side_text(c, back))
        .filter_map(|text| {
            let normal = norm(text);
            seen.insert(normal.clone()).then(|| Entry {
                text: text.to_owned(),
                norm: normal,
                length: text.chars().count(),
            })
        })
        .collect()
}

/// The entries closest in length to `target`, ties broken by the seed.
fn closest(pool: &[Entry], skip: &str, target: usize, rng: &mut Rng) -> Vec<Entry> {
    let mut best: Vec<(f64, &Entry)> = Vec::new();
    for entry in pool.iter().filter(|e| e.norm != skip) {
        let key = (entry.length as f64 - target as f64).abs() + rng.value();
        if best.len() == DISTRACTOR_WINDOW && best.last().is_some_and(|last| key >= last.0) {
            continue;
        }
        let at = best.iter().position(|b| b.0 > key).unwrap_or(best.len());
        best.insert(at, (key, entry));
        best.truncate(DISTRACTOR_WINDOW);
    }
    best.into_iter().map(|b| b.1.clone()).collect()
}

/// A test: each fact asked at most once. A kind that cannot be built falls back to a written question.
pub fn build(cards: &[Card], options: &Options, seed: u32, blank: &str, norm: Norm) -> Vec<Question> {
    let mut rng = Rng::new(seed);
    let asked: Vec<&Card> = cards.iter().filter(|c| options.only.as_ref().is_none_or(|o| o.contains(&c.id))).collect();
    let facts = facts(asked.iter().copied());
    let count = options.count.min(facts).min(MAX_QUESTIONS);
    if count == 0 || options.kinds.is_empty() {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let deck: Vec<&Card> = rng.shuffle(&asked).into_iter().filter(|c| seen.insert(note(c))).collect();
    let mut usable: Vec<Kind> = options
        .kinds
        .iter()
        .copied()
        .filter(|k| unavailable(cards, options.direction, facts, *k, norm).is_none())
        .collect();
    if usable.is_empty() {
        usable.push(Kind::Written);
    }
    let dealt: Vec<Kind> = (0..count).map(|i| usable[i % usable.len()]).collect();
    let plan = rng.shuffle(&dealt);
    let true_false = plan.iter().filter(|k| **k == Kind::TrueFalse).count();
    let truths = rng.shuffle(&(0..true_false).map(|i| i % 2 == 0).collect::<Vec<_>>());

    let mut pools: [Option<Vec<Entry>>; 2] = [None, None];
    let (mut questions, mut next, mut told) = (Vec::new(), 0, 0);
    for (i, planned) in plan.into_iter().enumerate() {
        let mut kind = planned;
        // Answering with the back means the front is the prompt.
        let ask_back = match options.direction {
            Direction::Back => false,
            Direction::Front => true,
            Direction::Mixed => rng.value() >= 0.5,
        };
        // At least one card is left for each question to come.
        let spare = (deck.len() - next).saturating_sub(count - i - 1);
        if kind == Kind::Matching && spare < 2 {
            kind = Kind::Written;
        }
        let group: &[&Card] = if kind == Kind::Matching { &deck[next..next + MAX_MATCH_PAIRS.min(spare)] } else { &[] };
        // A mask is a place on a picture, not a term to pair.
        if group.iter().any(|c| c.occlusion.is_some()) {
            kind = Kind::Written;
        }
        if kind == Kind::Matching {
            next += group.len();
            let terms = group.iter().map(|c| (c.id.clone(), prompt_of(c, ask_side(c, ask_back), blank))).collect();
            let definitions = rng
                .shuffle(group)
                .iter()
                .map(|c| (c.id.clone(), answer_of(c, ask_side(c, ask_back)).to_owned()))
                .collect();
            questions.push(Question::Matching { terms, definitions });
            continue;
        }
        let Some(card) = deck.get(next).copied() else { break };
        next += 1;
        let back = ask_side(card, ask_back);
        let asked_prompt = prompt(card, back, blank);
        let answer = answer_of(card, back).to_owned();
        let (normal, length) = (norm(&answer), answer.chars().count());
        let mut wrong = |rng: &mut Rng| {
            let side = usize::from(!back);
            let from = pools[side].get_or_insert_with(|| pool(cards, !back, norm));
            closest(from, &normal, length, rng)
        };
        if kind == Kind::MultipleChoice {
            let near = wrong(&mut rng);
            let picked: Vec<String> = rng.shuffle(&near).into_iter().take(MC_OPTIONS - 1).map(|e| e.text).collect();
            if picked.len() == MC_OPTIONS - 1 {
                let options = rng.shuffle(&[vec![answer.clone()], picked].concat());
                let at = options.iter().position(|o| *o == answer).unwrap_or(0);
                questions.push(Question::Choice { prompt: asked_prompt, options, answer: at });
                continue;
            }
        } else if kind == Kind::TrueFalse {
            let want = truths.get(told).copied().unwrap_or(true);
            told += 1;
            let near = if want { Vec::new() } else { wrong(&mut rng) };
            let other = rng.shuffle(&near).into_iter().next();
            let is_true = other.is_none();
            let shown = other.map_or_else(|| answer.clone(), |e| e.text);
            questions.push(Question::TrueFalse { prompt: asked_prompt, shown, answer, is_true });
            continue;
        }
        questions.push(Question::Written { prompt: asked_prompt, answer });
    }
    questions
}

pub struct Scored {
    pub points: usize,
    pub max: usize,
    pub missed: Vec<String>,
}

pub fn score(question: &Question, response: &Response, norm: Norm) -> Scored {
    if let (Question::Matching { terms, definitions }, Response::Matching(pairs)) = (question, response) {
        let text = |card: &str| definitions.iter().find(|d| d.0 == card).map(|d| norm(&d.1));
        let missed: Vec<String> = terms
            .iter()
            .filter(|(card, _)| {
                // Two cards with the same definition are interchangeable.
                let chosen = pairs.get(card).and_then(|c| text(c));
                chosen.is_none() || chosen != text(card)
            })
            .map(|t| t.0.clone())
            .collect();
        return Scored { points: terms.len() - missed.len(), max: terms.len(), missed };
    }
    let (right, card) = match (question, response) {
        (Question::Choice { prompt, answer, .. }, Response::Choice(chosen)) => (chosen == answer, &prompt.card),
        (Question::Written { prompt, answer }, Response::Written { text, accepted }) => {
            let graded = grade(answer, text, norm);
            (graded == Grade::Correct || (graded == Grade::Almost && *accepted), &prompt.card)
        }
        (Question::TrueFalse { prompt, is_true, .. }, Response::TrueFalse(said)) => (said == is_true, &prompt.card),
        (Question::Matching { terms, .. }, _) => return Scored { points: 0, max: terms.len(), missed: Vec::new() },
        (
            Question::Choice { prompt, .. } | Question::Written { prompt, .. } | Question::TrueFalse { prompt, .. },
            _,
        ) => (false, &prompt.card),
    };
    Scored { points: usize::from(right), max: 1, missed: if right { Vec::new() } else { vec![card.clone()] } }
}

/// `m:ss`, or `h:mm:ss` from an hour up.
pub fn duration(ms: f64) -> String {
    let total = (ms / 1000.0).round().max(0.0) as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

// ─── The setup, drawn by both sides ─────────────────────────────────────

pub struct Setup {
    pub count: String,
    pub kinds: Vec<Kind>,
    pub direction: Direction,
}

impl Setup {
    pub fn first(cards: &[Card]) -> Self {
        let max = facts(cards).min(MAX_QUESTIONS);
        Self { count: max.min(20).to_string(), kinds: KINDS.to_vec(), direction: Direction::Mixed }
    }

    /// The number asked for, when it is one the deck can give.
    pub fn number(&self, cards: &[Card]) -> Option<usize> {
        let max = facts(cards).min(MAX_QUESTIONS);
        let min = MIN_QUESTIONS.min(max);
        self.count.trim().parse().ok().filter(|n| (min..=max).contains(n))
    }

    pub fn chosen(&self, cards: &[Card], norm: Norm) -> Vec<Kind> {
        let facts = facts(cards);
        self.kinds.iter().copied().filter(|k| unavailable(cards, self.direction, facts, *k, norm).is_none()).collect()
    }
}

pub fn kind_label(kind: Kind) -> &'static str {
    let t = use_t("study-tests");
    match kind {
        Kind::MultipleChoice => t.s("kind-multiple-choice", "Multiple choice"),
        Kind::Written => t.s("kind-written", "Written"),
        Kind::TrueFalse => t.s("kind-true-false", "True or false"),
        Kind::Matching => t.s("kind-matching", "Matching"),
    }
}

pub fn setup_html(cards: &[Card], setup: &Setup, norm: Norm) -> String {
    let t = use_t("study-tests");
    let facts = facts(cards);
    let max = facts.min(MAX_QUESTIONS);
    let min = MIN_QUESTIONS.min(max);
    let valid = setup.number(cards).is_some();
    let chosen = setup.chosen(cards, norm);
    let hint = t.with("count-hint", "From {{min}} to {{max}}", &[("min", &min), ("max", &max)]);
    let mut kinds = String::new();
    for kind in KINDS {
        let why = unavailable(cards, setup.direction, facts, kind, norm);
        let on = why.is_none() && setup.kinds.contains(&kind);
        kinds += &[
            r#"<label class="pt-choice"><input type="checkbox" name="kind" value=""#,
            kind.name(),
            "\"",
            if on { " checked" } else { "" },
            if why.is_some() { " disabled" } else { "" },
            "><span>",
            &esc(kind_label(kind)),
            "</span>",
            &why.map_or_else(String::new, |why| {
                let reason = if why == "needs-four-answers" {
                    t.s("reason-four-answers", "Needs at least four different answers")
                } else {
                    t.s("reason-two-cards", "Needs at least two cards")
                };
                ["<small>", &esc(reason), "</small>"].concat()
            }),
            "</label>",
        ]
        .concat();
    }
    let mut directions = String::new();
    for direction in [Direction::Back, Direction::Front, Direction::Mixed] {
        let label = match direction {
            Direction::Back => t.s("direction-back", "Answer with the back"),
            Direction::Front => t.s("direction-front", "Answer with the front"),
            Direction::Mixed => t.s("direction-mixed", "Mixed"),
        };
        directions += &[
            r#"<label class="pt-choice"><input type="radio" name="direction" value=""#,
            direction.name(),
            "\"",
            if direction == setup.direction { " checked" } else { "" },
            "><span>",
            &esc(label),
            "</span></label>",
        ]
        .concat();
    }
    let none = if chosen.is_empty() {
        [r#"<p class="pt-wrong" role="alert">"#, &esc(t.s("kinds-none", "Choose at least one question type")), "</p>"]
            .concat()
    } else {
        String::new()
    };
    [
        r#"<form class="pt-setup" data-form="setup"><div class="pt-count"><label for="pt-count">"#,
        &esc(t.s("count-label", "Number of questions")),
        r#"</label><input id="pt-count" name="count" type="number" inputmode="numeric" min=""#,
        &min.to_string(),
        r#"" max=""#,
        &max.to_string(),
        r#"" value=""#,
        &esc(&setup.count),
        r#"" aria-invalid=""#,
        if valid { "false" } else { "true" },
        r#"" aria-describedby="pt-hint"><p id="pt-hint">"#,
        &esc(&hint),
        r#"</p></div><fieldset><legend>"#,
        &esc(t.s("kinds-legend", "Question types")),
        "</legend>",
        &kinds,
        &none,
        "</fieldset><fieldset><legend>",
        &esc(t.s("direction-legend", "Direction")),
        "</legend>",
        &directions,
        r#"</fieldset><button type="submit" class="pt-go""#,
        if valid && !chosen.is_empty() { "" } else { " disabled" },
        ">",
        &esc(t.s("start", "Start test")),
        "</button></form>",
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(s: &str) -> String {
        s.trim().to_lowercase()
    }

    fn card(id: &str, front: &str, back: &str) -> Card {
        Card { id: id.to_owned(), front: front.to_owned(), back: back.to_owned(), ..Card::default() }
    }

    /// The first values `mulberry32(1)` gives in the site's own code.
    #[test]
    fn the_generator_is_the_sites() {
        let mut rng = Rng::new(1);
        assert!((rng.value() - 0.627_073_940_588_161_4).abs() < 1e-12);
        assert!((rng.value() - 0.002_735_721_180_215_478).abs() < 1e-12);
    }

    #[test]
    fn a_test_asks_each_fact_once_and_is_the_same_again() {
        let cards: Vec<Card> = (0..8).map(|i| card(&i.to_string(), &format!("q{i}"), &format!("a{i}"))).collect();
        let options = Options { count: 8, kinds: KINDS.to_vec(), direction: Direction::Back, only: None };
        let ids = |seed| {
            build(&cards, &options, seed, "…", &norm)
                .iter()
                .flat_map(|q| match q {
                    Question::Matching { terms, .. } => terms.iter().map(|t| t.0.clone()).collect(),
                    Question::Choice { prompt, .. }
                    | Question::Written { prompt, .. }
                    | Question::TrueFalse { prompt, .. } => vec![prompt.card.clone()],
                })
                .collect::<Vec<_>>()
        };
        let asked = ids(7);
        assert_eq!(asked, ids(7));
        assert_eq!(asked.iter().collect::<HashSet<_>>().len(), asked.len());
    }

    #[test]
    fn typed_answers_are_read_forgivingly() {
        assert_eq!(grade("Mitochondrion", " mitochondrion ", &norm), Grade::Correct);
        assert_eq!(grade("Mitochondrion", "mitochondiron", &norm), Grade::Almost);
        assert_eq!(grade("cat", "car", &norm), Grade::Wrong);
        assert_eq!(grade("cat", "", &norm), Grade::Wrong);
    }
}
