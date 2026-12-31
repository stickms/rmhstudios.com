//! Every file that is another than the game's, line by line (`DiffView.tsx`).

use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::project::Status;
use tf2_hud::project::diff::{Kind, Line, count, lines_of, with_context};
use tf2_hud::project::paths::is_text;
use tf2_ui::{Btn, Choice, Hue, Kind as Look, Select, Size, empty_note, icons, panel_head, pill, t};

use crate::Msg as All;
use crate::core::Core;
use crate::files::{Kept, One, Twice};

const MOST_ROWS: usize = 2500;
/// Rows that are drawn at first, and as many more each time their end comes near.
const PART: usize = 200;
const LIST: &str = "changed-file";

pub struct Diff {
    picked: Option<String>,
    whole: bool,
    shown: usize,
    twice: Twice,
    made: Kept<(One<str>, One<str>, bool, usize), Made>,
}

impl Default for Diff {
    fn default() -> Self {
        Self { picked: None, whole: false, shown: PART, twice: Twice::default(), made: Kept::default() }
    }
}

struct Made {
    rows: Html,
    added: usize,
    removed: usize,
    /// Of all rows there are.
    count: usize,
    /// The first line that is another, from 1.
    first: usize,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Pick(String),
    Whole(bool),
    /// The game's own file is wanted.
    Want(String),
    More,
    /// A line of the file, by its number.
    Line(String, usize),
    /// Shows a line in the code pane.
    Go(String, usize),
    Revert(String),
}

fn on(msg: Msg) -> String {
    act(&All::Diff(msg))
}

/// Where a line begins, in bytes. The first is 1.
fn start_of(text: &str, line: usize) -> usize {
    match line.checked_sub(2) {
        Some(nth) => text.match_indices('\n').nth(nth).map_or(0, |(at, _)| at + 1),
        None => 0,
    }
}

fn row(line: &Line, path: &str) -> Html {
    let (look, sign) = match line.kind {
        Kind::Add => (Some("tf2hud-diff-add"), "+"),
        Kind::Del => (Some("tf2hud-diff-del"), "−"),
        Kind::Eq => (None, " "),
    };
    html! {
        tr class=[look] data-do=[line.new_line.map(|new| on(Msg::Line(path.to_owned(), new)))] {
            td class="w-10 px-1 text-end text-app-text-dim select-none" { @if let Some(old) = line.old_line { (old) } }
            td class="w-10 px-1 text-end text-app-text-dim select-none" { @if let Some(new) = line.new_line { (new) } }
            td class="px-2 whitespace-pre text-app-text" { span class="text-app-text-dim select-none" { (sign) } (line.text) }
        }
    }
}

fn make(old: &str, new: &str, path: &str, whole: bool, shown: usize) -> Made {
    let lines = lines_of(old, new);
    let (added, removed) = count(&lines);
    let rows = if whole { lines.iter().copied().map(Some).collect() } else { with_context(&lines, 3) };
    let first = lines.iter().position(|line| line.kind != Kind::Eq).unwrap_or_default();
    let html = html! {
        @for line in rows.iter().take(shown.min(MOST_ROWS)) {
            @match line {
                Some(line) => { (row(line, path)) }
                None => { tr { td colspan="3" class="bg-(--tf2-panel) px-3 py-0.5 text-center text-[11px] text-app-text-dim" { "⋯" } } }
            }
        }
    };
    let first = lines.iter().skip(first).find_map(|line| line.new_line).unwrap_or(1);
    Made { rows: html, added, removed, count: rows.len(), first }
}

