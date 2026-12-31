//! The queue and its dialogs (`MediaQueue`, `QueueItem`, `AddMediaModal`, `PlaylistPicker`, `SaveQueueDialog`,
//! `AddSubtitlesDialog`, `AddToPlaylistDialog`).

use kit::{Answer, Cx, Html, html, json, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::bridge::call;
use super::super::icons::icon;
use super::super::parts::dialog;
use super::super::{Msg as App, Stage, encode};
use super::{Field, Msg, Nothing, RoomUi, Sheet, act, app};
use crate::engine::media;
use crate::engine::text::{duration, total};
use crate::engine::types::{Item, Room};

/// The hub allows 20 adds a minute; room is left for the next by hand.
const MAX_BATCH: usize = 15;
const MAX_SUBTITLES: usize = 3;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub item_count: f64,
}

#[derive(Deserialize)]
struct Playlists {
    #[serde(default)]
    playlists: Vec<Playlist>,
}

pub enum Lists {
    Waiting,
    Failed,
    Ready(Vec<Playlist>),
}

impl Lists {
    fn read(answer: Answer) -> Self {
        answer.found::<Playlists>().map_or(Self::Failed, |p| Self::Ready(p.playlists))
    }
}

pub struct Add {
    pub playlist: bool,
    pub url: String,
    pub title: String,
    pub start: String,
    pub batch: Option<Vec<String>>,
    pub error: String,
    pub lists: Lists,
}

pub struct Save {
    pub name: String,
    pub busy: bool,
    pub error: String,
    pub saved: Option<(String, i64)>,
}

/// What a subtitle file held, as the page's side read it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Parsed {
    pub cues: Vec<super::Cue>,
    pub dropped: i64,
    pub problem: Option<String>,
}

pub struct Upload {
    pub item: String,
    pub parsed: Option<Parsed>,
    pub label: String,
    pub lang: String,
    /// `label` or `lang`.
    pub wrong: Option<&'static str>,
}

pub struct AddTo {
    pub url: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
    pub duration: Option<f64>,
    pub lists: Lists,
    pub busy: Option<String>,
    pub added: Option<String>,
    pub name: String,
    pub creating: bool,
}

/// Only for the types named in `mod.rs`.
pub type Gif = super::chat::Gif;

#[derive(Serialize, Deserialize)]
pub enum Act {
    OpenAdd,
    AddTab(bool),
    Submit,
    ClearBatch,
    Paste(String),
    Retry,
    #[serde(skip)]
    Lists(Box<Answer>),
    Pick(String),
    OpenSave,
    Save,
    #[serde(skip)]
    Created(Box<(String, Answer)>),
    #[serde(skip)]
    Filled(Box<(String, String, Answer)>),
    Subtitles(String),
    AddSubtitles,
    RemoveSubtitles(String),
    OpenAddTo(String),
    AddTo(String),
    #[serde(skip)]
    Added(Box<(String, Answer)>),
    CreateList,
    #[serde(skip)]
    ListCreated(Box<(String, Answer)>),
}

fn q(act_: Act) -> Msg {
    Msg::Queue(act_)
}

fn on(act_: Act) -> String {
    act(q(act_))
}

pub fn item_event(cx: &mut Cx<App>, name: &str, id: &str) {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Id<'a> {
        item_id: &'a str,
    }
    cx.emit(name, &Id { item_id: id });
}

#[derive(Serialize)]
struct Queue<'a> {
    url: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
}

pub fn re_add(ui: &RoomUi, cx: &mut Cx<App>, id: &str) {
    if let Some(item) = ui.room.as_ref().and_then(|r| r.played_items.iter().find(|i| i.id == id)) {
        cx.emit("rmhtube:queue:add", &Queue { url: &item.url, title: Some(&item.title) });
    }
}

pub fn field(ui: &mut RoomUi, field: Field, value: String) {
    match (&mut ui.sheet, field) {
        (Some(Sheet::Add(add)), Field::AddUrl) => {
            add.error.clear();
            let linked = media::start_offset(value.trim());
            if linked > 0.0 {
                add.start = duration(Some(linked));
            }
            add.url = value;
        }
        (Some(Sheet::Add(add)), Field::AddTitle) => add.title = value,
        (Some(Sheet::Add(add)), Field::AddStart) => {
            add.error.clear();
            add.start = value;
        }
        (Some(Sheet::Save(save)), Field::SaveName) => {
            save.error.clear();
            save.name = value;
        }
        (Some(Sheet::Subtitles(upload)), Field::Label) => {
            upload.wrong = None;
            upload.label = value;
        }
        (Some(Sheet::Subtitles(upload)), Field::Lang) => {
            upload.wrong = None;
            upload.lang = value;
        }
        (Some(Sheet::AddTo(to)), Field::PlaylistName) => to.name = value,
        _ => {}
    }
}

/// The page's side read a subtitle file.
pub fn cues(ui: &mut RoomUi, read: &str) {
    if let Some(Sheet::Subtitles(upload)) = &mut ui.sheet {
        upload.parsed = json::read(read);
    }
}

fn is_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && (media::parse(text).is_some() || media::maybe_raw(text))
}

/// A queue item's row in a saved playlist.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    external_id: String,
    title: String,
    subtitle: Option<String>,
    thumbnail: Option<String>,
    url: String,
    duration_ms: Option<f64>,
}

fn clip(text: &str, units: usize) -> String {
    let mut left = units;
    text.chars().take_while(|c| left.checked_sub(c.len_utf16()).map(|l| left = l).is_some()).collect()
}

fn millis(seconds: Option<f64>) -> Option<f64> {
    seconds.filter(|s| *s > 0.0).map(|s| (s * 1000.0 + 0.5).floor())
}

