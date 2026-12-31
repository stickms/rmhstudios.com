//! The desktop surface (`os/Desktop.tsx`): icons on a grid that are picked, dragged, renamed and recycled.

use std::collections::{BTreeMap, BTreeSet};

use kit::{Cx, Html};
use maud::html;

use super::desk::{Desk, Payload};
use super::icons::drawn;
use super::menu::Popup;
use super::msg::{Drag, Menu, Msg, Pos, Pref};
use super::sfx::Sfx;
use crate::engine::apps::AppId;
use crate::engine::os::{Cell, Clipboard, Params, params};
use crate::engine::vfs::{self, DESKTOP, Kind, New, RECYCLE, ROOT};

const MARGIN: f64 = 8.0;

/// What of the desktop lasts no longer than the page.
#[derive(Default)]
pub struct Icons {
    pub selected: BTreeSet<String>,
    focus: Option<String>,
    /// The icon being renamed and what its box says.
    renaming: Option<(String, String)>,
    /// The rubber band: where it began, and its left, top, width and height.
    band: Option<((f64, f64), [f64; 4])>,
}

fn cell(desk: &Desk) -> (f64, f64, u32) {
    let size = if desk.compact() { "large" } else { desk.os.prefs.icon_size.as_str() };
    match size {
        "small" => (76.0, 80.0, 36),
        "large" => (112.0, 124.0, 64),
        _ => (88.0, 96.0, 48),
    }
}

fn rows(desk: &Desk) -> i64 {
    (((desk.desk_height() - MARGIN * 2.0) / cell(desk).1).floor() as i64).max(1)
}

/// Computer, the Recycle Bin, then what the Desktop folder holds.
fn ids(desk: &Desk) -> Vec<String> {
    let inside = vfs::children(&desk.os.vfs, DESKTOP).into_iter().map(|n| n.id.clone());
    [ROOT.to_owned(), RECYCLE.to_owned()].into_iter().chain(inside).collect()
}

/// Stored cells first, then the gaps, column by column.
fn placed(desk: &Desk, ids: &[String]) -> BTreeMap<String, Cell> {
    let rows = rows(desk);
    let mut taken = BTreeSet::new();
    let mut out = BTreeMap::new();
    if !desk.os.prefs.auto_arrange && !desk.compact() {
        for id in ids {
            if let Some(&p) = desk.os.icon_pos.get(id).filter(|p| p.row < rows)
                && taken.insert((p.col, p.row))
            {
                out.insert(id.clone(), p);
            }
        }
    }
    let (mut col, mut row) = (0, 0);
    for id in ids {
        if out.contains_key(id) {
            continue;
        }
        while taken.contains(&(col, row)) {
            row += 1;
            if row >= rows {
                (col, row) = (col + 1, 0);
            }
        }
        out.insert(id.clone(), Cell { col, row });
        taken.insert((col, row));
    }
    out
}

fn name(desk: &Desk, id: &str) -> String {
    let t = desk.words();
    match id {
        ROOT => t.s("computer", "Computer").to_owned(),
        RECYCLE => t.s("recycle-bin", "Recycle Bin").to_owned(),
        _ => desk.os.vfs.get(id).map(|n| n.name.clone()).unwrap_or_default(),
    }
}

fn say(desk: &mut Desk, cx: &mut Cx<Msg>, title: Option<&str>, text: &str) {
    let key = desk.now.to_string();
    let params = params(&[("text", text), ("icon", "error"), ("key", &key)]);
    cx.later(0.0, Msg::Open(AppId::Dialog, params, title.map(str::to_owned)));
}

impl Icons {
    pub fn open(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, id: &str) -> Option<Msg> {
        desk.play(cx, Sfx::Tick);
        if id == ROOT || id == RECYCLE {
            return Some(Msg::Open(AppId::Explorer, params(&[("path", id)]), None));
        }
        desk.os.vfs.get(id).map(|node| desk.open_node(node))
    }

    fn recycle(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, all: Vec<String>) {
        let mut any = false;
        for id in all.iter().filter(|id| *id != ROOT && *id != RECYCLE) {
            match vfs::recycle(&mut desk.os.vfs, id) {
                Ok(()) => any = true,
                Err(e) => return say(desk, cx, None, &e.message),
            }
        }
        if any {
            desk.play(cx, Sfx::Pop);
        }
        self.selected.clear();
    }