impl Diff {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Pick(path) => (self.picked, self.shown, core.menu) = (Some(path), PART, None),
            Msg::Whole(whole) => (self.whole, self.shown) = (whole, PART),
            Msg::Want(path) => core.want(cx, [path.as_str()]),
            Msg::More => self.shown += PART,
            Msg::Line(path, line) => {
                if self.twice.press(&line.to_string(), cx.now) {
                    self.update(Msg::Go(path, line), core, cx);
                }
            }
            Msg::Go(path, line) => {
                let at = core.text(&path).map_or(0, |text| start_of(&text, line));
                core.jump(cx, &path, at);
            }
            Msg::Revert(path) => core.revert(cx, &path),
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let changed = core.project.overlay.changed(core.index());
        let find = |path: Option<&str>| changed.iter().find(|(had, _)| Some(&**had) == path);
        let shown = find(self.picked.as_deref()).or_else(|| find(core.active.as_deref())).or(changed.first());
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (panel_head(t.s("changes", "Changes"), html! {
                    @if shown.is_some() {
                        (Btn { kind: Look::Ghost, size: Size::Xs, icon: Some(icons::UNDO_2), text: t.s("revert-all", "Revert all"), press: act(&All::RevertAll), ..Btn::default() }.html())
                    }
                }))
                @if let Some((path, status)) = shown { (self.file(core, &changed, path, *status)) } @else {
                    (empty_note(t.s("no-changes-yet", "No changes from the TF2 Default HUD yet.")))
                }
            }
        }
    }

    fn file(&self, core: &Core, changed: &[(Rc<str>, Status)], path: &Rc<str>, status: Status) -> Html {
        let t = t();
        let old = if status == Status::Added { Some(Rc::from("")) } else { core.base.text(path).cloned() };
        let made = old.filter(|_| is_text(path)).map(|old| {
            let new = core.project.overlay.file(path).and_then(|file| file.as_text()).cloned();
            let key = (One(Some(old).filter(|old| !old.is_empty())), One(new), self.whole, self.shown);
            self.made.get(key, |(old, new, ..)| {
                make(
                    old.0.as_deref().unwrap_or_default(),
                    new.0.as_deref().unwrap_or_default(),
                    path,
                    self.whole,
                    self.shown,
                )
            })
        });
        let labels: Vec<String> = changed
            .iter()
            .map(|(path, status)| {
                let letter = match status {
                    Status::Modified => "M · ",
                    Status::Added => "A · ",
                    Status::Deleted => "D · ",
                    Status::Unchanged => "U · ",
                };
                [letter, path].concat()
            })
            .collect();
        let choices = changed.iter().zip(&labels).map(|((had, _), label)| Choice {
            label,
            pick: on(Msg::Pick(had.to_string())),
            on: had == path,
            group: "",
        });
        let own = || path.to_string();
        html! {
            div class="flex flex-wrap items-center gap-2 border-b border-app-border px-3 py-2" {
                (Select {
                    id: LIST, label: t.s("changed-file", "Changed file"), open: core.menu.as_deref() == Some(LIST),
                    toggle: act(&All::Menu(LIST.into())), close: act(&All::Close), choices: choices.collect(), class: "h-8 min-w-0 flex-1", off: false,
                }.html())
                @if let Some(made) = &made {
                    span class="flex gap-1 text-[11px] font-semibold" {
                        (pill(Hue::Success, &["+", &made.added.to_string()].concat()))
                        (pill(Hue::Danger, &["−", &made.removed.to_string()].concat()))
                    }
                    @if status != Status::Deleted {
                        (Btn { kind: Look::Ghost, size: Size::Xs, icon: Some(icons::FILE_TEXT), text: t.s("open", "Open"), press: on(Msg::Go(own(), made.first)), ..Btn::default() }.html())
                    }
                }
                (Btn { kind: Look::Ghost, size: Size::Xs, icon: Some(icons::UNDO_2), text: t.s("revert-file", "Revert"), press: on(Msg::Revert(own())), ..Btn::default() }.html())
                label class="flex items-center gap-1.5 text-[11px] text-app-text-muted pointer-coarse:min-h-11 pointer-coarse:text-xs" {
                    input type="checkbox" checked[self.whole] data-change=(on(Msg::Whole(!self.whole)));
                    (t.s("whole-file", "Whole file"))
                }
            }
            div data-key=(path) class="min-h-0 flex-1 overflow-auto bg-app-bg-subtle font-mono text-[12px] leading-5" {
                @if !is_text(path) {
                    (empty_note(t.s("binary-changed", "Binary file — changed.")))
                } @else if let Some(made) = &made {
                    table class="arrive w-full border-collapse" { tbody { (made.rows) } }
                    @if self.shown < made.count.min(MOST_ROWS) {
                        div data-key=(self.shown) data-seen=(on(Msg::More)) class="h-px" {}
                    } @else if made.count > MOST_ROWS {
                        p class="px-3 py-2 text-center text-[11px] text-app-text-dim" {
                            (t.count("diff-truncated", "Showing the first {{n}} row.", "Showing the first {{n}} rows.", MOST_ROWS as i64).replace("{{n}}", &kit::number(MOST_ROWS as f64)))
                        }
                    }
                } @else {
                    div data-seen=(on(Msg::Want(own()))) { (empty_note(t.s("loading", "Loading…"))) }
                }
            }
        }
    }
}
