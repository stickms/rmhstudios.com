//! Setlists and courses (`modes/SetlistPanel.tsx`): the lists, one list and its order, and playing one through, on one
//! health gauge for a course.

use kit::{Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::shared::RunModifiers;
use super::super::{Intent, Msg as Root, Shared};
use super::{Armed, parts};
use crate::engine::artist::encode_uri_component;
use crate::engine::course::{self, CourseOutcome, CourseRunResult, CourseState, MAX_COURSE_SONGS, MIN_COURSE_SONGS};
use crate::engine::run_tracker::RunTracker;
use crate::engine::setlist_schema::SETLIST_NAME_MAX;
use crate::engine::types::{RunStats, SliceSong};

const LIKED_ID: &str = "liked";

/// A list being played through.
#[derive(Clone)]
pub(crate) enum Chain {
    Set { label: String, songs: Vec<String>, at: usize, score: f64 },
    Course { label: String, state: CourseState },
}

impl Chain {
    pub(crate) fn current(&self) -> Option<&str> {
        match self {
            Self::Set { songs, at, .. } => songs.get(*at).map(String::as_str),
            Self::Course { state, .. } => course::current_song_id(state),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Out of the open list, or back to the library.
    Back,
    Leave,
    Open(String),
    Name(String),
    Create,
    Share,
    Delete,
    /// Moves the song at this place by one, up or down.
    Move(usize, bool),
    Remove(usize),
    Query(String),
    Search,
    Add(String),
    PlayAll,
    PlayCourse,
    PlayLiked,
    #[serde(skip)]
    Index(Option<Box<Index>>),
    #[serde(skip)]
    Got(u32, Option<Box<Setlist>>, After),
    #[serde(skip)]
    Deleted,
    #[serde(skip)]
    Found(Vec<SliceSong>),
    #[serde(skip)]
    Liked(Option<Box<Setlist>>),
}

/// What the request for one list was.
pub enum After {
    Open,
    Create,
    Save,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    id: String,
    name: String,
    owner_name: String,
    song_count: u32,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Liked {
    song_count: u32,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Index {
    mine: Vec<Summary>,
    public: Vec<Summary>,
    liked: Option<Liked>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Track {
    id: String,
    title: String,
    artist: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Setlist {
    id: String,
    name: String,
    is_public: bool,
    is_owner: bool,
    songs: Vec<Track>,
    missing_count: u32,
}

impl Setlist {
    fn ids(&self) -> Vec<String> {
        self.songs.iter().map(|song| song.id.clone()).collect()
    }
}

#[derive(Clone, Copy)]
enum Fault {
    Load,
    Create,
    Save,
}

#[derive(Default)]
pub struct State {
    index: Option<Box<Index>>,
    open: Option<Box<Setlist>>,
    loading: bool,
    busy: bool,
    error: Option<Fault>,
    name: String,
    query: String,
    results: Vec<SliceSong>,
    /// The chain that is on, for the banner.
    progress: Option<Chain>,
    /// Which list is waited for.
    asked: u32,
}

impl State {
    /// Nothing is being played through any more.
    pub(crate) fn stop(&mut self) {
        self.progress = None;
    }
}

fn wrap(msg: Msg) -> Root {
    Root::Boards(super::Msg::Setlists(msg))
}

fn path(id: &str) -> String {
    ["/api/slice-it/setlists/", &encode_uri_component(id)].concat()
}

fn load_index(state: &mut State, cx: &mut Cx<Root>) {
    state.loading = true;
    cx.get("/api/slice-it/setlists", |answer| wrap(Msg::Index(answer.found::<Index>().map(Box::new))));
}

pub(crate) fn show(state: &mut State, cx: &mut Cx<Root>) {
    state.open = None;
    state.results.clear();
    state.query.clear();
    state.name.clear();
    state.busy = false;
    state.asked += 1;
    load_index(state, cx);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Patch<'a> {
    song_ids: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    is_public: Option<bool>,
}

/// The whole order is what is saved.
fn save(state: &mut State, ids: &[String], is_public: Option<bool>, cx: &mut Cx<Root>) {
    let Some(open) = &state.open else { return };
    let to = path(&open.id);
    state.busy = true;
    state.asked += 1;
    let asked = state.asked;
    cx.send("PATCH", &to, Some(&Patch { song_ids: ids, is_public }), move |answer| {
        wrap(Msg::Got(asked, answer.found::<Setlist>().map(Box::new), After::Save))
    });
}

/// Asks for the song a chain is at.
fn start(chain: &Chain, shared: &mut Shared) {
    let Some(song) = chain.current() else { return };
    if matches!(chain, Chain::Course { .. }) {
        shared.ask(Intent::RunModifiers(RunModifiers::Gauge));
    }
    shared.ask(Intent::StartRun { song_id: song.to_owned(), chart_id: None, multiplayer: false });
}

fn begin(state: &mut State, tracker: &mut RunTracker<Armed>, shared: &mut Shared, chain: Chain) {
    start(&chain, shared);
    state.progress = Some(chain.clone());
    tracker.arm(Armed::Chain(chain));
}

/// A song of the chain ended: the next, or the end of it.
pub(crate) fn finished(
    state: &mut State,
    tracker: &mut RunTracker<Armed>,
    shared: &mut Shared,
    chain: Chain,
    stats: &RunStats,
    _cx: &mut Cx<Root>,
) {
    let next = match chain {
        Chain::Set { label, songs, at, score } => {
            (at + 1 < songs.len()).then(|| Chain::Set { label, songs, at: at + 1, score: score + stats.score })
        }
        Chain::Course { label, state } => {
            let run = CourseRunResult { score: stats.score, health: stats.health, max_combo: stats.max_combo };
            match course::advance(&state, run) {
                CourseOutcome::Continue(state) => Some(Chain::Course { label, state }),
                CourseOutcome::Complete(_) | CourseOutcome::Failed { .. } => None,
            }
        }
    };
    match next {
        Some(chain) => begin(state, tracker, shared, chain),
        None => state.stop(),
    }
}

pub(crate) fn update(
    state: &mut State,
    tracker: &mut RunTracker<Armed>,
    shared: &mut Shared,
    msg: Msg,
    cx: &mut Cx<Root>,
) {
    let t = use_t("r-slice-it");
    match msg {
        Msg::Back if state.open.is_some() => state.open = None,
        Msg::Back | Msg::Leave => shared.ask(Intent::Library),
        Msg::Open(id) => {
            state.busy = true;
            state.results.clear();
            state.asked += 1;
            let asked = state.asked;
            cx.get(&path(&id), move |answer| {
                wrap(Msg::Got(asked, answer.found::<Setlist>().map(Box::new), After::Open))
            });
        }
        Msg::Name(name) => state.name = name,
        Msg::Create => {
            let name = state.name.trim();
            if name.is_empty() || state.busy {
                return;
            }
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                name: &'a str,
                song_ids: [&'a str; 0],
            }
            state.busy = true;
            state.asked += 1;
            let asked = state.asked;
            cx.send("POST", "/api/slice-it/setlists", Some(&Body { name, song_ids: [] }), move |answer| {
                wrap(Msg::Got(asked, answer.found::<Setlist>().map(Box::new), After::Create))
            });
        }
        Msg::Got(asked, got, after) if asked == state.asked => {
            state.busy = false;
            match (got, after) {
                (Some(got), After::Open) => state.open = Some(got),
                (None, After::Open) => state.open = None,
                (Some(got), after) => {
                    if matches!(after, After::Create) {
                        state.name.clear();
                    }
                    state.open = Some(got);
                    load_index(state, cx);
                }
                (None, After::Create) => state.error = Some(Fault::Create),
                (None, After::Save) => state.error = Some(Fault::Save),
            }
        }
        Msg::Index(index) => {
            state.loading = false;
            state.error = index.is_none().then_some(Fault::Load);
            if index.is_some() {
                state.index = index;
            }
        }
        Msg::Share => {
            if let Some(open) = &state.open {
                let (ids, is_public) = (open.ids(), !open.is_public);
                save(state, &ids, Some(is_public), cx);
            }
        }
        Msg::Move(from, down) => {
            let Some(open) = &state.open else { return };
            let to = if down { from + 1 } else { from.wrapping_sub(1) };
            let mut ids = open.ids();
            if from >= ids.len() || to >= ids.len() {
                return;
            }
            ids.swap(from, to);
            save(state, &ids, None, cx);
        }
        Msg::Remove(at) => {
            let Some(open) = &state.open else { return };
            let mut ids = open.ids();
            if at < ids.len() {
                ids.remove(at);
                save(state, &ids, None, cx);
            }
        }
        Msg::Add(id) => {
            let Some(open) = &state.open else { return };
            let mut ids = open.ids();
            ids.push(id);
            save(state, &ids, None, cx);
        }
        Msg::Delete => {
            if let Some(open) = &state.open {
                state.busy = true;
                // A refused delete still closes the list and reloads.
                cx.send("DELETE", &path(&open.id), None::<&()>, |_| wrap(Msg::Deleted));
            }
        }
        Msg::Deleted => {
            state.busy = false;
            state.open = None;
            load_index(state, cx);
        }
        Msg::Query(query) => state.query = query,
        Msg::Search => {
            let query = state.query.trim();
            if query.is_empty() {
                state.results.clear();
                return;
            }
            #[derive(Default, Deserialize)]
            #[serde(default)]
            struct Songs {
                songs: Vec<SliceSong>,
            }
            let to = ["/api/slice-it/songs?q=", &encode_uri_component(query), "&limit=10"].concat();
            cx.get(&to, |answer| wrap(Msg::Found(answer.found::<Songs>().unwrap_or_default().songs)));
        }
        Msg::Found(results) => state.results = results,
        Msg::PlayAll => {
            let Some(open) = state.open.as_ref().filter(|open| !open.songs.is_empty()) else { return };
            let chain = Chain::Set { label: open.name.clone(), songs: open.ids(), at: 0, score: 0.0 };
            begin(state, tracker, shared, chain);
        }
        Msg::PlayCourse => {
            let Some(open) = &state.open else { return };
            let Some(course) = course::course_from_songs(&open.ids()) else { return };
            let chain = Chain::Course { label: open.name.clone(), state: course };
            begin(state, tracker, shared, chain);
        }
        Msg::PlayLiked => {
            cx.get(&path(LIKED_ID), |answer| wrap(Msg::Liked(answer.found::<Setlist>().map(Box::new))));
        }
        Msg::Liked(liked) => {
            let Some(liked) = liked.filter(|liked| !liked.songs.is_empty()) else { return };
            let label = t.s("setlist-liked", "Liked Songs").to_owned();
            let chain = Chain::Set { label, songs: liked.ids(), at: 0, score: 0.0 };
            begin(state, tracker, shared, chain);
        }
        Msg::Got(..) => {}
    }
}

fn banner(chain: &Chain) -> Html {
    let t = use_t("r-slice-it");
    let (running, label, position, health, score) = match chain {
        Chain::Set { label, songs, at, score } => (
            t.s("setlist-running", "Setlist in progress"),
            label,
            format!("{} / {}", at + 1, songs.len()),
            None,
            *score,
        ),
        Chain::Course { label, state } => (
            t.s("course-running", "Course in progress"),
            label,
            course::course_position(state),
            Some(state.health),
            state.cumulative_score,
        ),
    };
    html! {
        div class="neumorphic rounded-2xl p-4 flex flex-wrap items-center gap-4" {
            span class="text-[10px] font-black uppercase tracking-[0.3em] text-slice-text-muted" { (running) }
            span class="text-sm font-black text-slice-text truncate" { (label) }
            span class="text-sm font-black tabular-nums text-slice-text-muted" { (position) }
            @if let Some(health) = health {
                span class="text-sm font-black tabular-nums text-slice-text-muted" { (t.s("course-health", "Gauge")) " " (health.round()) }
            }
            span class="ms-auto text-sm font-black tabular-nums text-slice-text" { (number(score)) }
        }
    }
}

const PLAY: &str =
    "neumorphic rounded-2xl px-5 font-black uppercase tracking-widest text-slice-text disabled:opacity-50";
const FIELD: &str = "flex h-10 w-full border-site-border bg-site-surface text-base sm:text-sm placeholder:text-site-text-muted neumorphic-inset flex-1 min-w-[12rem] rounded-2xl border-none px-4 py-2 font-bold text-slice-text";

pub(crate) fn view(state: &State, _shared: &Shared) -> Html {
    let t = use_t("r-slice-it");
    let open = state.open.as_deref();
    html! {
        div class="slice-doc-panel flex flex-col h-full min-h-0 overflow-y-auto p-4 sm:p-6 gap-5" {
            div class="flex items-center gap-3" {
                button type="button" data-do=(act(&wrap(Msg::Back)))
                    class=(parts::button(parts::GHOST, "text-slice-text-muted hover:text-slice-text rounded-lg font-black uppercase tracking-wide text-xs")) {
                    (t.s("back", "Back"))
                }
                h2 class="flex items-center gap-2 text-lg sm:text-xl font-black uppercase tracking-tight text-slice-text" {
                    (parts::list_music("w-5 h-5"))
                    @if let Some(open) = open { (open.name) } @else { (t.s("setlists", "Setlists")) }
                }
                @if state.busy { (parts::loader("w-4 h-4 animate-spin text-slice-text-muted")) }
            }
            @if let Some(chain) = &state.progress { (banner(chain)) }
            @if let Some(fault) = state.error {
                p class="neumorphic-inset rounded-2xl p-4 text-sm font-bold arrive" role="alert" {
                    @match fault {
                        Fault::Load => (t.s("setlist-load-failed", "Could not load setlists.")),
                        Fault::Create => (t.s("setlist-create-failed", "Could not create that setlist.")),
                        Fault::Save => (t.s("setlist-save-failed", "Could not save that setlist.")),
                    }
                }
            }
            @if state.loading {
                div class="flex items-center gap-2 text-slice-text-muted font-bold uppercase text-xs tracking-widest" {
                    (parts::loader("w-4 h-4 animate-spin"))
                    (t.s("loading", "Loading"))
                }
            }
            @if let Some(open) = open { (one(state, open)) }
            @else if !state.loading { (index(state)) }
        }
    }
}

fn index(state: &State) -> Html {
    let t = use_t("r-slice-it");
    let index = state.index.as_deref();
    let liked = index.and_then(|index| index.liked.as_ref());
    let nothing = liked.is_none_or(|liked| liked.song_count == 0);
    html! {
        div class="neumorphic rounded-3xl p-4 flex flex-wrap items-center gap-3 arrive" {
            (parts::heart("w-5 h-5 text-slice-text-muted"))
            div class="min-w-0" {
                div class="text-sm font-black uppercase tracking-wide text-slice-text" { (t.s("setlist-liked", "Liked Songs")) }
                div class="text-[10px] font-bold uppercase tracking-widest text-slice-text-muted" {
                    @if let Some(liked) = liked {
                        (t.count("setlist-liked-count", "{{count}} track", "{{count}} tracks", i64::from(liked.song_count)))
                    } @else {
                        (t.s("setlist-liked-hint", "Like songs to fill this"))
                    }
                }
            }
            button type="button" disabled[nothing] data-do=(act(&wrap(Msg::PlayLiked)))
                class=(parts::button(parts::DEFAULT, &["ms-auto ", PLAY].concat())) {
                (parts::play("w-4 h-4 me-1.5"))
                (t.s("play", "Play"))
            }
        }
        div class="neumorphic rounded-3xl p-4 flex flex-wrap items-center gap-3 arrive" {
            input data-slot="input" aria-label=(t.s("field-setlist-name", "New setlist name")) value=(state.name)
                maxlength=(SETLIST_NAME_MAX) placeholder=(t.s("setlist-new-name", "New setlist name")) class=(FIELD)
                data-input=(act(&wrap(Msg::Name("$value".into()))));
            button type="button" disabled[state.busy || state.name.trim().is_empty()] data-do=(act(&wrap(Msg::Create)))
                class=(parts::button(parts::DEFAULT, PLAY)) {
                (parts::plus("w-4 h-4 me-1.5"))
                (t.s("setlist-create", "Create"))
            }
        }
        (summaries(t.s("setlist-mine", "My setlists"), index.map_or(&[], |index| &index.mine),
            t.s("setlist-mine-empty", "None yet. Make one above.")))
        (summaries(t.s("setlist-public", "Shared by others"), index.map_or(&[], |index| &index.public),
            t.s("setlist-public-empty", "Nothing shared yet.")))
    }
}

fn summaries(heading: &str, rows: &[Summary], empty: &str) -> Html {
    html! {
        div class="neumorphic rounded-3xl p-4 arrive" {
            h3 class="text-sm font-black uppercase tracking-widest text-slice-text mb-3" { (heading) }
            @if rows.is_empty() {
                p class="text-xs font-bold uppercase tracking-widest text-slice-text-muted" { (empty) }
            } @else {
                ul class="flex flex-col gap-2" {
                    @for row in rows {
                        li data-key=(row.id) {
                            button type="button" data-do=(act(&wrap(Msg::Open(row.id.clone()))))
                                class="neumorphic-inset w-full rounded-2xl px-3 py-2 flex items-center gap-3 text-start" {
                                span class="min-w-0 flex-1 truncate text-sm font-black text-slice-text" { (row.name) }
                                span class="text-[11px] font-bold text-slice-text-muted truncate" { (row.owner_name) }
                                span class="text-[11px] font-black tabular-nums text-slice-text-muted" { (row.song_count) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn one(state: &State, open: &Setlist) -> Html {
    let t = use_t("r-slice-it");
    let quiet =
        "rounded-2xl px-4 font-black uppercase tracking-widest text-xs text-slice-text-muted hover:text-slice-text";
    let icon = parts::button(parts::GHOST_ICON, "h-8 w-8 rounded-xl text-slice-text-muted hover:text-slice-text");
    html! {
        div class="flex flex-wrap items-center gap-3 arrive" {
            button type="button" disabled[open.songs.is_empty()] data-do=(act(&wrap(Msg::PlayAll)))
                class=(parts::button(parts::DEFAULT, PLAY)) {
                (parts::play("w-4 h-4 me-1.5"))
                (t.s("setlist-play-all", "Play all"))
            }
            button type="button" disabled[open.songs.len() < MIN_COURSE_SONGS] data-do=(act(&wrap(Msg::PlayCourse)))
                class=(parts::button(parts::DEFAULT, PLAY))
                title=(t.s("course-hint", "Songs back to back on the health gauge. Finish a song with the gauge gone and the course ends there. No retries.")) {
                (parts::swords("w-4 h-4 me-1.5"))
                (t.s("course-play", "Play as course"))
            }
            @if open.is_owner {
                button type="button" data-do=(act(&wrap(Msg::Share))) class=(parts::button(parts::GHOST, quiet)) {
                    @if open.is_public { (t.s("setlist-make-private", "Make private")) } @else { (t.s("setlist-share", "Share")) }
                }
                button type="button" data-do=(act(&wrap(Msg::Delete))) class=(parts::button(parts::GHOST, quiet)) {
                    (parts::trash("w-4 h-4 me-1.5"))
                    (t.s("delete", "Delete"))
                }
            }
            span class="text-[10px] font-black uppercase tracking-widest text-slice-text-muted" {
                (t.with("course-requires", "Course: {{min}}–{{max}} songs, one shared gauge",
                    &[("min", &MIN_COURSE_SONGS), ("max", &MAX_COURSE_SONGS)]))
            }
        }
        @if open.missing_count > 0 {
            p class="neumorphic-inset rounded-2xl p-3 text-[11px] font-bold uppercase tracking-widest text-slice-text-muted arrive" {
                (t.with("setlist-missing", "{{count}} track(s) in this setlist no longer exist.", &[("count", &open.missing_count)]))
            }
        }
        ol class="flex flex-col gap-2 arrive" {
            @for (i, song) in open.songs.iter().enumerate() {
                li data-key={ (song.id) "-" (i) } class="neumorphic-inset rounded-2xl px-3 py-2 flex items-center gap-3" {
                    span class="w-6 text-xs font-black tabular-nums text-slice-text-muted" { (i + 1) }
                    div class="min-w-0 flex-1" {
                        div class="truncate text-sm font-black text-slice-text" { (song.title) }
                        div class="truncate text-[11px] font-bold text-slice-text-muted" { (song.artist) }
                    }
                    @if open.is_owner {
                        button type="button" class=(icon) data-do=(act(&wrap(Msg::Move(i, false)))) {
                            span class="sr-only" { (t.s("move-up", "Move up")) }
                            (parts::chevron_up("w-4 h-4"))
                        }
                        button type="button" class=(icon) data-do=(act(&wrap(Msg::Move(i, true)))) {
                            span class="sr-only" { (t.s("move-down", "Move down")) }
                            (parts::chevron_down("w-4 h-4"))
                        }
                        button type="button" class=(icon) data-do=(act(&wrap(Msg::Remove(i)))) {
                            span class="sr-only" { (t.s("remove", "Remove")) }
                            (parts::trash("w-4 h-4"))
                        }
                    }
                }
            }
        }
        @if open.is_owner {
            div class="neumorphic rounded-3xl p-4 flex flex-col gap-3 arrive" {
                div class="flex flex-wrap items-center gap-3" {
                    // Enter fires `change`, which searches.
                    input data-slot="input" aria-label=(t.s("field-setlist-search", "Search tracks to add")) value=(state.query)
                        maxlength="120" placeholder=(t.s("setlist-search", "Search tracks to add")) class=(FIELD)
                        data-input=(act(&wrap(Msg::Query("$value".into())))) data-change=(act(&wrap(Msg::Search)));
                    button type="button" data-do=(act(&wrap(Msg::Search)))
                        class=(parts::button(parts::DEFAULT, "neumorphic rounded-2xl px-5 font-black uppercase tracking-widest text-slice-text")) {
                        (parts::search("w-4 h-4 me-1.5"))
                        (t.s("search", "Search"))
                    }
                }
                @for song in &state.results {
                    button type="button" data-key=(song.id) data-do=(act(&wrap(Msg::Add(song.id.clone()))))
                        class="neumorphic-inset rounded-2xl px-3 py-2 flex items-center gap-3 text-start" {
                        (parts::plus("w-4 h-4 text-slice-text-muted shrink-0"))
                        span class="min-w-0 flex-1 truncate text-sm font-bold text-slice-text" { (song.title) }
                        span class="min-w-0 truncate text-[11px] font-bold text-slice-text-muted" { (song.artist) }
                    }
                }
            }
        }
    }
}