    fn rename(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, id: &str) {
        let name = name(desk, id);
        self.renaming = Some((id.to_owned(), name));
        cx.focus(".ds-rename");
    }

    pub fn commit_rename(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>) {
        let Some((id, new)) = self.renaming.take() else { return };
        if desk.os.vfs.get(&id).is_none_or(|n| n.name == new.trim()) {
            return;
        }
        if let Err(e) = vfs::rename(&mut desk.os.vfs, &id, &new, desk.now) {
            let title = desk.words().s("rename", "Rename");
            say(desk, cx, Some(title), &e.message);
        }
    }

    pub fn rename_text(&mut self, text: String) {
        if let Some((_, old)) = &mut self.renaming {
            *old = text;
        }
    }

    pub fn rename_key(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, key: &str) {
        match key {
            "enter" => self.commit_rename(desk, cx),
            _ => self.renaming = None,
        }
    }

    /// A press on an icon: pick it, drag it, and on a touch screen open it.
    pub fn drag(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, id: &str, drag: &Drag) -> Option<Msg> {
        let system = id == ROOT || id == RECYCLE;
        if drag.phase == "down" {
            self.commit_rename(desk, cx);
            desk.os.focus(None);
            self.focus = Some(id.to_owned());
            if drag.ctrl {
                if !self.selected.remove(id) {
                    self.selected.insert(id.to_owned());
                }
            } else if !self.selected.contains(id) {
                self.selected = [id.to_owned()].into();
            }
        }
        let mut dragged: Vec<String> = self.selected.iter().filter(|i| *i != ROOT && *i != RECYCLE).cloned().collect();
        if dragged.is_empty() || system {
            dragged = vec![id.to_owned()];
        }
        let label = if self.selected.len() > 1 {
            desk.words().count("n-items", "{{count}} item", "{{count}} items", self.selected.len() as i64).into_owned()
        } else {
            name(desk, id)
        };
        let moved = desk.ghost.is_some();
        let over = desk.dragging(drag, &label);
        if drag.phase != "up" {
            return None;
        }
        if !moved {
            return if drag.touch { self.open(desk, cx, id) } else { None };
        }
        let over = over?;
        if over == "desktop" || system && over == "recycle" {
            // Rearranged: the icons go to the cell they were let go on.
            let (w, h, _) = cell(desk);
            let col = (((drag.x() - MARGIN) / w).floor() as i64).max(0);
            let rows = rows(desk);
            let row = (((drag.y() - MARGIN) / h).floor() as i64).clamp(0, rows - 1);
            for (i, id) in dragged.iter().enumerate() {
                desk.os.icon_pos.insert(id.clone(), Cell { col, row: (row + i as i64).min(rows - 1) });
            }
            desk.os.prefs.auto_arrange = false;
        } else if !system && let Err(text) = desk.drop_on(cx, &Payload::Nodes(dragged), &over) {
            say(desk, cx, None, &text);
        }
        None
    }

    /// A press on the empty desktop draws a rubber band.
    pub fn band(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, drag: &Drag) {
        match drag.phase.as_str() {
            "down" => {
                self.commit_rename(desk, cx);
                desk.os.focus(None);
                self.selected.clear();
                self.band = Some(((drag.x(), drag.y()), [0.0; 4]));
            }
            "move" => {
                let Some(((sx, sy), rect)) = &mut self.band else { return };
                let (x, y) = (drag.x(), drag.y());
                let now = [sx.min(x), sy.min(y), (x - *sx).abs(), (y - *sy).abs()];
                if now[2] < 4.0 && now[3] < 4.0 {
                    return;
                }
                *rect = now;
                let (w, h, _) = cell(desk);
                let all = ids(desk);
                self.selected = placed(desk, &all)
                    .into_iter()
                    .filter(|(_, p)| {
                        let (ix, iy) = (MARGIN + p.col as f64 * w, MARGIN + p.row as f64 * h);
                        ix < now[0] + now[2] && ix + w > now[0] && iy < now[1] + now[3] && iy + h > now[1]
                    })
                    .map(|(id, _)| id)
                    .collect();
            }
            _ => self.band = None,
        }
    }