/// `queueToPlaylistRows`.
fn rows(queue: &[Item]) -> Vec<Row> {
    let mut seen = std::collections::BTreeSet::new();
    queue
        .iter()
        .filter_map(|item| {
            let id = clip(&item.url, 255);
            seen.insert(id.clone()).then(|| {
                let title = clip(&item.title, 300);
                Row {
                    title: if title.is_empty() { id.clone() } else { title },
                    external_id: id,
                    subtitle: Some(item.added_by_name.clone()),
                    thumbnail: item.thumbnail_url.as_ref().filter(|t| !t.is_empty()).map(|t| clip(t, 500)),
                    url: clip(&item.url, 1000),
                    duration_ms: millis(item.duration),
                }
            })
        })
        .take(200)
        .collect()
}

#[derive(Serialize)]
struct NewList<'a> {
    name: &'a str,
    kind: &'static str,
}

#[derive(Deserialize)]
struct Made {
    id: String,
}

/// The server's own words for why it would not, or `fallback`.
fn refused(answer: &Answer, fallback: &str) -> String {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Refusal {
        error: Option<String>,
        code: Option<String>,
    }
    let refusal: Refusal = json::read(&answer.text).unwrap_or_default();
    match (refusal.code, refusal.error) {
        (Some(code), Some(english)) => use_t("errors").of(&code, &english).to_owned(),
        _ => fallback.to_owned(),
    }
}

pub fn update(ui: &mut RoomUi, app_: &mut Stage, cx: &mut Cx<App>, what: Act) {
    let t = use_t("rmhtube-playlists");
    match what {
        Act::OpenAdd => {
            ui.sheet = Some(Sheet::Add(Box::new(Add {
                playlist: false,
                url: String::new(),
                title: String::new(),
                start: String::new(),
                batch: None,
                error: String::new(),
                lists: Lists::Waiting,
            })));
            cx.focus("#media-url");
        }
        Act::AddTab(playlist) => {
            if let Some(Sheet::Add(add)) = &mut ui.sheet {
                add.playlist = playlist;
                if playlist && !matches!(add.lists, Lists::Ready(_)) {
                    add.lists = Lists::Waiting;
                    cx.get("/api/playlists", |a| app(q(Act::Lists(Box::new(a)))));
                }
            }
        }
        Act::Retry => {
            let waiting = |lists: &mut Lists| *lists = Lists::Waiting;
            match &mut ui.sheet {
                Some(Sheet::Add(add)) => waiting(&mut add.lists),
                Some(Sheet::AddTo(to)) => waiting(&mut to.lists),
                _ => {}
            }
            cx.get("/api/playlists", |a| app(q(Act::Lists(Box::new(a)))));
        }
        Act::Lists(answer) => match &mut ui.sheet {
            Some(Sheet::Add(add)) => add.lists = Lists::read(*answer),
            Some(Sheet::AddTo(to)) => to.lists = Lists::read(*answer),
            _ => {}
        },
        Act::Pick(playlist_id) => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Add<'a> {
                playlist_id: &'a str,
            }
            cx.emit("rmhtube:queue:add_playlist", &Add { playlist_id: &playlist_id });
            ui.sheet = None;
        }
        Act::Paste(text) => {
            let links: Vec<String> =
                text.split_whitespace().filter(|s| is_link(s)).take(MAX_BATCH).map(Into::into).collect();
            if let Some(Sheet::Add(add)) = &mut ui.sheet
                && links.len() >= 2
            {
                add.batch = Some(links);
                add.error.clear();
            }
        }
        Act::ClearBatch => {
            if let Some(Sheet::Add(add)) = &mut ui.sheet {
                add.batch = None;
            }
        }
        Act::Submit => submit(ui, cx),
        Act::OpenSave => {
            ui.sheet = Some(Sheet::Save(Box::new(Save {
                name: String::new(),
                busy: false,
                error: String::new(),
                saved: None,
            })));
            cx.focus("#save-queue-name");
        }
        Act::Save => {
            let Some(Sheet::Save(save)) = &mut ui.sheet else { return };
            let name = save.name.trim().to_owned();
            if name.is_empty() {
                save.error = t.s("save-name-required", "Give the playlist a name.").into();
                return;
            }
            if save.busy || ui.room.as_ref().is_none_or(|r| r.queue.is_empty()) {
                return;
            }
            save.busy = true;
            save.error.clear();
            let body = NewList { name: &name, kind: "video" };
            let kept = name.clone();
            cx.send("POST", "/api/playlists", Some(&body), move |a| app(q(Act::Created(Box::new((kept, a))))));
        }
        Act::Created(done) => {
            let (name, answer) = *done;
            let Some(room) = &ui.room else { return };
            if let Some(made) = answer.clone().found::<Made>() {
                #[derive(Serialize)]
                struct Items {
                    items: Vec<Row>,
                }
                let path = ["/api/playlists/", &encode(&made.id), "/items/bulk"].concat();
                let items = Items { items: rows(&room.queue) };
                cx.send("POST", &path, Some(&items), move |a| app(q(Act::Filled(Box::new((made.id, name, a))))));
            } else if let Some(Sheet::Save(save)) = &mut ui.sheet {
                save.busy = false;
                save.error = refused(&answer, t.s("save-failed", "Couldn't save the playlist. Try again."));
            }
        }
        Act::Filled(done) => {
            let (id, name, answer) = *done;
            #[derive(Deserialize)]
            struct Filled {
                added: i64,
            }
            if let Some(filled) = answer.clone().found::<Filled>() {
                if let Some(Sheet::Save(save)) = &mut ui.sheet {
                    save.busy = false;
                    save.saved = Some((name.clone(), filled.added));
                }
                let text = t
                    .count(
                        "save-success",
                        "Saved {{count}} video to \"{{name}}\".",
                        "Saved {{count}} videos to \"{{name}}\".",
                        filled.added,
                    )
                    .replace("{{name}}", &name);
                app_.toast(cx, "success", text);
            } else {
                // A playlist that was made but could not be filled is not left behind empty.
                cx.tell("DELETE", &["/api/playlists/", &encode(&id)].concat(), None::<&Nothing>);
                if let Some(Sheet::Save(save)) = &mut ui.sheet {
                    save.busy = false;
                    save.error = refused(&answer, t.s("save-failed", "Couldn't save the playlist. Try again."));
                }
            }
        }
        Act::Subtitles(item) => {
            ui.sheet = Some(Sheet::Subtitles(Box::new(Upload {
                item,
                parsed: None,
                label: String::new(),
                lang: String::new(),
                wrong: None,
            })));
        }
        Act::RemoveSubtitles(id) => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Remove<'a> {
                subtitle_id: &'a str,
            }
            cx.emit("rmhtube:subtitle:remove", &Remove { subtitle_id: &id });
        }
        Act::AddSubtitles => add_subtitles(ui, app_, cx),
        Act::OpenAddTo(id) => {
            let Some(item) = ui.room.as_ref().and_then(|r| r.queue.iter().find(|i| i.id == id)) else { return };
            ui.sheet = Some(Sheet::AddTo(Box::new(AddTo {
                url: item.url.clone(),
                title: item.title.clone(),
                subtitle: item.added_by_name.clone(),
                thumbnail: item.thumbnail_url.clone(),
                duration: millis(item.duration),
                lists: Lists::Waiting,
                busy: None,
                added: None,
                name: String::new(),
                creating: false,
            })));
            cx.get("/api/playlists", |a| app(q(Act::Lists(Box::new(a)))));
        }
        Act::AddTo(list) => add_to(ui, cx, list),
        Act::Added(done) => {
            let (list, answer) = *done;
            let t = use_t("feed");
            #[derive(Default, Deserialize)]
            #[serde(default)]
            struct Added {
                duplicate: bool,
            }
            let found = answer.clone().found::<Added>();
            if let Some(Sheet::AddTo(to)) = &mut ui.sheet {
                to.busy = None;
                if let Some(found) = &found {
                    to.added = Some(list.clone());
                    if let Lists::Ready(lists) = &mut to.lists {
                        for p in lists.iter_mut().filter(|p| p.id == list && !found.duplicate) {
                            p.item_count += 1.0;
                        }
                    }
                }
            }
            match found {
                Some(found) if found.duplicate => {
                    app_.toast(cx, "success", t.s("playlist-already", "Already in that playlist.").into());
                }
                Some(_) => app_.toast(cx, "success", t.s("playlist-added", "Added to playlist.").into()),
                None => {
                    let text = refused(&answer, t.s("playlist-add-failed", "Could not add."));
                    app_.toast(cx, "error", text);
                }
            }
        }
        Act::CreateList => {
            let Some(Sheet::AddTo(to)) = &mut ui.sheet else { return };
            let name = to.name.trim().to_owned();
            if name.is_empty() || to.creating {
                return;
            }
            to.creating = true;
            let body = NewList { name: &name, kind: "video" };
            let kept = name.clone();
            cx.send("POST", "/api/playlists", Some(&body), move |a| app(q(Act::ListCreated(Box::new((kept, a))))));
        }
        Act::ListCreated(done) => {
            let (name, answer) = *done;
            let Some(Sheet::AddTo(to)) = &mut ui.sheet else { return };
            to.creating = false;
            if let Some(made) = answer.clone().found::<Made>() {
                to.name.clear();
                if let Lists::Ready(lists) = &mut to.lists {
                    lists.insert(0, Playlist { id: made.id.clone(), name, item_count: 0.0 });
                }
                add_to(ui, cx, made.id);
            } else {
                let text = refused(&answer, use_t("feed").s("playlist-create-failed", "Could not create playlist."));
                app_.toast(cx, "error", text);
            }
        }
    }
}

