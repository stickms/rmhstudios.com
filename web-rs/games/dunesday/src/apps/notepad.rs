//! Notepad (`NotepadApp.tsx`): the sandbox's text files. New, Open and Exit ask before work that is not saved is lost.

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

use super::field;
use crate::engine::vfs::{self, DESKTOP, DOCUMENTS, HOME, Kind, New, Vfs};
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::is_text;
use crate::ui::dom;
use crate::ui::icons::icon;
use crate::ui::msg::Entry;
use crate::ui::sfx::Sfx;

const FOLDERS: [&str; 3] = [DOCUMENTS, DESKTOP, HOME];

/// What follows once the text is saved, or given up.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Then {
    Nothing,
    New,
    Open,
    Exit,
}

enum Modal {
    SaveAs { folder: String, name: String, then: Then },
    Open { pick: Option<String> },
    Unsaved { then: Then },
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    Caret(String),
    Menu(String),
    New,
    Open,
    Save,
    SaveAs,
    Exit,
    Find,
    SelectAll,
    TimeDate,
    Wrap,
    Font(u8),
    Status,
    Key(String),
    FindText(String),
    FindNext,
    CancelFind,
    /// Picks from one place to another, once the field is on the page.
    Select(usize, usize),
    SaveChanges,
    Discard,
    Cancel,
    Folder(String),
    Name(String),
    Submit,
    SelectName,
    Pick(String),
    OpenPicked,
    OpenFile(String),
}

pub struct Notepad {
    file: Option<String>,
    text: String,
    saved: String,
    wrap: bool,
    status: bool,
    font: u8,
    modal: Option<Modal>,
    caret: (usize, usize),
    find: Option<String>,
    /// Counts the texts put in by the program: each gets a new field, for a field keeps what was typed in it.
    made: u32,
}

/// Line and column, from one, of a place counted in UTF-16 units.
fn line_col(text: &str, at: usize) -> (usize, usize) {
    let (mut seen, mut line, mut col) = (0, 1, 1);
    for c in text.chars() {
        if seen >= at {
            break;
        }
        seen += c.len_utf16();
        if c == '\n' {
            (line, col) = (line + 1, 1);
        } else if c != '\r' {
            col += c.len_utf16();
        }
    }
    (line, col)
}

fn units(text: &str) -> Vec<u16> {
    let small = |c: char| c.to_lowercase().next().unwrap_or(c);
    text.chars().map(small).collect::<String>().encode_utf16().collect()
}

/// Where `needle` next is, from `from` and then from the start, whatever the case.
fn find(text: &str, needle: &str, from: usize) -> Option<usize> {
    let (text, needle) = (units(text), units(needle));
    let at = |from: usize| {
        (from..=text.len().checked_sub(needle.len())?).find(|&i| text[i..i + needle.len()] == needle[..])
    };
    at(from).or_else(|| at(0))
}

