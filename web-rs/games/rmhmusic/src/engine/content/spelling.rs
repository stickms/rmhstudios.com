//! `content/spelling.ts`: sharps, flats and notes read in a key.

use super::decks::{Card, Deck};
use crate::engine::theory::clef::{Clef, clef_step, note_letter};
use crate::engine::theory::key_signatures::{Accidental, Key, KeyMode, KeySignature, key_signature, signature_letters};
use crate::engine::theory::scales::{Letter, note_glyphs, parse_note};

kit::names!(KeyCardKey { G = "G", D = "D", A = "A", F = "F", Bb = "Bb", Eb = "Eb" });

pub const KEY_CARD_KEYS: [KeyCardKey; 6] =
    [KeyCardKey::G, KeyCardKey::D, KeyCardKey::A, KeyCardKey::F, KeyCardKey::Bb, KeyCardKey::Eb];
pub const SHARP_KEYS: [KeyCardKey; 3] = [KeyCardKey::G, KeyCardKey::D, KeyCardKey::A];
pub const FLAT_KEYS: [KeyCardKey; 3] = [KeyCardKey::F, KeyCardKey::Bb, KeyCardKey::Eb];

const NATURAL_PCS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

fn staff_range(clef: Clef) -> (i32, i32) {
    match clef {
        Clef::Treble => (64, 77),
        Clef::Bass => (43, 57),
    }
}

fn is_natural(midi: i32) -> bool {
    NATURAL_PCS.contains(&midi.rem_euclid(12))
}

pub fn accidental_card_id(clef: Clef, midi: i32, accidental: i32) -> String {
    format!("{}:{midi}:{}", clef.word(), if accidental > 0 { "sharp" } else { "flat" })
}

pub fn key_card_id(key: KeyCardKey, clef: Clef, midi: i32) -> String {
    format!("key:{}:{}:{midi}", key.word(), clef.word())
}

fn naturals_in((low, high): (i32, i32)) -> impl Iterator<Item = i32> {
    (low..=high).filter(|&m| is_natural(m))
}

/// The natural a card is drawn on.
pub fn card_written(card: &Card) -> i32 {
    card.written.unwrap_or(card.midi)
}

/// -1, 0 or +1: how far the sounding pitch is from the natural it is written on.
pub fn card_alteration(card: &Card) -> i32 {
    (card.midi - card_written(card)).signum()
}

/// Whether the card is named by letter and accidental.
pub fn is_spelled_card(card: &Card) -> bool {
    card.accidental.is_some() || card.key.is_some()
}

pub fn alteration_glyph(a: i32) -> &'static str {
    match a.signum() {
        1 => "\u{266F}",
        -1 => "\u{266D}",
        _ => "",
    }
}

pub fn card_letter(card: &Card) -> char {
    note_letter(card_written(card))
}

/// The card's name as printed: "F", "F♯", "B♭".
pub fn spelled_name(card: &Card) -> String {
    format!("{}{}", card_letter(card), alteration_glyph(card_alteration(card)))
}

/// A card's name for a screen reader: "F sharp", "B flat", "G".
pub fn spelled_name_words(card: &Card, sharp: &str, flat: &str) -> String {
    let letter = card_letter(card);
    match card_alteration(card) {
        1 => format!("{letter} {sharp}"),
        -1 => format!("{letter} {flat}"),
        _ => letter.to_string(),
    }
}

pub fn key_card_tonic(key: KeyCardKey) -> String {
    parse_note(key.word()).map_or_else(|| key.word().to_string(), note_glyphs)
}

pub fn is_key_card_key(v: &str) -> bool {
    KEY_CARD_KEYS.iter().any(|k| k.word() == v)
}

fn major_key(key: KeyCardKey) -> Key {
    let tonic = parse_note(key.word()).expect("a key card's key is a note");
    Key { tonic, mode: KeyMode::Major }
}

pub fn key_signature_of(key: KeyCardKey) -> KeySignature {
    key_signature(major_key(key))
}

/// The letters the key's signature marks, and whether they are raised (1) or lowered (-1).
pub fn key_alterations(key: KeyCardKey) -> (Vec<Letter>, i32) {
    let sig = key_signature_of(key);
    (signature_letters(sig), if sig.accidental == Some(Accidental::Flat) { -1 } else { 1 })
}

/// What a key does to a letter.
pub fn key_alteration_of(key: KeyCardKey, letter: char) -> i32 {
    let (letters, alteration) = key_alterations(key);
    if letters.iter().any(|l| l.word().starts_with(letter)) { alteration } else { 0 }
}

pub fn accidental_cards(clef: Clef) -> Vec<Card> {
    let mut out = Vec::new();
    for written in naturals_in(staff_range(clef)) {
        for accidental in [1, -1] {
            let midi = written + accidental;
            if is_natural(midi) {
                continue;
            }
            out.push(Card {
                written: Some(written),
                accidental: Some(accidental),
                ..Card::natural(accidental_card_id(clef, midi, accidental), clef, midi)
            });
        }
    }
    out
}

pub fn key_cards(key: KeyCardKey) -> Vec<Card> {
    let mut out = Vec::new();
    for clef in [Clef::Treble, Clef::Bass] {
        for written in naturals_in(staff_range(clef)) {
            let midi = written + key_alteration_of(key, note_letter(written));
            out.push(Card {
                key: Some(key),
                written: (midi != written).then_some(written),
                ..Card::natural(key_card_id(key, clef, midi), clef, midi)
            });
        }
    }
    out
}

/// `SPELLED_DECKS`, in their order.
pub fn spelled_decks() -> [Deck; 4] {
    let deck = |id, clef, cards| Deck { cards: Some(cards), ..Deck::natural(id, clef, Vec::new()) };
    [
        deck("accidentals-treble", Clef::Treble, accidental_cards(Clef::Treble)),
        deck("accidentals-bass", Clef::Bass, accidental_cards(Clef::Bass)),
        deck("keys-sharps", Clef::Treble, SHARP_KEYS.into_iter().flat_map(key_cards).collect()),
        deck("keys-flats", Clef::Treble, FLAT_KEYS.into_iter().flat_map(key_cards).collect()),
    ]
}

/// Where a card sits on its staff, in steps above the clef's bottom line.
pub fn card_step(card: &Card) -> i32 {
    clef_step(card.clef, card_written(card))
}
