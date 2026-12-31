//! The Start menu (`os/StartMenu7.tsx`): pinned and all programs, the search over programs, files and the watch list,
//! the places on the right, and the ways to leave.

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::icons::icon;
use super::msg::{End, Menu, Msg, Pos};
use super::taskbar::glyph;
use super::titles::app_title;
use super::view::user_tile;
use crate::engine::apps::{AppId, DEFS, Group};
use crate::engine::os::params;
use crate::engine::vfs::{self, RECYCLE};

const PINNED: [AppId; 9] = [
    AppId::Welcome,
    AppId::Planner,
    AppId::Calendar,
    AppId::Messenger,
    AppId::Player,
    AppId::Ie,
    AppId::Paint,
    AppId::Solitaire,
    AppId::Minesweeper,
];

#[derive(Default)]
pub struct Start {
    pub query: String,
    pub all: bool,
    pub hover: Option<String>,
    /// The result or program the arrows are on.
    pub at: usize,
}

struct Found {
    label: String,
    sub: Option<&'static str>,
    icon: &'static str,
    then: Msg,
}

fn program(desk: &Desk, app: AppId) -> Found {
    let then = Msg::Open(app, Default::default(), None);
    Found { label: app_title(desk.words(), app).to_owned(), sub: None, icon: app.def().icon, then }
}

fn found(desk: &Desk, query: &str) -> Vec<Found> {
    let t = desk.words();
    let q = query.trim().to_lowercase();
    let mut out: Vec<Found> = DEFS
        .iter()
        .filter(|d| d.group != Group::None && app_title(t, d.id).to_lowercase().contains(&q))
        .map(|d| program(desk, d.id))
        .collect();
    let files = desk
        .os
        .vfs
        .values()
        .filter(|n| n.parent.as_deref().is_some_and(|p| p != RECYCLE) && n.name.to_lowercase().contains(&q));
    out.extend(files.take(8).map(|n| Found {
        label: n.name.clone(),
        sub: Some(t.s("search-file", "File")),
        icon: desk.icon_of(n),
        then: desk.open_node(n),
    }));
    let state = &desk.book.state;
    let titles = state.all_titles().into_iter().filter(|x| x.title.to_lowercase().contains(&q));
    out.extend(titles.take(8).map(|x| Found {
        sub: Some(t.s("search-title", "Watch list")),
        icon: if state.is_watched(&x) {
            "film-watched"
        } else if x.kind == "series" {
            "series"
        } else {
            "film"
        },
        then: Msg::Open(AppId::Properties, params(&[("title", &x.id)]), None),
        label: x.title,
    }));
    out
}

/// What the list shows, in order.
fn list(start: &Start, desk: &Desk) -> Vec<Found> {
    if !start.query.trim().is_empty() {
        return found(desk, &start.query);
    }
    if !start.all {
        return PINNED.iter().map(|&a| program(desk, a)).collect();
    }
    groups().iter().flat_map(|g| in_group(*g)).map(|a| program(desk, a)).collect()
}

fn groups() -> [Group; 4] {
    [Group::Dunesday, Group::Accessories, Group::Games, Group::System]
}

fn in_group(group: Group) -> impl Iterator<Item = AppId> {
    DEFS.iter().filter(move |d| d.group == group || group == Group::Dunesday && d.group == Group::Pinned).map(|d| d.id)
}

impl Start {
    /// A key in the search box or the menu. A message is what was chosen.
    pub fn key(&mut self, key: &str, desk: &Desk) -> Option<Msg> {
        let all = list(self, desk);
        match key {
            "arrowdown" => self.at = (self.at + 1) % all.len().max(1),
            "arrowup" => self.at = (self.at + all.len().max(1) - 1) % all.len().max(1),
            "enter" => return all.into_iter().nth(self.at).map(|f| f.then),
            _ => {}
        }
        None
    }