    pub fn key(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, key: &str, popup: &mut Option<Popup>) -> Option<Msg> {
        if self.renaming.is_some() {
            return None;
        }
        let all = ids(desk);
        let current = self.focus.clone().filter(|id| all.contains(id)).unwrap_or_else(|| all[0].clone());
        let cells = placed(desk, &all);
        let here = cells.get(&current).copied()?;
        let step = match key {
            "arrowup" => Some((0, -1)),
            "arrowdown" => Some((0, 1)),
            "arrowleft" => Some((-1, 0)),
            "arrowright" => Some((1, 0)),
            _ => None,
        };
        if let Some((dc, dr)) = step {
            let next = all
                .iter()
                .filter_map(|id| {
                    let q = cells.get(id)?;
                    let (dx, dy) = (q.col - here.col, q.row - here.row);
                    let wrong = dc != 0 && dx.signum() != dc || dr != 0 && dy.signum() != dr || dx == 0 && dy == 0;
                    let score = if dc != 0 { dx.abs() * 10 + dy.abs() } else { dy.abs() * 10 + dx.abs() };
                    (!wrong).then_some((score, id))
                })
                .min_by_key(|(score, _)| *score);
            if let Some((_, id)) = next {
                self.focus = Some(id.clone());
                self.selected = [id.clone()].into();
                cx.focus(".ds-dicon[tabindex=\"0\"]");
            }
            return None;
        }
        match key {
            "enter" => return self.open(desk, cx, &current),
            "delete" => {
                let chosen =
                    if self.selected.is_empty() { vec![current] } else { self.selected.iter().cloned().collect() };
                self.recycle(desk, cx, chosen);
            }
            "f2" if current != ROOT && current != RECYCLE => self.rename(desk, cx, &current),
            "contextmenu" | "shift+f10" => {
                let (w, h, _) = cell(desk);
                let (x, y) = (MARGIN + (here.col + 1) as f64 * w, MARGIN + here.row as f64 * h);
                let chosen: Vec<String> = self.selected.iter().cloned().collect();
                *popup = Some(Popup::new(desk, &Menu::Desk(Some(current)), x, y, false, &chosen));
                cx.focus(".ds-menu7-item[tabindex=\"0\"]");
            }
            "ctrl+a" => self.selected = all.into_iter().collect(),
            _ => {}
        }
        None
    }

    /// The context menus' verbs.
    pub fn set(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, pref: Pref) -> Option<Msg> {
        match pref {
            Pref::Cut(all) => desk.os.clipboard = Some(clipboard(true, &all)),
            Pref::Copy(all) => desk.os.clipboard = Some(clipboard(false, &all)),
            Pref::Delete(all) => {
                let all = all.split('\n').map(str::to_owned).collect();
                self.recycle(desk, cx, all);
            }
            Pref::Rename(id) => self.rename(desk, cx, &id),
            Pref::Paste => self.paste(desk, cx),
            Pref::NewFolder => self.create(desk, cx, Kind::Folder),
            Pref::NewText => self.create(desk, cx, Kind::File),
            Pref::Properties(id) => {
                if id == ROOT {
                    return Some(Msg::Open(AppId::About, Params::new(), None));
                }
                let t = desk.words();
                let mut text = name(desk, &id);
                if desk.os.vfs.get(&id).is_some_and(|n| n.is_folder()) {
                    text = [&text, "\n", t.s("type-folder", "File folder")].concat();
                }
                let title = t.s("ctx-properties", "Properties").to_owned();
                let params = params(&[("text", &text), ("icon", "info")]);
                return Some(Msg::Open(AppId::Dialog, params, Some(title)));
            }
            _ => {}
        }
        None
    }

    fn create(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>, kind: Kind) {
        let t = desk.words();
        let new = if kind == Kind::Folder {
            New { name: t.s("new-folder", "New folder").to_owned(), kind, ..New::default() }
        } else {
            let name = t.s("new-txt", "New Text Document.txt").to_owned();
            New { name, kind, content: Some(String::new()), target: None }
        };
        let (files, ids) = desk.files();
        match vfs::create(files, DESKTOP, new, ids) {
            Ok(id) => {
                self.selected = [id.clone()].into();
                self.rename(desk, cx, &id);
            }
            Err(e) => say(desk, cx, None, &e.message),
        }
    }

    fn paste(&mut self, desk: &mut Desk, cx: &mut Cx<Msg>) {
        let Some(held) = desk.os.clipboard.clone() else { return };
        let now = desk.now;
        for id in held.ids.iter() {
            if !desk.os.vfs.contains_key(id) {
                continue;
            }
            let (files, ids) = desk.files();
            let done = if held.cut {
                vfs::move_to(files, id, DESKTOP, now)
            } else {
                vfs::copy(files, id, DESKTOP, ids).map(drop)
            };
            if let Err(e) = done {
                return say(desk, cx, None, &e.message);
            }
        }
        if held.cut {
            desk.os.clipboard = None;
        }
    }

