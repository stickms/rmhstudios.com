//! `content/today.ts`: the Today hub's numbers.

use super::path::{Lesson, LessonMode, path_for};
use super::practice::{CardRow, new_cards_introduced, state_from_row};
use crate::engine::learn::schemas::Instrument;
use crate::engine::srs::insights::{ByFamily, FAMILIES, build_insights};
use crate::engine::srs::items::{ear_item_id, interval_item_id};
use crate::engine::srs::schedule::is_due;
use crate::engine::theory::staff_intervals::staff_interval_lesson;

/// The ids of `SPRINT_LEVELS` (`sprint/levels.ts`), easiest first.
const SPRINT_LEVEL_IDS: [&str; 6] = ["note", "note-both", "accidental", "triad", "inversion", "bar"];

#[derive(Clone, Debug, PartialEq)]
pub struct TodayData {
    pub due: ByFamily<usize>,
    pub reviewed: ByFamily<usize>,
    pub total_due: usize,
    pub new_per_day: usize,
    pub new_introduced: usize,
    pub new_left: usize,
    /// The ear lesson with the most due items (its id, how many).
    pub ear: Option<(&'static str, usize)>,
    pub interval: Option<(&'static str, usize)>,
    /// The Sprint level with the most due items (its id, how many).
    pub sprint: Option<(&'static str, usize)>,
}

/// The Sprint level a Sprint item belongs to.
pub fn sprint_level_of(card_id: &str) -> Option<&'static str> {
    let p: Vec<&str> = card_id.split(':').collect();
    if p[0] != "sprint" {
        return None;
    }
    match p.get(1) {
        Some(&"chord") => Some("triad"),
        Some(&"note") if p.get(4) != Some(&"0") => Some("accidental"),
        Some(&"note") if p.get(2) == Some(&"bass") => Some("note-both"),
        Some(&"note") => Some("note"),
        _ => None,
    }
}

fn most(instrument: Instrument, count: impl Fn(&Lesson) -> usize) -> Option<(&'static str, usize)> {
    let mut best: Option<(&'static str, usize)> = None;
    for unit in path_for(instrument) {
        for lesson in unit.lessons.0 {
            if !lesson.available {
                continue;
            }
            let n = count(lesson);
            if n > 0 && best.is_none_or(|(_, due)| n > due) {
                best = Some((lesson.id.0, n));
            }
        }
    }
    best
}

pub fn build_today(rows: &[CardRow], now: f64, new_per_day: f64, instrument: Instrument) -> TodayData {
    let insights = build_insights(rows, now, now, 0);
    let mut due = ByFamily::<usize>::default();
    let mut reviewed = ByFamily::<usize>::default();
    let mut total_due = 0;
    for f in FAMILIES {
        *due.get_mut(f) = insights.families.get(f).due_now;
        *reviewed.get_mut(f) = insights.families.get(f).reviewed;
        total_due += insights.families.get(f).due_now;
    }
    let due_ids: std::collections::HashSet<&str> = rows
        .iter()
        .filter(|r| r.reps > 0.0 && is_due(&state_from_row(r), now))
        .map(|r| r.card_id.as_str())
        .collect();

    let ear = most(instrument, |lesson| {
        let kind = match lesson.mode {
            LessonMode::EarInterval => "interval",
            LessonMode::EarChord => "chord",
            _ => return 0,
        };
        lesson.pool.map_or(0, |pool| pool.iter().filter(|name| due_ids.contains(ear_item_id(kind, name.0).as_str())).count())
    });
    let interval = most(instrument, |lesson| {
        if lesson.mode != LessonMode::StaffIntervals {
            return 0;
        }
        let Some(setting) = staff_interval_lesson(lesson.id.0) else { return 0 };
        setting
            .directions
            .iter()
            .flat_map(|&d| setting.pool.iter().map(move |&name| interval_item_id(d, name)))
            .filter(|id| due_ids.contains(id.as_str()))
            .count()
    });

    let mut sprint: Option<(&'static str, usize)> = None;
    for level in SPRINT_LEVEL_IDS {
        let n = due_ids.iter().filter(|id| sprint_level_of(id) == Some(level)).count();
        if n > 0 && sprint.is_none_or(|(_, due)| n > due) {
            sprint = Some((level, n));
        }
    }

    let per_day = if new_per_day.is_finite() { new_per_day.floor().max(0.0) as usize } else { 0 };
    let new_introduced = new_cards_introduced(rows, now);
    TodayData {
        due,
        reviewed,
        total_due,
        new_per_day: per_day,
        new_introduced,
        new_left: per_day.saturating_sub(new_introduced),
        ear,
        interval,
        sprint,
    }
}
