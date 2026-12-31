//! Windows Explorer (`ExplorerApp.tsx`): the sandbox's files, and the watch list as the Videos library, where a title
//! in the Recycle Bin is one left out of the plan.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::field::{self, glyph};
use crate::ui::titles::common;
use crate::engine::apps::AppId;
use crate::engine::date;
use crate::engine::os::{Clipboard, params};
use crate::engine::schedule;
use crate::engine::state::Entry as Title;
use crate::engine::vfs::{
    self, DESKTOP, DOCUMENTS, DOWNLOADS, DRIVE, HOME, Kind, MUSIC, New, Node, PICTURES, RECYCLE, ROOT, VIDEOS,
};
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::{Desk, Payload};
use crate::ui::dom;
use crate::ui::icons::{drawn, icon};
use crate::ui::msg::{Drag, Entry, Pos};
use crate::ui::sfx::Sfx;

const GROUPS: [&str; 8] = ["p1", "p2", "p3", "p4", "p5", "p6", "dune", "extra"];

const BACK: &str = "m12 19-7-7 7-7M19 12H5";
const FORWARD: &str = "M5 12h14m-7-7 7 7-7 7";
const CHEVRON: &str = "m9 18 6-6-6-6";
const SEARCH: &str = "m21 21-4.3-4.3M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0";
const PANEL: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM9 3v18";
const LIST: &str = "M3 12h.01M3 18h.01M3 6h.01M8 12h13M8 18h13M8 6h13";
const GRID: &str = "M4 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-5a1 1 0 0 1 1-1zM4 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-5a1 1 0 0 1 1-1z";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Col {
    Name,
    Date,
    Type,
    Size,
    Status,
}

const COLS: [(Col, &str); 5] =
    [(Col::Name, "name"), (Col::Date, "date"), (Col::Type, "type"), (Col::Size, "size"), (Col::Status, "status")];

/// What a menu or a button does with what is picked.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Verb {
    Open,
    Watched(bool),
    Delete,
    Restore,
    Ask,
    Cut,
    Copy,
    Rename,
    Details,
    Icons,
    Refresh,
    Paste,
    NewFolder,
    NewText,
    Empty,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Go(String),
    Back,
    Forward,
    ToggleNav,
    View(bool),
    Sort(Col),
    Query(String),
    Order(String),
    EditPath,
    PathText(String),
    PathKey(String),
    /// A press on an item, followed until it is let go.
    Drag(String, Drag),
    Click(String),
    Open(String),
    /// A press on nothing.
    Clear(Drag),
    Context(Option<String>, Pos),
    Key(String),
    Do(Verb),
    RenameText(String),
    RenameKey(String),
    SelectName,
    Yes,
    No,
}

/// One line or one picture of the list.
struct Item {
    key: String,
    name: String,
    icon: &'static str,
    kind: String,
    size: String,
    date: String,
    sort_date: f64,
    status: String,
    node: Option<Node>,
    title: Option<Title>,
    group: Option<&'static str>,
}

/// The press that may become a click or a drag.
struct Press {
    ctrl: bool,
    shift: bool,
    touch: bool,
    from: (f64, f64),
    moved: bool,
}

enum Confirm {
    /// The picked items of the Recycle Bin: their count, and the files among them.
    Purge(usize, Vec<String>),
    Empty(usize),
}

pub struct Explorer {
    history: Vec<String>,
    cursor: usize,
    large: bool,
    query: String,
    selected: BTreeSet<String>,
    anchor: Option<String>,
    sort: (Col, bool),
    /// The item being renamed and what its box says.
    renaming: Option<(String, String)>,
    /// What the address field holds while it is open.
    editing: Option<String>,
    confirm: Option<Confirm>,
    nav: bool,
    press: Option<Press>,
}

fn group_of(x: &Title) -> &'static str {
    match x.franchise {
        "dune" => "dune",
        "extra" => "extra",
        _ => GROUPS.get(usize::from(x.phase).wrapping_sub(1)).copied().unwrap_or("extra"),
    }
}

fn group_name(t: T, group: &str) -> String {
    match group {
        "dune" => t.s("group-dune", "Dune").to_owned(),
        "extra" => t.s("group-extra", "Your extras").to_owned(),
        _ => t.with("group-phase", "MCU Phase {{n}}", &[("n", &group.get(1..).unwrap_or(""))]).into_owned(),
    }
}

fn filter_name(t: T, filter: &str) -> &'static str {
    match filter {
        "tonight" => t.s("fav-tonight", "Tonight"),
        "unwatched" => t.s("fav-unwatched", "Unwatched"),
        "watched" => t.s("fav-watched", "Watched"),
        _ => t.s("fav-essentials", "Essentials"),
    }
}

fn is_videos(path: &str) -> bool {
    path == VIDEOS || path.starts_with("videos:") || path.starts_with("filter:")
}

fn folder_label(desk: &Desk, path: &str) -> String {
    let t = desk.words();
    if let Some(group) = path.strip_prefix("videos:") {
        group_name(t, group)
    } else if let Some(filter) = path.strip_prefix("filter:") {
        filter_name(t, filter).to_owned()
    } else if path == ROOT {
        t.s("computer", "Computer").to_owned()
    } else if path == RECYCLE {
        t.s("recycle-bin", "Recycle Bin").to_owned()
    } else {
        desk.os.vfs.get(path).map(|n| n.name.clone()).unwrap_or_default()
    }
}

fn type_label(t: T, node: &Node) -> String {
    match node.kind {
        Kind::Folder => t.s("type-folder", "File folder").to_owned(),
        Kind::Shortcut => common().s("type-shortcut", "Shortcut").to_owned(),
        Kind::File => match vfs::ext(&node.name).as_str() {
            "txt" => common().s("type-txt", "Text Document").to_owned(),
            "png" => common().s("type-png", "PNG image").to_owned(),
            "svg" => common().s("type-svg", "SVG image").to_owned(),
            "" => common().s("type-file", "File").to_owned(),
            ext => format!("{} {}", ext.to_uppercase(), common().s("type-file", "File")),
        },
    }
}

fn size_label(node: &Node) -> String {
    if node.kind != Kind::File {
        return String::new();
    }
    let bytes = node.content.as_ref().map_or(0, String::len);
    format!("{} KB", kit::words::number(bytes.div_ceil(1024).max(1) as f64))
}

