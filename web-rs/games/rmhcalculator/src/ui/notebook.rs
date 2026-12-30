//! The Notebook panel (`NotebookTab.tsx`): one calculation on each line, computed on the device, and the member's
//! saved notebooks. No model is called here.

use kit::{Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::html::{self as ui, Size, Variant, button, caps, icon, icon_button};
use super::sci::marks;
use super::{App, Dialog, Msg as Up};
use crate::engine::js;
use crate::engine::notebook::{Line, evaluate};

const PATH: &str = "/api/calc-notebooks";
const STARTER: &str = "# Notebook - one calculation per line\nrent = $1,450 / 3\n5 ft in cm\n20% of 150\nrent * 12";
const MIN_ROWS: usize = 12;
const PRINT_MS: f64 = 500.0;

#[derive(Debug, Clone, Deserialize)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Default)]
struct Open {
    id: Option<String>,
    title: String,
    body: String,
}

#[derive(Default)]
pub struct Notebooks {
    saved: Vec<Row>,
    failed: bool,
    /// Until the member picks, edits or starts one, the tab shows their newest.
    picked: Option<Open>,
    dirty: bool,
    busy: bool,
    /// What each row last printed, for the document it was.
    printed: (u32, Vec<String>),
    prints: Vec<u32>,
    feed: u32,
    generation: u32,
    caret: usize,
    status: Option<(usize, String)>,
    typing: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Msg {
    Listed(u16, String),
    Retry,
    Pick(String),
    Title(String),
    Body(String),
    Caret(String),
    New,
    Save,
    Delete,
    Saved(u16, String, Option<String>, String, String),
    Deleted(String, u16),
    Print(u32),
}

fn up(msg: Msg) -> Up {
    Up::Note(msg)
}

pub fn fetch(cx: &mut Cx<Up>) {
    cx.get(PATH, |a| up(Msg::Listed(a.status, a.text)));
}

impl Notebooks {
    fn open(&self) -> Open {
        if let Some(picked) = &self.picked {
            return picked.clone();
        }
        match self.saved.first() {
            Some(row) => Open { id: Some(row.id.clone()), title: row.title.clone(), body: row.body.clone() },
            None => Open { id: None, title: String::new(), body: STARTER.to_owned() },
        }
    }

    /// Which document is shown: the print never compares one with another.
    fn document(&self) -> String {
        format!("{}:{}", self.generation, self.open().id.unwrap_or_default())
    }

    /// Looks again after the typing rests.
    fn settle(&mut self, cx: &mut Cx<Up>) {
        self.typing += 1;
        cx.later(PRINT_MS, up(Msg::Print(self.typing)));
    }

    fn print(&mut self, still: bool) {
        let results = evaluate(&self.open().body);
        let shown: Vec<String> = results
            .iter()
            .map(|r| match r {
                Line::Ok { text } => format!("={text}"),
                Line::Error { message } => format!("!{message}"),
                Line::Empty => String::new(),
            })
            .collect();
        self.status = match results.get(self.caret) {
            Some(Line::Error { message }) => Some((self.caret + 1, message.clone())),
            _ => None,
        };
        let document = self.generation * 1000 + self.saved.len() as u32;
        let (of, last) = std::mem::replace(&mut self.printed, (document, shown.clone()));
        // A notebook just opened or started: its values are simply there.
        if of != document {
            self.prints.clear();
            return;
        }
        let changed: Vec<bool> = results
            .iter()
            .enumerate()
            .map(|(i, r)| matches!(r, Line::Ok { .. }) && last.get(i) != shown.get(i))
            .collect();
        if !changed.contains(&true) || still {
            return;
        }
        self.prints = changed
            .iter()
            .enumerate()
            .map(|(i, changed)| self.prints.get(i).copied().unwrap_or_default() + u32::from(*changed))
            .collect();
        self.feed += 1;
    }

    fn save(&mut self, cx: &mut Cx<Up>) {
        if self.busy || !self.dirty {
            return;
        }
        let nb = self.open();
        let title = js::trim(&nb.title);
        let title = if title.is_empty() { use_t("f-tools").s("calc-untitled", "Untitled notebook") } else { title };
        #[derive(Serialize)]
        struct Body<'a> {
            title: &'a str,
            body: &'a str,
        }
        let body = Body { title, body: &nb.body };
        let (id, title, text) = (nb.id.clone(), title.to_owned(), nb.body.clone());
        let then = move |a: kit::Answer| up(Msg::Saved(a.status, a.text, id, title, text));
        self.busy = true;
        match &nb.id {
            Some(id) => cx.send("PUT", &[PATH, "/", id].concat(), Some(&body), then),
            None => cx.send("POST", PATH, Some(&body), then),
        }
    }
}

pub fn delete(app: &mut App, cx: &mut Cx<Up>) {
    let notes = &mut app.notes;
    let Some(id) = notes.open().id else { return };
    notes.busy = true;
    let path = [PATH, "/", &id].concat();
    cx.send("DELETE", &path, None::<&()>, move |a| up(Msg::Deleted(id, a.status)));
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Up>) {
    let still = app.still;
    let f = use_t("f-tools");
    let n = &mut app.notes;
    match msg {
        Msg::Listed(status, text) => {
            #[derive(Deserialize)]
            struct List {
                notebooks: Vec<Row>,
            }
            match (kit::Answer { status, text }).found::<List>() {
                Some(list) => {
                    n.saved = list.notebooks;
                    n.failed = false;
                    n.settle(cx);
                }
                None => n.failed = true,
            }
        }
        Msg::Retry => {
            n.failed = false;
            fetch(cx);
        }
        Msg::Pick(id) => {
            if let Some(row) = n.saved.iter().find(|row| row.id == id) {
                n.picked = Some(Open { id: Some(row.id.clone()), title: row.title.clone(), body: row.body.clone() });
                n.dirty = false;
                n.generation += 1;
                n.settle(cx);
            }
        }
        Msg::Title(title) => {
            n.picked = Some(Open { title, ..n.open() });
            n.dirty = true;
        }
        Msg::Body(body) => {
            n.picked = Some(Open { body, ..n.open() });
            n.dirty = true;
            n.settle(cx);
        }
        Msg::Caret(at) => {
            let at: usize = at.parse().unwrap_or_default();
            let line = n.open().body.encode_utf16().take(at).filter(|unit| *unit == 10).count();
            if line != n.caret {
                n.caret = line;
                n.settle(cx);
            }
        }
        Msg::New => {
            n.picked = Some(Open::default());
            n.dirty = false;
            n.generation += 1;
            n.settle(cx);
        }
        Msg::Save => n.save(cx),
        Msg::Delete => {
            if n.open().id.is_some() && !n.busy {
                app.dialog = Some(Dialog::DeleteNotebook);
            }
        }
        Msg::Saved(status, text, id, title, body) => {
            n.busy = false;
            #[derive(Deserialize)]
            struct Made {
                #[serde(default)]
                id: Option<String>,
                #[serde(default)]
                error: Option<String>,
            }
            let answer = kit::Answer { status, text };
            let made: Option<Made> = kit::json::read(&answer.text);
            if answer.ok() {
                let id = id.or_else(|| made.and_then(|m| m.id));
                // What was typed while it saved stays, and is still to be saved.
                let now = n.open();
                let same = now.body == body && js::trim(&now.title) == js::trim(&title)
                    || js::trim(&now.title).is_empty() && now.body == body;
                n.picked = Some(if same { Open { id, title, body } } else { Open { id, ..now } });
                n.dirty = !same;
                fetch(cx);
                app.toast(f.s("calc-saved", "Notebook saved"), false, cx);
            } else {
                let words =
                    made.and_then(|m| m.error).unwrap_or_else(|| f.s("calc-save-failed", "Could not save").to_owned());
                app.toast(words, true, cx);
            }
        }
        Msg::Deleted(id, status) => {
            n.busy = false;
            if (200..300).contains(&status) {
                n.saved.retain(|row| row.id != id);
                n.picked = Some(match n.saved.first() {
                    Some(row) => Open { id: Some(row.id.clone()), title: row.title.clone(), body: row.body.clone() },
                    None => Open::default(),
                });
                n.dirty = false;
                n.generation += 1;
                n.settle(cx);
                fetch(cx);
            } else {
                app.toast(f.s("calc-delete-failed", "Could not delete"), true, cx);
            }
        }
        Msg::Print(n_) => {
            if n_ == n.typing {
                n.print(still);
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let n = &app.notes;
    let f = use_t("f-tools");
    let nb = n.open();
    let results = evaluate(&nb.body);
    let rows = nb.body.split('\n').count().max(MIN_ROWS);
    let document = n.document();
    html! {
        section class="rmhcalc-paper rmhcalc-nb" data-arrive=[app.arrival.then_some("")] {
            (marks())
            div class="rmhcalc-nb__head" {
                span class="relative block rmhcalc-nb__pick-box" data-slot="select-control" {
                    select data-slot="select" class={ (ui::SELECT) " rmhcalc-nb__pick" } aria-label=(f.s("calc-pick", "Choose a notebook"))
                        data-value=(nb.id.as_deref().unwrap_or_default()) data-change=(act(&up(Msg::Pick("$value".into())))) {
                        @if nb.id.is_none() { option value="" selected { (f.s("calc-unsaved", "Unsaved notebook")) } }
                        @for row in &n.saved {
                            option value=(row.id) selected[nb.id.as_deref() == Some(row.id.as_str())] { (row.title) }
                        }
                    }
                }
                div class="rmhcalc-nb__name" {
                    input type="text" data-slot="input" class={ (ui::INPUT) " rmhcalc-nb__title" } value=(nb.title) maxlength="120" dir="auto"
                        aria-label=(f.s("calc-title", "Notebook title")) placeholder=(f.s("calc-title", "Notebook title"))
                        data-input=(act(&up(Msg::Title("$value".into()))));
                    @if n.dirty {
                        span class="rmhcalc-nb__unsaved rmhcalc-t-label" {
                            span class="rmhcalc-nb__dot" aria-hidden="true" {}
                            (caps(&html! { (f.s("calc-not-saved", "Not saved")) }))
                        }
                    }
                }
                div class="rmhcalc-nb__actions" {
                    (button(Variant::Default, Size::Default, "", &up(Msg::New), false, html! { (icon("plus")) (f.s("calc-new", "New")) }))
                    (button(Variant::Primary, Size::Default, "", &up(Msg::Save), n.busy || !n.dirty, html! { (icon("save")) (f.s("calc-save", "Save")) }))
                    @if nb.id.is_some() {
                        (icon_button("trash", f.s("calc-delete", "Delete notebook"), "", &up(Msg::Delete), n.busy))
                    }
                    span class="rmhcalc-nb__local rmhcalc-t-label" { (caps(&html! { (f.s("calc-local", "On this device")) })) }
                }
            }
            @if n.failed {
                div class="rule-notice rmhcalc-nb__notice" data-tone="danger" role="alert" {
                    p class="rmhcalc-t-prose" { (f.s("calc-load-failed-2", "Could not load your notebooks.")) }
                    (button(Variant::Default, Size::Default, "", &up(Msg::Retry), false, html! { (icon("rotate")) (f.s("calc-retry", "Try again")) }))
                }
            }
            div class="rmhcalc-nb__body" dir="ltr" {
                ol class="rmhcalc-nb__gutter" aria-hidden="true" {
                    @for i in 0..results.len() { li { (i + 1) } }
                }
                div class="rmhcalc-nb__editor" {
                    textarea data-key=(document) data-slot="textarea" class={ (ui::TEXTAREA) " rmhcalc-nb__input" } rows=(rows) wrap="off"
                        spellcheck="false" autocapitalize="off" autocorrect="off" maxlength="10000" dir="auto"
                        aria-label=(f.s("calc-editor", "Notebook lines")) data-value=(nb.body)
                        data-input=(act(&up(Msg::Body("$value".into())))) data-caret=(act(&up(Msg::Caret("$value".into())))) { (nb.body) }
                }
                ol class="rmhcalc-nb__results" aria-label=(f.s("calc-results", "Results")) style={ "--tape-feed:" (n.feed) } {
                    @for (i, r) in results.iter().enumerate() {
                        @let printed = n.prints.get(i).copied().unwrap_or_default();
                        li data-key={ (i) ":" (printed) } class="rmhcalc-nb__row" data-printed=[(printed > 0).then_some("")]
                            data-error=[matches!(r, Line::Error { .. }).then_some("")]
                            title=[match r { Line::Error { message } => Some(message), _ => None }] {
                            @match r {
                                Line::Ok { text } => span class="rmhcalc-nb__value" { span aria-hidden="true" { "= " } (text) },
                                Line::Error { message } => { (icon("circle-alert")) span class="rmhcalc-nb__msg" { (message) } }
                                Line::Empty => {}
                            }
                        }
                    }
                }
            }
            p class="rmhcalc-nb__status" role="status" data-error=[n.status.as_ref().map(|_| "")] {
                @if let Some((line, message)) = &n.status {
                    (icon("circle-alert"))
                    span class="rmhcalc-t-label" { (caps(&html! { (f.with("calc-line", "Line {{n}}", &[("n", line)])) })) }
                    span class="rmhcalc-nb__status-text rmhcalc-t-prose" dir="auto" { (message) }
                } @else {
                    span class="rmhcalc-nb__status-text rmhcalc-t-prose" dir="auto" {
                        (f.s("calc-hint", "Every line is computed on your device. Try x = 12, 5 ft in cm, 20% of 150, or ans * 2."))
                    }
                }
            }
        }
    }
}
