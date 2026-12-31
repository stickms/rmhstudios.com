//! `/rmhmusic/songs`: `SongLibrary.tsx`, `SongGrid.tsx` and `FolderPicker.tsx`.

use kit::{Answer, Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use super::{FIELD, SMALL_BUTTON, encode, instrument_name};
use crate::engine::songs::library::{
    Bests, FolderRow, Folders, Instrument, SongBest, SongPage, SongSummary, Visibility, folder_lines, search_text,
};
use crate::engine::songs::scoring::Mode;
use crate::ui::shell::{Icon, PRIMARY, Page, SECONDARY, icon, page, t, tabs};
use crate::ui::social::parts::dialog;
use crate::ui::{Msg as App, Screen, Shared};

const SONGS: &str = "/api/rmhmusic/songbook";
const FOLDERS: &str = "/api/rmhmusic/folders";
const BESTS: &str = "/api/rmhmusic/songs";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Mine,
    Public,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Tab(Tab),
    Folder(Option<String>),
    Typed(String),
    /// The search box has waited.
    Search(u32),
    Instrument(String),
    More,
    NewFolder,
    Rename(String),
    DeleteFolder(String),
    Visibility(usize),
    Delete(usize),
    Add(usize, String),
    Remove(usize),
    Name(String),
    /// The dialog's own button.
    Confirm,
    Cancel,
    #[serde(skip)]
    Bests(Answer),
    #[serde(skip)]
    Folders(Answer),
    /// A page of the list asked for as the number says.
    #[serde(skip)]
    Page(u32, Answer),
    #[serde(skip)]
    Changed(Answer, Failed),
}

/// What could not be done, for the line that says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failed {
    FolderCreate,
    FolderRename,
    FolderDelete,
    Private,
    Public,
    Delete,
    Folder,
}

impl Failed {
    fn words(self) -> &'static str {
        let t = t();
        match self {
            Failed::FolderCreate => t.s("folder-create-failed", "Couldn't make the folder."),
            Failed::FolderRename => t.s("folder-rename-failed", "Couldn't rename the folder."),
            Failed::FolderDelete => t.s("folder-delete-failed", "Couldn't delete the folder."),
            Failed::Private => t.s("song-private-failed", "Couldn't make the song private."),
            Failed::Public => t.s("song-public-failed", "Couldn't make the song public."),
            Failed::Delete => t.s("song-delete-failed", "Couldn't delete the song."),
            Failed::Folder => t.s("song-folder-failed", "Couldn't change the folder."),
        }
    }
}

enum Ask {
    NewFolder,
    Rename(String, String),
    DeleteFolder(String, String),
    Public(String),
    DeleteSong(String, String),
}

/// The pages of one list, and the one being asked for.
#[derive(Default)]
struct List {
    songs: Vec<SongSummary>,
    next: Option<String>,
    /// Which ask an answer must be.
    turn: u32,
    pending: bool,
    fetching: bool,
    failed: bool,
    pages: usize,
    /// Pages still to fetch again after a change.
    again: Vec<SongSummary>,
    want: usize,
}

#[derive(Default)]
pub struct Library {
    tab: Tab,
    folder: Option<String>,
    typed: String,
    q: Option<String>,
    searches: u32,
    instrument: Option<Instrument>,
    working: bool,
    bests: Option<Vec<SongBest>>,
    bests_failed: bool,
    folders: Vec<FolderRow>,
    list: List,
    ask: Option<Ask>,
    /// The name being written in the dialog.
    name: String,
    name_missing: bool,
    notice: Option<Failed>,
    /// Goes up with each choice of the "Add to folder" box, which is then made anew.
    chosen: u32,
}

