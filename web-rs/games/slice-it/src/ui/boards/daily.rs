//! The daily challenge (`modes/DailyPanel.tsx`): one song, one set of modifiers, one attempt, one board a day. All of
//! it is the server's; a run is filed with the receipt the song's read gave.

use kit::{Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::shared::RunModifiers;
use super::super::{Intent, Msg as Root, Shared};
use super::{Armed, parts};
use crate::engine::run_tracker::RunTracker;
use crate::engine::types::{Difficulty, Modifiers, RunStats};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Play,
    #[serde(skip)]
    Got(u32, Option<Box<Daily>>),
    /// A second of the countdown.
    Tick(u32),
    /// The attempt was filed, or refused; nothing is said either way.
    Filed,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Selection {
    day_key: String,
    song_id: String,
    title: String,
    artist: String,
    cover_url: Option<String>,
    difficulty: Difficulty,
    modifiers: Modifiers,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Line {
    rank: u32,
    user_id: String,
    name: String,
    score: f64,
    accuracy: f64,
    max_combo: u32,
    cleared: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Daily {
    selection: Option<Selection>,
    board: Vec<Line>,
    entry: Option<Line>,
    my_rank: Option<u32>,
    resets_in_ms: f64,
}

#[derive(Default)]
pub struct State {
    daily: Option<Box<Daily>>,
    loading: bool,
    failed: bool,
    /// When the day turns, on `cx.clock`; counted from the server's answer, so a wrong clock does not matter.
    ends: f64,
    remaining: f64,
    /// Which opening this is: an older one's answer and seconds are left.
    asked: u32,
}

impl State {
    /// The panel is gone: its countdown stops.
    pub(crate) fn hide(&mut self) {
        self.asked += 1;
    }
}

fn wrap(msg: Msg) -> Root {
    Root::Boards(super::Msg::Daily(msg))
}

pub(crate) fn show(state: &mut State, cx: &mut Cx<Root>) {
    state.asked += 1;
    state.loading = true;
    let asked = state.asked;
    cx.get("/api/slice-it/daily", move |answer| wrap(Msg::Got(asked, answer.found::<Daily>().map(Box::new))));
}

pub(crate) fn update(
    state: &mut State,
    tracker: &mut RunTracker<Armed>,
    shared: &mut Shared,
    msg: Msg,
    cx: &mut Cx<Root>,
) {
    match msg {
        Msg::Got(asked, daily) if asked == state.asked => {
            state.loading = false;
            state.failed = daily.is_none();
            if let Some(daily) = daily {
                state.remaining = daily.resets_in_ms;
                state.ends = cx.clock + daily.resets_in_ms;
                state.daily = Some(daily);
                if state.remaining > 0.0 {
                    cx.later(1000.0, wrap(Msg::Tick(asked)));
                }
            }
        }
        Msg::Tick(asked) if asked == state.asked => {
            state.remaining = (state.ends - cx.clock).max(0.0);
            if state.remaining > 0.0 {
                cx.later(1000.0, wrap(Msg::Tick(asked)));
            }
        }
        Msg::Play => {
            let Some(daily) = state.daily.as_deref().filter(|daily| daily.entry.is_none()) else { return };
            let Some(selection) = &daily.selection else { return };
            tracker.arm(Armed::Daily { song_id: selection.song_id.clone() });
            shared.ask(Intent::RunModifiers(RunModifiers::Exactly(selection.modifiers)));
            shared.ask(Intent::StartRun { song_id: selection.song_id.clone(), chart_id: None, multiplayer: false });
        }
        _ => {}
    }
}

/// Files the day's attempt.
pub(crate) fn submit(song_id: &str, stats: &RunStats, token: Option<&str>, cx: &mut Cx<Root>) {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Body<'a> {
        song_id: &'a str,
        score: i64,
        accuracy: f64,
        max_combo: u32,
        cleared: bool,
        run_token: &'a str,
        notes_resolved: u32,
    }
    let body = Body {
        song_id,
        score: stats.score.round().max(0.0) as i64,
        accuracy: stats.accuracy.clamp(0.0, 100.0),
        max_combo: stats.max_combo,
        cleared: !stats.failed,
        run_token: token.unwrap_or_default(),
        notes_resolved: stats.notes_resolved,
    };
    cx.send("POST", "/api/slice-it/daily/submit", Some(&body), |_| wrap(Msg::Filed));
}

fn countdown(ms: f64) -> String {
    let total = (ms / 1000.0).floor().max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", total / 3600, total % 3600 / 60, total % 60)
}

pub(crate) fn view(state: &State, _shared: &Shared) -> Html {
    let t = use_t("r-slice-it");
    let daily = state.daily.as_deref();
    let selection = daily.and_then(|daily| daily.selection.as_ref());
    let spent = daily.is_some_and(|daily| daily.entry.is_some());
    let chip = "neumorphic-inset rounded-full px-3 py-1 text-[10px] font-black uppercase tracking-widest text-slice-text-muted";
    html! {
        div class="slice-doc-panel flex flex-col h-full min-h-0 overflow-y-auto p-4 sm:p-6 gap-5" {
            div class="flex items-center gap-3" {
                button type="button" data-do=(act(&Root::Boards(super::Msg::Library)))
                    class=(parts::button(parts::GHOST, "text-slice-text-muted hover:text-slice-text rounded-lg font-black uppercase tracking-wide text-xs")) {
                    (t.s("back", "Back"))
                }
                h2 class="flex items-center gap-2 text-lg sm:text-xl font-black uppercase tracking-tight text-slice-text" {
                    (parts::calendar("w-5 h-5"))
                    (t.s("daily-challenge", "Daily Challenge"))
                }
                span class="ms-auto text-xs font-black tabular-nums text-slice-text-muted uppercase tracking-widest" {
                    (t.s("daily-resets-in", "Resets in")) " " (countdown(state.remaining))
                }
            }
            @if state.loading {
                div class="flex items-center gap-2 text-slice-text-muted font-bold uppercase text-xs tracking-widest" {
                    (parts::loader("w-4 h-4 animate-spin"))
                    (t.s("loading", "Loading"))
                }
            }
            @if state.failed {
                p class="neumorphic-inset rounded-2xl p-4 text-sm font-bold arrive" {
                    (t.s("daily-load-failed", "Could not load the daily challenge."))
                }
            }
            @if !state.loading && !state.failed && selection.is_none() {
                p class="neumorphic-inset rounded-2xl p-4 text-sm font-bold text-slice-text-muted arrive" {
                    (t.s("daily-none", "No daily challenge yet — the library needs more well-played charts before one can be chosen."))
                }
            }
            @if let Some(selection) = selection {
                div class="neumorphic rounded-3xl p-5 flex flex-col sm:flex-row gap-5 items-start arrive" {
                    @if let Some(cover) = selection.cover_url.as_deref().filter(|url| !url.is_empty()) {
                        img src=(cover) alt="" class="w-24 h-24 rounded-2xl object-cover shrink-0";
                    } @else {
                        div class="w-24 h-24 rounded-2xl neumorphic-inset shrink-0" {}
                    }
                    div class="min-w-0 flex-1" {
                        div class="text-xs font-black uppercase tracking-[0.3em] text-slice-text-muted" { (selection.day_key) }
                        div class="text-xl font-black text-slice-text truncate" { (selection.title) }
                        div class="text-sm font-bold text-slice-text-muted truncate" { (selection.artist) }
                        div class="mt-3 flex flex-wrap gap-2" {
                            span class=(chip) { (selection.difficulty.word()) }
                            span class=(chip) { (t.s("daily-gauge-on", "Health gauge on")) }
                            span class=(chip) { (t.s("daily-one-attempt", "One attempt")) }
                        }
                    }
                    button type="button" disabled[spent] data-do=(act(&wrap(Msg::Play)))
                        class=(parts::button(parts::DEFAULT, "neumorphic rounded-2xl px-6 py-5 font-black uppercase tracking-widest text-slice-text disabled:opacity-50")) {
                        @if spent { (t.s("daily-spent", "Attempt used")) } @else { (t.s("daily-play", "Play")) }
                    }
                }
            }
            @if let Some((daily, entry)) = daily.and_then(|daily| Some((daily, daily.entry.as_ref()?))) {
                div class="neumorphic-inset rounded-2xl p-4 arrive" {
                    div class="text-[10px] font-black uppercase tracking-[0.3em] text-slice-text-muted" { (t.s("daily-your-run", "Your run")) }
                    div class="mt-1 flex flex-wrap items-baseline gap-4 font-black text-slice-text" {
                        span class="text-2xl tabular-nums" { (number(entry.score)) }
                        span class="text-sm tabular-nums text-slice-text-muted" { (format!("{:.2}", entry.accuracy)) "%" }
                        span class="text-sm tabular-nums text-slice-text-muted" { "x" (entry.max_combo) }
                        @if let Some(rank) = daily.my_rank {
                            span class="text-sm text-slice-text-muted uppercase tracking-widest" { "#" (rank) }
                        }
                    }
                }
            }
            div class="neumorphic rounded-3xl p-4 min-h-0" {
                h3 class="flex items-center gap-2 text-sm font-black uppercase tracking-widest text-slice-text mb-3" {
                    (parts::trophy("w-4 h-4"))
                    (t.s("daily-board", "Today's Board"))
                }
                @if daily.is_some_and(|daily| daily.board.is_empty()) {
                    p class="text-xs font-bold uppercase tracking-widest text-slice-text-muted arrive" {
                        (t.s("daily-board-empty", "Nobody has played yet. Go first."))
                    }
                } @else {
                    ol class={ "flex flex-col gap-1.5" (if daily.is_some() { " arrive" } else { "" }) } {
                        @for row in daily.iter().flat_map(|daily| &daily.board) {
                            li data-key=(row.user_id) class="flex items-center gap-3 rounded-xl px-3 py-2 neumorphic-inset" {
                                span class="w-8 text-xs font-black tabular-nums text-slice-text-muted" { "#" (row.rank) }
                                span class="flex-1 min-w-0 truncate text-sm font-bold text-slice-text" { (row.name) }
                                @if !row.cleared {
                                    span class="text-[10px] font-black uppercase tracking-widest text-slice-text-muted" { (t.s("daily-failed", "Failed")) }
                                }
                                span class="text-sm font-black tabular-nums text-slice-text" { (number(row.score)) }
                            }
                        }
                    }
                }
            }
        }
    }
}
