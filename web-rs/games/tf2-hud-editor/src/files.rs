//! The HUD's folders and files, with what was done to each (`FileTree.tsx`, and `PromptDialog` of `dialogs.tsx`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::js::compare;
use tf2_hud::pages;
use tf2_hud::project::paths::{self, FOLDERS, Kind as Is, clean, file_name, kind};
use tf2_hud::project::{Index, Overlay, Status};
use tf2_hud::validate::{Issue, Severity};
use tf2_hud::view::Filter;
use tf2_ui::{Btn, FIELD, Icon, IconBtn, Item, Kind, Menu, Modal, Tab, Tabs, Tone, icon, icons, panel_head, t};

use crate::Msg as All;
use crate::assets::{Up, Upload};
use crate::core::Core;

/// Rows that are drawn at first, and as many more each time their end comes near.
const PART: usize = 80;
const MENU: &str = "file-menu";
const TABS: &str = "file-filter";

/// What was made from `K`, until that is another.
pub(crate) struct Kept<K, V>(RefCell<Option<(K, Rc<V>)>>);

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self(RefCell::new(None))
    }
}

impl<K: PartialEq, V> Kept<K, V> {
    pub fn get(&self, key: K, make: impl FnOnce(&K) -> V) -> Rc<V> {
        if let Some((had, made)) = &*self.0.borrow()
            && *had == key
        {
            return Rc::clone(made);
        }
        let made = Rc::new(make(&key));
        self.0.replace(Some((key, Rc::clone(&made))));
        made
    }
}

/// The very same state of the files, which is quicker to tell than an equal one.
pub(crate) struct Same(pub Overlay);

impl PartialEq for Same {
    fn eq(&self, other: &Self) -> bool {
        self.0.is(&other.0)
    }
}

/// Files of the same names, however they were edited.
struct Names(Overlay);

impl PartialEq for Names {
    fn eq(&self, other: &Self) -> bool {
        self.0.has_names_of(&other.0)
    }
}

/// The very same thing.
pub(crate) struct One<T: ?Sized>(pub Option<Rc<T>>);

impl<T: ?Sized> PartialEq for One<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

/// Two presses on one thing, soon after each other: a double click, and as well Enter twice or two taps.
#[derive(Default)]
pub(crate) struct Twice(Option<(String, f64)>);

