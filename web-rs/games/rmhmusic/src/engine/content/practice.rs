//! `content/practice.ts`: a flashcard session dealt from the learner's remembered cards.

use serde::{Deserialize, Serialize};

use super::decks::{Card, Deck, deck, deck_cards, parse_card_id, shuffle, voice_deck};
use super::path::{LessonMode, VOICE_RANGE_DECK, get_lesson, path_for};
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::srs::schedule::{CardState, due_cards, recall_chance};

pub const PRACTICE_CARDS: usize = 10;

/// One remembered card as the API sends it: its schedule, with times as ISO strings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardRow {
    pub card_id: String,
    pub due: String,
    pub last_review_at: Option<String>,
    pub stability: f64,
    pub difficulty: f64,
    pub reps: f64,
    pub lapses: f64,
}

/// `Date.parse` of the ISO strings the server writes (`2026-01-02T03:04:05.006Z`, or with an offset); NaN for others.
pub fn date_parse(text: &str) -> f64 {
    parse_iso(text).unwrap_or(f64::NAN)
}

fn parse_iso(text: &str) -> Option<f64> {
    let number = |from: usize, to: usize| {
        let part = text.get(from..to)?;
        part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse::<i64>().ok())?
    };
    let sep = |at: usize, c: u8| (text.as_bytes().get(at) == Some(&c)).then_some(());
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    sep(4, b'-')?;
    sep(7, b'-')?;
    sep(10, b'T')?;
    sep(13, b':')?;
    let (hour, minute) = (number(11, 13)?, number(14, 16)?);
    let mut at = 16;
    let mut second = 0;
    let mut millis = 0;
    if sep(at, b':').is_some() {
        second = number(17, 19)?;
        at = 19;
        if sep(at, b'.').is_some() {
            at += 1;
            let mut scale = 100;
            while let Some(digit) = text.as_bytes().get(at).filter(|b| b.is_ascii_digit()) {
                millis += i64::from(digit - b'0') * scale;
                scale /= 10;
                at += 1;
            }
        }
    }
    let offset = match text.get(at..)? {
        "Z" => 0,
        zone if zone.len() == 6 && &zone[3..4] == ":" => {
            let sign = match &zone[..1] {
                "+" => 1,
                "-" => -1,
                _ => return None,
            };
            sign * (number(at + 1, at + 3)? * 60 + number(at + 4, at + 6)?)
        }
        _ => return None,
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 24 || minute > 59 || second > 59 {
        return None;
    }
    // Days since 1970-01-01 (Howard Hinnant's civil-days sum).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(((days * 86_400 + hour * 3600 + (minute - offset) * 60 + second) * 1000 + millis) as f64)
}

pub fn state_from_row(row: &CardRow) -> CardState {
    let last = row.last_review_at.as_deref().map_or(f64::NAN, date_parse);
    CardState {
        due: date_parse(&row.due),
        stability: row.stability,
        difficulty: row.difficulty,
        reps: row.reps,
        lapses: row.lapses,
        last: last.is_finite().then_some(last),
    }
}

/// A row of the progress the API sends, as far as Practice reads it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProgressRow {
    pub lesson_id: String,
    pub completed_at: Option<String>,
}

pub fn completed_lesson_ids(progress: &[ProgressRow]) -> Vec<String> {
    progress.iter().filter(|p| p.completed_at.is_some()).map(|p| p.lesson_id.clone()).collect()
}

/// The decks of the flashcard lessons that have shipped on the learner's path.
pub fn practice_decks(instrument: Instrument, range: Option<VoiceRange>, completed: &[String]) -> Vec<&'static Deck> {
    let mut ids: Vec<&str> = Vec::new();
    for unit in path_for(instrument) {
        for lesson in unit.lessons.iter() {
            let Some(id) = lesson.deck else { continue };
            if !lesson.available || lesson.mode != LessonMode::StaffFlashcards {
                continue;
            }
            if lesson.practice_when_done && !completed.iter().any(|c| c == lesson.id.0) {
                continue;
            }
            if !ids.contains(&id.0) {
                ids.push(id.0);
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| if id == VOICE_RANGE_DECK { range.map(voice_deck) } else { deck(id) })
        .collect()
}

/// A card as the scheduler knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RememberedCard {
    pub card_id: String,
    pub state: CardState,
}