fn has_ending(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn text_files(files: &Vfs) -> Vec<&vfs::Node> {
    FOLDERS.iter().flat_map(|f| vfs::children(files, f).into_iter().filter(|n| is_text(n))).collect()
}

impl Notepad {
    fn area(ctx: &Ctx<Msg>) -> String {
        format!("ds-np-area-{}", ctx.win)
    }

    fn name(&self, files: &Vfs, untitled: &str) -> String {
        self.file.as_ref().and_then(|f| files.get(f)).map_or(untitled, |n| &n.name).to_owned()
    }

    fn retitle(&self, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let name = self.name(&ctx.desk.os.vfs, t.s("np-untitled", "Untitled"));
        let dirty = if self.text == self.saved { "" } else { "*" };
        let title = t.with("np-title", "{{dirty}}{{name}} - Notepad", &[("name", &name), ("dirty", &dirty)]);
        ctx.title(title.into_owned());
    }

    fn put(&mut self, text: String) {
        self.text = text;
        self.made += 1;
        self.caret = (1, 1);
    }

    fn open_file(&mut self, id: &str, files: &Vfs) {
        let Some(node) = files.get(id) else { return };
        let content = node.content.clone().unwrap_or_default();
        (self.file, self.saved, self.modal) = (Some(node.id.clone()), content.clone(), None);
        self.put(content);
    }

    fn follow(&mut self, then: Then, ctx: &mut Ctx<Msg>) {
        match then {
            Then::Nothing => {}
            Then::New => {
                (self.file, self.saved) = (None, String::new());
                self.put(String::new());
            }
            Then::Open => {
                let pick = text_files(&ctx.desk.os.vfs).first().map(|n| n.id.clone());
                self.modal = Some(Modal::Open { pick });
            }
            Then::Exit => ctx.close(),
        }
    }

    fn guard(&mut self, then: Then, ctx: &mut Ctx<Msg>) {
        if self.text == self.saved {
            self.follow(then, ctx);
        } else {
            self.modal = Some(Modal::Unsaved { then });
        }
    }

    fn save_as(&mut self, then: Then, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let name = self.name(&ctx.desk.os.vfs, t.s("np-default-name", "Untitled.txt"));
        self.modal = Some(Modal::SaveAs { folder: DOCUMENTS.to_owned(), name, then });
        ctx.later(0.0, Msg::SelectName);
    }

    fn save(&mut self, then: Then, ctx: &mut Ctx<Msg>) {
        let Some(id) = self.file.clone().filter(|f| ctx.desk.os.vfs.contains_key(f)) else {
            return self.save_as(then, ctx);
        };
        if let Err(error) = vfs::write(&mut ctx.desk.os.vfs, &id, self.text.clone(), ctx.desk.now) {
            return ctx.message("error", None, &error.message);
        }
        self.saved.clone_from(&self.text);
        ctx.sfx(Sfx::Tick);
        self.follow(then, ctx);
    }

    /// The Save As box was sent.
    fn create(&mut self, ctx: &mut Ctx<Msg>) {
        let Some(Modal::SaveAs { folder, name, then }) = &self.modal else { return };
        let (folder, wanted, then) = (folder.clone(), name.trim().to_owned(), *then);
        if wanted.is_empty() {
            return;
        }
        let wanted = if has_ending(&wanted) { wanted } else { [&wanted, ".txt"].concat() };
        let (files, ids) = ctx.desk.files();
        let name = vfs::unique_name(files, &folder, &wanted, None);
        let new = New { name, kind: Kind::File, content: Some(self.text.clone()), target: None };
        match vfs::create(files, &folder, new, ids) {
            Ok(id) => {
                (self.file, self.modal) = (Some(id), None);
                self.saved.clone_from(&self.text);
                ctx.sfx(Sfx::Tick);
                self.follow(then, ctx);
            }
            Err(error) => ctx.message("error", None, &error.message),
        }
    }

    fn find_next(&mut self, ctx: &mut Ctx<Msg>) {
        let Some(needle) = self.find.clone().filter(|n| !n.is_empty()) else { return };
        let shown = self.text.replace("\r\n", "\n");
        let area = Self::area(ctx);
        let from = field::selection(&area).map_or(0, |s| s.1);
        match find(&shown, &needle, from) {
            Some(at) => {
                let end = at + needle.encode_utf16().count();
                self.caret = line_col(&shown, at);
                field::select(&area, at, end);
            }
            None => {
                let t = ctx.desk.words();
                let text = t.with("np-not-found", "Cannot find “{{q}}”", &[("q", &needle)]);
                ctx.message("info", None, &text);
            }
        }
    }

    fn time_date(&mut self, ctx: &mut Ctx<Msg>) {
        let stamp = dom::date_text(ctx.desk.now, &[("timeStyle", "short"), ("dateStyle", "short")]);
        // The field counts a line's end as one.
        let shown: Vec<u16> = self.text.replace("\r\n", "\n").encode_utf16().collect();
        let (from, to) = field::selection(&Self::area(ctx)).unwrap_or((shown.len(), shown.len()));
        let (from, to) = (from.min(shown.len()), to.min(shown.len()));
        let mut next: Vec<u16> = shown[..from].to_vec();
        next.extend(stamp.encode_utf16());
        let at = next.len();
        next.extend_from_slice(&shown[to..]);
        self.put(String::from_utf16_lossy(&next));
        self.caret = line_col(&self.text, at);
        ctx.later(0.0, Msg::Select(at, at));
    }

    fn menu(&self, which: &str, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let item = |label: &str, then: Msg, hint: &str| Entry {
            label: label.to_owned(),
            then: ctx.act(then),
            hint: hint.to_owned(),
            ..Entry::default()
        };
        let items = match which {
            "file" => vec![
                item(t.s("np-new", "New"), Msg::New, "Ctrl+N"),
                item(t.s("np-open", "Open…"), Msg::Open, "Ctrl+O"),
                item(t.s("np-save", "Save"), Msg::Save, "Ctrl+S"),
                item(t.s("np-saveas", "Save As…"), Msg::SaveAs, ""),
                Entry::default(),
                item(t.s("np-exit", "Exit"), Msg::Exit, ""),
            ],
            "edit" => vec![
                item(t.s("np-find", "Find…"), Msg::Find, "Ctrl+F"),
                item(t.s("np-selectall", "Select All"), Msg::SelectAll, "Ctrl+A"),
                item(t.s("np-timedate", "Time/Date"), Msg::TimeDate, "F5"),
            ],
            "format" => {
                let size = |key: &str, english: &'static str, px: u8| Entry {
                    checked: Some(self.font == px),
                    ..item(t.s(key, english), Msg::Font(px), "")
                };
                vec![
                    Entry { checked: Some(self.wrap), ..item(t.s("np-wrap", "Word Wrap"), Msg::Wrap, "") },
                    Entry::default(),
                    size("np-font-small", "Small text", 13),
                    size("np-font-medium", "Medium text", 15),
                    size("np-font-large", "Large text", 19),
                ]
            }
            _ => vec![Entry {
                checked: Some(self.status),
                ..item(t.s("np-statusbar", "Status Bar"), Msg::Status, "")
            }],
        };
        let at = field::rect(&format!("ds-np-{which}-{}", ctx.win)).map_or([0.0; 2], |r| [r[0], r[2]]);
        ctx.menu(which, items, at);
    }

    fn modal_view(&self, at: &At<Msg>, modal: &Modal) -> Html {
        let t = at.t;
        let files = &at.desk.os.vfs;
        let cancel = html! {
            button type="button" class="ds-btn7" data-do=(at.act(Msg::Cancel)) { (t.s("cancel", "Cancel")) }
        };
        match modal {
            Modal::Unsaved { .. } => {
                let name = self.name(files, t.s("np-untitled", "Untitled"));
                html! {
                    div class="ds-modal7" data-key="unsaved" role="alertdialog" aria-modal="true" aria-label="Notepad" {
                        div class="ds-modal7-box" {
                            div class="ds-modal7-msg" {
                                (icon("warning", 32))
                                p { (t.with("np-unsaved", "Do you want to save changes to {{name}}?", &[("name", &name)])) }
                            }
                            div class="ds-dialog-foot" {
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::SaveChanges)) {
                                    (t.s("np-save", "Save"))
                                }
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::Discard)) {
                                    (t.s("np-dont-save", "Don’t Save"))
                                }
                                (cancel)
                            }
                        }
                    }
                }
            }
            Modal::SaveAs { folder, name, .. } => html! {
                div class="ds-modal7" data-key="saveas" role="dialog" aria-modal="true" aria-label=(t.s("np-saveas", "Save As…")) {
                    form class="ds-modal7-box" data-submit=(at.act(Msg::Submit)) {
                        label class="ds-modal7-field" {
                            (t.s("np-save-in", "Save in:"))
                            select class="ds-field7" value=(folder) data-input=(at.act(Msg::Folder("$value".into()))) {
                                @for f in FOLDERS {
                                    option value=(f) selected[f == folder] { (files.get(f).map_or(f, |n| &n.name)) }
                                }
                            }
                        }
                        label class="ds-modal7-field" {
                            (t.s("np-file-name", "File name:"))
                            input id={ "ds-np-name-" (at.win.id) } class="ds-field7" value=(name)
                                data-input=(at.act(Msg::Name("$value".into())))
                                data-listen="escape" data-keydown=(at.act(Msg::Cancel));
                        }
                        div class="ds-dialog-foot" {
                            button type="submit" class="ds-btn7" disabled[name.trim().is_empty()] { (t.s("np-save", "Save")) }
                            (cancel)
                        }
                    }
                }
            },
            Modal::Open { pick } => {
                let all = text_files(files);
                html! {
                    div class="ds-modal7" data-key="open" role="dialog" aria-modal="true" aria-label=(t.s("np-open", "Open…")) {
                        div class="ds-modal7-box" {
                            @if all.is_empty() {
                                p { (t.s("np-no-files", "No text documents in Documents, Desktop or your user folder yet.")) }
                            } @else {
                                ul class="ds-modal7-list" role="listbox" aria-label=(t.s("np-text-files", "Text documents")) {
                                    @for f in &all {
                                        @let on = pick.as_deref() == Some(f.id.as_str());
                                        li data-key=(f.id) role="option" aria-selected=(if on { "true" } else { "false" })
                                            tabindex=(if on { "0" } else { "-1" })
                                            data-do=(at.act(Msg::Pick(f.id.clone())))
                                            data-twice=(at.act(Msg::OpenFile(f.id.clone())))
                                            data-listen="enter" data-keydown=(at.act(Msg::OpenFile(f.id.clone()))) {
                                            (icon("txt", 18))
                                            span { (f.name) }
                                            small { (f.parent.as_ref().and_then(|p| files.get(p)).map_or("", |p| &p.name)) }
                                        }
                                    }
                                }
                            }
                            div class="ds-dialog-foot" {
                                button type="button" class="ds-btn7" disabled[pick.is_none()] data-do=(at.act(Msg::OpenPicked)) {
                                    (t.s("np-open-btn", "Open"))
                                }
                                (cancel)
                            }
                        }
                    }
                }
            }
        }
    }
}