fn title_item(desk: &Desk, x: Title) -> Item {
    let t = desk.words();
    let state = &desk.book.state;
    let (watched, included) = (state.is_watched(&x), state.is_included(&x));
    let seen = state.episodes_watched.get(&x.id).copied().unwrap_or(0.0);
    let dated = !x.released.starts_with("9999");
    let status = if !included {
        t.s("status-excluded", "Not in plan").to_owned()
    } else if watched {
        t.s("status-watched", "Watched").to_owned()
    } else if let Some(total) = x.episodes.filter(|&e| e > 0.0 && seen > 0.0) {
        let (n, total) = (kit::js::short(seen), kit::js::short(total));
        t.with("status-eps", "Ep {{n}}/{{total}}", &[("n", &n), ("total", &total)]).into_owned()
    } else {
        t.s("status-todo", "To watch").to_owned()
    };
    Item {
        key: ["t:", &x.id].concat(),
        name: x.title.clone(),
        icon: if watched {
            "film-watched"
        } else if x.kind == "series" {
            "series"
        } else {
            "film"
        },
        kind: match x.kind {
            "series" => t.s("type-series", "Series"),
            "special" => t.s("type-special", "Special"),
            _ => t.s("type-film", "Film"),
        }
        .to_owned(),
        size: schedule::minutes(state.runtime(&x)),
        date: if dated { x.released.chars().take(4).collect() } else { String::new() },
        sort_date: if dated { date::parse(x.released) as f64 * 86_400_000.0 } else { 0.0 },
        status,
        node: None,
        title: Some(x),
        group: None,
    }
}

impl Item {
    fn is_folder(&self) -> bool {
        self.node.as_ref().is_some_and(Node::is_folder)
    }
    /// What a drag over it is told.
    fn drop(&self) -> Option<String> {
        match &self.node {
            Some(node) if node.is_folder() => Some(drop_of(&node.id)),
            _ => self.group.map(|_| "videos".to_owned()),
        }
    }
    fn system(&self) -> bool {
        self.node.as_ref().is_some_and(Node::is_system)
    }
}

fn drop_of(folder: &str) -> String {
    match folder {
        RECYCLE | VIDEOS => folder.to_owned(),
        _ => ["folder:", folder].concat(),
    }
}

fn compare(a: &Item, b: &Item, col: Col) -> Ordering {
    match col {
        Col::Name => vfs::by_name(&a.name, &b.name),
        Col::Date => a.sort_date.total_cmp(&b.sort_date),
        Col::Type => vfs::by_name(&a.kind, &b.kind),
        Col::Size => vfs::by_name(&a.size, &b.size),
        Col::Status => vfs::by_name(&a.status, &b.status),
    }
}

impl Explorer {
    fn path(&self) -> &str {
        &self.history[self.cursor]
    }

    fn items(&self, desk: &Desk) -> Vec<Item> {
        let t = desk.words();
        let state = &desk.book.state;
        let path = self.path();
        let mut list: Vec<Item> = Vec::new();
        if path == VIDEOS {
            let titles = state.all_titles();
            for (i, &group) in GROUPS.iter().enumerate() {
                let inside: Vec<&Title> =
                    titles.iter().filter(|x| group_of(x) == group && state.is_included(x)).collect();
                if inside.is_empty() && group == "extra" {
                    continue;
                }
                let seen = inside.iter().filter(|x| state.is_watched(x)).count();
                list.push(Item {
                    key: ["g:", group].concat(),
                    name: group_name(t, group),
                    icon: "folder-videos",
                    kind: t.s("type-folder", "File folder").to_owned(),
                    size: String::new(),
                    date: String::new(),
                    sort_date: i as f64,
                    status: t
                        .with(
                            "status-group",
                            "{{seen}} of {{total}} watched",
                            &[("seen", &seen), ("total", &inside.len())],
                        )
                        .into_owned(),
                    node: None,
                    title: None,
                    group: Some(group),
                });
            }
        } else if let Some(group) = path.strip_prefix("videos:") {
            let found = state.ordered().into_iter().filter(|x| group_of(x) == group && state.is_included(x));
            list = found.map(|x| title_item(desk, x)).collect();
        } else if let Some(filter) = path.strip_prefix("filter:") {
            let today = &desk.book.today;
            let next = desk.book.plan.days.iter().find(|d| d.date >= *today && !d.entries.is_empty());
            let tonight: BTreeSet<&str> =
                next.map(|d| d.entries.iter().map(|e| e.title_id.as_str()).collect()).unwrap_or_default();
            let found = state.ordered().into_iter().filter(|x| {
                state.is_included(x)
                    && match filter {
                        "tonight" => tonight.contains(x.id.as_str()),
                        "watched" => state.is_watched(x),
                        "unwatched" => !state.is_watched(x),
                        _ => x.essential,
                    }
            });
            list = found.map(|x| title_item(desk, x)).collect();
        } else {
            for node in vfs::children(&desk.os.vfs, path) {
                let options = [("dateStyle", "short"), ("timeStyle", "short")];
                list.push(Item {
                    key: ["n:", &node.id].concat(),
                    name: node.name.clone(),
                    icon: desk.icon_of(node),
                    kind: type_label(t, node),
                    size: if node.id == VIDEOS { String::new() } else { size_label(node) },
                    date: if node.is_system() { String::new() } else { dom::date_text(node.modified, &options) },
                    sort_date: node.modified,
                    status: String::new(),
                    node: Some(node.clone()),
                    title: None,
                    group: None,
                });
            }
            if path == RECYCLE {
                let out = state.all_titles().into_iter().filter(|x| !state.is_included(x));
                list.extend(out.map(|x| title_item(desk, x)));
            }
        }
        let query = self.query.trim().to_lowercase();
        if !query.is_empty() {
            list.retain(|i| i.name.to_lowercase().contains(&query));
        }
        let (col, up) = self.sort;
        // Videos keep plan order until a column is clicked; folders stay first.
        if !(path.starts_with("videos:") && col == Col::Name && up && query.is_empty()) {
            list.sort_by(|a, b| {
                b.is_folder().cmp(&a.is_folder()).then_with(|| {
                    let order = compare(a, b, col);
                    if up { order } else { order.reverse() }
                })
            });
        }
        list
    }