/// Due cards first (most overdue first), then new ones from `decks`, `limit` in all; `new_limit` caps only the new.
pub fn build_practice_session(
    rows: &[RememberedCard],
    decks: &[&Deck],
    now: f64,
    rand: &mut dyn FnMut() -> f64,
    limit: usize,
    new_limit: Option<usize>,
) -> Vec<Card> {
    let known: Vec<&RememberedCard> = rows.iter().filter(|r| parse_card_id(&r.card_id).is_some()).collect();
    let mut out: Vec<Card> = Vec::new();
    let mut taken: std::collections::HashSet<String> = Default::default();
    for row in due_cards(known.clone(), |r| &r.state, now, limit) {
        if taken.insert(row.card_id.clone()) {
            out.extend(parse_card_id(&row.card_id));
        }
    }
    let remembered: std::collections::HashSet<&str> = known.iter().map(|r| r.card_id.as_str()).collect();
    let mut fresh = Vec::new();
    for deck in decks {
        for card in deck_cards(deck) {
            if remembered.contains(card.id.as_str()) || !taken.insert(card.id.clone()) {
                continue;
            }
            fresh.push(card);
        }
    }
    let room = limit.saturating_sub(out.len()).min(new_limit.unwrap_or(usize::MAX));
    shuffle(&mut fresh, rand);
    out.extend(fresh.into_iter().take(room));
    out
}

/// The window "a day" means for the new-card allowance.
pub const NEW_CARD_WINDOW_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

/// How many staff cards the learner met for the first time in the last 24 hours.
pub fn new_cards_introduced(rows: &[CardRow], now: f64) -> usize {
    rows.iter()
        .filter(|r| {
            let Some(last) = r.last_review_at.as_deref() else { return false };
            let age = now - date_parse(last);
            r.reps == 1.0 && parse_card_id(&r.card_id).is_some() && age >= 0.0 && age < NEW_CARD_WINDOW_MS
        })
        .count()
}

pub fn new_cards_left(rows: &[CardRow], now: f64, new_per_day: f64) -> usize {
    let per_day = if new_per_day.is_finite() { new_per_day.floor().max(0.0) as usize } else { 0 };
    per_day.saturating_sub(new_cards_introduced(rows, now))
}

/// The `limit` reviewed staff cards the learner is least likely to recall right now.
pub fn build_weak_session(rows: &[RememberedCard], now: f64, limit: usize) -> Vec<Card> {
    let mut seen: std::collections::HashSet<&str> = Default::default();
    let mut ranked: Vec<(Card, f64, f64, f64)> = Vec::new();
    for row in rows {
        let Some(card) = parse_card_id(&row.card_id) else { continue };
        if seen.contains(row.card_id.as_str()) {
            continue;
        }
        let Some(recall) = recall_chance(&row.state, now) else { continue };
        seen.insert(&row.card_id);
        ranked.push((card, recall, row.state.lapses, row.state.stability));
    }
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then(b.2.total_cmp(&a.2)).then(a.3.total_cmp(&b.3)));
    ranked.into_iter().take(limit).map(|r| r.0).collect()
}

pub fn has_due_reviewed_card(rows: &[CardRow], now: f64) -> bool {
    let reviewed: Vec<CardState> =
        rows.iter().filter(|r| r.reps > 0.0 && parse_card_id(&r.card_id).is_some()).map(state_from_row).collect();
    !due_cards(reviewed, |s| s, now, 1).is_empty()
}

/// Whether the home shows its Practice link.
pub fn practice_available(
    rows: &[CardRow],
    progress: &[ProgressRow],
    now: f64,
    instrument: Instrument,
    range: Option<VoiceRange>,
    new_per_day: Option<f64>,
) -> bool {
    if has_due_reviewed_card(rows, now) {
        return true;
    }
    let met_flashcards = progress.iter().any(|p| {
        p.completed_at.is_some() && get_lesson(&p.lesson_id).is_some_and(|l| l.mode == LessonMode::StaffFlashcards)
    });
    if !met_flashcards {
        return false;
    }
    let remembered: Vec<RememberedCard> =
        rows.iter().map(|r| RememberedCard { card_id: r.card_id.clone(), state: state_from_row(r) }).collect();
    let new_limit = new_per_day.map(|n| new_cards_left(rows, now, n));
    let decks = practice_decks(instrument, range, &completed_lesson_ids(progress));
    !build_practice_session(&remembered, &decks, now, &mut || 0.0, 1, new_limit).is_empty()
}