fn add_to(ui: &mut RoomUi, cx: &mut Cx<App>, list: String) {
    let Some(Sheet::AddTo(to)) = &mut ui.sheet else { return };
    to.busy = Some(list.clone());
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Body<'a> {
        external_id: &'a str,
        title: &'a str,
        subtitle: &'a str,
        thumbnail: Option<&'a str>,
        url: &'a str,
        duration_ms: Option<f64>,
    }
    let body = Body {
        external_id: &to.url,
        title: &to.title,
        subtitle: &to.subtitle,
        thumbnail: to.thumbnail.as_deref(),
        url: &to.url,
        duration_ms: to.duration,
    };
    let path = ["/api/playlists/", &encode(&list), "/items"].concat();
    cx.send("POST", &path, Some(&body), move |a| app(q(Act::Added(Box::new((list, a))))));
}

fn submit(ui: &mut RoomUi, cx: &mut Cx<App>) {
    let t = use_t("c-rmhtube");
    let Some(Sheet::Add(add)) = &mut ui.sheet else { return };
    if let Some(batch) = &add.batch {
        for url in batch {
            cx.emit("rmhtube:queue:add", &Queue { url, title: None });
        }
        ui.sheet = None;
        return;
    }
    let start = media::timestamp(&add.start);
    if !add.start.trim().is_empty() && start.is_none() {
        add.error = t.s("error-start-time", "Start time should look like 1:30, 90 or 1m30s.").into();
        return;
    }
    let url = add.url.trim().to_owned();
    if url.is_empty() {
        add.error = t.s("error-enter-url", "Please enter a URL").into();
        return;
    }
    if media::parse(&url).is_none() && !media::maybe_raw(&url) {
        add.error = t
            .s("error-unsupported-url", "That link can't be played here. Use a YouTube video or live stream, a Twitch channel or VOD, Vimeo, or a direct video/stream URL (.mp4, .webm, .m3u8).")
            .into();
        return;
    }
    let url = if add.start.trim().is_empty() { url } else { media::with_start(&url, start) };
    let title = Some(add.title.trim()).filter(|t| !t.is_empty());
    cx.emit("rmhtube:queue:add", &Queue { url: &url, title });
    ui.sheet = None;
}

