//! What the desktop and every app share: the plan, the files and windows, who is logged on, and the verbs on them
//! (`DunesdayProvider`, `actions.ts`, `dnd.ts`, `nodeIcon.ts`).

use std::collections::BTreeMap;

use kit::cx::User;
use kit::{Cx, T, use_t};

use super::msg::{Drag, Msg};
use super::sfx::Sfx;
use super::sync::Sync;
use crate::engine::apps::AppId;
use crate::engine::os::{Os, Params, TASKBAR_H, params};
use crate::engine::state::Book;
use crate::engine::vfs::{self, Ids, Kind, Node, Vfs};

pub struct Balloon {
    pub id: u32,
    pub title: String,
    pub body: String,
}

/// What is dragged across the desktop.
#[derive(Clone, Debug)]
pub enum Payload {
    Nodes(Vec<String>),
    /// Titles of the watch list: the Recycle Bin leaves them out of the plan, Videos brings them back.
    Titles(Vec<String>),
}

pub struct Ghost {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub over: Option<String>,
}

pub struct Desk {
    /// The plan and all that follows from it. Change `book.state`; the rest follows.
    pub book: Book,
    pub os: Os,
    pub user: Option<User>,
    pub muted: bool,
    pub sync: Sync,
    /// `Date.now()` as the message began.
    pub now: f64,
    pub width: f64,
    pub height: f64,
    pub balloons: Vec<Balloon>,
    serial: u32,
    pub(crate) saved: BTreeMap<&'static str, String>,
    pub ghost: Option<Ghost>,
    /// Where a drag began, while it has not moved.
    press: Option<(f64, f64)>,
    ids: Ids,
}

impl Desk {
    pub(crate) fn new(book: Book, os: Os, user: Option<User>, now: f64, seed: i32) -> Self {
        Self {
            book,
            os,
            user,
            muted: false,
            sync: Sync::default(),
            now,
            width: 1280.0,
            height: 800.0,
            balloons: Vec::new(),
            serial: 0,
            saved: BTreeMap::new(),
            ghost: None,
            press: None,
            ids: Ids { now, counter: 0, seed },
        }
    }

    pub fn words(&self) -> T {
        use_t("c-dunesday")
    }

    /// A phone-sized screen: every window fills it.
    pub fn compact(&self) -> bool {
        self.width <= 759.0 || self.height <= 499.0
    }

    /// The height windows have: all but the taskbar.
    pub fn desk_height(&self) -> f64 {
        self.height - TASKBAR_H
    }

    /// The name of whoever is logged on.
    pub fn name(&self) -> String {
        let name = self.user.as_ref().and_then(|u| u.name.as_deref()).map(str::trim).filter(|n| !n.is_empty());
        name.unwrap_or_else(|| self.words().s("guest", "Guest")).chars().take(40).collect()
    }

    pub fn image(&self) -> Option<&str> {
        self.user.as_ref()?.image.as_deref()
    }

    /// `C:\Users\<this>`.
    pub fn folder_name(&self) -> String {
        let name: String = self.name().chars().filter(|c| !"\\/:*?\"<>|.".contains(*c)).collect();
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() { "User".to_owned() } else { name }
    }

    /// Where new files get their names; give it to the `engine::vfs` calls that make nodes.
    pub fn ids(&mut self) -> &mut Ids {
        self.ids.now = self.now;
        &mut self.ids
    }

    /// The files and the names for new ones, at once.
    pub fn files(&mut self) -> (&mut Vfs, &mut Ids) {
        self.ids.now = self.now;
        (&mut self.os.vfs, &mut self.ids)
    }

    pub fn play(&mut self, cx: &mut Cx<Msg>, sfx: Sfx) {
        if !self.muted {
            cx.play(sfx.sounds());
        }
    }

    pub fn notify(&mut self, cx: &mut Cx<Msg>, title: String, body: String) {
        self.serial += 1;
        self.balloons.push(Balloon { id: self.serial, title, body });
        if self.balloons.len() > 3 {
            self.balloons.remove(0);
        }
        cx.later(6000.0, Msg::Dismiss(self.serial));
    }

