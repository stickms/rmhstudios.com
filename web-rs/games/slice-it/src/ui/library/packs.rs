//! The pack builder (`packs/PackPanel.tsx`), in the library's dialog and from a song's "Add to pack".

use kit::cx::Answer;
use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use super::data::{Failure, Items, NewPack, PackDetail, Packs, Publish};
use super::parts::{self as p, btn, icon, input_class, on};
use super::{Over, State as Library};
use crate::engine::artist::encode_uri_component;
use crate::engine::packs::{AUTHORABLE_PACK_KINDS, PACK_TITLE_MAX, PackKind, PackSummary, pack_library_path};
use crate::ui::Msg as Root;

const PACKS: &str = "/api/slice-it/packs";

/// What a change to a pack was, so that its answer is followed up.
#[derive(Clone, Copy)]
pub enum Did {
    Created,
    Added,
    Removed,
    Ordered,
    Published,
    Deleted,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Title(String),
    Kind(String),
    Create,
    Toggle(String),
    Add(String),
    /// A song's place, and whether it moves towards the end.
    Move(usize, bool),
    Remove(String),
    Publish(String),
    Delete(String),
    #[serde(skip)]
    Mine(Answer),
    #[serde(skip)]
    Shared(Answer),
    #[serde(skip)]
    Detail(String, Answer),
    #[serde(skip)]
    Done(Did, Answer),
}

#[derive(Default)]
pub struct State {
    /// The song that is being put in a pack.
    pub add_song: Option<String>,
    packs: Vec<PackSummary>,
    /// The viewer's own, which stand first: until both lists are here.
    mine: Option<Vec<PackSummary>>,
    loading: bool,
    open: Option<String>,
    detail: Option<PackDetail>,
    busy: bool,
    title: String,
    course: bool,
    /// Packs made, so that the title's field is made anew, empty.
    made: u32,
}

fn msg(msg: Msg) -> super::Msg {
    super::Msg::Packs(msg)
}

fn root(of: Msg) -> Root {
    Root::Library(msg(of))
}

/// The viewer's own lists first, which have the unpublished ones; then everyone's.
fn list(cx: &mut Cx<Root>) {
    cx.get(&[PACKS, "?scope=mine&limit=50"].concat(), |answer| root(Msg::Mine(answer)));
}

fn path(id: &str, rest: &str) -> String {
    [PACKS, "/", &encode_uri_component(id), rest].concat()
}

fn detail(id: &str, cx: &mut Cx<Root>) {
    let of = id.to_owned();
    cx.get(&path(id, ""), move |answer| root(Msg::Detail(of, answer)));
}

pub fn open(add_song: Option<String>, cx: &mut Cx<Root>) -> State {
    list(cx);
    State { add_song, loading: true, ..State::default() }
}

fn items(state: &mut State, id: &str, body: &Items, did: Did, cx: &mut Cx<Root>) {
    state.busy = true;
    cx.send("PATCH", &path(id, "/items"), Some(body), move |answer| root(Msg::Done(did, answer)));
}

