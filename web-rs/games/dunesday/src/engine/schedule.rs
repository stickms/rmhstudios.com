//! The scheduler: `lib/dunesday/schedule.ts`, function for function.

use serde::{Deserialize, Serialize};

use super::{date, round};
use super::state::Entry as Watch;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub start_date: String,
    pub deadline: String,
    /// `pace` or `fit`.
    pub mode: String,
    pub minutes_per_day: f64,
    pub weekday_weights: [f64; 7],
    pub skip_dates: Vec<String>,
    pub overrun_pct: f64,
    pub split_films: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_on_start: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanEntry {
    pub title_id: String,
    pub minutes: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<[u32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanDay {
    pub date: String,
    pub budget: f64,
    pub minutes: f64,
    pub entries: Vec<PlanEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub days: Vec<PlanDay>,
    pub finish_date: Option<String>,
    pub total_minutes: f64,
    pub minutes_per_day: f64,
    pub on_time: bool,
    pub slack_days: i64,
    pub impossible: bool,
}

/// What is left of one title.
#[derive(Clone, Debug)]
pub struct Remaining {
    pub title: Watch,
    pub minutes: f64,
    pub from_episode: Option<u32>,
    pub episodes_left: Option<u32>,
}

struct Unit {
    title: usize,
    minutes: f64,
    episode: Option<u32>,
    part: Option<[u32; 2]>,
}


fn units(items: &[Remaining], cap: f64, split: bool) -> Vec<Unit> {
    let mut units = Vec::new();
    for (title, item) in items.iter().enumerate() {
        let left = item.episodes_left.filter(|&n| n > 0);
        if let Some(left) = left.filter(|_| item.title.is_series()) {
            let per = item.minutes / f64::from(left);
            let from = item.from_episode.unwrap_or(1);
            units.extend((0..left).map(|i| Unit { title, minutes: per, episode: Some(from + i), part: None }));
        } else if split && item.minutes > cap && cap >= 30.0 {
            let parts = (item.minutes / cap).ceil() as u32;
            units.extend((1..=parts).map(|p| Unit {
                title,
                minutes: item.minutes / f64::from(parts),
                episode: None,
                part: Some([p, parts]),
            }));
        } else if item.minutes > 0.0 {
            units.push(Unit { title, minutes: item.minutes, episode: None, part: None });
        }
    }
    units
}

fn budget(day: i64, avg: f64, settings: &Settings) -> f64 {
    if !settings.skip_dates.is_empty() && settings.skip_dates.contains(&date::format(day)) {
        return 0.0;
    }
    let sum: f64 = settings.weekday_weights.iter().sum();
    if sum <= 0.0 {
        return 0.0;
    }
    (avg * 7.0 * settings.weekday_weights[date::weekday(day)]) / sum
}

const MAX_DAYS: usize = 3 * 365;

fn pack(items: &[Remaining], avg: f64, settings: &Settings) -> Vec<PlanDay> {
    let sum: f64 = settings.weekday_weights.iter().sum();
    let most = settings.weekday_weights.iter().copied().fold(f64::MIN, f64::max);
    let peak = if sum > 0.0 { (avg * 7.0 * most) / sum } else { avg };
    let units = units(items, peak.max(avg), settings.split_films);
    let mut days: Vec<PlanDay> = Vec::new();
    let overrun = 1.0 + settings.overrun_pct.max(0.0) / 100.0;
    let start = date::parse(&settings.start_date);
    let mut cursor = start;
    let mut i = 0;
    while i < units.len() && days.len() < MAX_DAYS {
        let full = budget(cursor, avg, settings);
        let allowed = match settings.used_on_start {
            Some(used) if cursor == start && used != 0.0 => (full - used).max(0.0),
            _ => full,
        };
        let mut day = PlanDay { date: date::format(cursor), budget: allowed, minutes: 0.0, entries: Vec::new() };
        if allowed > 0.0 {
            while let Some(unit) = units.get(i) {
                let fits = day.minutes + unit.minutes <= allowed * overrun + 0.5;
                if !(fits || day.entries.is_empty() && allowed == full) {
                    break;
                }
                push(&mut day, unit, &items[unit.title].title.id);
                i += 1;
            }
        }
        days.push(day);
        cursor += 1;
    }
    while days.last().is_some_and(|day| day.entries.is_empty()) {
        days.pop();
    }
    for day in &mut days {
        day.minutes = round(day.minutes);
        day.budget = round(day.budget);
        for entry in &mut day.entries {
            entry.minutes = round(entry.minutes);
        }
    }
    days
}

/// Consecutive episodes of one title on one day are one entry.
fn push(day: &mut PlanDay, unit: &Unit, id: &str) {
    match (day.entries.last_mut(), unit.episode) {
        (Some(last), Some(episode)) if last.title_id == id && last.episodes.is_some() => {
            last.episodes = last.episodes.map(|[from, _]| [from, episode]);
            last.minutes += unit.minutes;
        }
        _ => day.entries.push(PlanEntry {
            title_id: id.to_owned(),
            minutes: unit.minutes,
            episodes: unit.episode.map(|e| [e, e]),
            part: unit.part,
        }),
    }
    day.minutes += unit.minutes;
}

fn summarise(days: Vec<PlanDay>, avg: f64, settings: &Settings, impossible: bool) -> Plan {
    let finish_date = days.last().map(|day| day.date.clone());
    let total_minutes = days.iter().map(|day| day.minutes).sum();
    let slack_days = date::between(finish_date.as_deref().unwrap_or(&settings.start_date), &settings.deadline);
    Plan {
        days,
        finish_date,
        total_minutes,
        minutes_per_day: avg,
        on_time: slack_days >= 0,
        slack_days,
        impossible,
    }
}

pub fn build(items: &[Remaining], settings: &Settings) -> Plan {
    if settings.mode == "pace" {
        let avg = settings.minutes_per_day.max(5.0);
        return summarise(pack(items, avg, settings), avg, settings, false);
    }
    // The smallest average, in steps of 5 minutes, that finishes by the deadline.
    let (mut low, mut high) = (1_u32, 24 * 60 / 5);
    let finishes = |steps: u32| {
        let days = pack(items, f64::from(steps * 5), settings);
        let end = days.last().map_or(settings.start_date.as_str(), |day| day.date.as_str());
        let ok = date::between(end, &settings.deadline) >= 0;
        (days, ok)
    };
    let (days, ok) = finishes(high);
    if !ok {
        return summarise(days, f64::from(high * 5), settings, true);
    }
    while low < high {
        let mid = (low + high) / 2;
        if finishes(mid).1 {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    let avg = f64::from(high * 5);
    summarise(pack(items, avg, settings), avg, settings, false)
}

/// `2h 05m` or `45m`.
pub fn minutes(total: f64) -> String {
    let m = round(total).max(0.0) as u64;
    match (m / 60, m % 60) {
        (0, r) => format!("{r}m"),
        (h, r) if r < 10 => format!("{h}h 0{r}m"),
        (h, r) => format!("{h}h {r}m"),
    }
}