    /// What double-clicking a node does: the app and its params, or what to say.
    pub fn opener(&self, node: &Node) -> Result<(AppId, Params), String> {
        let t = self.words();
        let cannot = || {
            t.with(
                "cannot-open",
                "Windows can’t open “{{name}}”. There is no program on this computer for this type of file.",
                &[("name", &node.name)],
            )
            .into_owned()
        };
        if node.kind == Kind::Folder {
            return Ok((AppId::Explorer, params(&[("path", &node.id)])));
        }
        if let Some(target) = node.target.as_deref().filter(|_| node.kind == Kind::Shortcut) {
            if let Some(app) = target.strip_prefix("app:") {
                return AppId::of(app).map(|app| (app, Params::new())).ok_or_else(cannot);
            }
            let lower = target.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                return Ok((AppId::Ie, params(&[("url", target)])));
            }
        }
        if is_image(node) {
            return Ok((AppId::Photos, params(&[("file", &node.id)])));
        }
        if is_text(node) {
            return Ok((AppId::Notepad, params(&[("file", &node.id)])));
        }
        Err(cannot())
    }

    /// `opener` as a desktop message.
    pub fn open_node(&self, node: &Node) -> Msg {
        match self.opener(node) {
            Ok((app, params)) => Msg::Open(app, params, None),
            Err(text) => Msg::Open(AppId::Dialog, params(&[("text", &text), ("icon", "warning")]), None),
        }
    }

    /// Follows a `data-drag` of something that can be dropped (`beginDrag`): shows it under the pointer once it has
    /// moved, and on release says where it went, as the `data-drop` under it. None for a plain press, and until then.
    /// The caller does what is its own, and hands the rest to [`Desk::drop_on`].
    pub fn dragging(&mut self, drag: &Drag, label: &str) -> Option<String> {
        match drag.phase.as_str() {
            "down" => {
                self.press = Some((drag.x(), drag.y()));
                self.ghost = None;
            }
            "move" => {
                let (x, y) = self.press?;
                if self.ghost.is_some() || (drag.x() - x).hypot(drag.y() - y) >= 6.0 {
                    let (x, y, over) = (drag.x(), drag.y(), drag.over.clone());
                    self.ghost = Some(Ghost { label: label.to_owned(), x, y, over });
                }
            }
            _ => {
                self.press = None;
                self.ghost.take()?;
                return drag.over.clone();
            }
        }
        None
    }

    /// The default drop: onto `recycle`, `desktop`, `videos` or `folder:<id>`. An error is what to say.
    pub fn drop_on(&mut self, cx: &mut Cx<Msg>, payload: &Payload, target: &str) -> Result<(), String> {
        let folder = match target {
            "desktop" => Some(vfs::DESKTOP),
            "recycle" => Some(vfs::RECYCLE),
            "videos" => Some(vfs::VIDEOS),
            other => other.strip_prefix("folder:"),
        };
        let Some(folder) = folder else { return Ok(()) };
        match payload {
            Payload::Titles(ids) => {
                let ids = ids.iter().map(String::as_str);
                if folder == vfs::RECYCLE {
                    self.book.state.set_included(ids, false);
                    self.play(cx, Sfx::Pop);
                } else if folder == vfs::VIDEOS {
                    self.book.state.set_included(ids, true);
                    self.play(cx, Sfx::Bloop);
                }
            }
            Payload::Nodes(ids) => {
                for id in ids.iter().filter(|&id| id != folder) {
                    let done = if folder == vfs::RECYCLE {
                        vfs::recycle(&mut self.os.vfs, id)
                    } else {
                        vfs::move_to(&mut self.os.vfs, id, folder, self.now)
                    };
                    done.map_err(|e| e.message)?;
                }
                if !ids.is_empty() {
                    self.play(cx, if folder == vfs::RECYCLE { Sfx::Pop } else { Sfx::Tick });
                }
            }
        }
        Ok(())
    }

    pub fn icon_of(&self, node: &Node) -> &'static str {
        match node.id.as_str() {
            vfs::ROOT => return "computer",
            vfs::DRIVE => return "drive",
            vfs::DOCUMENTS => return "folder-docs",
            vfs::PICTURES => return "folder-pics",
            vfs::MUSIC => return "folder-music",
            vfs::VIDEOS => return "folder-videos",
            vfs::DOWNLOADS => return "folder-downloads",
            vfs::HOME => return "folder-user",
            vfs::DESKTOP => return "folder",
            vfs::RECYCLE => {
                let full = !vfs::children(&self.os.vfs, vfs::RECYCLE).is_empty();
                return if full { "recycle-full" } else { "recycle-empty" };
            }
            _ => {}
        }
        match node.kind {
            Kind::Folder => "folder",
            Kind::Shortcut => match node.target.as_deref().and_then(|t| t.strip_prefix("app:")) {
                Some(app) => AppId::of(app).map_or("file", |a| a.def().icon),
                None => "ie",
            },
            Kind::File if is_image(node) => "image",
            Kind::File if matches!(vfs::ext(&node.name).as_str(), "txt" | "log" | "ini" | "md") => "txt",
            Kind::File => "file",
        }
    }
}

pub fn is_image(node: &Node) -> bool {
    node.kind == Kind::File
        && matches!(vfs::ext(&node.name).as_str(), "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp")
}

pub fn is_text(node: &Node) -> bool {
    node.kind == Kind::File && matches!(vfs::ext(&node.name).as_str(), "txt" | "log" | "ini" | "md" | "")
}