    pub fn view(&self, desk: &Desk) -> Html {
        let t = desk.words();
        let name = desk.name();
        let rows = list(self, desk);
        let searching = !self.query.trim().is_empty();
        let row = |i: usize, f: &Found, size: u32, sub: bool| {
            html! {
                button type="button" class={ (if sub { "ds-sm-item ds-sm-item--sub" } else { "ds-sm-item" }) }
                    data-cursor[i == self.at] data-do=(kit::act(&Msg::Launch(Box::new(copy(&f.then))))) {
                    (icon(f.icon, size))
                    span { (f.label) @if let Some(s) = f.sub { small { (s) } } }
                }
            }
        };
        let open = |app: AppId, path: &str| {
            let params = if path.is_empty() { Default::default() } else { params(&[("path", path)]) };
            Msg::Open(app, params, None)
        };
        let right: [(&str, &str, &str, Msg); 10] = [
            ("home", &name, "folder-user", open(AppId::Explorer, vfs::HOME)),
            ("docs", t.s("documents", "Documents"), "folder-docs", open(AppId::Explorer, vfs::DOCUMENTS)),
            ("pics", t.s("pictures", "Pictures"), "folder-pics", open(AppId::Explorer, vfs::PICTURES)),
            ("music", t.s("music", "Music"), "folder-music", open(AppId::Explorer, vfs::MUSIC)),
            (
                "videos",
                t.s("videos-watchlist", "Videos (watch list)"),
                "folder-videos",
                open(AppId::Explorer, vfs::VIDEOS),
            ),
            ("computer", t.s("computer", "Computer"), "computer", open(AppId::Explorer, vfs::ROOT)),
            ("control", t.s("control-panel", "Control Panel"), "personalize", open(AppId::Personalize, "")),
            ("taskmgr", t.s("app-taskmgr", "Windows Task Manager"), "taskmgr", open(AppId::Taskmgr, "")),
            ("help", t.s("help", "Help and Support"), "question", open(AppId::About, "")),
            ("run", t.s("run", "Run…"), "run", open(AppId::Run, "")),
        ];
        let group_name = |g| match g {
            Group::Accessories => t.s("group-accessories", "Accessories"),
            Group::Games => t.s("group-games", "Games"),
            Group::System => t.s("group-system", "System Tools"),
            _ => "Dunesday",
        };
        html! {
            div class={ (if desk.compact() { "ds-sm ds-sm--compact" } else { "ds-sm" }) } data-key="start" role="dialog"
                aria-label=(t.s("start", "Start")) data-down=(kit::act(&Msg::Noop)) data-listen="escape arrowup arrowdown"
                data-keydown=(kit::act(&Msg::StartKey("$key".into()))) {
                div class="ds-sm-left" {
                    div class="ds-sm-list" {
                        @if searching && rows.is_empty() {
                            p class="ds-sm-empty" { (t.s("search-none", "No items match your search.")) }
                        } @else if !searching && self.all {
                            @let mut i = 0;
                            @for g in groups() {
                                div class="ds-sm-group" {
                                    p class="ds-sm-groupname" { (icon("folder", 18)) " " (group_name(g)) }
                                    @for app in in_group(g) {
                                        (row({ i += 1; i - 1 }, &program(desk, app), 20, true))
                                    }
                                }
                            }
                        } @else {
                            @for (i, f) in rows.iter().enumerate() {
                                (row(i, f, if searching { 28 } else { 32 }, false))
                            }
                        }
                    }
                    @if !searching {
                        button type="button" class="ds-sm-item ds-sm-all"
                            aria-expanded=(if self.all { "true" } else { "false" }) data-do=(kit::act(&Msg::AllPrograms)) {
                            @if self.all {
                                "◀ " (t.s("back", "Back"))
                            } @else {
                                (t.s("all-programs", "All Programs")) (glyph("m9 18 6-6-6-6", 14))
                            }
                        }
                    }
                    label class="ds-sm-search" {
                        span class="ds-sr-only" { (t.s("search-start", "Search programs and files")) }
                        input type="search" value=(self.query) placeholder=(t.s("search-start", "Search programs and files"))
                            data-input=(kit::act(&Msg::Query("$value".into())))
                            data-listen="enter arrowup arrowdown escape"
                            data-keydown=(kit::act(&Msg::StartKey("$key".into())));
                        (glyph("M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zm10 2-4.3-4.3", 14))
                    }
                }
                div class="ds-sm-right" {
                    div class="ds-sm-pic" aria-hidden="true" {
                        @match right.iter().find(|r| Some(r.0) == self.hover.as_deref() && r.0 != "home") {
                            Some(r) => span class="ds-usertile ds-sm-picicon" style="width:56px;height:56px" { (icon(r.2, 44)) },
                            None => (user_tile(desk.image(), 56, "")),
                        }
                    }
                    div class="ds-sm-links" {
                        @for (key, label, _, then) in &right {
                            button type="button"
                                class={ (if *key == "home" { "ds-sm-item ds-sm-link ds-sm-link--bold" } else { "ds-sm-item ds-sm-link" }) }
                                data-over=(kit::act(&Msg::Hover(Some((*key).to_owned()))))
                                data-out=(kit::act(&Msg::Hover(None)))
                                data-do=(kit::act(&Msg::Launch(Box::new(copy(then))))) { (label) }
                        }
                    }
                    div class="ds-sm-power" {
                        button type="button" class="ds-sm-shutdown"
                            data-do=(kit::act(&Msg::Launch(Box::new(Msg::Leave(End::Shutdown))))) {
                            (t.s("power-shutdown", "Shut down"))
                        }
                        button type="button" class="ds-sm-shutarrow" aria-haspopup="menu"
                            aria-label=(t.s("power-options", "Shut down options"))
                            data-do=(kit::act(&Msg::Context(Menu::Leave,
                                Pos([if desk.compact() { desk.width - 40.0 } else { 370.0 }, desk.desk_height() - 8.0])))) {
                            (glyph("m9 18 6-6-6-6", 14))
                        }
                    }
                }
            }
        }
    }
}

/// A message once more, through the JSON it is written as.
fn copy(msg: &Msg) -> Msg {
    kit::json::read(&kit::act(msg)).unwrap_or(Msg::Noop)
}