impl Library {
    fn url(&self, cursor: Option<&str>) -> String {
        let mut query = Vec::new();
        let base = if self.tab == Tab::Mine {
            if let Some(folder) = &self.folder {
                query.push(format!("folderId={}", encode(folder)));
            }
            SONGS.to_owned()
        } else {
            if let Some(q) = &self.q {
                query.push(format!("q={}", encode(q)));
            }
            if let Some(i) = self.instrument {
                query.push(format!("instrument={}", i.name()));
            }
            [SONGS, "/search"].concat()
        };
        if let Some(cursor) = cursor {
            query.push(format!("cursor={}", encode(cursor)));
        }
        if query.is_empty() { base } else { format!("{base}?{}", query.join("&")) }
    }

    fn get(&mut self, cursor: Option<&str>, cx: &mut Cx<App>) {
        let turn = self.list.turn;
        self.list.fetching = true;
        cx.get(&self.url(cursor), move |answer| App::Songs(Msg::Page(turn, answer)));
    }

    /// Another list: nothing of the last one stays.
    fn show(&mut self, cx: &mut Cx<App>) {
        self.list = List { turn: self.list.turn + 1, pending: true, want: 1, ..List::default() };
        self.get(None, cx);
    }

    /// After a change: the same pages again, the old ones standing until then.
    fn refresh(&mut self, cx: &mut Cx<App>) {
        self.list.turn += 1;
        self.list.want = self.list.pages.max(1);
        self.list.pages = 0;
        self.list.again.clear();
        self.get(None, cx);
        cx.get(FOLDERS, |a| App::Songs(Msg::Folders(a)));
    }

    fn change(
        &mut self,
        method: &'static str,
        path: &str,
        body: Option<&impl Serialize>,
        failed: Failed,
        cx: &mut Cx<App>,
    ) {
        self.working = true;
        self.notice = None;
        cx.send(method, path, body, move |answer| App::Songs(Msg::Changed(answer, failed)));
    }

    fn open(&mut self, ask: Ask, cx: &mut Cx<App>) {
        self.name = match &ask {
            Ask::Rename(_, name) => name.clone(),
            _ => String::new(),
        };
        self.name_missing = false;
        if matches!(ask, Ask::NewFolder | Ask::Rename(..)) {
            cx.focus("#rmm-folder-name");
        }
        self.ask = Some(ask);
    }