fn add_subtitles(ui: &mut RoomUi, app_: &mut Stage, cx: &mut Cx<App>) {
    let Some(Sheet::Subtitles(upload)) = &mut ui.sheet else { return };
    let Some(parsed) = upload.parsed.as_ref().filter(|p| p.problem.is_none()) else { return };
    let label = call("label", &[&upload.label]);
    if label.is_empty() {
        upload.wrong = Some("label");
        return;
    }
    let lang = match upload.lang.trim() {
        "" => None,
        typed => {
            let lang = call("lang", &[typed]);
            if lang.is_empty() {
                upload.wrong = Some("lang");
                return;
            }
            Some(lang)
        }
    };
    if app_.status != super::super::Status::Connected {
        let text = use_t("rmhtube-subtitles").s("send-failed", "Couldn't send the subtitles. Check your connection.");
        app_.toast(cx, "error", text.into());
        return;
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Added<'a> {
        item_id: &'a str,
        label: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        lang: Option<&'a str>,
        cues: &'a [super::Cue],
    }
    let body = Added { item_id: &upload.item, label: &label, lang: lang.as_deref(), cues: &parsed.cues };
    cx.emit("rmhtube:subtitle:add", &body);
    ui.sheet = None;
}

const SMALL: &str =
    "p-1 rounded-app-sm transition-colors text-app-text-dim hover:text-app-text-muted hover:bg-app-surface-hover";
const ROW_BUTTON: &str =
    "shrink-0 rounded-app-sm p-1 transition-colors text-app-text-dim hover:text-app-accent hover:bg-app-accent-dim";

fn item(room: &Room, item: &Item) -> Html {
    let t = use_t("c-rmhtube");
    let subs = use_t("rmhtube-subtitles");
    let (leader, host) = (room.is_leader(), room.is_host());
    let active = room.current_item.as_ref().is_some_and(|c| c.id == item.id);
    let mine = item.added_by == room.my_user_id;
    let tracks = item.subtitles.as_deref().unwrap_or_default();
    let add_subtitles = subs.s("add-subtitles", "Add subtitles");
    html! {
        div data-key=(item.id) class={ "flex items-center gap-3 p-2 rounded-app-sm transition-colors " (if active { "bg-app-accent-dim border border-app-accent/30" } else { "bg-app-bg hover:bg-app-surface-hover" }) } {
            @if leader {
                div class="shrink-0 cursor-grab text-app-text-dim hover:text-app-text-muted" { (icon("grip-vertical", "h-4 w-4")) }
            }
            @if let Some(thumb) = item.thumbnail_url.as_deref().filter(|t| !t.is_empty()) {
                img src=(thumb) alt="" class="shrink-0 w-16 h-9 rounded-app-sm object-cover bg-app-surface";
            } @else {
                div class="shrink-0 w-16 h-9 rounded-app-sm bg-app-surface flex items-center justify-center" { (icon("play", "h-4 w-4 text-app-text-dim")) }
            }
            div class="flex-1 min-w-0" role=[leader.then_some("button")] tabindex=[leader.then_some("0")]
                data-do=[leader.then(|| act(Msg::PlayItem(item.id.clone())))] {
                p class={ "text-sm font-medium truncate " (if leader { "cursor-pointer hover:text-app-accent" } else { "" }) " text-app-text" } { (item.title) }
                p class="flex items-center gap-1.5 text-xs text-app-text-dim" {
                    span class="truncate" { (item.added_by_name) }
                    span aria-hidden="true" { "·" }
                    @if item.live {
                        span class="inline-flex items-center gap-1 font-semibold uppercase tracking-wide text-app-danger" {
                            (icon("radio", "h-3 w-3"))
                            (t.s("live", "Live"))
                        }
                    } @else {
                        span { (duration(item.duration)) }
                    }
                }
                @if !tracks.is_empty() {
                    p class="truncate text-xs text-app-text-dim" {
                        (subs.s("queue-subtitles", "Subtitles")) ": "
                        @for (i, track) in tracks.iter().enumerate() {
                            span { @if i > 0 { ", " } bdi { (track.label) } }
                        }
                    }
                }
            }
            @if room.settings.queue_voting {
                button type="button" data-do=(act(Msg::Vote(item.id.clone()))) title=(t.s("vote-for-this-item", "Vote for this item"))
                    aria-label=(t.s("vote-for-this-item", "Vote for this item")) aria-pressed=(item.voted_by_me.to_string())
                    class={ "shrink-0 flex items-center gap-1 rounded-app-sm px-1.5 py-1 text-xs transition-colors " (if item.voted_by_me { "text-app-accent bg-app-accent-dim" } else { "text-app-text-dim hover:text-app-accent hover:bg-app-accent-dim" }) } {
                    (icon("thumbs-up", "h-3.5 w-3.5"))
                    @if item.votes > 0.0 { span { (number(item.votes)) } }
                }
            }
            @if (host || mine) && !item.live {
                button type="button" data-do=(on(Act::Subtitles(item.id.clone()))) class=(ROW_BUTTON) title=(add_subtitles) aria-label=(add_subtitles) {
                    (icon("captions", "h-3.5 w-3.5"))
                }
            }
            button type="button" data-do=(on(Act::OpenAddTo(item.id.clone()))) class=(ROW_BUTTON) title=(t.s("add-to-playlist", "Add to playlist"))
                aria-label=(t.s("add-to-playlist", "Add to playlist")) { (icon("list-plus", "h-3.5 w-3.5")) }
            @if host || mine {
                button type="button" data-do=(act(Msg::Remove(item.id.clone()))) title=(t.s("remove-from-queue", "Remove from queue"))
                    aria-label=(t.s("remove-from-queue", "Remove from queue"))
                    class="shrink-0 rounded-app-sm p-1 transition-colors text-app-text-dim hover:text-app-danger hover:bg-app-danger-dim" {
                    (icon("x", "h-3.5 w-3.5"))
                }
            }
        }
    }
}

