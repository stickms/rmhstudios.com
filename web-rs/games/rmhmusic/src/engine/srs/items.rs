//! `srs/items.ts`: the ids an FSRS card can be about.

use crate::engine::content::decks::is_known_card_id;
use crate::engine::theory::chords::ChordQuality;
use crate::engine::theory::clef::Clef;
use crate::engine::theory::intervals::IntervalName;
use crate::engine::theory::staff_intervals::{IntervalDirection, StaffIntervalName, is_staff_interval_name};

kit::names!(ItemFamily { Staff = "staff", Ear = "ear", Sprint = "sprint", Interval = "interval" });

const MIN_WRITTEN: i32 = 21;
const MAX_WRITTEN: i32 = 108;

/// `kind` is "interval" or "chord".
pub fn ear_item_id(kind: &str, name: &str) -> String {
    format!("ear:{kind}:{name}")
}

pub fn interval_item_id(direction: IntervalDirection, name: StaffIntervalName) -> String {
    format!("int:{}:{}", direction.word(), name.word())
}

pub fn sprint_note_item_id(clef: Clef, written: i32, accidental: i32) -> String {
    format!("sprint:note:{}:{written}:{accidental}", clef.word())
}

pub fn sprint_chord_item_id(clef: Clef, lowest_written: i32, quality: ChordQuality) -> String {
    format!("sprint:chord:{}:{lowest_written}:{}", clef.word(), quality.word())
}

fn valid_written(s: &str) -> bool {
    if s.is_empty() || s.len() > 3 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(n) = s.parse::<i32>() else { return false };
    (MIN_WRITTEN..=MAX_WRITTEN).contains(&n) && [0, 2, 4, 5, 7, 9, 11].contains(&(n % 12))
}

/// Which family an id belongs to, or None when no drill produces it.
pub fn item_family(id: &str) -> Option<ItemFamily> {
    if is_known_card_id(id) {
        return Some(ItemFamily::Staff);
    }
    let p: Vec<&str> = id.split(':').collect();
    match p[..] {
        ["ear", "interval", name] => IntervalName::parse(name).map(|_| ItemFamily::Ear),
        ["ear", "chord", name] => ChordQuality::parse(name).map(|_| ItemFamily::Ear),
        ["int", direction, name] => {
            (matches!(direction, "up" | "down") && is_staff_interval_name(name)).then_some(ItemFamily::Interval)
        }
        ["sprint", kind, clef, written, last] if Clef::parse(clef).is_some() && valid_written(written) => {
            let good = (kind == "note" && matches!(last, "-1" | "0" | "1"))
                || (kind == "chord" && ChordQuality::parse(last).is_some());
            good.then_some(ItemFamily::Sprint)
        }
        _ => None,
    }
}

pub fn is_known_item_id(id: &str) -> bool {
    item_family(id).is_some()
}