    fn navigate(&mut self, next: String) {
        if next == self.path() {
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history.push(next);
        self.cursor += 1;
        self.selected.clear();
        self.query.clear();
        (self.renaming, self.editing) = (None, None);
        if is_videos(self.path()) {
            self.large = true;
        }
    }

    fn fail(ctx: &mut Ctx<Msg>, text: &str) {
        ctx.sfx(Sfx::Undo);
        ctx.message("error", None, text);
    }

    fn open_item(&mut self, key: &str, ctx: &mut Ctx<Msg>) {
        let Some(item) = self.items(ctx.desk).into_iter().find(|i| i.key == key) else { return };
        ctx.sfx(Sfx::Tick);
        if let Some(group) = item.group {
            self.navigate(["videos:", group].concat());
        } else if let Some(title) = item.title {
            ctx.open(AppId::Properties, params(&[("title", &title.id)]));
        } else if let Some(node) = item.node {
            if node.is_folder() {
                self.navigate(node.id);
            } else {
                let open = ctx.desk.open_node(&node);
                ctx.desktop(open);
            }
        }
    }

    fn start_rename(&mut self, key: &str, ctx: &mut Ctx<Msg>) {
        let Some(item) = self.items(ctx.desk).into_iter().find(|i| i.key == key) else { return };
        if item.node.is_none() || item.system() {
            return;
        }
        self.renaming = Some((item.key, item.name));
        ctx.focus(".ds-os-win--active .ds-ex-item .ds-rename");
        ctx.later(0.0, Msg::SelectName);
    }

    fn commit_rename(&mut self, ctx: &mut Ctx<Msg>) {
        let Some((key, new)) = self.renaming.take() else { return };
        let Some(id) = key.strip_prefix("n:") else { return };
        if ctx.desk.os.vfs.get(id).is_none_or(|n| n.name == new.trim()) {
            return;
        }
        if let Err(error) = vfs::rename(&mut ctx.desk.os.vfs, id, &new, ctx.desk.now) {
            Self::fail(ctx, &error.message);
        }
    }

    fn create(&mut self, kind: Kind, ctx: &mut Ctx<Msg>) {
        let path = self.path().to_owned();
        if is_videos(&path) || path == RECYCLE || path == ROOT {
            return;
        }
        let t = ctx.desk.words();
        let new = if kind == Kind::Folder {
            New { name: t.s("new-folder", "New folder").to_owned(), kind, ..New::default() }
        } else {
            let name = t.s("new-txt", "New Text Document.txt").to_owned();
            New { name, kind, content: Some(String::new()), target: None }
        };
        let (files, ids) = ctx.desk.files();
        match vfs::create(files, &path, new, ids) {
            Ok(id) => {
                let key = ["n:", &id].concat();
                self.selected = [key.clone()].into();
                self.start_rename(&key, ctx);
            }
            Err(error) => Self::fail(ctx, &error.message),
        }
    }

    fn picked(&self, desk: &Desk) -> Vec<Item> {
        self.items(desk).into_iter().filter(|i| self.selected.contains(&i.key)).collect()
    }

    fn delete(&mut self, ctx: &mut Ctx<Msg>) {
        let picked = self.picked(ctx.desk);
        if self.path() == RECYCLE {
            if !picked.is_empty() {
                let files = picked.iter().filter_map(|i| Some(i.node.as_ref()?.id.clone())).collect();
                self.confirm = Some(Confirm::Purge(picked.len(), files));
            }
            return;
        }
        let titles: Vec<&str> = picked.iter().filter_map(|i| Some(i.title.as_ref()?.id.as_str())).collect();
        if !titles.is_empty() {
            ctx.desk.book.state.set_included(titles, false);
            ctx.sfx(Sfx::Pop);
        }
        let mut any = false;
        for node in picked.iter().filter_map(|i| i.node.as_ref()) {
            if let Err(error) = vfs::recycle(&mut ctx.desk.os.vfs, &node.id) {
                return Self::fail(ctx, &error.message);
            }
            any = true;
        }
        if any {
            ctx.sfx(Sfx::Pop);
        }
        self.selected.clear();
    }

    fn ask_empty(&mut self, desk: &Desk) {
        let count = vfs::children(&desk.os.vfs, RECYCLE).len();
        if count > 0 {
            self.confirm = Some(Confirm::Empty(count));
        }
    }

    fn mark(&mut self, on: bool, ctx: &mut Ctx<Msg>) {
        let today = ctx.desk.book.today.clone();
        for title in self.picked(ctx.desk).into_iter().filter_map(|i| i.title) {
            if ctx.desk.book.state.is_watched(&title) != on {
                ctx.desk.book.state.toggle_watched(&title.id, &today);
            }
        }
        ctx.sfx(if on { Sfx::Chime } else { Sfx::Undo });
    }

    fn hold(&mut self, cut: bool, ctx: &mut Ctx<Msg>) {
        let ids: Vec<String> = self.picked(ctx.desk).into_iter().filter_map(|i| Some(i.node?.id)).collect();
        if !ids.is_empty() {
            ctx.desk.os.clipboard = Some(Clipboard { cut, ids });
        }
    }

    fn paste(&mut self, ctx: &mut Ctx<Msg>) {
        let path = self.path().to_owned();
        let Some(held) = ctx.desk.os.clipboard.clone() else { return };
        if is_videos(&path) || path == RECYCLE || path == ROOT {
            return;
        }
        let now = ctx.desk.now;
        for id in held.ids.iter().filter(|id| ctx.desk.os.vfs.contains_key(*id)).cloned().collect::<Vec<_>>() {
            let (files, ids) = ctx.desk.files();
            let done = if held.cut {
                vfs::move_to(files, &id, &path, now)
            } else {
                vfs::copy(files, &id, &path, ids).map(drop)
            };
            if let Err(error) = done {
                return Self::fail(ctx, &error.message);
            }
        }
        if held.cut {
            ctx.desk.os.clipboard = None;
        }
        ctx.sfx(Sfx::Tick);
    }

    fn up(&mut self, ctx: &Ctx<Msg>) {
        let path = self.path();
        if path.starts_with("videos:") || path.starts_with("filter:") {
            return self.navigate(VIDEOS.to_owned());
        }
        if let Some(parent) = ctx.desk.os.vfs.get(path).and_then(|n| n.parent.clone()) {
            self.navigate(parent);
        }
    }

    fn click(&mut self, key: String, ctx: &mut Ctx<Msg>) {
        let press = self.press.take();
        if press.as_ref().is_some_and(|p| p.moved) {
            return;
        }
        let (ctrl, shift, touch) = press.map_or((false, false, false), |p| (p.ctrl, p.shift, p.touch));
        if shift && let Some(anchor) = self.anchor.clone() {
            let items = self.items(ctx.desk);
            let at = |key: &str| items.iter().position(|i| i.key == key);
            if let (Some(a), Some(b)) = (at(&anchor), at(&key)) {
                self.selected = items[a.min(b)..=a.max(b)].iter().map(|i| i.key.clone()).collect();
                return;
            }
        }
        if ctrl {
            if !self.selected.remove(&key) {
                self.selected.insert(key.clone());
            }
        } else {
            self.selected = [key.clone()].into();
        }
        self.anchor = Some(key.clone());
        if touch && !ctrl && !shift {
            self.open_item(&key, ctx);
        }
    }

    fn drag(&mut self, key: &str, drag: &Drag, ctx: &mut Ctx<Msg>) {
        if drag.phase == "down" {
            self.press = Some(Press {
                ctrl: drag.ctrl,
                shift: drag.shift,
                touch: drag.touch,
                from: (drag.x(), drag.y()),
                moved: false,
            });
        }
        if self.renaming.as_ref().is_some_and(|r| r.0 == key) {
            return;
        }
        // A finger that goes up or down scrolls the list; one that goes across carries the item.
        if let Some(press) = &self.press
            && press.touch
            && ctx.desk.ghost.is_none()
            && drag.phase == "move"
            && (drag.y() - press.from.1).abs() > (drag.x() - press.from.0).abs()
        {
            return;
        }
        let keys: BTreeSet<String> =
            if self.selected.contains(key) { self.selected.clone() } else { [key.to_owned()].into() };
        let chosen: Vec<Item> = self.items(ctx.desk).into_iter().filter(|i| keys.contains(&i.key)).collect();
        let titles: Vec<String> = chosen.iter().filter_map(|i| Some(i.title.as_ref()?.id.clone())).collect();
        let nodes: Vec<String> =
            chosen.iter().filter(|i| !i.system()).filter_map(|i| Some(i.node.as_ref()?.id.clone())).collect();
        if titles.is_empty() && nodes.is_empty() {
            return;
        }
        let label = match chosen.as_slice() {
            [one] => one.name.clone(),
            all => {
                ctx.desk.words().count("n-items", "{{count}} item", "{{count}} items", all.len() as i64).into_owned()
            }
        };
        let over = ctx.desk.dragging(drag, &label);
        if ctx.desk.ghost.is_some()
            && let Some(press) = &mut self.press
        {
            press.moved = true;
        }
        let Some(over) = over else { return };
        let payload = if titles.is_empty() { Payload::Nodes(nodes) } else { Payload::Titles(titles) };
        if let Err(text) = ctx.desk.drop_on(ctx.cx, &payload, &over) {
            Self::fail(ctx, &text);
        }
    }

    fn verb(&mut self, verb: Verb, ctx: &mut Ctx<Msg>) {
        match verb {
            Verb::Open => {
                // The one that was clicked, or the first of those picked.
                let picked = self.picked(ctx.desk);
                let title = picked.iter().find(|i| i.title.is_some()).map(|i| i.key.clone());
                let key = self.anchor.clone().filter(|a| self.selected.contains(a)).or(title);
                if let Some(key) = key.or_else(|| picked.first().map(|i| i.key.clone())) {
                    self.open_item(&key, ctx);
                }
            }
            Verb::Watched(on) => self.mark(on, ctx),
            Verb::Delete => self.delete(ctx),
            Verb::Restore => {
                for item in self.picked(ctx.desk) {
                    if let Some(title) = item.title {
                        ctx.desk.book.state.set_included([title.id.as_str()], true);
                    }
                    if let Some(node) = item.node {
                        vfs::restore(&mut ctx.desk.os.vfs, &node.id);
                    }
                }
                ctx.sfx(Sfx::Bloop);
                self.selected.clear();
            }
            Verb::Ask => {
                if let Some(title) = self.picked(ctx.desk).into_iter().find_map(|i| i.title) {
                    let ask = "Tell me about {{title}} — why does it matter for Dunesday?";
                    let ask = ctx.desk.words().with("ask-about-q", ask, &[("title", &title.title)]);
                    ctx.open(AppId::Messenger, params(&[("ask", &ask)]));
                }
            }
            Verb::Cut => self.hold(true, ctx),
            Verb::Copy => self.hold(false, ctx),
            Verb::Rename => {
                if let Some(key) = self.picked(ctx.desk).first().map(|i| i.key.clone()) {
                    let key = self.anchor.clone().filter(|a| self.selected.contains(a)).unwrap_or(key);
                    self.start_rename(&key, ctx);
                }
            }
            Verb::Details => self.large = false,
            Verb::Icons => self.large = true,
            Verb::Refresh => ctx.sfx(Sfx::Tick),
            Verb::Paste => self.paste(ctx),
            Verb::NewFolder => self.create(Kind::Folder, ctx),
            Verb::NewText => self.create(Kind::File, ctx),
            Verb::Empty => self.ask_empty(ctx.desk),
        }
    }

    fn menu(&mut self, key: Option<String>, at: [f64; 2], ctx: &mut Ctx<Msg>) {
        if let Some(key) = &key {
            if !self.selected.contains(key) {
                self.selected = [key.clone()].into();
            }
            self.anchor = Some(key.clone());
        }
        let t = ctx.desk.words();
        let item = |label: &str, verb: Verb| Entry {
            label: label.to_owned(),
            then: ctx.act(Msg::Do(verb)),
            ..Entry::default()
        };
        let path = self.path();
        let bin = path == RECYCLE;
        let chosen = key.and_then(|k| self.items(ctx.desk).into_iter().find(|i| i.key == k));
        let entries = match chosen {
            Some(Item { title: Some(title), .. }) => {
                let watched = ctx.desk.book.state.is_watched(&title);
                let mark = if watched {
                    t.s("mark-unwatched", "Mark as unwatched")
                } else {
                    t.s("mark-watched", "Mark as watched")
                };
                vec![
                    Entry { bold: true, ..item(t.s("ctx-properties-open", "Open"), Verb::Open) },
                    item(mark, Verb::Watched(!watched)),
                    if ctx.desk.book.state.is_included(&title) {
                        item(t.s("leave-out", "Leave out of plan"), Verb::Delete)
                    } else {
                        item(t.s("restore", "Restore"), Verb::Restore)
                    },
                    Entry::default(),
                    item(t.s("ask-about", "Ask Messenger about this"), Verb::Ask),
                ]
            }
            Some(chosen) => {
                let mut all = vec![Entry { bold: true, ..item(t.s("ctx-open", "Open"), Verb::Open) }];
                if chosen.group.is_none() && bin {
                    all.push(item(t.s("restore", "Restore"), Verb::Restore));
                } else if chosen.group.is_none() {
                    let off = chosen.system();
                    let sys = |label: &str, verb: Verb| Entry { off, ..item(label, verb) };
                    all.extend([
                        Entry::default(),
                        sys(t.s("ctx-cut", "Cut"), Verb::Cut),
                        sys(t.s("ctx-copy", "Copy"), Verb::Copy),
                        Entry::default(),
                        sys(t.s("ctx-delete", "Delete"), Verb::Delete),
                        sys(t.s("ctx-rename", "Rename"), Verb::Rename),
                    ]);
                }
                all
            }
            None => {
                let view = |label: &str, verb: Verb, on: bool| Entry { checked: Some(on), ..item(label, verb) };
                let mut all = vec![
                    view(t.s("view-details", "Details"), Verb::Details, !self.large),
                    view(t.s("view-large", "Large icons"), Verb::Icons, self.large),
                    Entry::default(),
                    item(t.s("refresh", "Refresh"), Verb::Refresh),
                ];
                if !is_videos(path) && !bin && path != ROOT {
                    let paste = item(t.s("paste", "Paste"), Verb::Paste);
                    all.extend([
                        Entry { off: ctx.desk.os.clipboard.is_none(), ..paste },
                        Entry::default(),
                        item(t.s("new-folder", "New folder"), Verb::NewFolder),
                        item(t.s("new-txt-menu", "New text document"), Verb::NewText),
                    ]);
                }
                if bin {
                    all.push(item(t.s("empty-bin", "Empty Recycle Bin"), Verb::Empty));
                }
                all
            }
        };
        ctx.menu(t.s("ctx-menu", "Context menu"), entries, at);
    }

    fn key_heard(&mut self, key: &str, ctx: &mut Ctx<Msg>) {
        if self.renaming.is_some() {
            return;
        }
        let items = self.items(ctx.desk);
        let at = self.anchor.as_ref().and_then(|a| items.iter().position(|i| &i.key == a)).map_or(-1, |i| i as i64);
        let cols = if self.large {
            let wide = field::width(&format!("ds-ex-list-{}", ctx.win)).unwrap_or(600.0);
            ((wide / 112.0) as i64).max(1)
        } else {
            1
        };
        let first = self.picked(ctx.desk).into_iter().next();
        let to = match key {
            "arrowdown" => Some(at + cols),
            "arrowup" => Some(at - cols),
            "arrowright" if self.large => Some(at + 1),
            "arrowleft" if self.large => Some(at - 1),
            "home" => Some(0),
            "end" => Some(items.len() as i64 - 1),
            _ => None,
        };
        if let Some(to) = to {
            if let Some(next) = items.get(to.clamp(0, (items.len() as i64 - 1).max(0)) as usize) {
                self.selected = [next.key.clone()].into();
                self.anchor = Some(next.key.clone());
                ctx.focus(".ds-os-win--active .ds-ex-item[tabindex=\"0\"]");
            }
            return;
        }
        match key {
            "enter" => {
                if let Some(first) = first {
                    self.open_item(&first.key, ctx);
                }
            }
            "delete" => self.delete(ctx),
            "f2" => {
                if let Some(first) = first {
                    self.start_rename(&first.key, ctx);
                }
            }
            "space" => {
                if let Some(title) = self.picked(ctx.desk).into_iter().find_map(|i| i.title) {
                    let on = !ctx.desk.book.state.is_watched(&title);
                    self.mark(on, ctx);
                }
            }
            "backspace" => self.up(ctx),
            "ctrl+a" => self.selected = items.into_iter().map(|i| i.key).collect(),
            "ctrl+c" => self.hold(false, ctx),
            "ctrl+x" => self.hold(true, ctx),
            "ctrl+v" => self.paste(ctx),
            _ => {}
        }
    }
}

impl App for Explorer {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let path = ctx.param("path").unwrap_or_else(|| HOME.to_owned());
        let mut this = Self {
            large: path.starts_with("videos") || path == VIDEOS,
            history: vec![path],
            cursor: 0,
            query: String::new(),
            selected: BTreeSet::new(),
            anchor: None,
            sort: (Col::Name, true),
            renaming: None,
            editing: None,
            confirm: None,
            nav: true,
            press: None,
        };
        // "Empty Recycle Bin" of the desktop's menu opens the bin with `empty`.
        if ctx.param("empty").is_some_and(|e| !e.is_empty()) && this.path() == RECYCLE {
            this.ask_empty(ctx.desk);
        }
        let label = folder_label(ctx.desk, this.path());
        ctx.title(label);
        this
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        // Anything but the box itself takes the keyboard from it, which keeps the name.
        let stays = match &msg {
            Msg::RenameText(_) | Msg::RenameKey(_) | Msg::SelectName => true,
            Msg::Drag(key, _) | Msg::Click(key) | Msg::Open(key) => self.renaming.as_ref().is_some_and(|r| &r.0 == key),
            _ => false,
        };
        if !stays {
            self.commit_rename(ctx);
        }
        match msg {
            Msg::Go(to) => self.navigate(to),
            Msg::Back => self.cursor = self.cursor.saturating_sub(1),
            Msg::Forward => self.cursor = (self.cursor + 1).min(self.history.len() - 1),
            Msg::ToggleNav => self.nav = !self.nav,
            Msg::View(large) => self.large = large,
            Msg::Sort(col) => self.sort = (col, if self.sort.0 == col { !self.sort.1 } else { true }),
            Msg::Query(query) => self.query = query,
            Msg::Order(order) => ctx.desk.book.state.set_order(&order),
            Msg::EditPath => {
                let path = self.path();
                let shown = if is_videos(path) || path == RECYCLE {
                    folder_label(ctx.desk, path)
                } else {
                    vfs::path_of(&ctx.desk.os.vfs, path)
                };
                self.editing = Some(shown);
                ctx.focus(".ds-os-win--active .ds-ex-pathinput");
            }
            Msg::PathText(text) => self.editing = self.editing.as_ref().map(|_| text),
            Msg::PathKey(key) => {
                let Some(typed) = self.editing.take() else { return };
                if key != "enter" {
                    return;
                }
                let files = &ctx.desk.os.vfs;
                let found = vfs::resolve(files, DRIVE, &typed).filter(|id| files.get(id).is_some_and(Node::is_folder));
                match found {
                    Some(id) => self.navigate(id),
                    None => {
                        let text = "Windows can’t find “{{path}}”. Check the spelling and try again.";
                        let text = ctx.desk.words().with("path-not-found", text, &[("path", &typed)]);
                        ctx.message("error", None, &text);
                    }
                }
            }
            Msg::Drag(key, drag) => self.drag(&key, &drag, ctx),
            Msg::Click(key) => self.click(key, ctx),
            Msg::Open(key) => self.open_item(&key, ctx),
            Msg::Clear(drag) => {
                if drag.phase == "down" {
                    self.selected.clear();
                    self.editing = None;
                }
            }
            Msg::Context(key, Pos(at)) => self.menu(key, at, ctx),
            Msg::Key(key) => self.key_heard(&key, ctx),
            Msg::Do(verb) => self.verb(verb, ctx),
            Msg::RenameText(text) => {
                if let Some((_, name)) = &mut self.renaming {
                    *name = text;
                }
            }
            Msg::RenameKey(key) => {
                if key == "enter" {
                    self.commit_rename(ctx);
                } else {
                    self.renaming = None;
                }
            }
            Msg::SelectName => {
                if let Some((_, name)) = &self.renaming {
                    let dot = name.rfind('.').filter(|&i| i > 0).unwrap_or(name.len());
                    let end = name[..dot].encode_utf16().count();
                    field::select(&format!("ds-ex-rename-{}", ctx.win), 0, end);
                }
            }
            Msg::Yes => {
                match self.confirm.take() {
                    Some(Confirm::Purge(_, files)) => {
                        files.iter().for_each(|id| vfs::purge(&mut ctx.desk.os.vfs, id));
                        self.selected.clear();
                    }
                    Some(Confirm::Empty(_)) => {
                        let all: Vec<String> =
                            vfs::children(&ctx.desk.os.vfs, RECYCLE).iter().map(|n| n.id.clone()).collect();
                        all.iter().for_each(|id| vfs::purge(&mut ctx.desk.os.vfs, id));
                    }
                    None => return,
                }
                ctx.sfx(Sfx::Pop);
            }
            Msg::No => self.confirm = None,
        }
        let label = folder_label(ctx.desk, self.path());
        ctx.title(label);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let desk = at.desk;
        let path = self.path();
        let items = self.items(desk);
        let label = folder_label(desk, path);
        let search = t.with("search-folder", "Search {{name}}", &[("name", &label)]);
        let videos = is_videos(path);
        let bin = path == RECYCLE;
        let address = t.s("address", "Address");
        html! {
            div class="ds-ex" {
                div class="ds-ex-top" {
                    div class="ds-ex-navbtns" {
                        button type="button" class="ds-ex-round" disabled[self.cursor == 0]
                            aria-label=(t.s("back", "Back")) data-do=(at.act(Msg::Back)) { (glyph(BACK, 16)) }
                        button type="button" class="ds-ex-round" disabled[self.cursor + 1 >= self.history.len()]
                            aria-label=(t.s("forward", "Forward")) data-do=(at.act(Msg::Forward)) { (glyph(FORWARD, 16)) }
                    }
                    div class="ds-ex-address" {
                        @if let Some(typed) = &self.editing {
                            input class="ds-ex-pathinput" data-key="path" value=(typed) aria-label=(address)
                                data-input=(at.act(Msg::PathText("$value".into())))
                                data-listen="enter escape" data-keydown=(at.act(Msg::PathKey("$key".into())));
                        } @else {
                            div class="ds-ex-crumbs" data-key="crumbs" role="presentation" {
                                (icon(if bin { "recycle-empty" } else if videos { "folder-videos" } else { "folder" }, 16))
                                @for (i, (name, to)) in self.crumbs(desk, &label).into_iter().enumerate() {
                                    span class="ds-ex-crumb" data-key=(to) {
                                        @if i > 0 { (glyph(CHEVRON, 12)) }
                                        button type="button" data-do=(at.act(Msg::Go(to.clone()))) { (name) }
                                    }
                                }
                                button type="button" class="ds-ex-editpath" aria-label=(t.s("edit-address", "Edit address"))
                                    data-do=(at.act(Msg::EditPath)) {}
                            }
                        }
                    }
                    label class="ds-ex-search" {
                        span class="ds-sr-only" { (search) }
                        input type="search" value=(self.query) placeholder=(search)
                            data-input=(at.act(Msg::Query("$value".into())));
                        (glyph(SEARCH, 14))
                    }
                }
                (self.commands(at, &items))
                div class="ds-ex-main" {
                    @if self.nav { (self.nav_pane(at)) }
                    (self.list(at, &items, &label))
                }
                (self.details(at, &items))
                @if let Some(confirm) = &self.confirm {
                    @let (one, other) = (
                        "Are you sure you want to permanently delete this {{count}} item?",
                        "Are you sure you want to permanently delete these {{count}} items?",
                    );
                    @let text = match confirm {
                        Confirm::Purge(count, _) => t.count("confirm-purge", one, other, *count as i64),
                        Confirm::Empty(count) => t.count("confirm-empty", one, other, *count as i64),
                    };
                    div class="ds-ex-confirm" data-key="confirm" role="alertdialog" aria-modal="true"
                        aria-label=(t.s("confirm-delete", "Delete Multiple Items")) {
                        div class="ds-ex-confirmbox" {
                            (icon("warning", 36))
                            p { (text) }
                            div class="ds-row" {
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::Yes)) { (t.s("yes", "Yes")) }
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::No)) { (t.s("no", "No")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Explorer {
    fn crumbs(&self, desk: &Desk, label: &str) -> Vec<(String, String)> {
        let t = desk.words();
        let path = self.path();
        let files = &desk.os.vfs;
        if is_videos(path) {
            let mut out: Vec<(String, String)> = vfs::trail(files, VIDEOS)
                .into_iter()
                .map(|n| (if n.id == DRIVE { "Local Disk (C:)".to_owned() } else { n.name.clone() }, n.id.clone()))
                .collect();
            if path != VIDEOS {
                out.push((label.to_owned(), path.to_owned()));
            }
            out
        } else if path == RECYCLE {
            vec![(t.s("recycle-bin", "Recycle Bin").to_owned(), RECYCLE.to_owned())]
        } else {
            vfs::trail(files, path)
                .into_iter()
                .map(|n| {
                    let name = if n.id == ROOT { t.s("computer", "Computer").to_owned() } else { n.name.clone() };
                    (name, n.id.clone())
                })
                .collect()
        }
    }

    fn commands(&self, at: &At<Msg>, items: &[Item]) -> Html {
        let t = at.t;
        let path = self.path();
        let state = &at.desk.book.state;
        let videos = is_videos(path);
        let bin = path == RECYCLE;
        let picked: Vec<&Item> = items.iter().filter(|i| self.selected.contains(&i.key)).collect();
        let titles: Vec<&Title> = picked.iter().filter_map(|i| i.title.as_ref()).collect();
        let nodes: Vec<&Node> = picked.iter().filter_map(|i| i.node.as_ref()).collect();
        let watched = titles.iter().all(|x| state.is_watched(x));
        let button = |label: &str, verb: Verb, off: bool| {
            html! {
                button type="button" class="ds-ex-cmdbtn" disabled[off] data-do=(at.act(Msg::Do(verb))) { (label) }
            }
        };
        let view = |large: bool, label: &str, path: &str| {
            html! {
                button type="button" class="ds-ex-cmdbtn" aria-pressed=(if self.large == large { "true" } else { "false" })
                    aria-label=(label) data-do=(at.act(Msg::View(large))) { (glyph(path, 15)) }
            }
        };
        html! {
            div class="ds-ex-cmd" role="toolbar" aria-label=(t.s("commands", "Commands")) {
                button type="button" class="ds-ex-cmdbtn ds-ex-navtoggle" aria-pressed=(if self.nav { "true" } else { "false" })
                    aria-label=(t.s("nav-pane", "Navigation pane")) data-do=(at.act(Msg::ToggleNav)) { (glyph(PANEL, 15)) }
                @if !titles.is_empty() {
                    @let mark = if watched {
                        t.s("mark-unwatched", "Mark as unwatched")
                    } else {
                        t.s("mark-watched", "Mark as watched")
                    };
                    (button(mark, Verb::Watched(!watched), false))
                    @if bin {
                        (button(t.s("restore", "Restore"), Verb::Restore, false))
                    } @else {
                        (button(t.s("leave-out", "Leave out of plan"), Verb::Delete, false))
                    }
                    (button(t.s("ctx-properties", "Properties"), Verb::Open, false))
                }
                @if !videos && !bin && path != ROOT {
                    (button(t.s("new-folder", "New folder"), Verb::NewFolder, false))
                    (button(t.s("new-txt-menu", "New text document"), Verb::NewText, false))
                }
                @if !nodes.is_empty() && !bin {
                    (button(t.s("ctx-delete", "Delete"), Verb::Delete, nodes.iter().any(|n| n.is_system())))
                }
                @if bin {
                    (button(t.s("empty-bin", "Empty Recycle Bin"), Verb::Empty, vfs::children(&at.desk.os.vfs, RECYCLE).is_empty()))
                    (button(t.s("restore-selected", "Restore the selected items"), Verb::Restore, picked.is_empty()))
                }
                @if path == VIDEOS || path.starts_with("videos:") {
                    label class="ds-ex-order" {
                        span { (t.s("plan-order", "Plan order")) }
                        select value=(state.order) data-input=(at.act(Msg::Order("$value".into()))) {
                            option value="release" selected[state.order == "release"] { (t.s("order-release", "Release")) }
                            option value="story" selected[state.order == "story"] { (t.s("order-story", "Story (timeline)")) }
                            option value="custom" selected[state.order == "custom"] { (t.s("order-custom", "My order")) }
                        }
                    }
                }
                span class="ds-ex-cmdspacer" {}
                (view(false, t.s("view-details", "Details"), LIST))
                (view(true, t.s("view-large", "Large icons"), GRID))
            }
        }
    }

    fn nav_pane(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let desk = at.desk;
        let state = &desk.book.state;
        let current = self.path();
        let over = desk.ghost.as_ref().and_then(|g| g.over.as_deref());
        let item = |to: &str, name: &str, label: &str| {
            let drop = (!to.contains(':')).then(|| drop_of(to));
            let mut class = String::from("ds-ex-nav-item");
            if current == to {
                class.push_str(" ds-ex-nav-item--on");
            }
            if drop.is_some() && over == drop.as_deref() {
                class.push_str(" ds-drop-over");
            }
            html! {
                button type="button" class=(class) data-do=(at.act(Msg::Go(to.to_owned()))) data-drop=[drop]
                    aria-current=[(current == to).then_some("page")] {
                    (icon(name, 18))
                    span { (label) }
                }
            }
        };
        let full = !vfs::children(&desk.os.vfs, RECYCLE).is_empty()
            || state.all_titles().iter().any(|x| !state.is_included(x));
        html! {
            nav class="ds-ex-nav" data-key="nav" aria-label=(t.s("nav-pane", "Navigation pane")) {
                p class="ds-ex-navhead" { (t.s("favorites", "Favorites")) }
                (item(DESKTOP, "folder", t.s("desktop", "Desktop")))
                (item(DOWNLOADS, "folder-downloads", t.s("downloads", "Downloads")))
                (item("filter:tonight", "player", filter_name(t, "tonight")))
                (item("filter:unwatched", "film", filter_name(t, "unwatched")))
                (item("filter:watched", "film-watched", filter_name(t, "watched")))
                (item("filter:essentials", "welcome", filter_name(t, "essentials")))
                p class="ds-ex-navhead" { (t.s("libraries", "Libraries")) }
                (item(DOCUMENTS, "folder-docs", t.s("documents", "Documents")))
                (item(MUSIC, "folder-music", t.s("music", "Music")))
                (item(PICTURES, "folder-pics", t.s("pictures", "Pictures")))
                (item(VIDEOS, "folder-videos", t.s("videos-watchlist", "Videos (watch list)")))
                p class="ds-ex-navhead" { (t.s("computer", "Computer")) }
                (item(HOME, "folder-user", desk.os.vfs.get(HOME).map_or("", |n| &n.name)))
                (item(DRIVE, "drive", "Local Disk (C:)"))
                (item(RECYCLE, if full { "recycle-full" } else { "recycle-empty" }, t.s("recycle-bin", "Recycle Bin")))
            }
        }
    }

    fn list(&self, at: &At<Msg>, items: &[Item], label: &str) -> Html {
        let t = at.t;
        let path = self.path();
        let videos = is_videos(path);
        let bin = path == RECYCLE;
        let target = if bin {
            Some("recycle".to_owned())
        } else if videos {
            Some("videos".to_owned())
        } else {
            (path != ROOT).then(|| ["folder:", path].concat())
        };
        let over = at.desk.ghost.as_ref().and_then(|g| g.over.as_deref());
        let cut = at.desk.os.clipboard.as_ref().filter(|c| c.cut);
        let col_name = |col: Col| match col {
            Col::Name => t.s("col-name", "Name"),
            Col::Date if videos || bin => t.s("col-year", "Year"),
            Col::Date => t.s("col-modified", "Date modified"),
            Col::Type => t.s("col-type", "Type"),
            Col::Size if videos => t.s("col-length", "Length"),
            Col::Size => t.s("col-size", "Size"),
            Col::Status => t.s("col-status", "Status"),
        };
        let mut class =
            String::from(if self.large { "ds-ex-list ds-ex-list--icons" } else { "ds-ex-list ds-ex-list--details" });
        if over.is_some() && over == target.as_deref() {
            class.push_str(" ds-drop-over");
        }
        // The rename box's own keys are not the list's.
        let listens = if self.renaming.is_some() {
            None
        } else {
            Some(
                "arrowup arrowdown arrowleft arrowright home end enter delete f2 space backspace ctrl+a ctrl+c ctrl+x ctrl+v",
            )
        };
        let anchor = self.anchor.as_ref().filter(|a| items.iter().any(|i| &i.key == *a));
        html! {
            div id={ "ds-ex-list-" (at.win.id) } class=(class) data-drop=[target] role="listbox"
                aria-multiselectable="true" aria-label=(label) tabindex=(if items.is_empty() { "0" } else { "-1" })
                data-drag=(at.act(Msg::Clear(Drag::default()))) data-drag-all
                data-context=(at.act(Msg::Context(None, Pos::asked())))
                data-listen=[listens] data-keydown=(at.act(Msg::Key("$key".into()))) {
                @if !self.large {
                    div class="ds-ex-head" data-key="head" role="presentation" {
                        @for (col, id) in COLS {
                            @let on = self.sort.0 == col;
                            button type="button"
                                class={ "ds-ex-col ds-ex-col--" (id) (if on { " ds-ex-col--on" } else { "" }) }
                                data-do=(at.act(Msg::Sort(col)))
                                aria-label=(t.with("sort-by", "Sort by {{col}}", &[("col", &id)])) {
                                (col_name(col))
                                @if on { span aria-hidden="true" { (if self.sort.1 { " ▴" } else { " ▾" }) } }
                            }
                        }
                    }
                }
                @for (i, item) in items.iter().enumerate() {
                    @let selected = self.selected.contains(&item.key);
                    @let drop = item.drop();
                    @let mut class = String::from("ds-ex-item");
                    div id={ (at.win.id) "-" (item.key) } data-key=(item.key) role="option"
                        aria-selected=(if selected { "true" } else { "false" })
                        tabindex=(if anchor == Some(&item.key) || anchor.is_none() && i == 0 { "0" } else { "-1" })
                        class=({
                            if selected { class.push_str(" ds-ex-item--sel"); }
                            if cut.is_some_and(|c| item.node.as_ref().is_some_and(|n| c.ids.contains(&n.id))) {
                                class.push_str(" ds-ex-item--cut");
                            }
                            if over.is_some() && over == drop.as_deref() { class.push_str(" ds-drop-over"); }
                            class
                        })
                        data-drop=[drop.as_deref()]
                        data-drag=(at.act(Msg::Drag(item.key.clone(), Drag::default()))) data-drag-all
                        data-do=(at.act(Msg::Click(item.key.clone())))
                        data-twice=(at.act(Msg::Open(item.key.clone())))
                        data-context=(at.act(Msg::Context(Some(item.key.clone()), Pos::asked()))) {
                        (drawn(item.icon, if self.large { 48 } else { 18 }, item.node.as_ref().is_some_and(|n| n.kind == Kind::Shortcut)))
                        @if let Some((_, name)) = self.renaming.as_ref().filter(|r| r.0 == item.key) {
                            input id={ "ds-ex-rename-" (at.win.id) } class="ds-rename" value=(name)
                                aria-label=(t.s("rename", "Rename"))
                                data-input=(at.act(Msg::RenameText("$value".into())))
                                data-listen="enter escape" data-keydown=(at.act(Msg::RenameKey("$key".into())));
                        } @else {
                            span class="ds-ex-name" { (item.name) }
                        }
                        @if !self.large {
                            span class="ds-ex-cell ds-ex-col--date" { (item.date) }
                            span class="ds-ex-cell ds-ex-col--type" { (item.kind) }
                            span class="ds-ex-cell ds-ex-col--size" { (item.size) }
                            span class="ds-ex-cell ds-ex-col--status" { (item.status) }
                        }
                    }
                }
                @if items.is_empty() {
                    p class="ds-ex-empty" data-key="empty" {
                        @if self.query.is_empty() {
                            (t.s("folder-empty", "This folder is empty."))
                        } @else {
                            (t.s("search-none", "No items match your search."))
                        }
                    }
                }
            }
        }
    }

    fn details(&self, at: &At<Msg>, items: &[Item]) -> Html {
        let t = at.t;
        let picked: Vec<&Item> = items.iter().filter(|i| self.selected.contains(&i.key)).collect();
        html! {
            div class="ds-ex-details" aria-live="polite" {
                @if let [one] = picked.as_slice() {
                    (icon(one.icon, 40))
                    div {
                        strong { (one.name) }
                        span {
                            @let parts: Vec<&str> = [&one.kind, &one.size, &one.date]
                                .into_iter()
                                .filter(|p| !p.is_empty())
                                .map(String::as_str)
                                .collect();
                            (parts.join(" · "))
                            @if let Some(x) = one.title.as_ref().filter(|x| !x.hook.is_empty()) { " — " (x.hook) }
                        }
                        @if !one.status.is_empty() { span { (one.status) } }
                    }
                } @else if picked.is_empty() {
                    span { (t.count("n-items", "{{count}} item", "{{count}} items", items.len() as i64)) }
                } @else {
                    span { (t.count("n-selected", "{{count}} item selected", "{{count}} items selected", picked.len() as i64)) }
                }
            }
        }
    }
}
