//! `srs/insights.ts`: what the stored cards say about how the learner is doing. Where TypeScript reads the clock's
//! local day, the caller passes `day_end`.

use super::items::{ItemFamily, item_family};
use super::schedule::{DAY_MS, is_due, recall_chance};
use crate::engine::content::decks::parse_card_id;
use crate::engine::content::practice::{CardRow, state_from_row};
use crate::engine::content::spelling::{card_alteration, card_written, key_card_tonic};
use crate::engine::learn::miss::spelled_note_name;
use crate::engine::notes::midi_to_name;
use crate::engine::theory::chords::ChordQuality;
use crate::engine::theory::clef::Clef;
use crate::engine::theory::intervals::IntervalName;
use crate::engine::theory::staff_intervals::{IntervalDirection, StaffIntervalName};

pub const FAMILIES: [ItemFamily; 4] = [ItemFamily::Staff, ItemFamily::Interval, ItemFamily::Ear, ItemFamily::Sprint];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FamilyCounts {
    pub reviewed: usize,
    pub due_now: usize,
    pub due_today: usize,
    pub due_week: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strength {
    pub card_id: String,
    pub family: ItemFamily,
    pub recall: f64,
    pub stability: f64,
    pub reps: f64,
    pub lapses: f64,
}

/// One thing for each family (`Record<ItemFamily, T>`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ByFamily<T> {
    pub staff: T,
    pub interval: T,
    pub ear: T,
    pub sprint: T,
}

impl<T> ByFamily<T> {
    pub fn get(&self, family: ItemFamily) -> &T {
        match family {
            ItemFamily::Staff => &self.staff,
            ItemFamily::Interval => &self.interval,
            ItemFamily::Ear => &self.ear,
            ItemFamily::Sprint => &self.sprint,
        }
    }

    pub fn get_mut(&mut self, family: ItemFamily) -> &mut T {
        match family {
            ItemFamily::Staff => &mut self.staff,
            ItemFamily::Interval => &mut self.interval,
            ItemFamily::Ear => &mut self.ear,
            ItemFamily::Sprint => &mut self.sprint,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Insights {
    pub reviewed: usize,
    pub families: ByFamily<FamilyCounts>,
    /// Lowest recall first.
    pub weakest: ByFamily<Vec<Strength>>,
    /// Longest-lasting memory first.
    pub strongest: ByFamily<Vec<Strength>>,
}

pub const INSIGHT_LIST: usize = 6;

/// `day_end` is the last millisecond of the local day `now` falls in (`endOfLocalDay`).
pub fn build_insights(rows: &[CardRow], now: f64, day_end: f64, limit: usize) -> Insights {
    let mut out = Insights::default();
    let mut all: ByFamily<Vec<Strength>> = ByFamily::default();
    let week = now + 7.0 * DAY_MS;
    for row in rows {
        if row.reps <= 0.0 {
            continue;
        }
        let Some(family) = item_family(&row.card_id) else { continue };
        let state = state_from_row(row);
        let Some(recall) = recall_chance(&state, now) else { continue };
        out.reviewed += 1;
        let c = out.families.get_mut(family);
        c.reviewed += 1;
        c.due_now += usize::from(is_due(&state, now));
        c.due_today += usize::from(is_due(&state, now.max(day_end)));
        c.due_week += usize::from(is_due(&state, week));
        all.get_mut(family).push(Strength {
            card_id: row.card_id.clone(),
            family,
            recall,
            stability: state.stability,
            reps: row.reps,
            lapses: row.lapses,
        });
    }
    for f in FAMILIES {
        let mut weak = all.get(f).clone();
        weak.sort_by(|a, b| {
            a.recall.total_cmp(&b.recall).then(b.lapses.total_cmp(&a.lapses)).then(a.stability.total_cmp(&b.stability))
        });
        weak.truncate(limit);
        *out.weakest.get_mut(f) = weak;
        let mut strong: Vec<Strength> = all.get(f).iter().filter(|s| s.reps >= 2.0).cloned().collect();
        strong.sort_by(|a, b| b.stability.total_cmp(&a.stability).then(b.recall.total_cmp(&a.recall)));
        strong.truncate(limit);
        *out.strongest.get_mut(f) = strong;
    }
    out
}

/// What an item is, in parts a screen translates.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemLabel {
    Staff { clef: Clef, name: String, key: Option<String> },
    StaffInterval { direction: IntervalDirection, name: StaffIntervalName },
    EarInterval { name: IntervalName },
    EarChord { name: ChordQuality },
    SprintNote { clef: Clef, name: String },
    SprintChord { clef: Clef, root: String, quality: ChordQuality },
}

/// A written note's spelling: its letter, the accidental printed beside it, its octave.
fn spelled(written_midi: i32, accidental: i32) -> String {
    let natural = midi_to_name(f64::from(written_midi), false);
    let letter = &natural[..1];
    let octave = &natural[natural.find(|c: char| c == '-' || c.is_ascii_digit()).unwrap_or(1)..];
    let mark = if accidental > 0 {
        "\u{266F}"
    } else if accidental < 0 {
        "\u{266D}"
    } else {
        ""
    };
    format!("{letter}{mark}{octave}")
}

pub fn describe_item(card_id: &str) -> Option<ItemLabel> {
    let family = item_family(card_id)?;
    if family == ItemFamily::Staff {
        let card = parse_card_id(card_id)?;
        let name = spelled_note_name(card_written(&card), card_alteration(&card));
        return Some(ItemLabel::Staff { clef: card.clef, name, key: card.key.map(key_card_tonic) });
    }
    let p: Vec<&str> = card_id.split(':').collect();
    Some(match family {
        ItemFamily::Interval => ItemLabel::StaffInterval {
            direction: if p[1] == "up" { IntervalDirection::Up } else { IntervalDirection::Down },
            name: StaffIntervalName::parse(p[2])?,
        },
        ItemFamily::Ear if p[1] == "chord" => ItemLabel::EarChord { name: ChordQuality::parse(p[2])? },
        ItemFamily::Ear => ItemLabel::EarInterval { name: IntervalName::parse(p[2])? },
        _ => {
            let clef = Clef::parse(p[2])?;
            let written: i32 = p[3].parse().ok()?;
            if p[1] == "note" {
                ItemLabel::SprintNote { clef, name: spelled(written, p[4].parse().ok()?) }
            } else {
                ItemLabel::SprintChord { clef, root: spelled(written, 0), quality: ChordQuality::parse(p[4])? }
            }
        }
    })
}

pub fn recall_percent(recall: f64) -> i32 {
    kit::js::round(recall.clamp(0.0, 1.0) * 100.0)
}