    pub fn view(&self, desk: &Desk) -> Html {
        let t = desk.words();
        let (w, h, size) = cell(desk);
        let size = if desk.compact() { 56 } else { size };
        let all = ids(desk);
        let cells = placed(desk, &all);
        let focus = self.focus.as_ref().filter(|id| all.contains(id)).unwrap_or(&all[0]);
        let kind = if desk.compact() { "large" } else { desk.os.prefs.icon_size.as_str() };
        let over = desk.ghost.as_ref().and_then(|g| g.over.as_deref());
        let held = desk.os.clipboard.as_ref().filter(|c| c.cut);
        html! {
            div class={ "ds-desk-surface ds-desk-surface--" (kind) } data-key="surface" role="listbox"
                aria-multiselectable="true" aria-label=(t.s("desktop", "Desktop"))
                data-drag=(kit::act(&Msg::Band(Drag::default()))) data-drag-all
                data-context=(kit::act(&Msg::Context(Menu::Desk(None), Pos::asked())))
                data-listen="arrowup arrowdown arrowleft arrowright enter delete f2 contextmenu shift+f10 ctrl+a"
                data-keydown=(kit::act(&Msg::DeskKey("$key".into()))) {
                @for id in &all {
                    @let p = cells[id];
                    @let node = desk.os.vfs.get(id);
                    @let drop = if id == RECYCLE {
                        Some("recycle".to_owned())
                    } else if id != ROOT && node.is_some_and(vfs::Node::is_folder) {
                        Some(["folder:", id].concat())
                    } else {
                        None
                    };
                    @let mut class = String::from("ds-dicon");
                    @let selected = self.selected.contains(id);
                    button type="button" id={ "ds-icon-" (id) } data-key=(id) role="option"
                        aria-selected=(if selected { "true" } else { "false" })
                        tabindex=(if id == focus { "0" } else { "-1" })
                        class=({
                            if selected { class.push_str(" ds-dicon--sel"); }
                            if held.is_some_and(|c| c.ids.contains(id)) { class.push_str(" ds-dicon--cut"); }
                            if over.is_some() && over == drop.as_deref() { class.push_str(" ds-drop-over"); }
                            class
                        })
                        style={
                            "left:" (MARGIN + p.col as f64 * w) "px;top:" (MARGIN + p.row as f64 * h)
                            "px;width:" (w - 4.0) "px"
                        }
                        data-drop=[drop.as_deref()]
                        data-drag=(kit::act(&Msg::IconDrag(id.clone(), Drag::default()))) data-drag-all
                        data-twice=(kit::act(&Msg::IconOpen(id.clone())))
                        data-context=(kit::act(&Msg::Context(Menu::Desk(Some(id.clone())), Pos::asked()))) {
                        @let glyph = match id.as_str() {
                            ROOT => "computer",
                            _ => node.map_or("recycle-empty", |n| desk.icon_of(n)),
                        };
                        (drawn(glyph, size, node.is_some_and(|n| n.kind == Kind::Shortcut)))
                        @if let Some((_, text)) = self.renaming.as_ref().filter(|(r, _)| r == id) {
                            input class="ds-rename" value=(text) aria-label=(t.s("rename", "Rename"))
                                data-down=(kit::act(&Msg::Noop))
                                data-input=(kit::act(&Msg::RenameText("$value".into())))
                                data-listen="enter escape"
                                data-keydown=(kit::act(&Msg::RenameKey("$key".into())));
                        } @else {
                            span class="ds-dicon-label" { (name(desk, id)) }
                        }
                    }
                }
                @if let Some((_, [x, y, bw, bh])) = self.band {
                    div class="ds-band" aria-hidden="true" data-key="band"
                        style={ "left:" (kit::js::short(x)) "px;top:" (kit::js::short(y)) "px;width:" (kit::js::short(bw)) "px;height:" (kit::js::short(bh)) "px" } {}
                }
            }
        }
    }
}

fn clipboard(cut: bool, all: &str) -> Clipboard {
    Clipboard { cut, ids: all.split('\n').map(str::to_owned).collect() }
}
