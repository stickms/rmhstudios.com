//! The code pane (`CodePane.tsx`, `CodeEditor.tsx`): a text field the size of the whole text, whose letters are clear, over
//! the same lines in colour. Only the lines that are seen are drawn. Selecting, typing, the clipboard, spelling aids and
//! undo are the browser's own; what is wrong, what can be completed and what is found is worked out here.
//!
//! The field has `\n` between lines whatever the file has, and a file keeps the line ends it came with. The browser counts
//! in UTF-16 units and [`Doc`] in bytes: [`Places`] goes from one to the other.

use std::borrow::Cow;
use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::completions::{WORDS, values};
use tf2_hud::kv::{Doc, Kind};
use tf2_hud::project::paths::{self, is_text};
use tf2_hud::validate::{self, Severity};
use tf2_ui::icons;
use tf2_ui::{FIELD, IconBtn, Tab, Tabs, empty_note, icon, t, tick};

use crate::Msg as All;
use crate::core::Core;

#[cfg(target_arch = "wasm32")]
pub mod web;

/// The height of a line in pixels, as the sheet has it (`.tf2-code`).
const LINE: f64 = 20.0;
/// Lines drawn above and below what is seen, so that a quick scroll finds them there.
const MORE: usize = 24;
/// As many places as are counted when something is looked for.
const MOST_FOUND: usize = 5000;
/// Words that are offered at once.
const MOST_OFFERED: usize = 200;
const LOOK_MS: f64 = 400.0;
/// Where the browser's part lays what was typed (`io::put`).
pub const TYPED: &str = "typed";

#[derive(Default)]
pub struct Code {
    path: String,
    /// The file as the project has it, and the same as the field has it.
    source: Option<Rc<str>>,
    text: String,
    doc: Doc,
    places: Places,
    /// The letters of the longest line.
    widest: usize,
    /// How to colour the text: a start, an end and a class, one after the other.
    colours: Vec<(usize, usize, &'static str)>,
    /// What is wrong: a place, and words for it.
    wrong: Vec<(usize, bool, String)>,
    /// Counts what was typed, so that an older look at it is not needed.
    turn: u32,
    /// In pixels.
    top: f64,
    height: f64,
    /// What is selected, in bytes. The keyboard's place is the second.
    from: usize,
    to: usize,
    offer: Option<Offer>,
    search: Option<Search>,
    jumped: u32,
}

/// Words that can stand where the keyboard is.
struct Offer {
    from: usize,
    all: Vec<String>,
    at: usize,
}

#[derive(Default)]
struct Search {
    what: String,
    with: String,
    exact: bool,
    found: Vec<(usize, usize)>,
    at: usize,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Open(String),
    Shut(String),
    Typed(String),
    /// A word that was offered, by its number.
    Take(usize),
    Find,
    Done,
    What(String),
    With(String),
    Exact(bool),
    /// The next place, or the one before.
    Next(bool),
    Replace,
    ReplaceAll,
    #[serde(skip)]
    Look(u32),
}

/// What the browser's part says of the field.
#[derive(Deserialize)]
struct At {
    from: usize,
    to: usize,
}

fn on(msg: Msg) -> String {
    act(&All::Code(msg))
}

/// Where the lines begin, and how bytes and the browser's units go together.
#[derive(Default)]
struct Places {
    /// The first byte and the first unit of each line.
    lines: Vec<(usize, usize)>,
}

fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

impl Places {
    fn of(text: &str) -> Self {
        let mut lines = vec![(0, 0)];
        let mut unit = 0;
        for (at, c) in text.char_indices() {
            unit += c.len_utf16();
            if c == '\n' {
                lines.push((at + 1, unit));
            }
        }
        Self { lines }
    }