pub fn update(library: &mut Library, of: Msg, cx: &mut Cx<Root>) {
    let t = use_t("r-slice-it");
    let Over::Packs(state) = &mut library.over else { return };
    let open_id = state.open.clone();
    match of {
        Msg::Title(value) => state.title = value,
        Msg::Kind(kind) => state.course = kind == "course",
        Msg::Create => {
            let title = state.title.trim();
            if title.is_empty() || state.busy {
                return;
            }
            let body = NewPack {
                title,
                kind: if state.course { "course" } else { "pack" },
                is_public: false,
                song_ids: state.add_song.as_deref().map(|id| [id]),
            };
            cx.send("POST", PACKS, Some(&body), |answer| root(Msg::Done(Did::Created, answer)));
            state.busy = true;
        }
        Msg::Toggle(id) => {
            state.detail = None;
            if state.open.as_deref() == Some(id.as_str()) {
                state.open = None;
            } else {
                detail(&id, cx);
                state.open = Some(id);
            }
        }
        Msg::Add(id) => {
            if let Some(song) = state.add_song.clone() {
                items(state, &id, &Items { add: Some([&song]), ..Items::default() }, Did::Added, cx);
            }
        }
        Msg::Remove(song) => {
            if let Some(id) = open_id {
                items(state, &id, &Items { remove: Some([&song]), ..Items::default() }, Did::Removed, cx);
            }
        }
        Msg::Move(index, down) => {
            let Some(detail) = &mut state.detail else { return };
            let target = if down { index + 1 } else { index.wrapping_sub(1) };
            if index >= detail.songs.len() || target >= detail.songs.len() {
                return;
            }
            detail.songs.swap(index, target);
            // The whole order goes: a pair of places from a list one edit old would move the wrong row.
            let order = detail.songs.iter().map(|song| song.id.clone()).collect::<Vec<_>>();
            let id = detail.pack.id.clone();
            let body = Items { order: Some(order.iter().map(String::as_str).collect()), ..Items::default() };
            items(state, &id, &body, Did::Ordered, cx);
        }
        Msg::Publish(id) => {
            if let Some(pack) = state.packs.iter().find(|pack| pack.id == id) {
                let body = Publish { is_public: !pack.is_public };
                cx.send("PATCH", &path(&id, ""), Some(&body), |answer| root(Msg::Done(Did::Published, answer)));
                state.busy = true;
            }
        }
        Msg::Delete(id) => {
            state.busy = true;
            if state.open.as_deref() == Some(id.as_str()) {
                state.open = None;
                state.detail = None;
            }
            cx.send("DELETE", &path(&id, ""), None::<&()>, |answer| root(Msg::Done(Did::Deleted, answer)));
        }
        Msg::Mine(answer) => {
            if answer.status == 0 {
                state.loading = false;
                library.say(cx, t.s("packs-load-failed", "Could not load packs."));
                return;
            }
            // A refused list is an empty one.
            state.mine = Some(answer.found::<Packs>().unwrap_or_default().packs);
            cx.get(&[PACKS, "?scope=public&limit=50"].concat(), |answer| root(Msg::Shared(answer)));
        }
        Msg::Shared(answer) => {
            state.loading = false;
            let failed = answer.status == 0;
            let mut all = state.mine.take().unwrap_or_default();
            for pack in answer.found::<Packs>().unwrap_or_default().packs {
                if !all.iter().any(|had| had.id == pack.id) {
                    all.push(pack);
                }
            }
            state.packs = all;
            if failed {
                library.say(cx, t.s("packs-load-failed", "Could not load packs."));
            }
        }
        Msg::Detail(id, answer) => {
            if state.open.as_deref() == Some(id.as_str()) {
                state.detail = answer.found::<PackDetail>();
                // A pack that cannot be read stays closed.
                if state.detail.is_none() {
                    state.open = None;
                }
            }
        }
        Msg::Done(did, answer) => {
            state.busy = false;
            let ok = answer.ok();
            let adding = state.add_song.is_some();
            let text: Option<std::borrow::Cow<'static, str>> = match (did, ok) {
                (Did::Created, true) => {
                    state.title.clear();
                    state.made += 1;
                    Some(t.s("pack-created", "Pack created.").into())
                }
                (Did::Created, false) => Some(t.s("pack-create-failed", "Could not create the pack.").into()),
                (Did::Added, true) => Some(t.s("pack-song-added", "Added to pack.").into()),
                (Did::Added | Did::Removed | Did::Ordered, false) => {
                    let refusal = kit::json::read::<Failure>(&answer.text).and_then(|failure| failure.error);
                    let refusal = refusal.filter(|text| !text.is_empty() && text.len() < 200);
                    Some(
                        refusal
                            .map_or_else(|| t.s("pack-update-failed", "Could not update the pack.").into(), Into::into),
                    )
                }
                (Did::Published, false) => Some(t.s("pack-update-failed", "Could not update the pack.").into()),
                (Did::Deleted, false) => Some(t.s("pack-delete-failed", "Could not delete the pack.").into()),
                _ => None,
            };
            // The pack that is open is read again after a change, and after a refused order.
            let again = match did {
                Did::Removed | Did::Published => ok,
                Did::Ordered => !ok,
                _ => false,
            };
            if again && let Some(id) = &open_id {
                detail(id, cx);
            }
            if ok && !matches!(did, Did::Ordered) {
                list(cx);
            }
            if ok && adding && matches!(did, Did::Created | Did::Added) {
                library.over = Over::Nothing;
            }
            if let Some(text) = text {
                library.say(cx, text);
            }
        }
    }
}

