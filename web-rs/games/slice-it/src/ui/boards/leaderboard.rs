//! A song's board (`Leaderboard.tsx`). React's component can draw the global skill board too, but no screen asks for
//! it, so that is not here.

use std::collections::BTreeMap;

use kit::{Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::{Msg as Root, Shared};
use super::parts;
use crate::engine::artist::encode_uri_component;
use crate::engine::constants::DIFFICULTIES;
use crate::engine::pools::MOD_POOLS;
use crate::engine::types::{LeaderboardEntry, Modifiers};

const SCOPES: [(&str, &str, &str); 3] = [
    ("global", "board-scope-global", "Everyone"),
    ("friends", "board-scope-friends", "Following"),
    ("country", "board-scope-country", "My area"),
];
const WINDOWS: [(&str, &str, &str); 3] = [
    ("all", "board-window-all", "All time"),
    ("month", "board-window-month", "This month"),
    ("week", "board-window-week", "This week"),
];

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Filter {
    Difficulty,
    Mods,
    Scope,
    Window,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Set(Filter, String),
    /// A row's run is to be watched; `boards` opens the viewer.
    Watch(String),
    #[serde(skip)]
    Got(u32, Option<Box<Board>>),
    #[serde(skip)]
    Replays(u32, BTreeMap<String, String>),
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Response {
    entries: Vec<LeaderboardEntry>,
    #[serde(rename = "self")]
    own: Option<LeaderboardEntry>,
    scope_unavailable: Option<String>,
}

pub struct Board {
    rows: Vec<LeaderboardEntry>,
    own: Option<LeaderboardEntry>,
    unavailable: Option<String>,
}

pub struct State {
    song: Option<String>,
    difficulty: String,
    mods: String,
    scope: String,
    window: String,
    /// Which request is waited for; an older one's answer is left.
    asked: u32,
    loading: bool,
    board: Board,
    /// Replay id by user id, for the rows on screen.
    replays: BTreeMap<String, String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            song: None,
            difficulty: "all".into(),
            mods: "all".into(),
            scope: "global".into(),
            window: "all".into(),
            asked: 0,
            loading: false,
            board: Board { rows: Vec::new(), own: None, unavailable: None },
            replays: BTreeMap::new(),
        }
    }
}

fn wrap(msg: Msg) -> Root {
    Root::Boards(super::Msg::Board(msg))
}

/// Loads a song's board; none when the record is closed.
pub fn show(state: &mut State, song: Option<String>, cx: &mut Cx<Root>) {
    if state.song != song {
        state.board = Board { rows: Vec::new(), own: None, unavailable: None };
        state.replays.clear();
    }
    state.song = song;
    reload(state, cx);
}

pub fn reload(state: &mut State, cx: &mut Cx<Root>) {
    if state.song.is_some() {
        load(state, cx);
    }
}

fn load(state: &mut State, cx: &mut Cx<Root>) {
    let Some(song) = &state.song else { return };
    let mut path = ["/api/slice-it/leaderboard?songId=", &encode_uri_component(song)].concat();
    let filters = [
        ("difficulty", &state.difficulty, "all"),
        ("modPool", &state.mods, "all"),
        ("scope", &state.scope, "global"),
        ("window", &state.window, "all"),
    ];
    for (name, value, none) in filters {
        if value != none {
            path.extend(["&", name, "=", &encode_uri_component(value)]);
        }
    }
    state.asked += 1;
    state.loading = true;
    let asked = state.asked;
    cx.get(&path, move |answer| {
        let board = answer
            .found::<Response>()
            .map(|got| Box::new(Board { rows: got.entries, own: got.own, unavailable: got.scope_unavailable }));
        wrap(Msg::Got(asked, board))
    });
}

pub fn update(state: &mut State, msg: Msg, cx: &mut Cx<Root>) {
    match msg {
        Msg::Set(filter, value) => {
            let field = match filter {
                Filter::Difficulty => &mut state.difficulty,
                Filter::Mods => &mut state.mods,
                Filter::Scope => &mut state.scope,
                Filter::Window => &mut state.window,
            };
            if *field != value {
                *field = value;
                load(state, cx);
            }
        }
        Msg::Got(asked, board) if asked == state.asked => {
            state.loading = false;
            // A failed load leaves what was there.
            if let Some(board) = board {
                state.board = *board;
                replays(state, cx);
            }
        }
        Msg::Replays(asked, replays) if asked == state.asked => state.replays = replays,
        _ => {}
    }
}

