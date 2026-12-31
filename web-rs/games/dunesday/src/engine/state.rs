//! The plan the reader keeps (`lib/dunesday/state.ts` and `components/dunesday/useDunesdayState.ts`): what they picked,
//! what they have seen, and what follows from it. Stored under `dunesday:v1` in the TypeScript's shape.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::date;
use super::schedule::{self, Plan, Remaining, Settings};
use super::tables::Title;
use super::value::Object;
use kit::data::{List, Text};

pub static TITLES: List<Title> = kit::table!("titles");

pub const DUNESDAY: &str = "2026-12-18";
pub const STORAGE_KEY: &str = "dunesday:v1";

pub const WEIGHTS_EVEN: [f64; 7] = [1.0; 7];
pub const WEIGHTS_WEEKENDS: [f64; 7] = [2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0];
pub const WEIGHTS_WEEKNIGHTS: [f64; 7] = [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0];
pub const WEIGHTS_WEEKENDS_ONLY: [f64; 7] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub id: String,
    pub title: String,
    pub minutes: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episodes: Option<f64>,
}

/// A title of the list, built in or the reader's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub franchise: &'static str,
    pub kind: &'static str,
    pub released: &'static str,
    pub minutes: f64,
    pub episodes: Option<f64>,
    pub chrono: f64,
    pub phase: u8,
    pub essential: bool,
    pub animated: bool,
    pub approx: bool,
    pub hook: &'static str,
}

impl Entry {
    pub fn is_series(&self) -> bool {
        self.kind == "series" && self.episodes.is_some_and(|n| n > 0.0)
    }
    fn of(t: &Title) -> Self {
        Self {
            id: t.id.0.to_owned(),
            title: t.title.0.to_owned(),
            franchise: t.franchise.0,
            kind: t.kind.0,
            released: t.released.0,
            minutes: t.minutes,
            episodes: t.episodes,
            chrono: t.chrono,
            phase: t.phase,
            essential: t.essential,
            animated: t.animated == Some(true),
            approx: t.approx == Some(true),
            hook: t.hook.0,
        }
    }
}

/// Every film and live-action series, no animation, no Lynch.
pub fn default_included(title: &Title) -> bool {
    title.animated != Some(true) && &*title.id != "dune-1984" && &*title.id != "dune-prophecy"
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub v: u8,
    pub settings: Settings,
    /// `release`, `story` or `custom`.
    pub order: String,
    /// `end`, `start` or `mixed`.
    pub dune_placement: String,
    pub custom_order: Vec<String>,
    pub included: BTreeMap<String, bool>,
    /// id to the day it was ticked off.
    pub watched: BTreeMap<String, String>,
    pub episodes_watched: BTreeMap<String, f64>,
    pub runtime_overrides: BTreeMap<String, f64>,
    pub custom_titles: Vec<Custom>,
    pub auto_replan: bool,
    pub watch_time: String,
    pub night: bool,
    pub spoiler_shield: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Everything,
    Essentials,
    Films,
    Default,
    None,
}

impl State {
    pub fn default(today: &str) -> Self {
        Self {
            v: 1,
            settings: Settings {
                start_date: today.to_owned(),
                deadline: date::add(DUNESDAY, -1),
                mode: "fit".to_owned(),
                minutes_per_day: 120.0,
                weekday_weights: WEIGHTS_EVEN,
                skip_dates: Vec::new(),
                overrun_pct: 25.0,
                split_films: false,
                used_on_start: None,
            },
            order: "release".to_owned(),
            dune_placement: "end".to_owned(),
            custom_order: Vec::new(),
            included: TITLES.iter().map(|t| (t.id.0.to_owned(), default_included(t))).collect(),
            watched: BTreeMap::new(),
            episodes_watched: BTreeMap::new(),
            runtime_overrides: BTreeMap::new(),
            custom_titles: Vec::new(),
            auto_replan: true,
            watch_time: "19:30".to_owned(),
            night: false,
            spoiler_shield: true,
        }
    }