fn members(state: &State, pack: &PackSummary) -> Html {
    let t = use_t("r-slice-it");
    let editable = pack.is_owner && pack.kind != PackKind::Album;
    let step = |msg_of: Msg, disabled: bool, body: &'static str, label: &str| {
        html! {
            button type="button" data-slot="button" data-variant="ghost" data-size="icon"
                class=(btn("rounded-site border-transparent hover:bg-site-bg-subtle pointer-coarse:size-11 h-6 w-6 text-slice-text-muted"))
                data-do=(on(msg(msg_of))) disabled[disabled] aria-label=(label) { (icon(body, "w-3 h-3")) }
        }
    };
    html! {
        div class="mt-2 pt-2 border-t border-slice-shadow-dark/40 space-y-2" {
            @if pack.is_owner {
                div class="flex items-center gap-3 flex-wrap" {
                    label class="flex items-center gap-2 text-[11px] font-bold text-slice-text-muted" {
                        (p::switch(pack.is_public, msg(Msg::Publish(pack.id.clone())), None, Some(t.s("pack-published", "Published")), state.busy))
                        (t.s("pack-published", "Published"))
                    }
                    button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                        class=(btn("rounded-site border-transparent hover:bg-site-bg-subtle gap-1.5 pointer-coarse:h-11 h-7 px-2 text-[11px] font-bold text-red-400 hover:text-red-300"))
                        data-do=(on(msg(Msg::Delete(pack.id.clone())))) disabled[state.busy] {
                        (icon(p::TRASH, "w-3 h-3 me-1"))
                        (t.s("pack-delete", "Delete"))
                    }
                }
            }
            @if let Some(detail) = &state.detail {
                ol class="space-y-1" {
                    @for (index, song) in detail.songs.iter().enumerate() {
                        li class="flex items-center gap-2 text-xs" data-key=(song.id) {
                            span class="w-5 tabular-nums text-slice-text-light" { (index + 1) }
                            span class="min-w-0 flex-1 truncate text-slice-text" {
                                (song.title)
                                span class="text-slice-text-light" { " — " (song.artist) }
                            }
                            @if editable {
                                (step(Msg::Move(index, false), state.busy || index == 0, p::CHEVRON_UP, t.s("pack-move-up", "Move up")))
                                (step(Msg::Move(index, true), state.busy || index + 1 == detail.songs.len(), p::CHEVRON_DOWN, t.s("pack-move-down", "Move down")))
                                (step(Msg::Remove(song.id.clone()), state.busy, p::X, t.s("pack-remove", "Remove")))
                            }
                        }
                    }
                    @if detail.songs.is_empty() {
                        li class="text-[11px] text-slice-text-light" { (t.s("pack-empty", "Empty — add tracks from a song’s details panel.")) }
                    }
                }
            } @else {
                div class="flex justify-center py-3 text-slice-text-light" { (p::spinner("w-4 h-4")) }
            }
        }
    }
}