/// Which of the players on screen have a replay of this song.
fn replays(state: &mut State, cx: &mut Cx<Root>) {
    state.replays.clear();
    let Some(song) = &state.song else { return };
    let shown: Vec<&str> = state.board.rows.iter().chain(&state.board.own).map(|row| row.user_id.as_str()).collect();
    if shown.is_empty() {
        return;
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Found {
        replays: BTreeMap<String, String>,
    }
    let asked = state.asked;
    let path = [
        "/api/slice-it/replay?songId=",
        &encode_uri_component(song),
        "&userIds=",
        &encode_uri_component(&shown.join(",")),
    ]
    .concat();
    cx.get(&path, move |answer| wrap(Msg::Replays(asked, answer.found::<Found>().unwrap_or_default().replays)));
}

fn select(label: &str, filter: Filter, value: &str, options: &[(&str, &str)]) -> Html {
    html! {
        label class="flex-1 min-w-[6.5rem]" {
            span class="sr-only" { (label) }
            select class="w-full rounded-lg bg-slice-bg px-2 py-1 text-[10px] font-bold uppercase tracking-wide text-slice-text-light border border-slice-border"
                data-change=(act(&wrap(Msg::Set(filter, "$value".into())))) {
                @for (option, name) in options {
                    option value=(option) selected[*option == value] { (name) }
                }
            }
        }
    }
}

pub fn view(state: &State, _shared: &Shared) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let arrive = if state.loading { "" } else { " arrive" };
    let empty = ["text-slice-text-light text-center py-4", arrive].concat();
    html! {
        div class="space-y-2 flex-1 overflow-auto flex flex-col min-h-0" {
            label class="text-xs text-slice-text-light uppercase tracking-widest font-bold flex items-center gap-2 shrink-0" {
                span class="w-2 h-2 rounded-full bg-blue-500 animate-pulse" {}
                (t.s("song-leaderboard", "Song Leaderboard"))
            }
            (filters(state))
            div class="bg-slice-bg rounded-xl border border-slice-border px-3 pb-3 pt-4 text-xs space-y-1 overflow-y-auto custom-scrollbar flex-1 min-h-[200px]" {
                @if state.loading {
                    div class="text-slice-text-light text-center py-4" { (t.s("loading", "Loading...")) }
                } @else if let Some(why) = &state.board.unavailable {
                    div class={ "text-slice-text-light text-center py-4 px-2 leading-relaxed" (arrive) } {
                        @if why == "signed-out" {
                            (ts.s("board-scope-signed-out", "Sign in to see how you compare to people you follow."))
                        } @else {
                            (ts.s("board-scope-no-location", "Add a location to your profile to see a board for your area."))
                        }
                    }
                } @else if state.board.rows.is_empty() {
                    div class=(empty) { (t.s("no-scores-yet", "No scores yet")) }
                } @else {
                    @for row in &state.board.rows { (line(state, row, arrive)) }
                    // Their own row only where it is not on screen already.
                    @if let Some(own) = &state.board.own {
                        @if !state.board.rows.iter().any(|row| row.is_self) {
                            div class={ "h-px bg-slice-shadow-dark/40 my-1" (arrive) } role="presentation" {}
                            (line(state, own, arrive))
                        }
                    }
                }
            }
        }
    }
}

fn filters(state: &State) -> Html {
    let ts = use_t("r-slice-it");
    let mut tiers = vec![("all", ts.s("board-all-difficulties", "All tiers"))];
    tiers.extend(DIFFICULTIES.iter().map(|tier| (tier.word(), tier.word())));
    let mut pools = vec![("all", ts.s("board-all-mods", "All mods"))];
    pools.extend(MOD_POOLS.iter().map(|pool| (pool.word(), pool.word())));
    let scopes: Vec<_> = SCOPES.iter().map(|(value, key, english)| (*value, ts.s(key, english))).collect();
    let windows: Vec<_> = WINDOWS.iter().map(|(value, key, english)| (*value, ts.s(key, english))).collect();
    html! {
        div class="flex flex-wrap gap-1.5 shrink-0" {
            (select(ts.s("board-difficulty", "Difficulty"), Filter::Difficulty, &state.difficulty, &tiers))
            (select(ts.s("board-mods", "Mods"), Filter::Mods, &state.mods, &pools))
            (select(ts.s("board-scope", "Who"), Filter::Scope, &state.scope, &scopes))
            (select(ts.s("board-window", "When"), Filter::Window, &state.window, &windows))
        }
    }
}