    fn confirm(&mut self, cx: &mut Cx<App>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct NewFolder<'a> {
            name: &'a str,
            parent_id: Option<&'a str>,
        }
        #[derive(Serialize)]
        struct Name<'a> {
            name: &'a str,
        }
        #[derive(Serialize)]
        struct Public {
            visibility: Visibility,
            attested: bool,
        }
        let name = self.name.trim().to_owned();
        if name.is_empty() && matches!(self.ask, Some(Ask::NewFolder | Ask::Rename(..))) {
            self.name_missing = true;
            return;
        }
        let Some(ask) = self.ask.take() else { return };
        match ask {
            Ask::NewFolder => {
                let parent = self.folder.clone();
                let body = NewFolder { name: &name, parent_id: parent.as_deref() };
                self.change("POST", FOLDERS, Some(&body), Failed::FolderCreate, cx);
            }
            Ask::Rename(id, was) => {
                if name != was {
                    let path = [FOLDERS, "/", &id].concat();
                    self.change("PATCH", &path, Some(&Name { name: &name }), Failed::FolderRename, cx);
                }
            }
            Ask::DeleteFolder(id, _) => {
                let path = [FOLDERS, "/", &id].concat();
                self.change("DELETE", &path, None::<&()>, Failed::FolderDelete, cx);
                if self.folder.as_deref() == Some(id.as_str()) {
                    self.folder = None;
                    self.list = List { turn: self.list.turn, ..List::default() };
                }
            }
            Ask::Public(id) => {
                let path = [SONGS, "/", &id].concat();
                let body = Public { visibility: Visibility::Public, attested: true };
                self.change("PATCH", &path, Some(&body), Failed::Public, cx);
            }
            Ask::DeleteSong(id, _) => {
                let path = [SONGS, "/", &id].concat();
                self.change("DELETE", &path, None::<&()>, Failed::Delete, cx);
            }
        }
    }

    fn bests_sentence(&self, song: &SongSummary) -> String {
        let t = t();
        let Some(bests) = &self.bests else {
            return if self.bests_failed { t.s("songs-row-new", "Not played yet.").to_owned() } else { String::new() };
        };
        let of = |mode| bests.iter().find(|b| b.song_id == song.id && b.mode == mode).map(|b| b.best_score);
        match (of(Mode::Wait), of(Mode::Play)) {
            (None, None) => t.s("songs-row-new", "Not played yet.").to_owned(),
            (Some(wait), None) => {
                t.with("songs-row-best-wait", "Wait for me: best {{wait}}.", &[("wait", &wait)]).into_owned()
            }
            (None, Some(play)) => {
                t.with("songs-row-best-play", "Play along: best {{play}}.", &[("play", &play)]).into_owned()
            }
            (Some(wait), Some(play)) => t
                .with(
                    "songs-row-best-both",
                    "Wait for me: best {{wait}}. Play along: best {{play}}.",
                    &[("wait", &wait), ("play", &play)],
                )
                .into_owned(),
        }
    }

    fn folders_view(&self) -> Html {
        let t = t();
        let row = "flex min-h-11 min-w-0 flex-1 items-center rounded-app-sm px-3 text-start text-sm transition-colors";
        let pick = |active: bool| {
            if active {
                format!("{row} bg-app-surface-hover font-semibold text-app-text")
            } else {
                format!("{row} text-app-text-muted hover:bg-app-surface-hover")
            }
        };
        let icon_button = "inline-flex min-h-11 min-w-11 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text disabled:opacity-50";
        let pencil = r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"#;
        let trash = r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>"#;
        let glyph = |body: &'static str| {
            html! {
                svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                    stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="h-4 w-4" aria-hidden="true" {
                    (Html::from_already_escaped_const(body))
                }
            }
        };
        html! {
            nav aria-label=(t.s("folders-label", "Folders")) class="space-y-2" data-key="folders" {
                ul class="space-y-0.5" {
                    li {
                        button type="button" data-do=(act(&App::Songs(Msg::Folder(None))))
                            aria-current=[self.folder.is_none().then_some("true")] class=(pick(self.folder.is_none())) {
                            (t.s("folders-all", "All songs"))
                        }
                    }
                    @for (f, depth) in folder_lines(&self.folders) {
                        @let on = self.folder.as_deref() == Some(f.id.as_str());
                        li class="flex items-center" data-key=(f.id)
                            style={ "padding-inline-start:" (kit::js::short(depth as f64 * 0.75)) "rem" } {
                            button type="button" data-do=(act(&App::Songs(Msg::Folder(Some(f.id.clone())))))
                                aria-current=[on.then_some("true")] class=(pick(on)) {
                                span class="min-w-0 flex-1 truncate" { (f.name) }
                                span class="ms-2 text-xs text-app-text-muted" { (f.song_count) }
                            }
                            button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::Rename(f.id.clone()))))
                                class=(icon_button) aria-label=(t.with("folder-rename", "Rename {{name}}", &[("name", &f.name)])) {
                                (glyph(pencil))
                            }
                            button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::DeleteFolder(f.id.clone()))))
                                class=(icon_button) aria-label=(t.with("folder-delete", "Delete {{name}}", &[("name", &f.name)])) {
                                (glyph(trash))
                            }
                        }
                    }
                }
                button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::NewFolder)))
                    class={ (SECONDARY) " w-full" } {
                    (icon(Icon::Plus, "h-4 w-4"))
                    (t.s("folder-new", "New folder"))
                }
            }
        }
    }

    fn filter_view(&self) -> Html {
        let t = t();
        html! {
            div class="space-y-2" data-key="filter" {
                label class="block text-sm font-medium text-app-text" for="rmm-lib-instrument" {
                    (t.s("filter-instrument", "Instrument"))
                }
                select id="rmm-lib-instrument" class=(FIELD)
                    data-change=(act(&App::Songs(Msg::Instrument("$value".into())))) {
                    option value="" selected[self.instrument.is_none()] { (t.s("filter-any", "Any instrument")) }
                    @for i in Instrument::ALL {
                        option value=(i.name()) selected[self.instrument == Some(i)] { (instrument_name(i)) }
                    }
                }
            }
        }
    }

    fn actions(&self, at: usize, song: &SongSummary) -> Html {
        let t = t();
        html! {
            div class="flex flex-wrap items-center gap-1 border-t border-app-border px-2" {
                button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::Visibility(at)))) class=(SMALL_BUTTON) {
                    @if song.visibility == Visibility::Public {
                        (t.s("song-make-private", "Make private"))
                    } @else {
                        (t.s("song-make-public", "Make public"))
                    }
                }
                @if self.folder.is_some() {
                    button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::Remove(at)))) class=(SMALL_BUTTON) {
                        (t.s("song-remove-from-folder", "Remove from folder"))
                    }
                }
                @if !self.folders.is_empty() {
                    select data-key={ "add" (self.chosen) } aria-label=(t.s("song-add-to-folder", "Add to folder"))
                        disabled[self.working] data-change=(act(&App::Songs(Msg::Add(at, "$value".into()))))
                        class="min-h-11 max-w-40 rounded-app-sm bg-transparent px-2 text-sm text-app-accent" {
                        option value="" selected { (t.s("song-add-to-folder", "Add to folder")) }
                        @for f in &self.folders {
                            option value=(f.id) { (f.name) }
                        }
                    }
                }
                button type="button" disabled[self.working] data-do=(act(&App::Songs(Msg::Delete(at))))
                    class={ (SMALL_BUTTON) " ms-auto" } {
                    (t.s("song-delete", "Delete"))
                }
            }
        }
    }

    fn grid(&self) -> Html {
        let t = t();
        let mine = self.tab == Tab::Mine;
        if self.list.pending && !self.list.failed {
            return html! {
                ul aria-hidden="true" class="grid gap-3 lg:grid-cols-2 xl:grid-cols-3" data-key="pending" {
                    @for w in ["w-40", "w-32", "w-48", "w-36", "w-44", "w-28"] {
                        li class="rmm-sheet flex flex-col" {
                            div class="flex min-h-20 flex-1 flex-col items-start justify-center px-4 py-3" {
                                span class="flex h-6 items-center" { span class={ "app-skeleton h-4 " (w) } {} }
                                span class="flex h-5 items-center" { span class="app-skeleton h-3 w-24" {} }
                                span class="mt-1 flex h-5 items-center" { span class="app-skeleton h-2.5 w-28" {} }
                                span class="min-h-5" {}
                            }
                            @if mine {
                                div class="flex min-h-11 flex-wrap items-center gap-1 border-t border-app-border px-2" {
                                    span class="app-skeleton h-3.5 w-16" {}
                                    span class="app-skeleton h-3.5 w-16" {}
                                }
                            }
                        }
                    }
                }
            };
        }
        if self.list.songs.is_empty() {
            return html! {
                div class="rmm-measure text-sm leading-6 text-app-text-muted" data-key="empty" {
                    @if self.list.failed {
                        (t.s("songs-load-failed", "Couldn't load your songs."))
                    } @else if !mine {
                        @if self.q.is_some() || self.instrument.is_some() {
                            (t.s("public-no-results", "No public songs match that search."))
                        } @else {
                            (t.s("public-empty", "No public songs yet."))
                        }
                    } @else if self.folder.is_some() {
                        (t.s("folder-empty", "This folder has no songs yet. Add one from All songs."))
                    } @else {
                        p { (t.s("songs-empty", "You have no songs yet.")) }
                        p { (t.s("songs-empty-hint", "Start a new song, then keep it private or share it.")) }
                    }
                }
            };
        }
        html! {
            ul class="grid gap-3 lg:grid-cols-2 xl:grid-cols-3" data-key="songs" {
                @for (at, song) in self.list.songs.iter().enumerate() {
                    @let details = [instrument_name(song.instrument)]
                        .into_iter()
                        .chain(song.mine.then(|| if song.visibility == Visibility::Public {
                            t.s("visibility-public", "Public")
                        } else {
                            t.s("visibility-private", "Private")
                        }))
                        .chain(song.tags.iter().map(String::as_str))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    li class="rmm-sheet flex flex-col" data-key=(song.id) {
                        a href={ "/rmhmusic/songs/" (song.id) }
                            class="flex min-h-20 flex-1 flex-col items-start justify-center rounded-app-sm px-4 py-3 text-start transition-colors hover:bg-app-surface-hover" {
                            span class="text-base leading-6 break-words text-app-text" { (song.title) }
                            @if !song.composer.is_empty() {
                                span class="text-sm leading-5 break-words text-app-text-muted" { (song.composer) }
                            }
                            span class="mt-1 text-xs leading-5 text-app-text-muted" { (details) }
                            span class="min-h-5 text-sm leading-5 text-app-text-muted" { (self.bests_sentence(song)) }
                        }
                        @if mine { (self.actions(at, song)) }
                    }
                }
            }
        }
    }

    fn dialog_view(&self, ask: &Ask) -> Html {
        let t = t();
        let ui = kit::use_t("c-ui");
        let cancel = App::Songs(Msg::Cancel);
        let named = |title: &str, confirm: &str| {
            html! {
                // `method="dialog"` outside a `<dialog>` sends nothing: Enter in the field presses the first button.
                form method="dialog" class="grid gap-5 sm:gap-6" {
                    div class="flex flex-col gap-2 pr-11 text-left" {
                        h2 id="rmm-ask-title" class="t-heading rmm-display text-xl" { (title) }
                    }
                    div class="grid gap-2" {
                        label for="rmm-folder-name" class="text-sm font-medium text-app-text" {
                            (t.s("folder-name-label", "Folder name"))
                        }
                        input id="rmm-folder-name" value=(self.name) autocomplete="off" maxlength="80"
                            aria-invalid=[self.name_missing.then_some("true")]
                            data-input=(act(&App::Songs(Msg::Name("$value".into())))) class=(FIELD);
                        @if self.name_missing {
                            p role="alert" class="text-sm text-app-danger" {
                                (t.s("folder-name-required", "Give the folder a name."))
                            }
                        }
                    }
                    div class="flex flex-col-reverse gap-3 sm:flex-row-reverse sm:items-center sm:justify-start sm:gap-4" {
                        button type="submit" data-do=(act(&App::Songs(Msg::Confirm))) class=(PRIMARY) { (confirm) }
                        button type="button" data-do=(act(&cancel)) class=(SECONDARY) { (ui.s("cancel", "Cancel")) }
                    }
                }
            }
        };
        let sure = |title: &str, body: &str, confirm: &str, danger: bool| {
            let confirm_class =
                if danger { format!("{SECONDARY} text-app-danger border-app-danger") } else { SECONDARY.to_owned() };
            html! {
                div class="flex flex-col gap-2 pr-11 text-left" {
                    h2 id="rmm-ask-title" class="t-heading rmm-display text-xl" { (title) }
                    p id="rmm-ask-body" class="text-sm text-app-text-muted" { (body) }
                }
                div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                    button type="button" data-do=(act(&cancel)) class=(SECONDARY) { (ui.s("cancel", "Cancel")) }
                    button type="button" data-do=(act(&App::Songs(Msg::Confirm))) class=(confirm_class) { (confirm) }
                }
            }
        };
        let body = match ask {
            Ask::NewFolder => named(t.s("folder-new-title", "New folder"), t.s("folder-create", "Create")),
            Ask::Rename(..) => {
                named(t.s("folder-rename-title", "Rename folder"), t.s("folder-rename-confirm", "Rename"))
            }
            Ask::DeleteFolder(_, name) => sure(
                &t.with("folder-delete-title", "Delete {{name}}?", &[("name", name)]),
                t.s("folder-delete-body", "The songs in it stay in your library."),
                t.s("folder-delete-confirm", "Delete folder"),
                true,
            ),
            Ask::Public(_) => sure(
                t.s("song-public-title", "Make this song public?"),
                t.s("song-public-body", "Anyone signed in to RMH Music can find it and play along. Only make it public if you wrote it, it is in the public domain, or you have permission to share it."),
                t.s("song-public-confirm", "I may share it: make public"),
                false,
            ),
            Ask::DeleteSong(_, title) => sure(
                &t.with("song-delete-title", "Delete {{title}}?", &[("title", title)]),
                t.s("song-delete-body", "This removes the song and your scores for it."),
                t.s("song-delete-confirm", "Delete song"),
                true,
            ),
        };
        dialog("rmm-ask-title", None, "ask-dialog", &cancel, body)
    }
}