/// What the last playlist add did.
fn notice(ui: &RoomUi) -> Html {
    let t = use_t("rmhtube-playlists");
    let text = ui.added.as_ref().map(|(_, r)| {
        let mut text = match (r.added, r.full) {
            (0, true) => t.s("result-none-full", "Nothing added: the queue is full.").to_owned(),
            (0, false) => t.s("result-none-playable", "Nothing could be added from that playlist.").to_owned(),
            (added, true) => t
                .with(
                    "result-partial-full",
                    "Added {{added}} of {{total}}: the queue is full.",
                    &[("added", &added), ("total", &r.total)],
                )
                .into_owned(),
            (added, false) => {
                t.count("result-added", "Added {{count}} video.", "Added {{count}} videos.", added).into_owned()
            }
        };
        if r.skipped > 0 {
            let skipped = t.count(
                "result-skipped",
                "{{count}} could not be played here.",
                "{{count}} could not be played here.",
                r.skipped,
            );
            text.push(' ');
            text.push_str(&skipped);
        }
        text
    });
    html! {
        div data-key="notice" role="status" aria-live="polite" {
            @if let Some(text) = text { p class="border-b border-app-border px-3 py-2 text-xs text-app-text-muted" { (text) } }
        }
    }
}

pub fn view(ui: &RoomUi, _app: &Stage, room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    let save = use_t("rmhtube-playlists").s("save-as-playlist", "Save as playlist");
    let (leader, host) = (room.is_leader(), room.is_host());
    let can_add = host || room.settings.allow_member_queue;
    let seconds: f64 = room.queue.iter().filter_map(|i| i.duration).sum();
    let looping = room.settings.loop_queue;
    let loop_title =
        if looping { t.s("loop-queue-on", "Loop queue: ON") } else { t.s("loop-queue-off", "Loop queue: OFF") };
    html! {
        div class="flex flex-col h-full" {
            div class="flex items-center justify-between px-3 py-2 border-b border-app-border" {
                h3 class="text-sm font-semibold text-app-text-muted" {
                    (t.count("queue-count", "Queue ({{count}})", "Queue ({{count}})", room.queue.len() as i64))
                    @if seconds > 0.0 {
                        span class="font-normal text-app-text-dim" { " · " (total(seconds)) }
                    }
                }
                div class="flex items-center gap-1" {
                    @if host {
                        button data-key="loop" type="button" data-do=(act(Msg::Loop)) title=(loop_title) aria-label=(loop_title) aria-pressed=(looping.to_string())
                            class={ "p-1 rounded-app-sm transition-colors " (if looping { "text-app-accent bg-app-accent-dim" } else { "text-app-text-dim hover:text-app-text-muted hover:bg-app-surface-hover" }) } {
                            (icon("repeat", "h-3.5 w-3.5"))
                        }
                    }
                    @if leader {
                        button data-key="shuffle" type="button" data-do=(act(Msg::Shuffle)) class=(SMALL) title=(t.s("shuffle-queue", "Shuffle queue"))
                            aria-label=(t.s("shuffle-queue", "Shuffle queue")) { (icon("shuffle", "h-3.5 w-3.5")) }
                    }
                    @if !room.queue.is_empty() {
                        button data-key="save" type="button" data-do=(on(Act::OpenSave)) class=(SMALL) title=(save) aria-label=(save) { (icon("list-plus", "h-3.5 w-3.5")) }
                    }
                    @if can_add {
                        button data-key="add" type="button" data-do=(on(Act::OpenAdd))
                            class="flex items-center gap-1 text-xs px-2 py-1 rounded-app-sm transition-colors bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" {
                            (icon("plus", "h-3 w-3"))
                            (t.s("add", "Add"))
                        }
                    }
                }
            }
            (notice(ui))
            div data-key="items" class="flex-1 overflow-y-auto p-2 space-y-1" {
                @if room.queue.is_empty() {
                    p class="text-sm text-center py-8 text-app-text-dim" { (t.s("queue-empty", "Queue is empty")) }
                } @else {
                    @for entry in &room.queue { (item(room, entry)) }
                }
            }
            @if !room.played_items.is_empty() {
                div data-key="history" class="border-t border-app-border" {
                    button type="button" data-do=(act(Msg::History)) aria-expanded=(ui.history.to_string())
                        class="flex items-center justify-between w-full px-3 py-2 text-xs font-semibold text-app-text-dim hover:text-app-text-muted transition-colors" {
                        span class="flex items-center gap-1.5" {
                            (icon("history", "h-3.5 w-3.5"))
                            (t.count("history-count", "History ({{count}})", "History ({{count}})", room.played_items.len() as i64))
                        }
                        (icon(if ui.history { "chevron-up" } else { "chevron-down" }, "h-3.5 w-3.5"))
                    }
                    @if ui.history {
                        div class="max-h-48 overflow-y-auto px-2 pb-2 space-y-1" {
                            @for entry in &room.played_items {
                                button data-key=(entry.id) type="button" data-do=(act(Msg::ReAdd(entry.id.clone())))
                                    class="flex items-start gap-2 w-full p-2 rounded-app-sm text-left transition-colors bg-app-bg hover:bg-app-surface-hover group"
                                    title=(t.s("re-add-to-queue", "Click to re-add to queue")) {
                                    div class="flex-1 min-w-0" {
                                        p class="text-sm truncate text-app-text group-hover:text-app-accent" { (entry.title) }
                                        p class="text-xs text-app-text-dim" {
                                            (entry.added_by_name)
                                            @if entry.added_at != 0.0 { " · " (call("time", &[&entry.added_at.to_string()])) }
                                        }
                                    }
                                    (icon("plus", "h-3.5 w-3.5 shrink-0 mt-0.5 text-app-text-dim opacity-0 group-hover:opacity-100 transition-opacity"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

const INPUT: &str = "w-full px-4 py-2.5 rounded-app-sm border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
const WIDE: &str = "w-full rounded-app-sm bg-app-accent py-2.5 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:cursor-not-allowed disabled:opacity-50";

/// The scrim and the sheet of RMHTube's own dialogs.
pub fn modal(width: &str, label: &str, body: Html) -> Html {
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center p-4" {
            div class="absolute inset-0 app-scrim" data-do=(act(Msg::Close)) {}
            div role="dialog" aria-modal="true" aria-label=(label) class={ "relative w-full max-h-[85dvh] overflow-y-auto rounded-app app-glass p-6 " (width) } { (body) }
        }
    }
}

pub fn heading(title: &str) -> Html {
    html! {
        div class="flex items-center justify-between mb-4" {
            h3 class="text-lg font-semibold" { (title) }
            (close_button())
        }
    }
}

pub fn close_button() -> Html {
    let t = use_t("c-ui");
    html! {
        button type="button" data-do=(act(Msg::Close)) aria-label=(t.s("close", "Close"))
            class="rounded-app-sm p-1 transition-colors text-app-text-muted hover:text-app-text" { (icon("x", "h-5 w-5")) }
    }
}

fn picker(lists: &Lists) -> Html {
    let t = use_t("rmhtube-playlists");
    html! {
        @match lists {
            Lists::Failed => div class="space-y-2 py-4" role="alert" {
                p class="text-sm text-app-danger" { (t.s("picker-error", "Couldn't load your playlists.")) }
                button type="button" data-do=(on(Act::Retry)) class="text-xs underline text-app-text-muted hover:text-app-text" { (t.s("picker-retry", "Try again")) }
            },
            Lists::Waiting => div class="space-y-2" aria-busy="true" {
                p class="sr-only" role="status" { (t.s("picker-loading", "Loading your playlists")) }
                @for _ in 0..3 { div class="h-11 rounded-app-sm bg-app-bg border border-app-border" {} }
            },
            Lists::Ready(lists) => {
                @if lists.is_empty() {
                    p class="py-6 text-sm text-center text-app-text-dim" { (t.s("picker-empty", "You have no playlists yet. Save the queue as a playlist to start one.")) }
                } @else {
                    ul role="listbox" aria-label=(t.s("picker-label", "Your playlists")) class="max-h-64 space-y-1 overflow-y-auto" {
                        @for p in lists {
                            li role="presentation" {
                                button type="button" role="option" aria-selected="false" disabled[p.item_count == 0.0] data-do=(on(Act::Pick(p.id.clone())))
                                    class="flex min-h-11 w-full items-center justify-between gap-3 rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-left transition-colors hover:bg-app-surface-hover disabled:cursor-not-allowed disabled:opacity-50" {
                                    span class="min-w-0 truncate text-sm text-app-text" { (p.name) }
                                    span class="shrink-0 text-xs tabular-nums text-app-text-dim" { (t.count("picker-item-count", "{{count}} video", "{{count}} videos", p.item_count as i64)) }
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}

pub fn add_dialog(add: &Add) -> Html {
    let t = use_t("c-rmhtube");
    let lists = use_t("rmhtube-playlists");
    let url = add.url.trim();
    let parsed = (!url.is_empty()).then(|| media::parse(url)).flatten();
    let raw = parsed.is_none() && !url.is_empty() && media::maybe_raw(url);
    let start_wrong = !add.start.trim().is_empty() && media::timestamp(&add.start).is_none();
    let live = parsed.as_ref().is_some_and(|p| p.live_hint == "live");
    let tab =
        |on_: bool| if on_ { "bg-app-surface-active text-app-text" } else { "text-app-text-muted hover:text-app-text" };
    let title = t.s("add-video", "Add Video");
    modal(
        "max-w-md",
        title,
        html! {
            (heading(title))
            div role="tablist" class="mb-4 flex gap-1 rounded-app-sm bg-app-bg p-1" {
                button type="button" role="tab" aria-selected=((!add.playlist).to_string()) data-do=(on(Act::AddTab(false)))
                    class={ "min-h-9 flex-1 rounded-app-sm px-3 text-sm font-medium transition-colors pointer-coarse:min-h-11 " (tab(!add.playlist)) } { (lists.s("tab-link", "From a link")) }
                button type="button" role="tab" aria-selected=(add.playlist.to_string()) data-do=(on(Act::AddTab(true)))
                    class={ "min-h-9 flex-1 rounded-app-sm px-3 text-sm font-medium transition-colors pointer-coarse:min-h-11 " (tab(add.playlist)) } { (lists.s("tab-playlist", "From a playlist")) }
            }
            @if add.playlist {
                div data-key="picker" { (picker(&add.lists)) }
            } @else {
                form data-key="link" data-submit=(on(Act::Submit)) class="space-y-4" novalidate {
                    @if let Some(batch) = &add.batch {
                        div data-key="batch" {
                            p class="mb-2 flex items-center gap-1.5 text-sm font-medium text-app-text-muted" {
                                (icon("list-plus", "h-4 w-4"))
                                (t.count("batch-count", "{{count}} link found", "{{count}} links found", batch.len() as i64))
                            }
                            ul class="max-h-48 space-y-1 overflow-y-auto rounded-app-sm border border-app-border bg-app-bg p-2 text-xs" {
                                @for link in batch { li class="truncate text-app-text-muted" title=(link) { (link) } }
                            }
                            button type="button" data-do=(on(Act::ClearBatch)) class="mt-2 text-xs text-app-text-dim underline hover:text-app-text" { (t.s("batch-cancel", "Add one link instead")) }
                        }
                    } @else {
                        div data-key="url" {
                            label for="media-url" class="block text-sm font-medium mb-1 text-app-text-muted" { (t.s("video-url-label", "Video URL")) }
                            div class="relative" {
                                (icon("link-2", "absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-app-text-dim"))
                                input id="media-url" type="url" value=(add.url) data-input=(act(Msg::Field(Field::AddUrl, "$value".into()))) data-paste
                                    placeholder=(t.s("url-placeholder", "https://youtube.com/watch?v=..."))
                                    class="w-full pl-10 pr-4 py-2.5 rounded-app-sm border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                            }
                            @if let Some(media) = &parsed {
                                div class="mt-2 flex items-center gap-2" {
                                    @if let Some(thumb) = &media.thumbnail_url {
                                        img src=(thumb) alt="" width="64" height="36" class="h-9 w-16 shrink-0 rounded-app-sm object-cover";
                                    }
                                    p class="flex items-center gap-1.5 text-xs text-app-success" {
                                        (t.with("detected-media-type", "Detected: {{type}}", &[("type", &media.media_type)]))
                                        @if live {
                                            span class="inline-flex items-center gap-1 font-semibold uppercase tracking-wide text-app-danger" { (icon("radio", "h-3 w-3")) (t.s("live", "Live")) }
                                        }
                                    }
                                }
                            }
                            @if raw { p class="mt-2 text-xs text-app-text-muted" { (t.s("raw-link-check", "Direct link — we'll check it's a playable video when you add it.")) } }
                            @if !add.error.is_empty() { p class="mt-1 text-xs text-app-danger" role="alert" { (add.error) } }
                        }
                        div data-key="name" {
                            label for="media-title" class="block text-sm font-medium mb-1 text-app-text-muted" {
                                (t.s("title-label", "Title")) " " span class="text-app-text-dim" { (t.s("optional", "(optional)")) }
                            }
                            input id="media-title" type="text" value=(add.title) data-input=(act(Msg::Field(Field::AddTitle, "$value".into()))) maxlength="256"
                                placeholder=(t.s("title-placeholder", "Custom title...")) class=(INPUT);
                        }
                        @if !live {
                            div data-key="start" {
                                label for="media-start" class="block text-sm font-medium mb-1 text-app-text-muted" {
                                    (t.s("start-at-label", "Start at")) " " span class="text-app-text-dim" { (t.s("optional", "(optional)")) }
                                }
                                input id="media-start" type="text" inputmode="numeric" value=(add.start) data-input=(act(Msg::Field(Field::AddStart, "$value".into())))
                                    maxlength="12" placeholder="0:00" aria-invalid=[start_wrong.then_some("true")]
                                    class="w-32 px-4 py-2.5 rounded-app-sm border border-app-border bg-app-bg text-app-text tabular-nums placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                            }
                        }
                    }
                    button data-key="submit" type="submit" disabled[add.batch.is_none() && url.is_empty()] class=(WIDE) {
                        @if let Some(batch) = &add.batch {
                            (t.count("add-batch-to-queue", "Add {{count}} to Queue", "Add {{count}} to Queue", batch.len() as i64))
                        } @else {
                            (t.s("add-to-queue", "Add to Queue"))
                        }
                    }
                }
            }
        },
    )
}

pub fn save_dialog(save: &Save, queue: &[Item]) -> Html {
    let t = use_t("rmhtube-playlists");
    let title = t.s("save-title", "Save queue as playlist");
    modal(
        "max-w-md",
        title,
        html! {
            (heading(title))
            @if let Some((name, added)) = &save.saved {
                div class="space-y-4" {
                    p class="text-sm text-app-text" { (t.count("save-done", "\"{{name}}\" has {{count}} video.", "\"{{name}}\" has {{count}} videos.", *added).replace("{{name}}", name)) }
                    div class="flex items-center justify-between gap-3" {
                        a href="/library?view=playlists" target="_blank" rel="noopener noreferrer" class="text-sm underline text-app-accent hover:text-app-accent-hover" { (t.s("save-open", "Open your playlists")) }
                        button type="button" data-do=(act(Msg::Close)) class="rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover" { (t.s("save-done-button", "Done")) }
                    }
                }
            } @else {
                form data-submit=(on(Act::Save)) class="space-y-4" {
                    p class="text-sm text-app-text-muted" { (t.count("save-count", "{{count}} video in the queue will be saved, in order.", "{{count}} videos in the queue will be saved, in order.", rows(queue).len() as i64)) }
                    div {
                        label for="save-queue-name" class="mb-1 block text-sm font-medium text-app-text-muted" { (t.s("save-name-label", "Playlist name")) }
                        input id="save-queue-name" type="text" value=(save.name) data-input=(act(Msg::Field(Field::SaveName, "$value".into()))) maxlength="100"
                            aria-invalid=[(!save.error.is_empty()).then_some("true")] class=(INPUT);
                        @if !save.error.is_empty() { p role="alert" class="mt-1 text-xs text-app-danger" { (save.error) } }
                    }
                    button type="submit" disabled[save.busy || queue.is_empty()] class=(WIDE) {
                        (if save.busy { t.s("save-saving", "Saving…") } else { t.s("save-submit", "Save playlist") })
                    }
                }
            }
        },
    )
}

pub fn subtitles_dialog(upload: &Upload, room: &Room) -> Html {
    let t = use_t("rmhtube-subtitles");
    let Some(item) = room.queue.iter().find(|i| i.id == upload.item) else { return html! {} };
    let tracks = item.subtitles.as_deref().unwrap_or_default();
    let title = t.s("title", "Subtitles");
    let problem = upload.parsed.as_ref().and_then(|p| p.problem.as_deref()).map(|problem| match problem {
        "too-big" => t.s("problem-too-big", "That file is over 256 KB."),
        "empty" => t.s("problem-empty", "That file is empty."),
        "too-many" => t.s("problem-too-many", "That file has more than 5,000 cues."),
        "unreadable" => t.s("problem-unreadable", "Couldn't read that file."),
        "cues-too-big" => t.s("problem-cues-too-big", "Those subtitles are too large to add."),
        _ => t.s("problem-no-cues", "No subtitles found. Use a .vtt or .srt file."),
    });
    let ready = upload.parsed.as_ref().filter(|p| p.problem.is_none());
    modal(
        "max-w-md",
        title,
        html! {
            (heading(title))
            p dir="auto" class="mb-4 truncate text-sm text-app-text-muted" { (item.title) }
            @if !tracks.is_empty() {
                ul class="mb-4 divide-y divide-app-border border-y border-app-border" {
                    @for track in tracks {
                        li data-key=(track.id) class="flex items-center justify-between gap-3 py-2" {
                            span class="min-w-0 truncate text-sm" {
                                bdi { (track.label) }
                                span class="text-app-text-dim" { " · " (t.count("cue-count", "{{count}} cue", "{{count}} cues", track.cue_count as i64)) }
                            }
                            button type="button" data-do=(on(Act::RemoveSubtitles(track.id.clone())))
                                class="shrink-0 rounded-app-sm px-2 py-1 text-sm text-app-text-muted transition-colors hover:text-app-danger" { (t.s("remove", "Remove")) }
                        }
                    }
                }
            }
            @if tracks.len() >= MAX_SUBTITLES {
                p class="text-sm text-app-text-muted" { (t.s("full", "This video has 3 subtitle files. Remove one to add another.")) }
            } @else {
                form data-submit=(on(Act::AddSubtitles)) class="space-y-4" {
                    div {
                        label for="subtitle-file" class="mb-1 block text-sm font-medium text-app-text-muted" { (t.s("file-label", "Subtitle file (.vtt or .srt)")) }
                        input id="subtitle-file" type="file" accept=".vtt,.srt,text/vtt" data-subtitles aria-invalid=[problem.map(|_| "true")] class="block w-full text-sm text-app-text";
                        @if let Some(problem) = problem { p role="alert" class="mt-1 text-xs text-app-danger" { (problem) } }
                        @if let Some(parsed) = ready {
                            p class="mt-1 text-xs text-app-text-muted" {
                                (t.count("parsed", "Found {{count}} cue.", "Found {{count}} cues.", parsed.cues.len() as i64))
                                @if parsed.dropped > 0 { " " (t.count("parsed-skipped", "{{count}} entry was skipped.", "{{count}} entries were skipped.", parsed.dropped)) }
                            }
                        }
                    }
                    div {
                        label for="subtitle-label" class="mb-1 block text-sm font-medium text-app-text-muted" { (t.s("label-label", "Label")) }
                        input id="subtitle-label" type="text" dir="auto" value=(upload.label) data-input=(act(Msg::Field(Field::Label, "$value".into()))) maxlength="40"
                            placeholder=(t.s("label-placeholder", "English")) aria-invalid=[(upload.wrong == Some("label")).then_some("true")] class=(INPUT);
                        @if upload.wrong == Some("label") { p role="alert" class="mt-1 text-xs text-app-danger" { (t.s("label-error", "Give the subtitles a label of up to 40 characters.")) } }
                    }
                    div {
                        label for="subtitle-lang" class="mb-1 block text-sm font-medium text-app-text-muted" { (t.s("lang-label", "Language tag (optional)")) }
                        input id="subtitle-lang" type="text" dir="auto" value=(upload.lang) data-input=(act(Msg::Field(Field::Lang, "$value".into()))) maxlength="16"
                            placeholder=(t.s("lang-placeholder", "en, es, pt-BR")) aria-invalid=[(upload.wrong == Some("lang")).then_some("true")] class=(INPUT);
                        @if upload.wrong == Some("lang") { p role="alert" class="mt-1 text-xs text-app-danger" { (t.s("lang-error", "That is not a valid language tag.")) } }
                    }
                    button type="submit" disabled[ready.is_none()] class=(WIDE) { (t.s("add", "Add subtitles")) }
                }
            }
        },
    )
}

pub fn add_to_dialog(to: &AddTo) -> Html {
    let t = use_t("feed");
    let title = t.s("add-to-playlist", "Add to playlist");
    dialog(
        "sm:max-w-lg",
        "add-to-title",
        html! {
            h2 id="add-to-title" class="text-lg font-semibold" { (title) }
            p class="truncate text-sm text-site-text-muted" { (to.title) @if !to.subtitle.is_empty() { " · " (to.subtitle) } }
            form class="flex items-center gap-2" data-submit=(on(Act::CreateList)) {
                input type="text" value=(to.name) data-input=(act(Msg::Field(Field::PlaylistName, "$value".into()))) maxlength="100"
                    placeholder=(t.s("playlist-new-placeholder", "New playlist name…")) aria-label=(t.s("playlist-new-label", "New playlist name"))
                    class="surface-field h-9 min-w-0 flex-1 rounded-site-sm px-3 text-sm text-site-text pointer-coarse:h-11";
                button type="submit" disabled[to.name.trim().is_empty() || to.creating] class=(super::super::parts::button_class("default", "sm")) {
                    (icon("plus", "h-4 w-4")) (t.s("playlist-create", "Create"))
                }
            }
            div class="max-h-[45dvh] overflow-y-auto" {
                @match &to.lists {
                    Lists::Waiting => div class="flex justify-center py-8" { (icon("loader-circle", "h-5 w-5 app-spin")) },
                    Lists::Failed => p class="py-6 text-center text-sm text-site-text-muted" { (t.s("playlist-none-yet", "No playlists yet — create one above.")) },
                    Lists::Ready(lists) => {
                        @if lists.is_empty() {
                            p class="py-6 text-center text-sm text-site-text-muted" { (t.s("playlist-none-yet", "No playlists yet — create one above.")) }
                        } @else {
                            ul class="space-y-1" {
                                @for p in lists {
                                    li data-key=(p.id) {
                                        button type="button" data-do=(on(Act::AddTo(p.id.clone()))) disabled[to.busy.as_deref() == Some(&p.id)]
                                            class="flex w-full items-center gap-3 rounded-site-sm px-3 py-2 text-left transition-colors hover:bg-site-bg-subtle" {
                                            (icon("list-music", "h-4 w-4 shrink-0 text-site-text-muted"))
                                            span class="min-w-0 flex-1" {
                                                span class="block truncate text-sm text-site-text" { (p.name) }
                                                span class="block text-xs text-site-text-muted" { (t.count("playlist-item-count", "{{n}} item", "{{n}} items", p.item_count as i64).replace("{{n}}", &number(p.item_count))) }
                                            }
                                            @if to.added.as_deref() == Some(&p.id) { (icon("check", "h-4 w-4 shrink-0 text-site-success")) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}
