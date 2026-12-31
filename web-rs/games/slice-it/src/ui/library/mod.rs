//! The song library (`SongLibrary.tsx`) and a song's details (`SongDetailsPanel.tsx`): browsing, previews, likes,
//! uploads, packs, charts, comments and reports.
//!
//! `menu` draws [`view`] as the stage, [`details`] (or [`details_with`], with the leaderboard in its slot) as the
//! panel and [`phone_record`] above the list on a phone. Messages: [`key`] and [`away`] are asked by `ui/mod.rs`.

mod browse;
mod data;
mod details;
mod list;
mod packs;
mod parts;
mod report;
mod upload;

use std::borrow::Cow;

use kit::cx::Answer;
use kit::{Cx, Html, Key, Start, html};
use serde::{Deserialize, Serialize};

use super::{Intent, Msg as Root, Shared};
use crate::engine::library_filters::{
    DEFAULT_RANDOM_CONSTRAINTS, LibrarySearch, LibrarySong, LibrarySort, RandomConstraints,
};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    // Browsing.
    Typed(String),
    #[serde(skip)]
    Debounced(u32),
    Sort(String),
    SortChoice(LibrarySort),
    View(bool),
    TableSort(LibrarySort),
    Artist(Option<String>),
    More,
    #[serde(skip)]
    Loaded(u32, bool, Answer),
    #[serde(skip)]
    Poll(u32),
    #[serde(skip)]
    Facet(Answer),
    // A song in the list.
    Pick(String),
    Open(String),
    Preview(String),
    #[serde(skip)]
    PreviewOver(u32),
    StopPreview,
    Like(String),
    #[serde(skip)]
    Liked(String, Answer),
    AskDelete(String),
    Delete,
    #[serde(skip)]
    Deleted(String, Answer),
    // The toolbar's menu and dialogs.
    Options,
    Random,
    RandomMin(String),
    RandomMax(String),
    RandomUnplayed,
    RandomLiked,
    Roll,
    #[serde(skip)]
    Rolled(Answer),
    OpenPacks,
    AddToPack,
    OpenUpload,
    Close,
    #[serde(skip)]
    ToastOver(u32),
    Details(details::Msg),
    Upload(upload::Msg),
    Packs(packs::Msg),
    Report(report::Msg),
}

/// What is open over the library or the panel: one at a time.
#[derive(Default)]
enum Over {
    #[default]
    Nothing,
    Menu,
    Random,
    Packs(Box<packs::State>),
    Upload(upload::State),
    Delete(String),
    Edit(details::Edit),
    Report(report::State),
}

struct Preview {
    id: String,
    src: String,
    playing: bool,
    turn: u32,
    /// Milliseconds still to be heard, and when it last began.
    left: f64,
    since: f64,
}

pub struct State {
    filters: LibrarySearch,
    /// `?lobby=`, which the address keeps.
    lobby: Option<String>,
    q_input: String,
    q_turn: u32,
    songs: Vec<LibrarySong>,
    next_cursor: Option<String>,
    total: f64,
    loading: bool,
    load_turn: u32,
    polling: bool,
    poll_turn: u32,
    poll_attempts: u32,
    facet: Vec<data::Artist>,
    facet_loading: bool,
    random: RandomConstraints,
    rolling: bool,
    liking: Option<String>,
    preview: Option<Preview>,
    preview_turn: u32,
    over: Over,
    toast: Option<Cow<'static, str>>,
    toast_turn: u32,
    selected: Option<LibrarySong>,
    record: details::Record,
    /// `Date.now()` of the last message: what a row's "Charting…" is measured by.
    clock: f64,
    /// The lobby is choosing: a row's action is ADD, and starts nothing.
    adding: bool,
}

impl State {
    pub fn new(_shared: &mut Shared, start: &Start, cx: &mut Cx<Root>) -> Self {
        let filters = browse::from_address(start);
        let mut state = Self {
            q_input: filters.q.clone(),
            lobby: start.query("lobby").map(str::to_owned),
            filters,
            q_turn: 0,
            songs: Vec::new(),
            next_cursor: None,
            total: 0.0,
            loading: true,
            load_turn: 0,
            polling: false,
            poll_turn: 0,
            poll_attempts: 0,
            facet: Vec::new(),
            facet_loading: true,
            random: DEFAULT_RANDOM_CONSTRAINTS,
            rolling: false,
            liking: None,
            preview: None,
            preview_turn: 0,
            over: Over::Nothing,
            toast: None,
            toast_turn: 0,
            selected: None,
            record: details::Record::default(),
            clock: cx.clock,
            adding: false,
        };
        browse::load(&mut state, cx, false);
        browse::load_facet(cx);
        state
    }

    fn say(&mut self, cx: &mut Cx<Root>, text: impl Into<Cow<'static, str>>) {
        self.toast = Some(text.into());
        self.toast_turn += 1;
        cx.later(5000.0, Root::Library(Msg::ToastOver(self.toast_turn)));
    }

