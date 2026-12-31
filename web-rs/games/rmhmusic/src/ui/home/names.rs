//! Words for what the learner is drilled on (`item-names.ts`, `ear-names.ts`, `interval-text.ts`, `sprint-text.ts`).

use kit::T;

use crate::engine::srs::insights::ItemLabel;
use crate::engine::theory::clef::Clef;

/// An interval's name as the ear lessons say it.
fn ear_interval(t: T, word: &str) -> String {
    t.of(&["ear-interval-", word].concat(), word).to_owned()
}

fn quality(t: T, word: &str) -> String {
    t.of(&["chord-quality-", word].concat(), word).to_owned()
}

/// An interval's name as the reading lessons' answers say it: "Minor second".
fn interval_label(t: T, word: &str) -> String {
    let mut english = word.replace('-', " ");
    if let Some(first) = english.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    t.of(&["interval-name-", word].concat(), &english).to_owned()
}

fn clef_word(t: T, clef: Clef) -> &'static str {
    if clef == Clef::Bass { t.s("item-clef-bass", "bass") } else { t.s("item-clef-treble", "treble") }
}

pub fn item_name(t: T, label: &ItemLabel) -> String {
    use crate::engine::theory::staff_intervals::IntervalDirection;
    match label {
        ItemLabel::Staff { clef, name, key } => match key {
            Some(key) => t.with("item-staff-key", "{{note}} in {{key}} major", &[("note", name), ("key", key)]),
            None if *clef == Clef::Bass => {
                t.with("flash-card-named-bass", "{{note}} on the bass staff", &[("note", name)])
            }
            None => t.with("flash-card-named-treble", "{{note}} on the treble staff", &[("note", name)]),
        }
        .into_owned(),
        ItemLabel::StaffInterval { direction, name } => {
            let direction = if *direction == IntervalDirection::Down {
                t.s("item-direction-down", "going down")
            } else {
                t.s("item-direction-up", "going up")
            };
            let name = interval_label(t, name.word());
            t.with("item-staff-interval", "{{name}}, {{direction}}", &[("name", &name), ("direction", &direction)])
                .into_owned()
        }
        ItemLabel::EarInterval { name } => {
            t.with("item-ear-interval", "Interval: {{name}}", &[("name", &ear_interval(t, name.word()))]).into_owned()
        }
        ItemLabel::EarChord { name } => {
            t.with("item-ear-chord", "Chord: {{name}}", &[("name", &quality(t, name.word()))]).into_owned()
        }
        ItemLabel::SprintNote { clef, name } => t
            .with(
                "item-sprint-note",
                "Reading {{note}}, {{clef}} clef",
                &[("note", name), ("clef", &clef_word(t, *clef))],
            )
            .into_owned(),
        ItemLabel::SprintChord { clef, root, quality: kind } => t
            .with(
                "item-sprint-chord",
                "{{root}} {{quality}} chord, {{clef}} clef",
                &[("root", root), ("quality", &quality(t, kind.word())), ("clef", &clef_word(t, *clef))],
            )
            .into_owned(),
    }
}

/// A sprint level's name.
pub fn level_name(t: T, id: &str) -> Option<&'static str> {
    let (key, english) = match id {
        "note" => ("sprint-level-note", "One note"),
        "note-both" => ("sprint-level-more-notes", "More notes"),
        "accidental" => ("sprint-level-accidental", "Sharps and flats"),
        "triad" => ("sprint-level-triad", "Triads"),
        "inversion" => ("sprint-level-inversion", "Inverted triads"),
        "bar" => ("sprint-level-bar", "Four notes in a row"),
        _ => return None,
    };
    Some(t.s(key, english))
}