    /// The line a byte is in, from 0.
    fn line(&self, byte: usize) -> usize {
        self.lines.partition_point(|(start, _)| *start <= byte).saturating_sub(1)
    }
    fn unit(&self, text: &str, byte: usize) -> usize {
        let (start, unit) = self.lines.get(self.line(byte)).copied().unwrap_or_default();
        unit + text.get(start..byte.min(text.len())).map_or(0, units)
    }
    fn byte(&self, text: &str, unit: usize) -> usize {
        let line = self.lines.partition_point(|(_, start)| *start <= unit).saturating_sub(1);
        let (start, mut now) = self.lines.get(line).copied().unwrap_or_default();
        for (at, c) in text.get(start..).unwrap_or_default().char_indices() {
            if now >= unit {
                return start + at;
            }
            now += c.len_utf16();
        }
        text.len()
    }
    /// Where a line begins and ends, without its `\n`.
    fn range(&self, text: &str, line: usize) -> (usize, usize) {
        let start = self.lines.get(line).map_or(text.len(), |(start, _)| *start);
        let end = self.lines.get(line + 1).map_or(text.len(), |(next, _)| next - 1);
        (start, end)
    }
}

/// `\r\n` and `\r` as `\n`.
fn to_field(text: &str) -> Cow<'_, str> {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n").into() } else { text.into() }
}

fn to_file(text: &str, had: &str) -> String {
    if had.contains("\r\n") { text.replace('\n', "\r\n") } else { text.to_owned() }
}