    /// `hydrateState`: what is stored or shared over the defaults, field by field.
    pub fn hydrate(raw: &Object, today: &str) -> Self {
        let base = Self::default(today);
        let s = raw.object("settings");
        let day = |v: Option<String>| v.filter(|v| date::is_day(v));
        let number = |o: &Object, key: &str, low: f64, high: f64, or: f64| {
            o.get::<f64>(key).map_or(or, |v| v.clamp(low, high))
        };
        let one = |v: Option<String>, all: &[&str], or: &str| {
            v.filter(|v| all.contains(&v.as_str())).unwrap_or_else(|| or.to_owned())
        };
        let weights = s
            .get::<Vec<kit::json::Raw>>("weekdayWeights")
            .filter(|w| w.len() == 7)
            .map(|w| {
                let mut all = [1.0; 7];
                for (to, raw) in all.iter_mut().zip(&w) {
                    *to = kit::json::read::<f64>(&raw.0).map_or(1.0, |v| v.clamp(0.0, 4.0));
                }
                all
            })
            .unwrap_or(base.settings.weekday_weights);
        let custom_titles = raw
            .objects("customTitles")
            .iter()
            .filter_map(|c| {
                let id: String = c.get("id").filter(|id: &String| id.starts_with("custom-"))?;
                let title: String = c.get("title")?;
                let minutes: f64 = c.get("minutes").filter(|&m| m >= 0.0)?;
                Some(Custom {
                    id: cut(&id, 40),
                    title: cut(&title, 80),
                    minutes: super::round(minutes).min(6000.0),
                    episodes: c.get::<f64>("episodes").filter(|&e| e >= 1.0).map(|e| super::round(e).min(200.0)),
                })
            })
            .take(30)
            .collect();
        let numbers = |key: &str| {
            let mut all = raw.record::<f64>(key);
            all.retain(|_, v| *v >= 0.0);
            all
        };
        let mut included = base.included;
        included.extend(raw.record::<bool>("included"));
        let mut watched = raw.record::<String>("watched");
        watched.retain(|_, v| date::is_day(v));
        let mut skips = s.list::<String>("skipDates").unwrap_or_default();
        skips.retain(|v| date::is_day(v));
        skips.truncate(120);
        let mut custom_order = raw.list::<String>("customOrder").unwrap_or_default();
        custom_order.truncate(200);
        let time = |v: &String| {
            v.len() == 5 && v.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() })
        };
        Self {
            v: 1,
            settings: Settings {
                start_date: day(s.get("startDate")).unwrap_or(base.settings.start_date),
                deadline: day(s.get("deadline")).unwrap_or(base.settings.deadline),
                mode: one(s.get("mode"), &["pace", "fit"], &base.settings.mode),
                minutes_per_day: number(&s, "minutesPerDay", 5.0, 1440.0, base.settings.minutes_per_day),
                weekday_weights: weights,
                skip_dates: skips,
                overrun_pct: number(&s, "overrunPct", 0.0, 100.0, base.settings.overrun_pct),
                split_films: s.get("splitFilms").unwrap_or(base.settings.split_films),
                used_on_start: None,
            },
            order: one(raw.get("order"), &["story", "custom"], "release"),
            dune_placement: one(raw.get("dunePlacement"), &["start", "mixed"], "end"),
            custom_order,
            included,
            watched,
            episodes_watched: numbers("episodesWatched"),
            runtime_overrides: numbers("runtimeOverrides"),
            custom_titles,
            auto_replan: raw.get("autoReplan").unwrap_or(base.auto_replan),
            watch_time: raw.get("watchTime").filter(time).unwrap_or(base.watch_time),
            night: raw.get("night").unwrap_or(base.night),
            spoiler_shield: raw.get("spoilerShield").unwrap_or(base.spoiler_shield),
        }
    }

    pub fn all_titles(&self) -> Vec<Entry> {
        let own = self.custom_titles.iter().enumerate().map(|(index, c)| Entry {
            id: c.id.clone(),
            title: c.title.clone(),
            franchise: "extra",
            kind: if c.episodes.is_some_and(|n| n > 0.0) { "series" } else { "film" },
            released: "9999-12-31",
            minutes: c.minutes,
            episodes: c.episodes,
            chrono: 500.0 + index as f64,
            phase: 0,
            essential: false,
            animated: false,
            approx: false,
            hook: "",
        });
        TITLES.iter().map(Entry::of).chain(own).collect()
    }

    pub fn title(&self, id: &str) -> Option<Entry> {
        self.all_titles().into_iter().find(|t| t.id == id)
    }

    pub fn runtime(&self, title: &Entry) -> f64 {
        self.runtime_overrides.get(&title.id).copied().unwrap_or(title.minutes)
    }

    /// Every title, included or not, in the chosen order.
    pub fn ordered(&self) -> Vec<Entry> {
        let mut titles = self.all_titles();
        if self.order == "custom" && !self.custom_order.is_empty() {
            let at = |t: &Entry| {
                self.custom_order.iter().position(|id| *id == t.id).map_or(1e6 + t.chrono, |i| i as f64)
            };
            titles.sort_by(|a, b| at(a).total_cmp(&at(b)));
            return titles;
        }
        if self.order == "story" {
            titles.sort_by(|a, b| a.chrono.total_cmp(&b.chrono));
        } else {
            titles.sort_by(|a, b| a.released.cmp(b.released).then(a.chrono.total_cmp(&b.chrono)));
        }
        if self.dune_placement == "mixed" {
            return titles;
        }
        let (mut dune, mut rest): (Vec<_>, Vec<_>) = titles.into_iter().partition(|t| t.franchise == "dune");
        if self.dune_placement == "start" {
            dune.append(&mut rest);
            dune
        } else {
            rest.append(&mut dune);
            rest
        }
    }

    pub fn is_included(&self, title: &Entry) -> bool {
        self.included.get(&title.id).copied().unwrap_or(true)
    }

    pub fn is_watched(&self, title: &Entry) -> bool {
        self.watched.contains_key(&title.id)
    }

    pub fn remaining(&self) -> Vec<Remaining> {
        let mut out = Vec::new();
        for title in self.ordered() {
            if !self.is_included(&title) || self.is_watched(&title) {
                continue;
            }
            let total = self.runtime(&title);
            if title.is_series() {
                let episodes = title.episodes.unwrap_or(1.0);
                let seen = self.episodes_watched.get(&title.id).copied().unwrap_or(0.0).min(episodes - 1.0);
                let left = episodes - seen;
                out.push(Remaining {
                    minutes: (total * left) / episodes,
                    from_episode: Some(seen as u32 + 1),
                    episodes_left: Some(left as u32),
                    title,
                });
            } else {
                out.push(Remaining { minutes: total, from_episode: None, episodes_left: None, title });
            }
        }
        out
    }

    /// The settings as the planner should see them today.
    pub fn effective(&self, today: &str) -> Settings {
        let s = &self.settings;
        let start = if self.auto_replan && today > s.start_date.as_str() { today } else { s.start_date.as_str() };
        let mut used = 0.0;
        if start == today {
            for title in self.all_titles() {
                if self.watched.get(&title.id).map(String::as_str) == Some(today) && self.is_included(&title) {
                    used += self.runtime(&title);
                }
            }
        }
        Settings { start_date: start.to_owned(), used_on_start: Some(used), ..s.clone() }
    }

    pub fn progress(&self, today: &str) -> Progress {
        let mut p = Progress::default();
        let (mut total, mut seen) = (0.0, 0.0);
        for title in self.all_titles() {
            if !self.is_included(&title) {
                continue;
            }
            let runtime = self.runtime(&title);
            p.titles_total += 1;
            total += runtime;
            if self.is_watched(&title) {
                p.titles_watched += 1;
                seen += runtime;
            } else if title.is_series() {
                let episodes = title.episodes.unwrap_or(1.0);
                seen += runtime * self.episodes_watched.get(&title.id).copied().unwrap_or(0.0).min(episodes) / episodes;
            }
        }
        let days: BTreeSet<&str> = self.watched.values().map(String::as_str).collect();
        let mut cursor = date::parse(today);
        if !days.contains(today) {
            cursor -= 1;
        }
        while days.contains(date::format(cursor).as_str()) {
            p.streak += 1;
            cursor -= 1;
        }
        p.total_minutes = super::round(total);
        p.watched_minutes = super::round(seen);
        p
    }

    // What the reader does (`useDunesdayState`).

    pub fn toggle_included(&mut self, id: &str) {
        let now = self.included.get(id).copied().unwrap_or(true);
        self.included.insert(id.to_owned(), !now);
    }
    pub fn set_included<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, on: bool) {
        for id in ids {
            self.included.insert(id.to_owned(), on);
        }
    }
    pub fn toggle_watched(&mut self, id: &str, today: &str) {
        if self.watched.remove(id).is_none() {
            self.watched.insert(id.to_owned(), today.to_owned());
        }
    }
    pub fn mark_watched<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, today: &str) {
        for id in ids {
            self.watched.entry(id.to_owned()).or_insert_with(|| today.to_owned());
        }
    }
    pub fn set_episodes(&mut self, id: &str, n: f64, total: f64, today: &str) {
        self.episodes_watched.insert(id.to_owned(), n.min(total).max(0.0));
        // The last episode ticks the show; stepping back un-ticks it.
        if n >= total {
            self.watched.entry(id.to_owned()).or_insert_with(|| today.to_owned());
        } else {
            self.watched.remove(id);
        }
    }
    pub fn set_runtime(&mut self, id: &str, minutes: Option<f64>) {
        match minutes.filter(|m| m.is_finite() && *m > 0.0) {
            Some(m) => drop(self.runtime_overrides.insert(id.to_owned(), super::round(m).min(6000.0))),
            None => drop(self.runtime_overrides.remove(id)),
        }
    }
    /// `made` is `Date.now()`, which names it.
    pub fn add_custom(&mut self, title: &str, minutes: f64, episodes: Option<f64>, made: f64) {
        let id = ["custom-", &super::base36(made as u64)].concat();
        if self.custom_titles.len() < 30 {
            self.custom_titles.push(Custom { id: id.clone(), title: title.to_owned(), minutes, episodes });
        }
        self.included.insert(id.clone(), true);
        if self.order == "custom" {
            self.custom_order.push(id);
        }
    }
    pub fn remove_custom(&mut self, id: &str) {
        self.custom_titles.retain(|c| c.id != id);
        self.custom_order.retain(|x| x != id);
    }
    pub fn set_order(&mut self, order: &str) {
        // A custom order starts from what was being looked at.
        if order == "custom" && self.order != "custom" {
            self.custom_order = self.ordered().into_iter().map(|t| t.id).collect();
        }
        self.order = order.to_owned();
    }
    pub fn shift(&mut self, id: &str, delta: i64) {
        let mut list = self.custom_order.clone();
        if list.is_empty() {
            list = self.ordered().into_iter().map(|t| t.id).collect();
        }
        let Some(from) = list.iter().position(|x| x == id) else { return };
        let to = from as i64 + delta;
        if to < 0 || to >= list.len() as i64 {
            return;
        }
        let moved = list.remove(from);
        list.insert(to as usize, moved);
        self.custom_order = list;
        self.order = "custom".to_owned();
    }
    pub fn toggle_skip(&mut self, day: &str) {
        let skips = &mut self.settings.skip_dates;
        match skips.iter().position(|d| d == day) {
            Some(i) => drop(skips.remove(i)),
            None => {
                skips.push(day.to_owned());
                skips.sort();
            }
        }
    }
    pub fn preset(&mut self, preset: Preset) {
        for t in &TITLES {
            let on = match preset {
                Preset::Everything => true,
                Preset::None => false,
                Preset::Essentials => t.essential,
                Preset::Films => &*t.kind == "film" && &*t.id != "dune-1984",
                Preset::Default => default_included(t),
            };
            self.included.insert(t.id.0.to_owned(), on);
        }
    }
    pub fn reset_progress(&mut self) {
        self.watched.clear();
        self.episodes_watched.clear();
    }

    /// A `#plan=` link: its list and pace, over your own progress. None when the code is no plan.
    pub fn with_shared(&self, code: &str, today: &str) -> Option<Self> {
        let shared = Object::read(&super::base64::decode(code)?);
        let mine = Object::read(&kit::json::write(self)?);
        let settings = mine.object("settings").over(shared.object("settings"));
        let mut merged = mine.over(shared);
        merged.put("settings", &settings);
        let mut next = Self::hydrate(&merged, today);
        next.watched = self.watched.clone();
        next.episodes_watched = self.episodes_watched.clone();
        next.night = self.night;
        Some(next)
    }

    /// The code of a share link: the list and the pace, never the ticks.
    pub fn share_code(&self) -> String {
        let mut settings = Object::read(&kit::json::write(&self.settings).unwrap_or_default());
        settings.remove("startDate");
        let mut out = Object::default();
        out.put("settings", &settings);
        out.set("order", &self.order);
        out.set("dunePlacement", &self.dune_placement);
        if self.order == "custom" {
            out.set("customOrder", &self.custom_order);
        }
        let changed: BTreeMap<&String, bool> = self
            .included
            .iter()
            .filter(|(id, on)| TITLES.iter().find(|t| *t.id == ***id).is_none_or(|t| default_included(t) != **on))
            .map(|(id, on)| (id, *on))
            .collect();
        out.set("included", &changed);
        out.set("runtimeOverrides", &self.runtime_overrides);
        out.set("customTitles", &self.custom_titles);
        super::base64::encode(&out.text())
    }
}