    /// The song a list's row names.
    fn song(&self, id: &str) -> Option<&LibrarySong> {
        self.songs.iter().find(|song| song.id == id)
    }

    /// Changes a song wherever it is held.
    fn patch(&mut self, id: &str, change: impl Fn(&mut LibrarySong)) {
        for song in self.songs.iter_mut().chain(self.selected.as_mut()) {
            if song.id == id {
                change(song);
            }
        }
    }
}

/// The id of the song whose details are shown.
pub fn selected(state: &State) -> Option<&str> {
    state.selected.as_ref().map(|song| song.id.as_str())
}

/// The song whose details are shown, as the list or the random pick gave it.
pub fn selected_song(state: &State) -> Option<&LibrarySong> {
    state.selected.as_ref()
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    state.clock = cx.clock;
    match msg {
        Msg::Options => {
            let open = matches!(state.over, Over::Menu);
            state.over = if open { Over::Nothing } else { Over::Menu };
        }
        Msg::Random => state.over = Over::Random,
        Msg::OpenPacks => state.over = Over::Packs(Box::new(packs::open(None, cx))),
        Msg::AddToPack => {
            let id = state.selected.as_ref().map(|song| song.id.clone());
            state.over = Over::Packs(Box::new(packs::open(id, cx)));
        }
        Msg::OpenUpload => state.over = Over::Upload(upload::State::default()),
        Msg::Close => state.over = Over::Nothing,
        Msg::ToastOver(turn) => {
            if turn == state.toast_turn {
                state.toast = None;
            }
        }
        Msg::AskDelete(id) => state.over = Over::Delete(id),
        Msg::Details(msg) => details::update(state, shared, msg, cx),
        Msg::Upload(msg) => upload::update(state, shared, msg, cx),
        Msg::Packs(msg) => packs::update(state, msg, cx),
        Msg::Report(msg) => report::update(state, msg, cx),
        other => browse::update(state, shared, other, cx),
    }
}

pub fn intent(state: &mut State, shared: &mut Shared, intent: &Intent, cx: &mut Cx<Root>) {
    match intent {
        Intent::StartRun { .. } => {
            state.preview = None;
            state.over = Over::Nothing;
        }
        // React's library is made anew when a run is over.
        Intent::Menu => browse::load(state, cx, false),
        Intent::ChooseSong(on) => {
            state.adding = *on;
            state.preview = None;
        }
        Intent::CloseDetails => {
            state.selected = None;
            shared.ask(Intent::ShowLeaderboard(None));
        }
        _ => {}
    }
}

/// Escape closes what is over the library.
pub fn key(state: &State, key: &Key) -> Option<Msg> {
    (key.key == "Escape" && !matches!(state.over, Over::Nothing)).then_some(Msg::Close)
}

/// A preview stops when the reader looks away.
pub fn away(state: &State) -> Option<Msg> {
    state.preview.is_some().then_some(Msg::StopPreview)
}

/// The library's stage, with its dialogs.
pub fn view(state: &State, shared: &Shared) -> Html {
    html! {
        (list::view(state, shared))
        @match &state.over {
            Over::Random => (list::random_dialog(state, shared)),
            Over::Packs(packs) if packs.add_song.is_none() => (packs::dialog(packs)),
            Over::Upload(upload) => (upload::dialog(upload)),
            Over::Delete(_) => (list::delete_dialog()),
            _ => {}
        }
        @if let Some(preview) = &state.preview {
            audio data-preview="" data-key=(preview.id) src=(preview.src) preload="auto" {}
        }
        div class="slice-tokens pointer-events-none fixed inset-x-0 bottom-4 z-200 flex justify-center px-4" role="status" {
            @if let Some(text) = &state.toast {
                p class="surface-overlay bg-slice-card-bg text-slice-text rounded-lg px-4 py-2 text-sm font-bold" { (text) }
            }
        }
    }
}

/// The record of the picked song, with nothing in the leaderboard's place.
pub fn details(state: &State, shared: &Shared) -> Html {
    details_with(state, shared, html! {})
}

/// The record of the picked song; `board` is its leaderboard (`boards` draws it).
pub fn details_with(state: &State, shared: &Shared, board: Html) -> Html {
    html! {
        (details::view(state, shared, board))
        @match &state.over {
            Over::Packs(packs) if packs.add_song.is_some() => (packs::dialog(packs)),
            Over::Edit(edit) => (details::edit_dialog(state, edit)),
            Over::Report(report) => (report::dialog(report)),
            _ => {}
        }
    }
}

/// The picked record, compact, above the list on a phone (`PhoneRecord.tsx`).
pub fn phone_record(state: &State, shared: &Shared) -> Html {
    details::phone(state, shared)
}