/// Every comment in what stands between two tokens.
fn comments(text: &str, from: usize, to: usize, out: &mut Vec<(usize, usize, &'static str)>) {
    let mut at = from;
    while let Some(found) = text.get(at..to).and_then(|rest| rest.find("//")) {
        let start = at + found;
        let end = text[start..to].find('\n').map_or(to, |len| start + len);
        out.push((start, end, "tok-comment"));
        at = end;
    }
}

fn colours(doc: &Doc) -> Vec<(usize, usize, &'static str)> {
    let mut keys = Vec::new();
    doc.top().walk(
        &mut |node, _| {
            let class = if node.key().starts_with('#') { "tok-directive" } else { "tok-key" };
            keys.push((node.key_token().start, class));
            true
        },
        0,
    );
    let mut keys = keys.into_iter().peekable();
    let mut out = Vec::with_capacity(doc.tokens.len());
    let mut last = 0;
    for token in &doc.tokens {
        comments(&doc.text, last, token.start, &mut out);
        last = token.end;
        while keys.next_if(|(at, _)| *at < token.start).is_some() {}
        let class = match token.kind {
            Kind::Open | Kind::Close => "tok-brace",
            Kind::Cond => "tok-cond",
            Kind::Text => keys.next_if(|(at, _)| *at == token.start).map_or("tok-string", |(_, class)| class),
        };
        out.push((token.start, token.end, class));
    }
    comments(&doc.text, last, doc.text.len(), &mut out);
    out
}

/// The brace that belongs to one beside the keyboard, and that one.
fn pair(doc: &Doc, at: usize) -> Option<(usize, usize)> {
    let is_brace = |kind| matches!(kind, Kind::Open | Kind::Close);
    let here = doc.tokens.partition_point(|token| token.end < at);
    let here = (here..doc.tokens.len().min(here + 2))
        .find(|&i| is_brace(doc.tokens[i].kind) && (doc.tokens[i].start == at || doc.tokens[i].end == at))?;
    let opens = doc.tokens[here].kind == Kind::Open;
    let mut deep = 0;
    let mut step = here;
    loop {
        match doc.tokens[step].kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ => {}
        }
        if deep == 0 {
            return Some((doc.tokens[here].start, doc.tokens[step].start));
        }
        step = if opens { step + 1 } else { step.checked_sub(1)? };
        if step >= doc.tokens.len() {
            return None;
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '#' | '-')
}

/// What can stand at `at`: a key where the line's first word goes, and after it what that key can be. Only `asked` offers
/// something where nothing was typed yet.
fn offer(text: &str, at: usize, asked: bool, core: &Core) -> Option<Offer> {
    let start = text.get(..at)?.rfind('\n').map_or(0, |end| end + 1);
    let end = text[at..].find('\n').map_or(text.len(), |len| at + len);
    let before = &text[start..at];
    let quotes = before.matches('"').count();
    let inside = quotes % 2 == 1;
    let word = at - before.chars().rev().take_while(|c| is_word(*c)).map(char::len_utf8).sum::<usize>();
    if !asked && word == at && !inside {
        return None;
    }
    let from = if inside { start + before.rfind('"')? + 1 } else { word };
    let typed = text[from..at].to_lowercase();
    let mut all: Vec<String> = Vec::new();
    let mut add = |word: &str| {
        let lower = word.to_lowercase();
        if all.len() < MOST_OFFERED && lower.contains(&typed) && lower != typed {
            all.push(word.to_owned());
        }
    };
    if quotes / 2 == 0 {
        WORDS.properties.iter().for_each(|word| add(word));
    } else {
        let key = text[start..end].split('"').nth(1).unwrap_or_default();
        values(key, core.scheme()).into_iter().for_each(add);
    }
    // Those that begin with it go before those that have it inside.
    let begins = |word: &String| word.to_lowercase().starts_with(&typed);
    let (mut first, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(begins);
    first.extend(rest);
    (!first.is_empty()).then_some(Offer { from, all: first, at: 0 })
}

impl Search {
    fn look(&mut self, text: &str) {
        self.found.clear();
        if self.what.is_empty() {
            return;
        }
        if self.exact {
            self.found.extend(text.match_indices(&self.what).take(MOST_FOUND).map(|(at, one)| (at, at + one.len())));
        } else {
            // Letters of the same length in both cases: the places in the small text are those in the text.
            let (small, what) = (text.to_ascii_lowercase(), self.what.to_ascii_lowercase());
            self.found.extend(small.match_indices(&what).take(MOST_FOUND).map(|(at, one)| (at, at + one.len())));
        }
        self.at = self.at.min(self.found.len().saturating_sub(1));
    }
}

impl Code {
    /// Reads the shown file again if it is another, or has changed elsewhere (undo, a drag in the preview).
    pub fn follow(&mut self, core: &Core, cx: &mut Cx<All>) {
        let path = core.active.clone().unwrap_or_default();
        let source = core.text(&path);
        let same = match (&self.source, &source) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b) || a == b,
            (None, None) => true,
            _ => false,
        };
        if path != self.path {
            (self.top, self.from, self.to) = (0.0, 0, 0);
            (self.offer, self.wrong) = (None, Vec::new());
        } else if same {
            self.source = source;
            return self.go(core, cx);
        }
        self.path = path;
        let text = source.as_deref().map(to_field).unwrap_or_default().into_owned();
        self.source = source;
        self.read(text);
        cx.command("code", &Text { path: &self.path, text: &self.text });
        self.look_later(cx);
        self.go(core, cx);
    }

    fn read(&mut self, text: String) {
        self.text = text;
        self.places = Places::of(&self.text);
        self.widest = self.text.lines().map(|line| width(line, 0)).max().unwrap_or(0);
        self.doc = if is_text(&self.path) { Doc::read(self.text.clone()) } else { Doc::default() };
        self.colours = colours(&self.doc);
        (self.from, self.to) = (self.from.min(self.text.len()), self.to.min(self.text.len()));
        if let Some(search) = &mut self.search {
            search.look(&self.text);
        }
    }

    fn look_later(&mut self, cx: &mut Cx<All>) {
        self.turn += 1;
        cx.later(LOOK_MS, All::Code(Msg::Look(self.turn)));
    }

    /// Goes where something else in the editor points.
    fn go(&mut self, core: &Core, cx: &mut Cx<All>) {
        let Some((path, at, number)) = &core.jump else { return };
        if *number == self.jumped || *path != self.path {
            return;
        }
        let Some(source) = &self.source else { return };
        self.jumped = *number;
        let before = source.get(..(*at).min(source.len())).unwrap_or_default();
        let at = to_field(before).len();
        self.select(cx, at, at, true);
    }

    /// Selects a part of the text and shows it. `take` gives the field the keyboard.
    fn select(&mut self, cx: &mut Cx<All>, from: usize, to: usize, take: bool) {
        (self.from, self.to) = (from, to);
        let line = self.places.line(from) as f64 * LINE;
        let unit = |byte| self.places.unit(&self.text, byte);
        cx.command("code-select", &(unit(from), unit(to), line, take));
    }

    /// Puts words in the place of others, as if they were typed: the browser can undo it.
    fn put(&self, cx: &mut Cx<All>, from: usize, to: usize, text: &str) {
        let unit = |byte| self.places.unit(&self.text, byte);
        cx.command("code-put", &(unit(from), unit(to), text));
    }

    fn write(&mut self, core: &mut Core, cx: &mut Cx<All>, text: String) {
        let had = self.source.as_deref().unwrap_or_default();
        let file = to_file(&text, had);
        self.read(text);
        let path = self.path.clone();
        core.write(cx, &path, &file, None);
        core.typed(cx, file.len());
        self.source = core.text(&path);
        self.look_later(cx);
    }

    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Open(path) => {
                core.menu = None;
                core.open(cx, &path);
            }
            Msg::Shut(path) => core.close(&path),
            Msg::Typed(text) => {
                // One of a file that is shown no more, or the same again.
                if self.source.is_none() || text == self.text {
                    return;
                }
                // The keyboard stands after what was typed; the browser says where in a moment.
                let same = self.text.bytes().rev().zip(text.bytes().rev()).take_while(|(a, b)| a == b).count();
                let mut at = text.len() - same.min(text.len());
                while !text.is_char_boundary(at) {
                    at += 1;
                }
                let grew = text.len() > self.text.len();
                self.write(core, cx, text);
                (self.from, self.to) = (at, at);
                self.offer = if grew { offer(&self.text, at, false, core) } else { None };
            }
            Msg::Take(number) => {
                if let Some(offer) = self.offer.take()
                    && let Some(word) = offer.all.get(number)
                {
                    self.put(cx, offer.from, self.to.max(offer.from), word);
                }
            }
            Msg::Find => {
                self.offer = None;
                let chosen = self.text.get(self.from.min(self.to)..self.from.max(self.to)).unwrap_or_default();
                let had = self.search.take().unwrap_or_default();
                let what = if chosen.is_empty() || chosen.contains('\n') { had.what } else { chosen.to_owned() };
                let mut search = Search { what, with: had.with, exact: had.exact, ..Search::default() };
                search.look(&self.text);
                search.at = search.found.partition_point(|(at, _)| *at < self.from.min(self.to));
                search.at = search.at.min(search.found.len().saturating_sub(1));
                self.search = Some(search);
                cx.focus("#code-find");
            }
            Msg::Done => {
                self.search = None;
                self.select(cx, self.from, self.to, true);
            }
            Msg::What(what) => self.seek(cx, |search| search.what = what),
            Msg::Exact(exact) => self.seek(cx, |search| search.exact = exact),
            Msg::With(with) => {
                if let Some(search) = &mut self.search {
                    search.with = with;
                }
            }
            Msg::Next(on) => {
                let Some(search) = &mut self.search else { return };
                let count = search.found.len();
                if count > 0 {
                    search.at = (search.at + if on { 1 } else { count - 1 }) % count;
                    let (from, to) = search.found[search.at];
                    self.select(cx, from, to, false);
                }
            }
            Msg::Replace => {
                let Some(search) = &self.search else { return };
                if let Some(&(from, to)) = search.found.get(search.at) {
                    self.put(cx, from, to, &search.with);
                    cx.focus("#code-with");
                }
            }
            Msg::ReplaceAll => {
                let Some(search) = &self.search else { return };
                let mut out = String::with_capacity(self.text.len());
                let mut last = 0;
                for &(from, to) in &search.found {
                    // Two places can share letters only when they are looked for one by one.
                    if from >= last {
                        out.push_str(&self.text[last..from]);
                        out.push_str(&search.with);
                        last = to;
                    }
                }
                if last > 0 {
                    out.push_str(&self.text[last..]);
                    self.put(cx, 0, self.text.len(), &out);
                }
            }
            Msg::Look(turn) => {
                if turn == self.turn && !self.path.is_empty() {
                    self.look(core);
                }
            }
        }
    }

    fn seek(&mut self, cx: &mut Cx<All>, with: impl FnOnce(&mut Search)) {
        let Some(search) = &mut self.search else { return };
        with(search);
        search.look(&self.text);
        if let Some(&(from, to)) = search.found.get(search.at) {
            self.select(cx, from, to, false);
        }
    }

    /// What is wrong in this file, whether it was changed or not.
    fn look(&mut self, core: &Core) {
        let text = &self.text;
        let issues = validate::validate(
            &[self.path.as_str()],
            validate::Project {
                read: &|path| if path == self.path { Some(text.into()) } else { None },
                size: &|_| None,
                exists: &|path| core.has(path),
                scheme: core.scheme(),
                env: core.reading().env,
            },
        );
        self.wrong = issues
            .into_iter()
            .filter(|issue| issue.severity != Severity::Info)
            .filter_map(|issue| Some((issue.at?, issue.severity == Severity::Error, issue.message)))
            .collect();
    }

    /// What the browser's part says (`code:<name>`).
    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        match name {
            "seen" => {
                if let Some((top, height)) = kit::json::read(data) {
                    (self.top, self.height) = (top, height);
                }
            }
            "at" => {
                let Some(At { from, to }) = kit::json::read(data) else { return };
                (self.from, self.to) = (self.places.byte(&self.text, from), self.places.byte(&self.text, to));
                // It went somewhere else than where the words are for.
                if self.offer.as_ref().is_some_and(|offer| {
                    self.to < offer.from
                        || !self.text[offer.from..self.to].chars().all(is_word) && self.to != offer.from
                }) {
                    self.offer = None;
                }
            }
            // The whole text: as a message of the page's it would be written down and read again.
            "typed" => {
                if let Some(text) = crate::io::take(TYPED).and_then(|text| String::from_utf8(text).ok()) {
                    self.update(Msg::Typed(text), core, cx);
                    self.heard("at", data, core, cx);
                }
            }
            "find" => self.update(Msg::Find, core, cx),
            "offer" => self.offer = offer(&self.text, self.to, true, core),
            "key" => {
                let key = kit::json::read::<String>(data).unwrap_or_default();
                let Some(offer) = &mut self.offer else { return };
                let last = offer.all.len() - 1;
                match key.as_str() {
                    "ArrowDown" => offer.at = if offer.at == last { 0 } else { offer.at + 1 },
                    "ArrowUp" => offer.at = offer.at.checked_sub(1).unwrap_or(last),
                    "Enter" | "Tab" => {
                        let at = offer.at;
                        self.update(Msg::Take(at), core, cx);
                    }
                    _ => self.offer = None,
                }
            }
            _ => {}
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let Some(path) = core.active.as_deref().filter(|_| !core.open.is_empty()) else {
            return empty_note(t.s(
                "code-empty",
                "Open a file from the tree, or double-click a panel in the preview, to edit its source.",
            ));
        };
        let tabs = core.open.iter().map(|open| Tab {
            label: paths::file_name(open),
            icon: None,
            count: None,
            press: on(Msg::Open(open.clone())),
            on: open == path,
        });
        html! {
            div class="flex h-full min-h-0 flex-col" {
                div class="flex items-center gap-1 border-b border-app-border p-1.5" {
                    div class="min-w-0 flex-1" {
                        (Tabs {
                            id: "open-files", label: t.s("open-files", "Open files"), small: true, tabs: tabs.collect(),
                            open: core.menu.as_deref() == Some("open-files"), toggle: act(&All::Menu("open-files".into())), close: act(&All::Close),
                        }.html())
                    }
                    (IconBtn { icon: Some(icons::SEARCH), label: t.s("sc-find", "Find in the open file"), press: on(Msg::Find), off: self.source.is_none(), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::X), label: t.s("close-file", "Close file"), press: on(Msg::Shut(path.to_owned())), ..IconBtn::default() }.html())
                }
                p class="truncate border-b border-app-border px-3 py-1 font-mono text-[11px] text-app-text-dim" { (path) }
                @if !is_text(path) {
                    (empty_note(if matches!(paths::kind(path), paths::Kind::Image | paths::Kind::Font | paths::Kind::Sound) {
                        t.s("binary-assets", "This is a binary file — manage it in the Assets tab.")
                    } else {
                        t.s("binary-file", "Binary file; nothing to edit as text.")
                    }))
                } @else if self.source.is_none() || self.path != path {
                    p role="status" class="px-3 py-6 text-center text-xs text-app-text-dim" { (t.s("loading", "Loading…")) }
                } @else {
                    @if let Some(search) = &self.search { (find(search)) }
                    (self.field(path))
                }
            }
        }
    }

    fn field(&self, path: &str) -> Html {
        let count = self.places.lines.len();
        let first = ((self.top / LINE) as usize).saturating_sub(MORE).min(count);
        let last = (((self.top + self.height.max(400.0)) / LINE) as usize + MORE).min(count);
        let here = self.places.line(self.to);
        let high = count as f64 * LINE;
        let digits = count.to_string().len().max(3);
        let height = |line: usize| ["top:", &kit::js::short(line as f64 * LINE), "px"].concat();
        let wrong = |line: usize| {
            let (start, end) = self.places.range(&self.text, line);
            self.wrong.iter().filter(move |(at, ..)| (start..=end).contains(at))
        };
        html! {
            div data-code=(path) data-key=(path) data-offers[self.offer.is_some()] data-own-chords="z shift+z y f"
                class="tf2-code tf2hud-cm relative min-h-0 flex-1 overflow-auto bg-app-bg-subtle font-mono"
                style={ "--digits:" (digits) } dir="ltr" {
                div class="tf2-code-page relative" style={ "height:" (kit::js::short(high)) "px;--widest:" (self.widest) } {
                    @for line in first..last {
                        div data-key=(line) aria-hidden="true" class={ "tf2-code-line" (if line == here { " tf2-code-here" } else { "" }) } style=(height(line)) {
                            @let slips: Vec<_> = wrong(line).collect();
                            @let bad = slips.iter().any(|(_, error, _)| *error);
                            span class={ "tf2-code-number" (if bad { " text-app-danger" } else if slips.is_empty() { "" } else { " text-app-warning" }) }
                                title=[(!slips.is_empty()).then(|| slips.iter().map(|(.., why)| why.as_str()).collect::<Vec<_>>().join("\n"))] {
                                @if !slips.is_empty() { (icon(if bad { icons::CIRCLE_ALERT } else { icons::ALERT_TRIANGLE }, "size-3")) }
                                (line + 1)
                            }
                            (self.line(line))
                        }
                    }
                    textarea data-code-field aria-label=(path) spellcheck="false" autocapitalize="off" autocomplete="off" autocorrect="off" wrap="off"
                        aria-autocomplete="list" aria-expanded=(if self.offer.is_some() { "true" } else { "false" }) aria-controls="code-offers"
                        aria-activedescendant=[self.offer.as_ref().map(|offer| ["code-offer-", &offer.at.to_string()].concat())] {}
                    @if let Some(offer) = &self.offer { (self.offers(offer)) }
                }
            }
        }
    }

    /// A line in its colours.
    fn line(&self, line: usize) -> Html {
        let (start, end) = self.places.range(&self.text, line);
        let mut at = start;
        let mut parts: Vec<(&str, &str)> = Vec::new();
        let from = self.colours.partition_point(|(_, end, _)| *end <= start);
        for &(a, b, class) in self.colours.get(from..).unwrap_or_default() {
            if a >= end {
                break;
            }
            let (a, b) = (a.max(start), b.min(end));
            if a > at {
                parts.push(("", self.text.get(at..a).unwrap_or_default()));
            }
            parts.push((class, self.text.get(a..b).unwrap_or_default()));
            at = b;
        }
        if at < end {
            parts.push(("", self.text.get(at..end).unwrap_or_default()));
        }
        // Boxes under the letters: a place that is wrong, found, or a brace and its other half.
        let mut marks: Vec<(usize, usize, &str)> = Vec::new();
        if let Some((a, b)) = pair(&self.doc, self.to) {
            marks.extend([(a, a + 1, "tf2-code-pair"), (b, b + 1, "tf2-code-pair")]);
        }
        marks.extend(
            self.wrong
                .iter()
                .map(|(at, error, _)| (*at, at + 1, if *error { "tf2-code-error" } else { "tf2-code-warning" })),
        );
        if let Some(search) = &self.search {
            let first = search.found.partition_point(|(_, b)| *b <= start);
            let here = search.found.iter().enumerate().skip(first).take_while(|(_, (a, _))| *a < end);
            marks.extend(here.map(|(i, &(a, b))| {
                (a, b, if i == search.at { "tf2-code-found tf2-code-now" } else { "tf2-code-found" })
            }));
        }
        let columns = |to: usize| self.text.get(start..to.clamp(start, end)).map_or(0, |text| width(text, 0));
        html! {
            @for (a, b, class) in marks.into_iter().filter(|(a, b, _)| *b > start && *a <= end) {
                @let left = columns(a);
                span class={ "tf2-code-mark " (class) } style={ "--at:" (left) ";--wide:" (columns(b).max(left + 1) - left) } {}
            }
            span class="tf2-code-text" { @for (class, text) in parts { @if class.is_empty() { (text) } @else { span class=(class) { (text) } } } }
        }
    }

    fn offers(&self, offer: &Offer) -> Html {
        let line = self.places.line(offer.from);
        let (start, _) = self.places.range(&self.text, line);
        let left = self.text.get(start..offer.from).map_or(0, |text| width(text, 0));
        html! {
            div id="code-offers" role="listbox" aria-label=(t().s("completions", "Suggestions")) class="tf2-code-offers absolute z-10 max-h-52 min-w-40 overflow-y-auto rounded-app-sm border border-app-border-bright bg-app-bg-subtle p-1 shadow-app"
                style={ "--at:" (left) ";top:" (kit::js::short((line + 1) as f64 * LINE)) "px" } {
                @for (at, word) in offer.all.iter().enumerate() {
                    div id={ "code-offer-" (at) } role="option" aria-selected=(if at == offer.at { "true" } else { "false" }) data-down=(on(Msg::Take(at)))
                        class={ "cursor-pointer truncate rounded-app-sm px-2 py-0.5 text-xs pointer-coarse:py-2.5 " (if at == offer.at { "bg-app-accent-dim text-app-text" } else { "text-app-text-muted" }) } { (word) }
                }
            }
        }
    }
}