/// As `String.slice`, by UTF-16 units, without splitting a character.
fn cut(text: &str, most: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= most
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub total_minutes: f64,
    pub watched_minutes: f64,
    pub titles_total: u32,
    pub titles_watched: u32,
    pub streak: u32,
}

/// The plan and all that follows from it on one day (`DunesdayProvider`).
pub struct Book {
    pub state: State,
    pub today: String,
    pub settings: Settings,
    pub plan: Plan,
    pub progress: Progress,
    pub remaining_minutes: f64,
    pub pct: f64,
    /// What a late plan would need: an average that finishes on time, and when the essentials alone would end.
    pub fit_minutes: Option<f64>,
    pub essentials_finish: Option<String>,
}

impl Book {
    pub fn new(state: State, today: &str) -> Self {
        let settings = state.effective(today);
        let work = state.remaining();
        let plan = schedule::build(&work, &settings);
        let progress = state.progress(today);
        let remaining_minutes = work.iter().map(|w| w.minutes).sum();
        let pct = match progress.total_minutes {
            total if total > 0.0 => super::round(progress.watched_minutes / total * 100.0),
            _ => 0.0,
        };
        let mut fit_minutes = None;
        let mut essentials_finish = None;
        if !plan.on_time {
            let fit = schedule::build(&work, &Settings { mode: "fit".to_owned(), ..settings.clone() });
            fit_minutes = (!fit.impossible).then_some(fit.minutes_per_day);
            let essentials: Vec<Remaining> = work.iter().filter(|w| w.title.essential).cloned().collect();
            if essentials.len() != work.len() {
                let pace = Settings { mode: "pace".to_owned(), minutes_per_day: plan.minutes_per_day, ..settings.clone() };
                essentials_finish = schedule::build(&essentials, &pace).finish_date;
            }
        }
        let today = today.to_owned();
        Self { state, today, settings, plan, progress, remaining_minutes, pct, fit_minutes, essentials_finish }
    }