fn line(state: &State, entry: &LeaderboardEntry, arrive: &str) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let ring = match entry.rank {
        1 => "ring-2 ring-yellow-400 ring-inset shadow-[inset_0_0_8px_rgba(250,204,21,0.2)]",
        2 => "ring-2 ring-zinc-300 ring-inset shadow-[inset_0_0_8px_rgba(212,212,216,0.2)]",
        3 => "ring-2 ring-amber-600 ring-inset shadow-[inset_0_0_8px_rgba(180,83,9,0.2)]",
        _ => "",
    };
    let own = if entry.is_self { "bg-blue-500/10" } else { "" };
    let name = if entry.is_self { "font-bold truncate text-blue-500" } else { "font-bold truncate text-slice-text" };
    let speed = format!("{:.1}", entry.speed_mod);
    html! {
        div data-key={ (entry.user_id) "-" (entry.rank) }
            class={ "flex items-center gap-2 p-2 hover:bg-slice-shadow-dark/50 rounded border-b border-slice-shadow-dark/30 last:border-0 " (ring) " " (own) (arrive) } {
            span class="text-slice-text-light w-5 text-center font-bold shrink-0" { (entry.rank) "." }
            @if let Some(handle) = entry.handle.as_deref().filter(|handle| !handle.is_empty()) {
                a class="flex-1 min-w-0 hover:underline" href={ "/slice-it/player/" (encode_uri_component(handle)) }
                    title={ "@" (handle) } {
                    span class=(name) { (entry.username) }
                }
            } @else {
                span class="flex-1 min-w-0 flex items-center gap-1.5 opacity-80" {
                    span class=(name) { (entry.username) }
                    span class="text-[9px] uppercase tracking-wide text-slice-text-muted shrink-0" { (ts.s("guest", "guest")) }
                }
            }
            @if let Some(replay) = state.replays.get(&entry.user_id) {
                button type="button" class="text-slice-text-light hover:text-blue-500 shrink-0"
                    title=(ts.s("replay-watch", "Watch this run"))
                    aria-label=(ts.with("replay-watch-of", "Watch {{name}}'s run", &[("name", &entry.username)]))
                    data-do=(act(&wrap(Msg::Watch(replay.clone())))) {
                    (parts::circle_play("h-4 w-4"))
                }
            }
            div class="flex flex-col items-end shrink-0 gap-0.5" {
                div class="flex items-center gap-1 mb-0.5" {
                    @if let Some(modifiers) = &entry.modifiers { (modifier_icons(modifiers)) }
                    @if entry.speed_mod != 1.0 {
                        span class="text-[10px] font-black text-purple-500 bg-purple-100 px-1.5 py-0.5 rounded-full"
                            title=(t.with("speed-mod-tooltip", "{{speed}}x Speed", &[("speed", &speed)])) {
                            (speed) "x"
                        }
                    }
                    span class="text-blue-500 font-mono font-bold tabular-nums ms-1" { (number(entry.score)) }
                }
                div class="flex items-center gap-1.5" {
                    @if let Some(difficulty) = entry.difficulty {
                        span class="text-[9px] font-black uppercase text-slice-text-muted" { (difficulty.word()) }
                    }
                    @if let Some(accuracy) = entry.accuracy {
                        @let tone = if accuracy >= 1.0 { "bg-cyan-100 text-cyan-600" }
                            else if accuracy >= 0.95 { "bg-green-100 text-green-600" }
                            else if accuracy >= 0.8 { "bg-yellow-100 text-yellow-600" }
                            else { "bg-slice-shadow-dark text-slice-text-muted" };
                        span class={ "text-[10px] font-bold font-mono px-1.5 py-0.5 rounded-full " (tone) }
                            title=(t.with("accuracy-tooltip", "{{pct}}% Accuracy", &[("pct", &format!("{:.2}", accuracy * 100.0))])) {
                            (format!("{:.1}", accuracy * 100.0)) "%"
                        }
                    }
                    @if entry.max_combo > 0.0 {
                        span class="text-[10px] font-bold text-slice-text-light font-mono italic"
                            title=(t.with("max-combo-tooltip", "{{combo}}x Max Combo", &[("combo", &entry.max_combo)])) {
                            (entry.max_combo) "x"
                        }
                    }
                }
            }
        }
    }
}

fn mark(name: &str, icon: Html) -> Html {
    html! { span role="img" aria-label=(name) title=(name) { (icon) } }
}

fn modifier_icons(on: &Modifiers) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    html! {
        div class="flex items-center gap-1" {
            @if on.bombs { (mark(t.s("mod-bombs", "Bombs"), parts::bomb("w-3 h-3 text-red-500"))) }
            @if on.switching { (mark(t.s("mod-switching", "Switching"), parts::refresh("w-3 h-3 text-blue-400"))) }
            @if on.sudden_death { (mark(t.s("mod-sudden-death", "Sudden Death"), parts::flame("w-3 h-3 text-orange-500"))) }
            @if on.invisible { (mark(t.s("mod-invisible-notes", "Invisible Notes"), parts::ghost("w-3 h-3 text-purple-400"))) }
            @if on.spin { (mark(t.s("mod-spin-leaderboard", "Spin Mod"), parts::rotate_ccw("w-3 h-3 text-indigo-400"))) }
            @if on.strict_timing { (mark(t.s("mod-strict-timing", "Strict Timing"), parts::crosshair("w-3 h-3 text-emerald-500"))) }
            @if on.one_track { (mark(t.s("mod-one-track", "One Track"), parts::layers("w-3 h-3 text-amber-500"))) }
            @if on.health_gauge { (mark(ts.s("mod-health-gauge", "Health Gauge"), parts::heart_pulse("w-3 h-3 text-rose-500"))) }
        }
    }
}
