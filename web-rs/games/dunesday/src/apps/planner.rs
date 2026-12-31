//! Dunesday Planner (`PlannerApp.tsx`): the settings (`controls`) beside the marathon's status (`status`) and where the
//! hours go. `parts` is what the other marathon windows use too.

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

pub(crate) mod glyphs;
pub(crate) mod parts;

mod controls;
mod status;

use crate::engine::date;
use crate::engine::state::{Preset, State, TITLES};
use crate::ui::app::{App, At, Ctx};

/// How long a reset stays armed: the React button lets go when the keyboard leaves it, which the kit does not say.
const ARMED_MS: f64 = 6000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reset {
    Progress,
    All,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Mode(String),
    ModeArrow(usize, String),
    Rhythm(usize),
    RhythmArrow(usize, String),
    Start(String),
    Deadline(String),
    Hours(String),
    Minutes(String),
    Average(String),
    Weight(usize, bool),
    SkipDraft(String),
    SkipAdd,
    Skip(String),
    Overrun(String),
    Split,
    Replan,
    WatchTime(String),
    Preset(Preset),
    Reset(Reset),
    Disarm(u32),
}

pub struct Planner {
    /// The day off that is being picked.
    skip: String,
    armed: Option<(Reset, u32)>,
    serial: u32,
}

/// `Number(text) || 0`.
fn number(text: &str) -> f64 {
    text.trim().parse().ok().filter(|v: &f64| v.is_finite()).unwrap_or(0.0)
}

impl App for Planner {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self { skip: String::new(), armed: None, serial: 0 }
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        if !matches!(msg, Msg::Reset(_) | Msg::Disarm(_)) {
            self.armed = None;
        }
        let today = ctx.desk.book.today.clone();
        let state = &mut ctx.desk.book.state;
        match msg {
            Msg::Mode(mode) => state.settings.mode = mode,
            Msg::ModeArrow(at, key) => {
                let to = parts::step(at, controls::MODES.len(), &key);
                state.settings.mode = controls::MODES[to].to_owned();
                ctx.focus(".ds-os-win--active [data-seg=\"mode\"] [aria-checked=\"true\"]");
            }
            Msg::Rhythm(i) => rhythm(state, i),
            Msg::RhythmArrow(at, key) => {
                let custom = !controls::RHYTHMS.iter().any(|r| r.1 == state.settings.weekday_weights);
                rhythm(state, parts::step(at, if custom { 5 } else { 4 }, &key));
                ctx.focus(".ds-os-win--active [data-seg=\"rhythm\"] [aria-checked=\"true\"]");
            }
            Msg::Start(day) if date::is_day(&day) => state.settings.start_date = day,
            Msg::Deadline(day) if date::is_day(&day) => state.settings.deadline = day,
            Msg::Start(_) | Msg::Deadline(_) => {}
            Msg::Hours(text) => pace(state, number(&text), state.settings.minutes_per_day % 60.0),
            Msg::Minutes(text) => pace(state, (state.settings.minutes_per_day / 60.0).floor(), number(&text)),
            Msg::Average(text) => state.settings.minutes_per_day = number(&text),
            Msg::Weight(i, more) => {
                let mut next = state.settings.weekday_weights;
                if let Some(w) = next.get_mut(i) {
                    *w = (*w + if more { 0.5 } else { -0.5 }).clamp(0.0, 4.0);
                }
                if next.iter().any(|&w| w != 0.0) {
                    state.settings.weekday_weights = next;
                }
            }
            Msg::SkipDraft(day) => self.skip = if date::is_day(&day) { day } else { String::new() },
            Msg::SkipAdd => {
                if !self.skip.is_empty() && !state.settings.skip_dates.contains(&self.skip) {
                    state.toggle_skip(&std::mem::take(&mut self.skip));
                }
            }
            Msg::Skip(day) => state.toggle_skip(&day),
            Msg::Overrun(text) => state.settings.overrun_pct = number(&text),
            Msg::Split => state.settings.split_films = !state.settings.split_films,
            Msg::Replan => state.auto_replan = !state.auto_replan,
            Msg::WatchTime(time) if !time.is_empty() => state.watch_time = time,
            Msg::WatchTime(_) => {}
            Msg::Preset(preset) => state.preset(preset),
            Msg::Reset(what) => {
                if self.armed.is_some_and(|a| a.0 == what) {
                    match what {
                        Reset::Progress => state.reset_progress(),
                        Reset::All => *state = State::default(&today),
                    }
                    self.armed = None;
                } else {
                    self.serial += 1;
                    self.armed = Some((what, self.serial));
                    ctx.later(ARMED_MS, Msg::Disarm(self.serial));
                }
            }
            Msg::Disarm(serial) => {
                if self.armed.is_some_and(|a| a.1 == serial) {
                    self.armed = None;
                }
            }
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        html! {
            div class="ds-app-grid2" {
                (self.controls(at))
                div class="ds-stack" {
                    (self.status(at))
                    (mix(at))
                }
            }
        }
    }
}

fn rhythm(state: &mut State, i: usize) {
    if let Some(&(_, weights)) = controls::RHYTHMS.get(i) {
        state.settings.weekday_weights = weights;
    }
}

fn pace(state: &mut State, hours: f64, minutes: f64) {
    state.settings.minutes_per_day = (hours * 60.0 + minutes).clamp(5.0, 1440.0);
    state.settings.mode = "pace".to_owned();
}

/// Where the hours go: MCU films, series and specials, Dune, extras.
fn mix(at: &At<Msg>) -> Html {
    let t = at.t;
    let state = &at.desk.book.state;
    let all = state.all_titles();
    let mut sums = [0.0_f64; 4];
    for x in all.iter().filter(|x| state.is_included(x)) {
        let row = match (x.franchise, x.kind) {
            ("mcu", "film") => 0,
            ("mcu", _) => 1,
            ("dune", _) => 2,
            ("extra", _) => 3,
            _ => continue,
        };
        sums[row] += state.runtime(x);
    }
    let labels = [
        t.s("mix-films", "MCU films"),
        t.s("mix-series", "MCU series & specials"),
        t.s("mix-dune", "Dune"),
        t.s("mix-extra", "Your extras"),
    ];
    let total: f64 = sums.iter().filter(|&&m| m > 0.0).sum();
    let total = if total > 0.0 { total } else { 1.0 };
    let skipped = all.iter().take(TITLES.len()).filter(|x| !state.is_included(x)).count();
    let body = html! {
        @for (label, minutes) in labels.iter().zip(sums).filter(|row| row.1 > 0.0) {
            div {
                div class="ds-row" style="justify-content:space-between;font-size:14px" {
                    span { (label) }
                    strong { (crate::engine::round(minutes / 60.0) as u64) "h" }
                }
                (parts::progress(minutes / total, None, "", true, ""))
            }
        }
        @if skipped > 0 {
            span class="ds-hint" {
                (t.count("mix-skipped", "{{count}} title left out of the plan.", "{{count}} titles left out of the plan.",
                    skipped as i64))
            }
        }
    };
    let id = format!("ds-mix-{}", at.win.id);
    parts::group(&id, t.s("mix-title", "Where the hours go"), None, None, "ds-stack", Some("gap:10px"), body)
}