impl App for Notepad {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let file = ctx.param("file");
        let text = file.as_ref().and_then(|f| ctx.desk.os.vfs.get(f)).and_then(|n| n.content.clone()).unwrap_or_default();
        let this = Self {
            file,
            saved: text.clone(),
            text,
            wrap: true,
            status: true,
            font: 15,
            modal: None,
            caret: (1, 1),
            find: None,
            made: 0,
        };
        field::watch_fields();
        this.retitle(ctx);
        this
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Typed(text) => {
                self.text = text;
                let at = field::selection(&Self::area(ctx)).map_or_else(|| self.text.encode_utf16().count(), |s| s.0);
                self.caret = line_col(&self.text, at);
            }
            Msg::Caret(_) => {
                if let Some((at, _)) = field::selection(&Self::area(ctx)) {
                    self.caret = line_col(&self.text.replace("\r\n", "\n"), at);
                }
            }
            Msg::Menu(which) => self.menu(&which, ctx),
            Msg::New => self.guard(Then::New, ctx),
            Msg::Open => self.guard(Then::Open, ctx),
            Msg::Save => self.save(Then::Nothing, ctx),
            Msg::SaveAs => self.save_as(Then::Nothing, ctx),
            Msg::Exit => self.guard(Then::Exit, ctx),
            Msg::Find => {
                self.find = Some(String::new());
                ctx.focus(".ds-os-win--active .ds-np-find input");
            }
            Msg::SelectAll => {
                let area = Self::area(ctx);
                field::select(&area, 0, self.text.encode_utf16().count());
            }
            Msg::TimeDate => self.time_date(ctx),
            Msg::Wrap => self.wrap = !self.wrap,
            Msg::Font(px) => self.font = px,
            Msg::Status => self.status = !self.status,
            Msg::Key(key) => match key.as_str() {
                "f5" => self.time_date(ctx),
                "ctrl+s" => self.save(Then::Nothing, ctx),
                "ctrl+o" => self.guard(Then::Open, ctx),
                "ctrl+f" => self.update(Msg::Find, ctx),
                "f3" => self.find_next(ctx),
                _ => {}
            },
            Msg::FindText(text) => self.find = Some(text),
            Msg::FindNext => self.find_next(ctx),
            Msg::CancelFind => self.find = None,
            Msg::Select(from, to) => field::select(&Self::area(ctx), from, to),
            Msg::SaveChanges => {
                if let Some(Modal::Unsaved { then }) = self.modal.take() {
                    self.save(then, ctx);
                }
            }
            Msg::Discard => {
                if let Some(Modal::Unsaved { then }) = self.modal.take() {
                    self.follow(then, ctx);
                }
            }
            Msg::Cancel => self.modal = None,
            Msg::Folder(to) => {
                if let Some(Modal::SaveAs { folder, .. }) = &mut self.modal {
                    *folder = to;
                }
            }
            Msg::Name(to) => {
                if let Some(Modal::SaveAs { name, .. }) = &mut self.modal {
                    *name = to;
                }
            }
            Msg::Submit => self.create(ctx),
            Msg::SelectName => {
                if let Some(Modal::SaveAs { name, .. }) = &self.modal {
                    let dot = name.rfind('.').filter(|&i| i > 0).unwrap_or(name.len());
                    let end = name[..dot].encode_utf16().count();
                    field::select(&format!("ds-np-name-{}", ctx.win), 0, end);
                }
            }
            Msg::Pick(id) => {
                if let Some(Modal::Open { pick }) = &mut self.modal {
                    *pick = Some(id);
                }
            }
            Msg::OpenPicked => {
                if let Some(Modal::Open { pick: Some(id) }) = &self.modal {
                    let id = id.clone();
                    self.open_file(&id, &ctx.desk.os.vfs);
                }
            }
            Msg::OpenFile(id) => self.open_file(&id, &ctx.desk.os.vfs),
        }
        self.retitle(ctx);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let files = &at.desk.os.vfs;
        let style = format!(
            "font-size:{}px;white-space:{};overflow-x:{}",
            self.font,
            if self.wrap { "pre-wrap" } else { "pre" },
            if self.wrap { "hidden" } else { "auto" },
        );
        // A field's markup drops a line's end that it begins with.
        let spare = if self.text.starts_with(['\n', '\r']) { "\n" } else { "" };
        let listens = if self.find.as_ref().is_some_and(|f| !f.is_empty()) {
            "f5 ctrl+s ctrl+o ctrl+f f3"
        } else {
            "f5 ctrl+s ctrl+o ctrl+f"
        };
        let menu = |which: &str, key: &str, english: &'static str| {
            html! {
                button type="button" role="menuitem" aria-haspopup="menu" id={ "ds-np-" (which) "-" (at.win.id) }
                    data-do=(at.act(Msg::Menu(which.to_owned()))) { (t.s(key, english)) }
            }
        };
        html! {
            div class="ds-np" {
                div class="ds-menubar7" role="menubar" aria-label=(t.s("np-menubar", "Notepad menu")) {
                    (menu("file", "np-m-file", "File"))
                    (menu("edit", "np-m-edit", "Edit"))
                    (menu("format", "np-m-format", "Format"))
                    (menu("view", "np-m-view", "View"))
                }
                @if let Some(needle) = &self.find {
                    form class="ds-np-find" data-key="find" data-submit=(at.act(Msg::FindNext)) {
                        label {
                            (t.s("np-find-what", "Find what:"))
                            input class="ds-field7" value=(needle) data-input=(at.act(Msg::FindText("$value".into())))
                                data-listen="escape" data-keydown=(at.act(Msg::CancelFind));
                        }
                        button type="submit" class="ds-btn7" disabled[needle.is_empty()] { (t.s("np-find-next", "Find Next")) }
                        button type="button" class="ds-btn7" data-do=(at.act(Msg::CancelFind)) { (t.s("cancel", "Cancel")) }
                    }
                }
                textarea id={ "ds-np-area-" (at.win.id) } data-key={ "text" (self.made) } data-caret class="ds-np-text"
                    style=(style) spellcheck="false" aria-label=(t.s("np-area", "Text editor"))
                    data-input=(at.act(Msg::Typed("$value".into())))
                    data-change=(at.act(Msg::Caret("$value".into())))
                    data-do=(at.act(Msg::Caret(String::new())))
                    data-listen=(listens) data-keydown=(at.act(Msg::Key("$key".into()))) {
                    (spare) (self.text)
                }
                @if self.status {
                    div class="ds-np-status" data-key="status" {
                        span { (self.file.as_ref().and_then(|f| files.get(f)).map_or("", |n| &n.name)) }
                        span {
                            (t.with("np-caret", "Ln {{line}}, Col {{col}}", &[("line", &self.caret.0), ("col", &self.caret.1)]))
                        }
                    }
                }
                @if let Some(modal) = &self.modal {
                    (self.modal_view(at, modal))
                }
            }
        }
    }
}
