//! Leaderboards, replays, the daily and setlists (`Leaderboard.tsx`, `ReplayViewer.tsx`, `modes/`). Packs are `library`'s.
//!
//! The others compose [`leaderboard`], [`daily`] and [`setlists`], and ask `Intent::ShowLeaderboard`, `ShowDaily` or
//! `ShowSetlists` as one is opened: that is when it loads.

mod daily;
mod leaderboard;
mod parts;
mod replay;
mod setlists;

use kit::{Cx, Html, Key, Start, html};
use serde::{Deserialize, Serialize};

use super::{Intent, Msg as Root, Shared};
use crate::engine::run_tracker::RunTracker;
use crate::engine::types::RunStats;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Board(leaderboard::Msg),
    Replay(replay::Msg),
    Daily(daily::Msg),
    Setlists(setlists::Msg),
    /// From the daily or the setlists back to the library.
    Library,
}

/// What happens when the run that is on ends (`runTracker.ts`).
pub(crate) enum Armed {
    Daily { song_id: String },
    Chain(setlists::Chain),
}

#[derive(Default)]
pub struct State {
    board: leaderboard::State,
    replay: Option<replay::Viewer>,
    daily: daily::State,
    setlists: setlists::State,
    tracker: RunTracker<Armed>,
}

impl State {
    pub fn new(_shared: &mut Shared, _start: &Start, _cx: &mut Cx<Root>) -> Self {
        Self::default()
    }
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    match msg {
        Msg::Board(leaderboard::Msg::Watch(id)) => state.replay = Some(replay::Viewer::open(id, cx)),
        Msg::Board(msg) => leaderboard::update(&mut state.board, msg, cx),
        Msg::Replay(replay::Msg::Close) => close_replay(state, cx),
        Msg::Replay(msg) => {
            if let Some(viewer) = &mut state.replay {
                replay::update(viewer, shared, msg, cx);
            }
        }
        Msg::Daily(msg) => daily::update(&mut state.daily, &mut state.tracker, shared, msg, cx),
        Msg::Setlists(msg) => setlists::update(&mut state.setlists, &mut state.tracker, shared, msg, cx),
        Msg::Library => shared.ask(Intent::Library),
    }
}

fn close_replay(state: &mut State, cx: &mut Cx<Root>) {
    if let Some(viewer) = state.replay.take() {
        viewer.close(cx);
    }
}

pub fn intent(state: &mut State, shared: &mut Shared, intent: &Intent, cx: &mut Cx<Root>) {
    match intent {
        Intent::ShowLeaderboard(song) => {
            close_replay(state, cx);
            leaderboard::show(&mut state.board, song.clone(), cx);
        }
        Intent::ShowDaily => daily::show(&mut state.daily, cx),
        Intent::ShowSetlists => {
            state.daily.hide();
            setlists::show(&mut state.setlists, cx);
        }
        Intent::Library => state.daily.hide(),
        Intent::StartRun { .. } => {
            state.daily.hide();
            close_replay(state, cx);
        }
        Intent::RunOver { song_id, stats, run_token } => {
            run_over(state, shared, song_id, stats, run_token.as_deref(), cx);
        }
        // Left or never begun: nothing waits for it any more.
        Intent::Menu | Intent::RunFailed => {
            // The board may have the run that was just played.
            if matches!(intent, Intent::Menu) {
                leaderboard::reload(&mut state.board, cx);
            }
            state.tracker.disarm();
            state.setlists.stop();
        }
        _ => {}
    }
}

fn run_over(
    state: &mut State,
    shared: &mut Shared,
    song: &str,
    stats: &RunStats,
    token: Option<&str>,
    cx: &mut Cx<Root>,
) {
    match state.tracker.status_changed(true, true) {
        // Another song than the one armed for is another run: nothing is filed.
        Some(Armed::Daily { song_id }) if song_id == song => daily::submit(&song_id, stats, token, cx),
        Some(Armed::Chain(chain)) if chain.current() == Some(song) => {
            setlists::finished(&mut state.setlists, &mut state.tracker, shared, chain, stats, cx);
        }
        _ => state.setlists.stop(),
    }
}

/// The leaderboard of the song last asked for (`Intent::ShowLeaderboard`), with its replay dialog.
pub fn leaderboard(state: &State, shared: &Shared) -> Html {
    html! {
        (leaderboard::view(&state.board, shared))
        @if let Some(viewer) = &state.replay { (replay::view(viewer)) }
    }
}

/// The daily challenge panel.
pub fn daily(state: &State, shared: &Shared) -> Html {
    daily::view(&state.daily, shared)
}

/// The setlists and courses panel.
pub fn setlists(state: &State, shared: &Shared) -> Html {
    setlists::view(&state.setlists, shared)
}

/// Escape closes the replay.
pub fn key(state: &State, key: &Key) -> Option<Root> {
    (state.replay.is_some() && key.key == "Escape").then_some(Root::Boards(Msg::Replay(replay::Msg::Close)))
}

/// A replay is playing: it needs frames.
pub fn moving(state: &State) -> bool {
    state.replay.as_ref().is_some_and(replay::Viewer::moving)
}

pub fn frame(state: &mut State, cx: &mut Cx<Root>) {
    if let Some(viewer) = &mut state.replay {
        replay::frame(viewer, cx);
    }
}

pub fn loaded(state: &mut State, cx: &mut Cx<Root>) {
    if let Some(viewer) = &mut state.replay {
        replay::loaded(viewer, cx);
    }
}

/// Draws the replay where one is open. False where the canvas is another's.
#[cfg(target_arch = "wasm32")]
pub fn draw(state: &State, on: &kit::browser::Canvas) -> bool {
    state.replay.as_ref().is_some_and(|viewer| replay::draw(viewer, on))
}

pub fn view(state: &State, shared: &Shared) -> Html {
    leaderboard(state, shared)
}
