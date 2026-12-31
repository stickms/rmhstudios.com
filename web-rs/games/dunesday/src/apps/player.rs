//! Dunesday Media Player (`PlayerApp.tsx`): the next night's lineup. It streams nothing: it times what you watch
//! elsewhere and ticks it off.

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

use super::planner::glyphs::{self, glyph};
use super::planner::parts::{self, LONG, fmt_day, label};
use crate::engine::apps::AppId;
use crate::engine::os::Params;
use crate::engine::schedule::{PlanDay, minutes};
use crate::ui::app::{App, At, Ctx};
use crate::ui::icons::icon;
use crate::ui::msg::Msg as Desktop;
use crate::ui::sfx::Sfx;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Select(usize),
    Play,
    /// A second of the timer's, and which run of it.
    Second(u32),
    Done(String),
    Mute,
    Planner,
}

#[derive(Default)]
pub struct Player {
    index: usize,
    playing: bool,
    elapsed: u32,
    /// Numbers the timer's runs: a second of an older one is late.
    run: u32,
}

fn next<'a>(days: &'a [PlanDay], today: &str) -> Option<&'a PlanDay> {
    days.iter().find(|d| d.date.as_str() >= today && !d.entries.is_empty())
}

fn clock(s: u32) -> String {
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

impl App for Player {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self::default()
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        let book = &ctx.desk.book;
        let entries = next(&book.plan.days, &book.today).map_or(&[][..], |d| &d.entries);
        // The plan re-flows when something is ticked off.
        if self.index >= entries.len() {
            self.index = 0;
        }
        let entry = entries.get(self.index).cloned();
        let count = entries.len();
        match msg {
            Msg::Select(i) => {
                if i < count {
                    self.index = i;
                    self.stop();
                    ctx.sfx(Sfx::Tick);
                }
            }
            Msg::Play => {
                if entry.is_some() {
                    ctx.sfx(Sfx::Bloop);
                    self.playing = !self.playing;
                    self.run += 1;
                    if self.playing {
                        ctx.later(1000.0, Msg::Second(self.run));
                    }
                }
            }
            Msg::Second(run) => {
                if self.playing && run == self.run {
                    let total = entry.map_or(0.0, |e| e.minutes * 60.0) as u32;
                    let most = if total > 0 { total } else { self.elapsed + 1 };
                    self.elapsed = (self.elapsed + 1).min(most);
                    ctx.later(1000.0, Msg::Second(run));
                }
            }
            // Named, so that a second press does not tick off what slid into its place.
            Msg::Done(what) => {
                let Some(entry) = entry.filter(|e| what == mark(e)) else { return };
                let today = ctx.desk.book.today.clone();
                let state = &mut ctx.desk.book.state;
                let Some(title) = state.title(&entry.title_id) else { return };
                match (entry.episodes, title.episodes.filter(|&n| n > 0.0)) {
                    (Some([_, last]), Some(total)) => state.set_episodes(&title.id, f64::from(last), total, &today),
                    _ if entry.part.is_none_or(|[a, b]| a == b) => state.mark_watched([title.id.as_str()], &today),
                    _ => {}
                }
                ctx.sfx(Sfx::Chime);
                self.stop();
                if entry.part.is_some_and(|[a, b]| a < b) {
                    self.index = (self.index + 1).min(count.saturating_sub(1));
                }
            }
            Msg::Mute => ctx.desktop(Desktop::Mute),
            Msg::Planner => ctx.open(AppId::Planner, Params::new()),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let today = book.today.as_str();
        let day = next(&book.plan.days, today);
        let entries = day.map_or(&[][..], |d| &d.entries);
        let index = if self.index < entries.len() { self.index } else { 0 };
        let entry = entries.get(index);
        let titles = book.state.all_titles();
        let title = entry.and_then(|e| parts::find(&titles, &e.title_id));
        let total = entry.map_or(0.0, |e| e.minutes * 60.0) as u32;
        let done = if total > 0 { f64::from(self.elapsed) / f64::from(total) } else { 0.0 };
        let watched = t.s("wmp-watched", "Mark as watched");
        let muted = at.desk.muted;
        html! {
            div class=(if self.playing { "ds-wmp ds-wmp--playing" } else { "ds-wmp" }) {
                div class="ds-wmp-main" {
                    div class="ds-wmp-stage" {
                        div class="ds-wmp-viz" aria-hidden="true" {
                            @for i in 0..9_u32 {
                                span style={ "animation-delay:" (kit::js::short(-f64::from(i * 37) / 100.0)) "s" } {}
                            }
                        }
                        @if let (Some(title), Some(entry)) = (title, entry) {
                            div class="ds-wmp-now" data-key="now" {
                                (icon(if title.kind == "series" { "series" } else { "film" }, 64))
                                h2 { (label(t, &titles, entry)) }
                                p { (title.hook) }
                                p class="ds-wmp-meta" {
                                    @if !title.released.starts_with("9999") {
                                        (title.released.get(..4).unwrap_or_default()) " · "
                                    }
                                    (minutes(entry.minutes))
                                }
                            }
                        } @else {
                            div class="ds-wmp-now" data-key="none" {
                                (icon("player", 64))
                                h2 { (t.s("wmp-empty", "Nothing scheduled")) }
                                p { (t.s("wmp-empty-text", "Your watch list is done — or empty. Open the planner to add titles.")) }
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::Planner)) {
                                    (t.s("ie-open-planner", "Open the planner"))
                                }
                            }
                        }
                    }
                    aside class="ds-wmp-list" aria-label=(t.s("wmp-playlist", "Playlist")) {
                        header {
                            strong { (t.s("wmp-tonight", "Tonight")) }
                            @if let Some(day) = day {
                                span {
                                    @if day.date == today { (t.s("wmp-today", "Today")) } @else { (fmt_day(&day.date, LONG)) }
                                    " · " (minutes(day.minutes))
                                }
                            }
                        }
                        ol {
                            @for (i, e) in entries.iter().enumerate() {
                                li data-key={ (e.title_id) "-" (i) } {
                                    button type="button" aria-current=[(i == index).then_some("true")]
                                        class=[(i == index).then_some("ds-wmp-on")] data-do=(at.act(Msg::Select(i))) {
                                        span class="ds-wmp-n" { (i + 1) }
                                        span class="ds-wmp-t" { (label(t, &titles, e)) }
                                        span class="ds-wmp-d" { (minutes(e.minutes)) }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="ds-wmp-seek" {
                    span { (clock(self.elapsed)) }
                    span class="ds-wmp-track" role="progressbar" aria-label=(t.s("wmp-progress", "Watch timer"))
                        aria-valuemin="0" aria-valuemax=(total.max(1)) aria-valuenow=(self.elapsed) {
                        span style={ "transform:scaleX(" (kit::js::short(done)) ")" } {}
                    }
                    span { (clock(total)) }
                }
                div class="ds-wmp-controls" {
                    button type="button" class="ds-wmp-btn ds-wmp-btn--done" disabled[entry.is_none()]
                        data-do=(at.act(Msg::Done(entry.map(mark).unwrap_or_default()))) aria-label=(watched)
                        title=(watched) {
                        (glyph(glyphs::CHECK, 18))
                    }
                    span class="ds-wmp-transport" {
                        button type="button" class="ds-wmp-btn" disabled[index == 0]
                            data-do=(at.act(Msg::Select(index.saturating_sub(1)))) aria-label=(t.s("wmp-prev", "Previous")) {
                            (glyph(glyphs::SKIP_BACK, 16))
                        }
                        button type="button" class="ds-wmp-play" disabled[entry.is_none()] data-do=(at.act(Msg::Play))
                            aria-label=(if self.playing { t.s("wmp-pause", "Pause timer") } else { t.s("wmp-play", "Start timer") })
                            aria-pressed=(if self.playing { "true" } else { "false" }) {
                            (glyph(if self.playing { glyphs::PAUSE } else { glyphs::PLAY }, 24))
                        }
                        button type="button" class="ds-wmp-btn" disabled[index + 1 >= entries.len()]
                            data-do=(at.act(Msg::Select(index + 1))) aria-label=(t.s("wmp-next", "Next")) {
                            (glyph(glyphs::SKIP_FORWARD, 16))
                        }
                    }
                    button type="button" class="ds-wmp-btn" data-do=(at.act(Msg::Mute))
                        aria-pressed=(if muted { "true" } else { "false" })
                        aria-label=(if muted { t.s("unmute", "Turn sounds on") } else { t.s("mute", "Mute sounds") }) {
                        (glyph(if muted { glyphs::VOLUME_X } else { glyphs::VOLUME_2 }, 16))
                    }
                }
            }
        }
    }
}

/// What tells one entry from another.
fn mark(e: &crate::engine::schedule::PlanEntry) -> String {
    let [a, b] = e.episodes.or(e.part).unwrap_or_default();
    format!("{}:{a}:{b}", e.title_id)
}

impl Player {
    fn stop(&mut self) {
        (self.elapsed, self.playing) = (0, false);
        self.run += 1;
    }
}