impl Screen for Library {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        cx.get(BESTS, |a| App::Songs(Msg::Bests(a)));
        cx.get(FOLDERS, |a| App::Songs(Msg::Folders(a)));
        self.show(cx);
    }

    fn update(&mut self, msg: App, _: &mut Shared, cx: &mut Cx<App>) {
        let App::Songs(msg) = msg else { return };
        match msg {
            Msg::Tab(tab) => {
                if self.tab != tab {
                    self.tab = tab;
                    self.show(cx);
                }
            }
            Msg::Folder(folder) => {
                if self.folder != folder {
                    self.folder = folder;
                    self.show(cx);
                }
            }
            Msg::Typed(text) => {
                self.typed = text;
                self.searches += 1;
                cx.later(250.0, App::Songs(Msg::Search(self.searches)));
            }
            Msg::Search(n) => {
                let q = search_text(&self.typed);
                if n == self.searches && q != self.q {
                    self.q = q;
                    self.show(cx);
                }
            }
            Msg::Instrument(value) => {
                self.instrument = Instrument::parse(&value);
                self.show(cx);
            }
            Msg::More => {
                if let Some(cursor) = self.list.next.clone()
                    && !self.list.fetching
                {
                    self.list.want = self.list.pages + 1;
                    self.get(Some(&cursor), cx);
                }
            }
            Msg::NewFolder => self.open(Ask::NewFolder, cx),
            Msg::Rename(id) => {
                if let Some(f) = self.folders.iter().find(|f| f.id == id) {
                    let ask = Ask::Rename(id, f.name.clone());
                    self.open(ask, cx);
                }
            }
            Msg::DeleteFolder(id) => {
                if let Some(f) = self.folders.iter().find(|f| f.id == id) {
                    let ask = Ask::DeleteFolder(id, f.name.clone());
                    self.open(ask, cx);
                }
            }
            Msg::Visibility(at) => {
                let Some(song) = self.list.songs.get(at).cloned() else { return };
                if song.visibility == Visibility::Public {
                    #[derive(Serialize)]
                    struct Private {
                        visibility: Visibility,
                    }
                    let path = [SONGS, "/", &song.id].concat();
                    let body = Private { visibility: Visibility::Private };
                    self.change("PATCH", &path, Some(&body), Failed::Private, cx);
                } else {
                    self.open(Ask::Public(song.id), cx);
                }
            }
            Msg::Delete(at) => {
                if let Some(song) = self.list.songs.get(at) {
                    let ask = Ask::DeleteSong(song.id.clone(), song.title.clone());
                    self.open(ask, cx);
                }
            }
            Msg::Add(at, folder) => {
                let Some(song) = self.list.songs.get(at) else { return };
                if folder.is_empty() {
                    return;
                }
                let path = format!("{FOLDERS}/{folder}/songs/{}", song.id);
                self.chosen += 1;
                self.change("PUT", &path, None::<&()>, Failed::Folder, cx);
            }
            Msg::Remove(at) => {
                let (Some(song), Some(folder)) = (self.list.songs.get(at), &self.folder) else { return };
                let path = format!("{FOLDERS}/{folder}/songs/{}", song.id);
                self.change("DELETE", &path, None::<&()>, Failed::Folder, cx);
            }
            Msg::Name(name) => {
                self.name = name;
                self.name_missing = false;
            }
            Msg::Confirm => self.confirm(cx),
            Msg::Cancel => self.ask = None,
            Msg::Bests(answer) => match answer.found::<Bests>() {
                Some(b) => self.bests = Some(b.bests),
                None => self.bests_failed = true,
            },
            Msg::Folders(answer) => {
                if let Some(f) = answer.found::<Folders>() {
                    self.folders = f.folders;
                }
            }
            Msg::Page(turn, answer) => {
                if turn != self.list.turn {
                    return;
                }
                self.list.fetching = false;
                self.list.pending = false;
                let Some(found) = answer.found::<SongPage>() else {
                    self.list.failed = self.list.songs.is_empty();
                    return;
                };
                self.list.failed = false;
                self.list.pages += 1;
                // Pages fetched again gather aside until they are all there.
                if self.list.pages == 1 {
                    self.list.again = found.songs;
                } else {
                    self.list.again.extend(found.songs);
                }
                self.list.next = found.next_cursor;
                match self.list.next.clone() {
                    Some(cursor) if self.list.pages < self.list.want => self.get(Some(&cursor), cx),
                    _ => self.list.songs = self.list.again.clone(),
                }
            }
            Msg::Changed(answer, failed) => {
                self.working = false;
                if answer.ok() {
                    self.refresh(cx);
                } else {
                    self.notice = Some(failed);
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        (key.key == "Escape" && self.ask.is_some()).then_some(App::Songs(Msg::Cancel))
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let mine = self.tab == Tab::Mine;
        let action = html! {
            div class="flex flex-wrap gap-2" {
                a href="/rmhmusic/songs/import" class=(SECONDARY) { (t.s("song-import", "Import sheet music")) }
                a href="/rmhmusic/songs/transcribe" class=(SECONDARY) { (t.s("song-transcribe", "Transcribe a recording")) }
                a href="/rmhmusic/songs/new" class=(PRIMARY) {
                    (icon(Icon::Plus, "h-4 w-4"))
                    (t.s("song-new", "New song"))
                }
            }
        };
        let chosen = if mine { "mine" } else { "public" };
        let body = html! {
            p class="rmm-measure text-sm leading-6 text-app-text-muted" {
                (t.s("songs-intro", "Read a melody from its score and play it: the cursor can wait for you, or keep time."))
            }
            (tabs(t.s("songs-tabs", "Song library"), "rmm-songs", chosen, &[
                ("mine", t.s("tab-mine", "Mine"), App::Songs(Msg::Tab(Tab::Mine))),
                ("public", t.s("tab-public", "Public"), App::Songs(Msg::Tab(Tab::Public))),
            ]))
            @if !mine {
                input type="search" data-key="search" value=(self.typed)
                    data-input=(act(&App::Songs(Msg::Typed("$value".into()))))
                    placeholder=(t.s("search-placeholder", "Search by title, composer or tag"))
                    aria-label=(t.s("search-label", "Search public songs")) maxlength="80"
                    class={ (FIELD) " lg:max-w-md" };
            }
            (self.grid())
            @if self.list.next.is_some() {
                button type="button" data-key="more" disabled[self.list.fetching] data-do=(act(&App::Songs(Msg::More)))
                    class=(SECONDARY) {
                    (t.s("songs-more", "Show more"))
                }
            }
            p role="status" data-key="status" class="min-h-6 text-sm leading-6 text-app-text-muted" {
                @if let Some(notice) = self.notice {
                    span class="text-app-danger" { (notice.words()) }
                } @else if self.bests_failed {
                    (t.s("songs-bests-failed", "Couldn't load your best scores."))
                }
            }
            @if let Some(ask) = &self.ask { (self.dialog_view(ask)) }
        };
        let title = t.s("songs-title", "Songs");
        let shell = Page {
            action: Some(action),
            busy: self.list.pending && !self.list.failed,
            aside: Some(if mine { self.folders_view() } else { self.filter_view() }),
            ..Page::titled(title)
        };
        page(s, shell, body)
    }
}