    /// Everything that follows, anew: after the state or the day changed.
    pub fn follow(&mut self) {
        *self = Self::new(self.state.clone(), &self.today.clone());
    }

    pub fn tonight(&self) -> Option<&schedule::PlanDay> {
        self.plan.days.iter().find(|day| day.date == self.today)
    }

    /// The achievements held now, by key: one that is new during a visit is told of.
    pub fn earned(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let titles: Vec<Entry> =
            self.state.all_titles().into_iter().filter(|x| self.state.is_included(x)).collect();
        let seen = titles.iter().filter(|x| self.state.is_watched(x)).count();
        let mut add = |yes: bool, key: &str| {
            if yes {
                out.insert(key.to_owned());
            }
        };
        add(seen >= 1, "first");
        add(seen >= 10, "ten");
        add(!titles.is_empty() && seen * 2 >= titles.len(), "half");
        add(!titles.is_empty() && seen == titles.len(), "all");
        let done = |mut of: Box<dyn Iterator<Item = &Entry> + '_>| {
            let mut any = false;
            of.all(|x| {
                any = true;
                self.state.is_watched(x)
            }) && any
        };
        for phase in 1..=6_u8 {
            let of = titles.iter().filter(move |x| x.franchise == "mcu" && x.phase == phase);
            add(done(Box::new(of)), &format!("phase-{phase}"));
        }
        add(done(Box::new(titles.iter().filter(|x| x.franchise == "dune"))), "dune");
        add(self.progress.streak >= 3, "streak-3");
        add(self.progress.streak >= 7, "streak-7");
        out
    }
}