impl Twice {
    pub fn press(&mut self, what: &str, now: f64) -> bool {
        let again = self.0.take().is_some_and(|(had, at)| had == what && now - at < 500.0);
        if !again {
            self.0 = Some((what.to_owned(), now));
        }
        again
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    New,
    Rename,
    Duplicate,
}

/// A file or a folder, and what is asked about it.
enum Dialog {
    Name(Ask, String, String),
    Delete(String),
}

/// What the list is made from: the files, those of the game, what is wrong in them, and what is looked for.
type From = (Names, One<Index>, One<Vec<Issue>>, Filter, String, Vec<String>);

pub struct Files {
    typed: String,
    /// The folders that are open, by their paths with the `/` at the end.
    open: Vec<String>,
    /// How many rows are drawn.
    shown: usize,
    menu: (String, String),
    dialog: Option<Dialog>,
    upload: Upload,
    twice: Twice,
    /// Where the keyboard goes when a dialog closes.
    back: String,
    list: Kept<From, List>,
    rows: Kept<(One<List>, usize, Option<String>, String), Html>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            typed: String::new(),
            open: vec!["resource/".into(), "resource/ui/".into()],
            shown: PART,
            menu: Default::default(),
            dialog: None,
            upload: Upload::default(),
            twice: Twice::default(),
            back: String::new(),
            list: Kept::default(),
            rows: Kept::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    Filter(Filter),
    Fold(String),
    /// The end of what is drawn comes near.
    More,
    Open(String),
    /// Of a file or folder, and the pointer's place or nothing.
    Menu(String, String),
    Preview(String),
    Page(String),
    Ask(Ask, String),
    Name(String),
    /// The name as it stands in the field.
    Done(String),
    Submit,
    Moved(String, String),
    Copied(String, String),
    Delete(String),
    DeleteYes,
    Away,
    Download(String),
    Give(String),
    Revert(String),
    Picked,
    Upload(Up),
}

fn on(msg: Msg) -> String {
    act(&All::Files(msg))
}

struct Row {
    path: Rc<str>,
    depth: usize,
    /// Of a folder, whether it is open.
    open: Option<bool>,
    status: Status,
    worst: Option<Severity>,
}

struct List {
    rows: Vec<Row>,
    changed: usize,
    problems: usize,
}

/// The worst that is wrong in each file, but for what is only good to know.
fn worst(issues: &[Issue]) -> BTreeMap<&str, Severity> {
    let mut out = BTreeMap::new();
    for issue in issues.iter().filter(|issue| issue.severity != Severity::Info) {
        let had = out.entry(issue.path.as_str()).or_insert(issue.severity);
        *had = (*had).min(issue.severity);
    }
    out
}

/// Adds what is in the folder `inside`, whose files `paths` are.
fn rows(paths: &[Rc<str>], inside: &str, depth: usize, open: &dyn Fn(&str) -> bool, out: &mut Vec<Row>) {
    let mut folders: BTreeMap<&str, Vec<Rc<str>>> = BTreeMap::new();
    let mut files: Vec<&Rc<str>> = Vec::new();
    for path in paths {
        match path.get(inside.len()..).and_then(|rest| rest.split_once('/')) {
            Some((name, _)) => folders.entry(name).or_default().push(Rc::clone(path)),
            None => files.push(path),
        }
    }
    let mut folders: Vec<_> = folders.into_iter().collect();
    let place = |name: &str| FOLDERS.iter().position(|had| depth == 0 && *had == name).unwrap_or(FOLDERS.len());
    kit::js::sort_by(&mut folders, |(a, _), (b, _)| place(a).cmp(&place(b)).then_with(|| compare(a, b, true)));
    for (name, paths) in folders {
        let path = [inside, name, "/"].concat();
        let is_open = open(&path);
        out.push(Row {
            path: path.as_str().into(),
            depth,
            open: Some(is_open),
            status: Status::Unchanged,
            worst: None,
        });
        if is_open {
            self::rows(&paths, &path, depth + 1, open, out);
        }
    }
    kit::js::sort_by(&mut files, |a, b| compare(a, b, true));
    out.extend(files.into_iter().map(|path| Row {
        path: Rc::clone(path),
        depth,
        open: None,
        status: Status::Unchanged,
        worst: None,
    }));
}

fn list(core: &Core, filter: Filter, typed: &str, open: &[String]) -> List {
    let changed = core.project.overlay.changed(core.index());
    let issues = core.issues();
    let worst = worst(issues);
    let mut paths: Vec<Rc<str>> = match filter {
        Filter::Modified => changed.iter().map(|(path, _)| Rc::clone(path)).collect(),
        // The base also has files that the browser game's menus read (`cfg/`, `hl2/`), which are no HUD's.
        _ => {
            let of_hud = |path: &str| FOLDERS.contains(&path.split('/').next().unwrap_or_default());
            let mut all = core.paths();
            all.retain(|path| of_hud(path) || core.project.overlay.get(path).is_some());
            all
        }
    };
    if filter == Filter::Problems {
        paths.retain(|path| worst.contains_key(&**path));
    }
    let typed = typed.trim().to_lowercase();
    paths.retain(|path| path.to_lowercase().contains(&typed));
    let all_open = !typed.is_empty() || filter != Filter::All;
    let mut out = Vec::new();
    rows(&paths, "", 0, &|path| all_open || open.iter().any(|had| had == path), &mut out);
    for row in out.iter_mut().filter(|row| row.open.is_none()) {
        row.status = core.project.overlay.status(core.index(), &row.path);
        row.worst = worst.get(&*row.path).copied();
    }
    List { rows: out, changed: changed.len(), problems: worst.len() }
}

fn picture(path: &str) -> Icon {
    match kind(path) {
        Is::Scheme | Is::Font => icons::TYPE,
        Is::Panel | Is::Script | Is::Text => icons::FILE_TEXT,
        Is::Image => icons::IMAGE,
        Is::Sound => icons::MUSIC,
        Is::Other => icons::FILE,
    }
}

/// The rows from `at` on that are as deep as `depth`, with what is in them.
fn level(rows: &[Row], at: &mut usize, depth: usize, active: Option<&str>, back: &str) -> Html {
    let t = t();
    html! {
        @while let Some(row) = rows.get(*at).filter(|row| row.depth == depth) {
            @let path = &*row.path;
            @let name = file_name(path.trim_end_matches('/'));
            @let is_active = active == Some(path);
            @let id = ["more:", path].concat();
            // The next row is in this one, or beside it.
            @let is_around = { *at += 1; rows.get(*at).is_some_and(|next| next.depth > depth) };
            li data-key=(path) {
                div class="group relative flex items-center" data-context=(on(Msg::Menu(path.to_owned(), "$at".into()))) {
                    @if let Some(open) = row.open {
                        button type="button" aria-expanded=(if open { "true" } else { "false" }) data-do=(on(Msg::Fold(path.to_owned())))
                            data-back[path == back] style={ "padding-inline-start:" (8 + depth * 12) "px" }
                            class="flex h-7 min-w-0 flex-1 items-center gap-1.5 pe-8 text-start text-xs text-app-text-muted hover:bg-app-surface-hover pointer-coarse:h-11 pointer-coarse:pe-12" {
                            (icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, if open { "size-3.5 shrink-0" } else { "size-3.5 shrink-0 rtl-flip" }))
                            (icon(if open { icons::FOLDER_OPEN } else { icons::FOLDER }, "size-3.5 shrink-0"))
                            span class="truncate" { (name) }
                        }
                    } @else {
                        button type="button" aria-current=[is_active.then_some("true")] data-active=(if is_active { "true" } else { "false" })
                            data-do=(on(Msg::Open(path.to_owned()))) data-back[path == back] style={ "padding-inline-start:" (24 + depth * 12) "px" }
                            class="tf2hud-tree-row flex h-7 min-w-0 flex-1 items-center gap-1.5 pe-8 text-start text-xs text-app-text hover:bg-app-surface-hover pointer-coarse:h-11 pointer-coarse:pe-12" {
                            (icon(picture(path), "size-3.5 shrink-0 text-app-text-dim"))
                            span class=(if row.status == Status::Deleted { "truncate line-through opacity-60" } else { "truncate" }) { (name) }
                            @if let Some(worst) = row.worst {
                                @let (word, tone) = if worst == Severity::Error { ("error", "bg-app-danger") } else { ("warning", "bg-app-warning") };
                                span role="img" aria-label=(t.with("has-issues", "Has {{severity}}", &[("severity", &word)]))
                                    class={ "ms-auto size-1.5 shrink-0 rounded-full " (tone) } {}
                            }
                            @let (letter, word, look) = match row.status {
                                Status::Unchanged => ("", "", ""),
                                Status::Modified => ("M", "modified", "tf2hud-badge-modified"),
                                Status::Added => ("A", "added", "tf2hud-badge-added"),
                                Status::Deleted => ("D", "deleted", "tf2hud-badge-deleted"),
                            };
                            @if !letter.is_empty() {
                                span title=(word) class={ (if row.worst.is_some() { "" } else { "ms-auto " }) "font-mono text-[10px] font-bold " (look) } { (letter) }
                            }
                        }
                    }
                    button type="button" id=(id) aria-haspopup="menu" aria-label=(t.with("file-actions", "Actions for {{name}}", &[("name", &name)]))
                        data-do=(on(Msg::Menu(path.to_owned(), String::new())))
                        class="absolute end-0.5 flex size-6 items-center justify-center rounded-app-sm text-app-text-muted opacity-0 group-hover:opacity-100 hover:bg-app-surface-hover hover:text-app-text focus-visible:opacity-100 pointer-coarse:size-11 pointer-coarse:opacity-100" {
                        (icon(icons::CHEVRON_DOWN, "size-3.5"))
                    }
                }
                @if is_around { ul { (level(rows, at, depth + 1, active, back)) } }
            }
        }
    }
}

