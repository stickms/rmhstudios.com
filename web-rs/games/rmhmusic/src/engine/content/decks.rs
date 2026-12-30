//! `content/decks.ts`: the flashcard decks and how a session is dealt from one.

use std::sync::LazyLock;

use super::spelling::{KeyCardKey, spelled_decks};
use crate::engine::learn::schemas::VoiceRange;
use crate::engine::theory::clef::Clef;
use crate::engine::voice::{StaffCardRange, range_naturals, staff_card_range, voice_reading};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// `treble:64`, `treble:66:sharp`, `key:G:treble:66`, `grand:bass:60`. Stored with the card's schedule.
    pub id: String,
    pub clef: Clef,
    /// The sounding pitch.
    pub midi: i32,
    /// The natural the note is drawn on, when that is not `midi`.
    pub written: Option<i32>,
    /// The sign printed before the notehead: -1 flat, +1 sharp.
    pub accidental: Option<i32>,
    /// A key card: the major key whose signature is drawn after the clef.
    pub key: Option<KeyCardKey>,
    /// Drawn on the grand staff.
    pub grand: bool,
}

impl Card {
    pub fn natural(id: String, clef: Clef, midi: i32) -> Self {
        Self { id, clef, midi, written: None, accidental: None, key: None, grand: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deck {
    pub id: &'static str,
    pub clef: Clef,
    /// Natural notes only, lowest first. Empty for a deck that lists its `cards`.
    pub midis: Vec<i32>,
    pub cards: Option<Vec<Card>>,
    pub octave_clef: bool,
    pub low_card: bool,
    pub grand: bool,
}

impl Deck {
    pub fn natural(id: &'static str, clef: Clef, midis: Vec<i32>) -> Self {
        Self { id, clef, midis, cards: None, octave_clef: false, low_card: false, grand: false }
    }
}

pub fn card_id(clef: Clef, midi: i32) -> String {
    format!("{}:{midi}", clef.word())
}

pub fn grand_card_id(staff: Clef, midi: i32) -> String {
    format!("grand:{}:{midi}", staff.word())
}

fn grand_card(staff: Clef, midi: i32) -> Card {
    Card { grand: true, ..Card::natural(grand_card_id(staff, midi), staff, midi) }
}

fn naturals(low: i32, high: i32) -> Vec<i32> {
    (low..=high).filter(|m| [0, 2, 4, 5, 7, 9, 11].contains(&(m % 12))).collect()
}

fn voice_range_deck(range: VoiceRange) -> Deck {
    let reading = voice_reading(range);
    let id = match range {
        VoiceRange::Soprano => "voice-soprano",
        VoiceRange::Alto => "voice-alto",
        VoiceRange::Tenor => "voice-tenor",
        VoiceRange::Bass => "voice-bass",
    };
    Deck {
        octave_clef: reading.octave_clef,
        low_card: staff_card_range(range) == StaffCardRange::Low,
        ..Deck::natural(id, reading.clef, range_naturals(range).iter().map(|m| m + reading.written_shift).collect())
    }
}

/// `DECKS`, in their order.
pub static DECKS: LazyLock<Vec<Deck>> = LazyLock::new(|| {
    use Clef::{Bass, Treble};
    let mut decks = vec![
        Deck::natural("treble-lines", Treble, vec![64, 67, 71, 74, 77]),
        Deck::natural("treble-spaces", Treble, vec![65, 69, 72, 76]),
        Deck::natural("treble-all", Treble, naturals(60, 81)),
        Deck::natural("middle-c", Treble, vec![59, 60, 62, 72]),
        Deck::natural("bass-lines", Bass, vec![43, 47, 50, 53, 57]),
        Deck::natural("bass-spaces", Bass, vec![45, 48, 52, 55]),
        Deck::natural("bass-all", Bass, naturals(40, 60)),
        Deck {
            grand: true,
            cards: Some(vec![
                grand_card(Bass, 57),
                grand_card(Bass, 59),
                grand_card(Bass, 60),
                grand_card(Treble, 60),
                grand_card(Treble, 62),
                grand_card(Treble, 64),
            ]),
            ..Deck::natural("grand-middle", Treble, Vec::new())
        },
    ];
    decks.extend(spelled_decks());
    decks.extend([VoiceRange::Soprano, VoiceRange::Alto, VoiceRange::Tenor, VoiceRange::Bass].map(voice_range_deck));
    decks
});

/// `DECKS[id]`.
pub fn deck(id: &str) -> Option<&'static Deck> {
    DECKS.iter().find(|d| d.id == id)
}

pub fn voice_deck(range: VoiceRange) -> &'static Deck {
    deck(voice_range_deck(range).id).expect("every range has a deck")
}

pub const MAX_SESSION_CARDS: usize = 200;

fn to_card(deck: &Deck, midi: i32) -> Card {
    Card::natural(card_id(deck.clef, midi), deck.clef, midi)
}

pub fn deck_cards(deck: &Deck) -> Vec<Card> {
    deck.cards.clone().unwrap_or_else(|| deck.midis.iter().map(|&midi| to_card(deck, midi)).collect())
}

/// Every card some deck deals, by id (a later deck's wins, as in a `Map`).
static KNOWN_CARDS: LazyLock<std::collections::HashMap<String, Card>> =
    LazyLock::new(|| DECKS.iter().flat_map(deck_cards).map(|card| (card.id.clone(), card)).collect());

pub fn is_known_card_id(id: &str) -> bool {
    KNOWN_CARDS.contains_key(id)
}

pub fn parse_card_id(id: &str) -> Option<Card> {
    KNOWN_CARDS.get(id).cloned()
}

/// Fisher-Yates, in place, with an injected `rand` clamped to [0, 1).
pub fn shuffle<T>(items: &mut [T], rand: &mut dyn FnMut() -> f64) {
    for i in (1..items.len()).rev() {
        let r = rand();
        let unit = if r.is_finite() { r.max(0.0).min(1.0 - f64::EPSILON) } else { 0.0 };
        let j = (unit * (i + 1) as f64).floor() as usize;
        items.swap(i, j);
    }
}

/// Deal `count` values: shuffled and dealt through whole, then again, never the same twice in a row.
pub fn deal_rounds<T: Clone + PartialEq>(values: &[T], count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<T> {
    if values.is_empty() {
        return Vec::new();
    }
    let total = count.min(MAX_SESSION_CARDS);
    let mut out: Vec<T> = Vec::new();
    while out.len() < total {
        let mut round = values.to_vec();
        shuffle(&mut round, rand);
        if round.len() > 1 && out.last() == Some(&round[0]) {
            round.swap(0, 1);
        }
        let room = total - out.len();
        out.extend(round.into_iter().take(room));
    }
    out
}

/// Deal `count` cards from `deck`: no card twice in a row.
pub fn build_session(deck: &Deck, count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Card> {
    if let Some(cards) = &deck.cards {
        let at: Vec<usize> = (0..cards.len()).collect();
        return deal_rounds(&at, count, rand).into_iter().map(|i| cards[i].clone()).collect();
    }
    deal_rounds(&deck.midis, count, rand).into_iter().map(|midi| to_card(deck, midi)).collect()
}