fn panel(state: &State) -> Html {
    let t = use_t("r-slice-it");
    html! {
        div class="space-y-4" {
            div class="neumorphic-inset rounded-xl p-3 space-y-2" {
                label for="slice-pack-title" class="text-[11px] font-bold uppercase tracking-wide text-slice-text-light" { (t.s("pack-new", "New pack")) }
                div class="flex gap-2" {
                    input data-slot="input" id="slice-pack-title" data-key={ "title-" (state.made) } value=(state.title)
                        maxlength=(PACK_TITLE_MAX) placeholder=(t.s("pack-title-placeholder", "Pack title"))
                        class=(input_class("h-10 border bg-slice-card-bg border-slice-shadow-dark/50 text-slice-text rounded-lg"))
                        data-input=(on(msg(Msg::Title(p::VALUE.into()))));
                    button type="button" data-slot="button" data-variant="default" data-size="default"
                        class=(btn("border-site-border h-9 px-4 pointer-coarse:h-11 rounded-lg bg-blue-500 text-white hover:bg-blue-600 font-bold shrink-0"))
                        data-do=(on(msg(Msg::Create))) disabled[state.busy || state.title.trim().is_empty()] {
                        (icon(p::PLUS, "w-4 h-4 me-1"))
                        (t.s("pack-create", "Create"))
                    }
                }
                div class="flex gap-1.5" {
                    @for kind in AUTHORABLE_PACK_KINDS {
                        @let chosen = (kind == PackKind::Course) == state.course;
                        button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                            aria-pressed=(if chosen { "true" } else { "false" })
                            class=(btn(if chosen {
                                "border-transparent gap-1.5 pointer-coarse:h-11 h-7 px-2.5 text-[11px] font-bold rounded-lg bg-blue-500/15 text-blue-500"
                            } else {
                                "border-transparent gap-1.5 pointer-coarse:h-11 h-7 px-2.5 text-[11px] font-bold rounded-lg text-slice-text-muted hover:text-slice-text"
                            }))
                            data-do=(on(msg(Msg::Kind(kind.word().into())))) {
                            @if kind == PackKind::Course { (t.s("pack-kind-course", "Course")) } @else { (t.s("pack-kind-pack", "Pack")) }
                        }
                    }
                }
            }
            @if state.loading {
                div class="flex justify-center py-8 text-slice-text-light" { (p::spinner("w-5 h-5")) }
            } @else if state.packs.is_empty() {
                p class="text-center text-slice-text-light py-8 text-sm font-bold" { (t.s("packs-empty", "No packs yet — make the first one.")) }
            } @else {
                ul class="space-y-1.5 max-h-80 overflow-y-auto" {
                    @for pack in &state.packs {
                        @let open = state.open.as_deref() == Some(pack.id.as_str());
                        li class="neumorphic-sm rounded-xl p-2.5" data-key=(pack.id) {
                            div class="flex items-center gap-2" {
                                (icon(p::LAYERS, "w-4 h-4 shrink-0 text-slice-text-light"))
                                button type="button" class="min-w-0 flex-1 text-start" aria-expanded=(if open { "true" } else { "false" })
                                    data-do=(on(msg(Msg::Toggle(pack.id.clone())))) {
                                    span class="block truncate font-bold text-slice-text text-sm" { (pack.title) }
                                    span class="block text-[11px] text-slice-text-light" {
                                        (t.count("pack-track-count", "{{count}} track", "{{count}} tracks", i64::from(pack.song_count)))
                                        @if !pack.is_public { " • " (t.s("pack-draft", "Draft")) }
                                        @if pack.kind == PackKind::Album { " • " (t.s("pack-kind-album", "Album")) }
                                    }
                                }
                                @if state.add_song.is_some() {
                                    @if pack.is_owner && pack.kind != PackKind::Album {
                                        button type="button" data-slot="button" data-variant="default" data-size="sm"
                                            class=(btn("border-site-border gap-1.5 px-4 pointer-coarse:h-11 h-7 rounded-lg bg-blue-500 text-white hover:bg-blue-600 text-[11px] font-bold shrink-0"))
                                            data-do=(on(msg(Msg::Add(pack.id.clone())))) disabled[state.busy] { (t.s("pack-add", "Add")) }
                                    }
                                } @else {
                                    a href=(pack_library_path(&pack.id)) class="text-[11px] font-bold text-blue-500 hover:underline shrink-0" { (t.s("pack-open", "Open")) }
                                }
                            }
                            @if open { (members(state, pack)) }
                        }
                    }
                }
            }
        }
    }
}

pub fn dialog(state: &State) -> Html {
    let t = use_t("r-slice-it");
    // "Add to pack" is `c-game`'s word, as the panel's button says it.
    let title = if state.add_song.is_some() {
        use_t("c-game").s("add-to-pack", "Add to pack")
    } else {
        t.s("packs-title", "Packs")
    };
    p::dialog("packs", "max-w-lg", title, super::Msg::Close, use_t("common").s("close", "Close"), panel(state))
}