/// How many letters wide a text is when a tab goes to the next fourth.
fn width(text: &str, from: usize) -> usize {
    text.chars().fold(from, |at, c| if c == '\t' { (at / TAB + 1) * TAB } else { at + 1 }) - from
}
const TAB: usize = 4;

#[derive(Serialize)]
struct Text<'a> {
    path: &'a str,
    text: &'a str,
}

fn find(search: &Search) -> Html {
    let t = t();
    let nothing = search.found.is_empty();
    let place = if nothing { 0 } else { search.at + 1 };
    const BUTTON: &str = "h-8 shrink-0 rounded-app-sm border border-app-border-bright bg-(--tf2-panel) px-2 text-xs font-semibold text-app-text hover:bg-app-surface-hover disabled:opacity-45 pointer-coarse:h-11";
    let (what, with) = (t.s("find", "Find"), t.s("replace-with", "Replace with"));
    html! {
        search class="flex flex-wrap items-center gap-1.5 border-b border-app-border p-1.5" data-escape=(on(Msg::Done)) {
            div class="min-w-32 flex-1" { input id="code-find" value=(search.what) placeholder=(what) aria-label=(what) data-input=(r#"{"Code":{"What":"$value"}}"#) data-enter=(on(Msg::Next(true)))
                class={ (FIELD) "h-8 w-full" }; }
            span role="status" class="text-[11px] text-app-text-dim" { (place) "/" (search.found.len()) }
            (IconBtn { icon: Some(icons::ARROW_LEFT), label: t.s("find-previous", "Previous match"), off: nothing, press: on(Msg::Next(false)), class: "rotate-90", ..IconBtn::default() }.html())
            (IconBtn { icon: Some(icons::ARROW_RIGHT), label: t.s("find-next", "Next match"), off: nothing, press: on(Msg::Next(true)), class: "rotate-90", ..IconBtn::default() }.html())
            label class="flex items-center gap-1.5 text-xs text-app-text-muted" {
                (tick(t.s("match-case", "Match case"), search.exact, &on(Msg::Exact(!search.exact)))) (t.s("match-case", "Match case"))
            }
            div class="min-w-32 flex-1" { input id="code-with" value=(search.with) placeholder=(with) aria-label=(with) data-input=(r#"{"Code":{"With":"$value"}}"#) data-enter=(on(Msg::Replace))
                class={ (FIELD) "h-8 w-full" }; }
            button type="button" disabled[nothing] data-do=(on(Msg::Replace)) class=(BUTTON) { (t.s("replace-one", "Replace")) }
            button type="button" disabled[nothing] data-do=(on(Msg::ReplaceAll)) class=(BUTTON) { (t.s("replace-every", "Replace all")) }
            (IconBtn { icon: Some(icons::X), label: t.s("close", "Close"), press: on(Msg::Done), ..IconBtn::default() }.html())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_bytes_go_together() {
        let text = "a\né😀b\n\nc";
        let places = Places::of(text);
        for (byte, unit) in [(0, 0), (2, 2), (4, 3), (8, 5), (9, 6), (10, 7), (11, 8), (12, 9)] {
            assert_eq!((places.unit(text, byte), places.byte(text, unit)), (unit, byte));
        }
        assert_eq!((places.line(9), places.range(text, 1), places.range(text, 3)), (1, (2, 9), (11, 12)));
        assert_eq!(places.byte(text, 99), text.len());
    }

    #[test]
    fn a_text_has_its_colours_once_and_in_order() {
        let doc = Doc::read("#base \"a\" // x\n\"r\" { k \"v\" [$X360] //\n}");
        let all = colours(&doc);
        assert!(all.windows(2).all(|two| two[0].1 <= two[1].0));
        let say: Vec<_> = all.iter().map(|&(a, b, class)| (&doc.text[a..b], &class[4..])).collect();
        assert_eq!(say[..4], [("#base", "directive"), ("\"a\"", "string"), ("// x", "comment"), ("\"r\"", "key")]);
        assert_eq!(
            say[4..],
            [("{", "brace"), ("k", "key"), ("\"v\"", "string"), ("[$X360]", "cond"), ("//", "comment"), ("}", "brace")]
        );
    }

    #[test]
    fn a_brace_has_its_other_half() {
        let doc = Doc::read("a { b { c d } }");
        assert_eq!(
            (pair(&doc, 2), pair(&doc, 7), pair(&doc, 15), pair(&doc, 9)),
            (Some((2, 14)), Some((6, 12)), Some((14, 2)), None)
        );
        assert_eq!(pair(&Doc::read("a { b"), 2), None);
    }

    #[test]
    fn line_ends_stay() {
        assert_eq!(to_field("a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!((to_file("a\nb", "x\r\n"), to_file("a\nb", "x\n")), ("a\r\nb".into(), "a\nb".into()));
        assert_eq!((width("\ta", 0), width("ab\tc", 0)), (5, 5));
    }
}