impl Files {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Typed(text) => (self.typed, self.shown) = (text, PART),
            Msg::Filter(filter) => {
                (self.shown, core.menu) = (PART, None);
                core.prefer(cx, |prefs| prefs.tree_filter = filter);
            }
            Msg::Fold(path) => {
                let had = self.open.len();
                self.open.retain(|open| *open != path);
                if self.open.len() == had {
                    self.open.push(path);
                }
            }
            Msg::More => self.shown += PART,
            Msg::Open(path) => {
                core.menu = None;
                if self.twice.press(&path, cx.now) && kind(&path) == Is::Panel {
                    self.update(Msg::Preview(path), core, cx);
                } else {
                    core.open(cx, &path);
                }
            }
            Msg::Menu(path, at) => {
                let same = core.menu.as_deref() == Some(MENU) && at.is_empty() && self.menu.0 == path;
                core.menu = (!same).then(|| MENU.to_owned());
                self.menu = (path, at);
            }
            Msg::Preview(path) => {
                core.menu = None;
                core.once(cx, [path.as_str()], All::Files(Msg::Page(path.clone())));
            }
            Msg::Page(path) => core.show_page(&pages::file_page(&path)),
            Msg::Ask(ask, path) => {
                core.menu = None;
                self.back.clone_from(&path);
                let name = match ask {
                    Ask::New => path.clone(),
                    Ask::Rename => path.trim_end_matches('/').to_owned(),
                    Ask::Duplicate => {
                        // Its ending stays at the end.
                        let at = path.rfind('.').filter(|at| *at > path.rfind('/').map_or(0, |at| at + 1));
                        let (name, ending) = path.split_at(at.unwrap_or(path.len()));
                        [name, "_copy", ending].concat()
                    }
                };
                self.dialog = Some(Dialog::Name(ask, path, name));
                cx.focus("#file-name");
            }
            Msg::Name(text) => {
                if let Some(Dialog::Name(_, _, name)) = &mut self.dialog {
                    *name = text;
                }
            }
            Msg::Done(text) => {
                self.update(Msg::Name(text), core, cx);
                self.update(Msg::Submit, core, cx);
            }
            Msg::Submit => self.submit(core, cx),
            Msg::Moved(from, to) => _ = core.rename(cx, &from, &to),
            Msg::Copied(from, to) => match core.text(&from) {
                Some(text) if core.create(cx, &to, &text).is_some() => {}
                Some(_) => {
                    let there = clean(&to).unwrap_or_default();
                    core.open(cx, &there);
                    let why = t().with("file-exists", "There is already a file at {{path}}.", &[("path", &there)]);
                    core.say(cx, Tone::Error, why);
                }
                None => {
                    let why = t().s("cannot-duplicate", "Only text files can be duplicated here.");
                    core.say(cx, Tone::Error, why);
                }
            },
            Msg::Delete(path) => {
                core.menu = None;
                self.back.clone_from(&path);
                self.dialog = Some(Dialog::Delete(path));
            }
            Msg::DeleteYes => {
                if let Some(Dialog::Delete(path)) = self.dialog.take() {
                    core.delete(cx, &path);
                }
            }
            Msg::Away => {
                self.dialog = None;
                cx.focus("[data-back]");
            }
            Msg::Download(path) => {
                core.menu = None;
                core.once(cx, [path.as_str()], All::Files(Msg::Give(path.clone())));
            }
            Msg::Give(path) => {
                if let Some(bytes) = core.bytes(&path) {
                    crate::io::put("give", bytes.to_vec());
                    cx.command("assets:give", &file_name(&path));
                }
            }
            Msg::Revert(path) => {
                core.menu = None;
                core.revert(cx, &path);
            }
            Msg::Picked => cx.command("assets:picked", &"files"),
            Msg::Upload(up) => self.upload.update(up, core, cx),
        }
    }

    fn submit(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        let Some(Dialog::Name(ask, path, name)) = &self.dialog else { return };
        let (ask, path, name) = (*ask, path.clone(), name.trim().to_owned());
        if name.is_empty() {
            return;
        }
        self.dialog = None;
        cx.focus("[data-back]");
        let Some(to) = clean(&name) else {
            let why = t().with("bad-path", "Invalid path: {{path}}", &[("path", &name)]);
            return core.say(cx, Tone::Error, why);
        };
        match ask {
            // One that is there is opened, and not emptied.
            Ask::New if core.has(&to) => core.open(cx, &to),
            Ask::New => _ = core.create(cx, &to, ""),
            Ask::Rename => {
                let folder = path.ends_with('/');
                let moves = core.paths().into_iter().filter(|had| **had == *path || folder && had.starts_with(&path));
                let moves: Vec<Rc<str>> = moves.collect();
                let then = All::Files(Msg::Moved(path, name));
                core.once(cx, moves.iter().map(|path| &**path), then);
            }
            Ask::Duplicate => core.once(cx, [path.as_str()], All::Files(Msg::Copied(path.clone(), to))),
        }
    }

    /// Files that were picked or dropped have been read.
    pub fn heard(&mut self, name: &str, data: &str) {
        if name == "picked" {
            self.upload.picked(data);
        }
    }

    fn menu(&self, core: &Core) -> Html {
        let t = t();
        let (path, at) = (&self.menu.0, &self.menu.1);
        let own = || path.clone();
        let mut items = Vec::new();
        let mut add = |label, icon, msg| items.push(Item { label, icon, press: on(msg), danger: false });
        let is_folder = path.ends_with('/');
        if !is_folder {
            add(t.s("open", "Open"), icons::FILE_TEXT, Msg::Open(own()));
            if matches!(kind(path), Is::Panel | Is::Scheme) {
                add(t.s("preview-file", "Preview this file"), icons::MONITOR, Msg::Preview(own()));
            }
        }
        let folder = path.rfind('/').and_then(|at| path.get(..=at)).unwrap_or_default().to_owned();
        add(t.s("new-file-here", "New file here…"), icons::FILE_PLUS, Msg::Ask(Ask::New, folder));
        if is_folder {
            add(t.s("rename-folder", "Rename folder…"), icons::PENCIL, Msg::Ask(Ask::Rename, own()));
        } else {
            add(t.s("rename", "Rename / move…"), icons::PENCIL, Msg::Ask(Ask::Rename, own()));
            add(t.s("duplicate", "Duplicate…"), icons::COPY, Msg::Ask(Ask::Duplicate, own()));
            add(t.s("download-file", "Download file"), icons::DOWNLOAD, Msg::Download(own()));
        }
        if core.project.overlay.get(path).is_some() {
            add(t.s("revert", "Revert changes"), icons::UNDO_2, Msg::Revert(own()));
        }
        add(t.s("delete", "Delete"), icons::TRASH_2, Msg::Delete(own()));
        if let Some(last) = items.last_mut() {
            last.danger = true;
        }
        let name = file_name(path.trim_end_matches('/'));
        let label = t.with("file-actions", "Actions for {{name}}", &[("name", &name)]);
        Menu { label: &label, beside: &["more:", path].concat(), at, close: &act(&All::Close) }.html(&items)
    }

    fn dialog(&self) -> Html {
        let t = t();
        let close = on(Msg::Away);
        match &self.dialog {
            None => html! {},
            Some(Dialog::Delete(path)) => tf2_ui::confirm(
                &t.with(
                    "delete-confirm-title",
                    "Delete {{name}}?",
                    &[("name", &file_name(path.trim_end_matches('/')))],
                ),
                t.s("delete-confirm", "You can undo this, or revert the file later to restore the TF2 Default copy."),
                t.s("delete", "Delete"),
                true,
                &close,
                on(Msg::DeleteYes),
            ),
            Some(Dialog::Name(ask, _, name)) => {
                let title = match ask {
                    Ask::New => t.s("new-file", "New file"),
                    Ask::Rename => t.s("rename-file", "Rename / move"),
                    Ask::Duplicate => t.s("duplicate-file", "Duplicate file"),
                };
                let foot = html! {
                    (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.clone(), ..Btn::default() }.html())
                    (Btn { kind: Kind::Primary, text: t.s("ok", "OK"), press: on(Msg::Submit), off: name.trim().is_empty(), ..Btn::default() }.html())
                };
                Modal { title, close: &close, ..Modal::default() }.html(
                    html! {
                        label class="flex flex-col gap-1 text-xs font-semibold tracking-wider text-app-text-dim uppercase" {
                            (t.s("path", "Path"))
                            input id="file-name" value=(name) autocomplete="off" autocapitalize="off" spellcheck="false" maxlength=(paths::LONGEST)
                                data-input=(on(Msg::Name("$value".into()))) data-enter=(on(Msg::Done("$value".into())))
                                class={ (FIELD) "h-10 w-full tracking-normal normal-case" };
                        }
                    },
                    Some(foot),
                )
            }
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let filter = core.prefs.tree_filter;
        let key = (
            Names(core.project.overlay.clone()),
            One(core.base.index.clone()),
            One(Some(Rc::clone(core.issues()))),
            filter,
            self.typed.clone(),
            self.open.clone(),
        );
        let list = self.list.get(key, |_| list(core, filter, &self.typed, &self.open));
        let key = (One(Some(Rc::clone(&list))), self.shown, core.active.clone(), self.back.clone());
        let rows = self.rows.get(key, |_| {
            let part = list.rows.get(..self.shown).unwrap_or(&list.rows);
            level(part, &mut 0, 0, core.active.as_deref(), &self.back)
        });
        let tab = |label, count, to| Tab { label, icon: None, count, press: on(Msg::Filter(to)), on: filter == to };
        html! {
            section class="flex h-full min-h-0 flex-col" aria-label=(t.s("files", "Files")) {
                (panel_head(t.s("files", "Files"), html! {
                    (IconBtn { icon: Some(icons::FILE_PLUS), label: t.s("new-file", "New file"), press: on(Msg::Ask(Ask::New, "resource/ui/".into())), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::UPLOAD), label: t.s("upload-files", "Upload files"), picks: Some("files-upload"), ..IconBtn::default() }.html())
                }))
                div class="space-y-2 border-b border-app-border p-2" {
                    (Tabs {
                        id: TABS, label: t.s("file-filter", "File filter"), small: true, open: core.menu.as_deref() == Some(TABS),
                        toggle: act(&All::Menu(TABS.into())), close: act(&All::Close),
                        tabs: vec![
                            tab(t.s("filter-all", "All"), None, Filter::All),
                            tab(t.s("filter-changed", "Changed"), Some(list.changed), Filter::Modified),
                            tab(t.s("filter-problems", "Problems"), Some(list.problems), Filter::Problems),
                        ],
                    }.html())
                    div class="relative" {
                        (icon(icons::SEARCH, "pointer-events-none absolute start-2 top-1/2 size-3.5 -translate-y-1/2 text-app-text-dim"))
                        input type="search" value=(self.typed) placeholder=(t.s("search-files", "Search files")) aria-label=(t.s("search-files", "Search files"))
                            data-input=(on(Msg::Typed("$value".into())))
                            class="h-8 w-full rounded-app-sm border border-app-border-bright bg-app-bg ps-7 pe-2 text-xs text-app-text placeholder:text-app-text-dim pointer-coarse:h-11 pointer-coarse:text-base";
                    }
                }
                // Files can be dropped here as well. The button above does the same for the keyboard.
                div class="min-h-0 flex-1 overflow-y-auto py-1" data-drop=(on(Msg::Picked)) {
                    @if list.rows.is_empty() {
                        p class="px-3 py-6 text-center text-xs text-app-text-dim" {
                            (match filter {
                                Filter::Modified => t.s("no-changes", "No changed files yet."),
                                Filter::Problems => t.s("no-problems-files", "No files with problems."),
                                Filter::All => t.s("no-files", "No files match."),
                            })
                        }
                    } @else {
                        ul aria-label=(t.s("hud-files", "HUD files")) { (*rows) }
                        @if self.shown < list.rows.len() { div data-key=(self.shown) data-seen=(on(Msg::More)) class="h-px" {} }
                    }
                }
                input id="files-upload" type="file" multiple class="sr-only" tabindex="-1" aria-hidden="true" data-files=(on(Msg::Picked));
                @if core.menu.as_deref() == Some(MENU) { (self.menu(core)) }
                (self.dialog())
                (self.upload.view(|up| on(Msg::Upload(up))))
            }
        }
    }
}
