//! The Scientific panel (`ScientificCalculator.tsx`, `Readout.tsx`, `Keypad.tsx`, `ReasoningStream.tsx`,
//! `HistoryLedger.tsx`): the expression, the run, the answer and the ledger.

use std::fmt::Write;

use kit::{Cx, Edit, Html, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::html::{self as ui, Size, Variant, button, caps, icon};
use super::{App, Came, Msg as Up, SCI, events, refused};
use crate::engine::types::Answer;
use crate::engine::typeset::{Node, typeset};
use crate::engine::{js, keys};

const HISTORY_MAX: usize = 20;
const FIELD: &str = "#rmhcalc-expr";
const T_EXIT: f64 = 140.0;
/// How long a new answer's lines take to land, and a ledger row's wash.
const LAND_MS: f64 = 790.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ended {
    #[default]
    Not,
    Done,
    Stopped,
}

/// What a run is doing, as the chip and the spoken status say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Idle,
    Working,
    Live,
    Done,
    Stopped,
}

/// A run and its tape, of either panel.
#[derive(Default)]
pub struct Tape {
    pub computing: bool,
    pub reasoning: String,
    pub buffer: String,
    /// Which run this is: a message for an older one is late.
    pub number: u32,
    pub started: Option<f64>,
    /// When it stopped counting.
    pub ran_until: Option<f64>,
    pub ended: Ended,
    pub open: bool,
}

impl Tape {
    pub fn begin(&mut self, now: f64) {
        self.computing = true;
        self.number += 1;
        self.reasoning.clear();
        self.buffer.clear();
        self.started = Some(now);
        self.ran_until = None;
        self.ended = Ended::Not;
    }

    pub fn end(&mut self, how: Ended, now: f64) {
        self.computing = false;
        self.ended = how;
        self.ran_until = Some(now);
    }

    pub fn run(&self) -> Run {
        if self.computing {
            return if self.reasoning.is_empty() { Run::Working } else { Run::Live };
        }
        match self.ended {
            Ended::Done => Run::Done,
            Ended::Stopped => Run::Stopped,
            Ended::Not if self.started.is_some() => Run::Done,
            Ended::Not => Run::Idle,
        }
    }

    pub fn seconds(&self, now: f64) -> Option<f64> {
        let from = self.started?;
        Some(((self.ran_until.unwrap_or(now) - from) / 1000.0).max(0.0))
    }
}

/// The reasoning as rows: paragraphs split at blank lines, empty ones dropped.
pub fn rows(text: &str) -> Vec<&str> {
    let mut rows = Vec::new();
    let (mut from, mut at) = (0, 0);
    // `/\n[ \t]*\n/`
    while let Some(line) = text[at..].find('\n').map(|i| at + i) {
        let blank = text[line + 1..].trim_start_matches([' ', '\t']);
        if blank.starts_with('\n') {
            rows.push(&text[from..line]);
            from = text.len() - blank.len() + 1;
            at = from;
        } else {
            at = line + 1;
        }
    }
    rows.push(&text[from..]);
    rows.iter().map(|row| js::trim(row)).filter(|row| !row.is_empty()).collect()
}

pub fn seconds_words(seconds: f64) -> String {
    use_t("c-rmhcalculator").with("run-elapsed", "{{seconds}} s", &[("seconds", &js::fixed(seconds, 1))]).into_owned()
}

fn run_word(t: T, run: Run) -> &'static str {
    match run {
        Run::Idle => "",
        Run::Working => t.s("run-working", "Working"),
        Run::Live => t.s("run-live", "Live"),
        Run::Done => t.s("run-done", "Done"),
        Run::Stopped => t.s("run-stopped", "Stopped"),
    }
}

/// The run chip (`LiveMark`).
pub fn chip(tape: &Tape, now: f64, class: &str) -> Html {
    let run = tape.run();
    if run == Run::Idle {
        return html! {};
    }
    let t = use_t("c-rmhcalculator");
    let state = match run {
        Run::Working => "working",
        Run::Live => "live",
        Run::Done => "done",
        _ => "stopped",
    };
    html! {
        span class={ "rmhcalc-live rmhcalc-t-label " (class) } data-state=(state) aria-hidden="true" {
            span class="rmhcalc-live__glyph" {
                @match run {
                    Run::Working => span class="rmhcalc-live__dots" { span {} span {} span {} },
                    Run::Live => span class="rmhcalc-live__dot" {},
                    Run::Done => (icon("done")),
                    _ => (icon("stopped")),
                }
            }
            span { (run_word(t, run)) }
            @if let Some(seconds) = tape.seconds(now) { bdi class="rmhcalc-live__secs" { (seconds_words(seconds)) } }
        }
    }
}

/// The panel's one spoken status.
pub fn status(run: Run) -> Html {
    let t = use_t("c-rmhcalculator");
    let words = match run {
        Run::Live => run_word(t, Run::Working),
        run => run_word(t, run),
    };
    html! { p role="status" class="rmhcalc-status" { (words) } }
}

/// The tape the model's working is written on.
#[allow(clippy::too_many_arguments)]
pub fn tape_view(
    tape: &Tape,
    now: f64,
    chat: bool,
    id: &str,
    column: bool,
    class: &str,
    ledger: Option<Html>,
    toggle: &Up,
) -> Html {
    let t = use_t("c-rmhcalculator");
    let state = tape.run();
    let rows = rows(&tape.reasoning);
    let writing = state == Run::Live || (tape.computing && !rows.is_empty());
    let sentence = if chat {
        t.s("tape-chat", "Chat shows no reasoning. Its answer arrives in one piece.")
    } else {
        t.s("tape-reasoner-idle", "Reasoner writes out its working as it computes.")
    };
    let title = [id, "-title"].concat();
    let body = [id, "-body"].concat();
    let history = [id, "-ledger"].concat();
    let show = if tape.open { t.s("tape-hide", "Hide reasoning") } else { t.s("tape-show", "Show reasoning") };
    html! {
        section class={ "rmhcalc-tape " (class) } data-variant=(if column { "column" } else { "strip" })
            data-open=[tape.open.then_some("")] aria-labelledby=(title) style={ "--tape-feed:" (rows.len()) } {
            div class="rmhcalc-tape__head" {
                h2 id=(title) class="rmhcalc-tape__title rmhcalc-t-label" { (caps(&html! { (t.s("reasoning-done", "Reasoning")) })) }
                (chip(tape, now, ""))
                span role="presentation" class="inline-flex" {
                button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm"
                    class=(ui::button_class(Variant::Ghost, Size::Icon, "rmhcalc-tape__toggle")) aria-label=(show) title=(show)
                    aria-expanded=(if tape.open { "true" } else { "false" }) aria-controls=(body) data-do=(act(toggle)) {
                    (icon("chevron-down"))
                }
                }
            }
            div class="rmhcalc-tape__body" id=(body) {
                div class="rmhcalc-tape__scroll" data-stick="" {
                    div {
                        @if !rows.is_empty() {
                            ol class="rmhcalc-tape__rows" {
                                @for (i, row) in rows.iter().enumerate() {
                                    li class="rmhcalc-tape__row" data-writing=[(writing && i + 1 == rows.len()).then_some("")] {
                                        span class="rmhcalc-tape__index rmhcalc-t-label" aria-hidden="true" { (format!("{:02}", i + 1)) }
                                        p class="rmhcalc-tape__text rmhcalc-t-prose" dir="auto" { (row) }
                                    }
                                }
                            }
                        } @else if !(state == Run::Working && !chat) {
                            p class="rmhcalc-tape__idle rmhcalc-t-prose" { (sentence) }
                        }
                    }
                }
            }
            @if let Some(ledger) = ledger {
                div class="rmhcalc-tape__ledger" {
                    h2 id=(history) class="rmhcalc-tape__tear rmhcalc-t-label" { (caps(&html! { (t.s("history", "History")) })) }
                    div class="rmhcalc-tape__ledger-scroll" role="region" aria-labelledby=(history) { (ledger) }
                }
            }
        }
    }
}

fn node(n: &Node) -> Html {
    html! {
        @match n {
            Node::Mn { v } => mn { (v) },
            Node::Mi { v } => mi { (v) },
            Node::Mo { v, fence: true } => mo fence="true" stretchy="false" { (v) },
            Node::Mo { v, fence: false } => mo { (v) },
            Node::Mrow { c } => mrow { @for child in c { (node(child)) } },
            Node::Mfrac { n, d } => mfrac { (node(n)) (node(d)) },
            Node::Msup { b, e } => msup { (node(b)) (node(e)) },
            Node::Msqrt { c } => msqrt { (node(c)) },
        }
    }
}

/// `MathEcho`: the source as mathematics, or with `fallback` as it was written.
pub fn echo(source: &str, decorative: bool, fallback: bool, class: &str) -> Html {
    let Some(tree) = typeset(source) else {
        if !fallback || js::trim(source).is_empty() {
            return html! {};
        }
        return html! {
            bdi dir="ltr" class={ "rmhcalc-echo rmhcalc-echo--plain " (class) } aria-hidden=[decorative.then_some("true")] { (source) }
        };
    };
    html! {
        math dir="ltr" class={ "rmhcalc-echo " (class) } aria-hidden="true" { (node(&tree)) }
        @if !decorative { span class="sr-only" { (source) } }
    }
}

#[derive(Debug, Clone)]
struct Request {
    expression: String,
    model: String,
    angle: String,
}

struct Item {
    id: u32,
    expression: String,
    result: String,
    model: String,
    seconds: f64,
}

pub struct Scientific {
    pub expression: String,
    angle: String,
    pub tape: Tape,
    result: Option<Answer>,
    error: Option<String>,
    history: Vec<Item>,
    seq: u32,
    /// The model and seconds of the answer shown.
    shown: Option<(String, f64)>,
    leaving: Option<String>,
    last: Option<Request>,
    /// The run whose answer is still landing, and whose steps are open.
    fresh: Option<u32>,
    steps: Option<u32>,
    steps_fresh: bool,
    fresh_item: Option<u32>,
    copied: u32,
    copy_shown: bool,
    second: bool,
    wide: bool,
    active_fn: &'static str,
    active_main: &'static str,
    echoed: Option<(&'static str, u32)>,
    echo_n: u32,
    /// The kind of finger or mouse that pressed a key, until its click is heard.
    pressing: Option<String>,
    no_keyboard: bool,
}

impl Default for Scientific {
    fn default() -> Self {
        Self {
            expression: String::new(),
            angle: "rad".into(),
            tape: Tape::default(),
            result: None,
            error: None,
            history: Vec::new(),
            seq: 0,
            shown: None,
            leaving: None,
            last: None,
            fresh: None,
            steps: None,
            steps_fresh: false,
            fresh_item: None,
            copied: 0,
            copy_shown: false,
            second: false,
            wide: true,
            active_fn: "sin",
            active_main: "clear",
            echoed: None,
            echo_n: 0,
            pressing: None,
            no_keyboard: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Msg {
    Expression(String),
    /// What the field holds after a key was typed into it.
    Typed(String),
    FieldKey(String),
    FieldPointer(String),
    Angle(String),
    Press(String),
    /// A key on a block's toolbar.
    Toolbar(bool, String),
    /// A key of the pad has the keyboard or a finger.
    At(bool, String, String),
    Keys(String),
    Unecho(u32),
    Came(u32, Came),
    Tick(u32),
    Example(usize),
    Pick(u32),
    Retry,
    Copy,
    Copied(bool),
    Uncopy(u32),
    Steps,
    Tape,
    Left(u32),
}

fn up(msg: Msg) -> Up {
    Up::Sci(msg)
}

/// The landing of an answer, its steps or a ledger row is over.
pub fn settle(app: &mut App, what: u32) {
    let s = &mut app.sci;
    match what {
        0 => s.fresh = None,
        1 => s.steps_fresh = false,
        _ => s.fresh_item = None,
    }
}

const EXAMPLES: [(&str, &str); 4] = [
    ("example-1", "integral of x^2 from 0 to 3"),
    ("example-2", "solve x^2 - 5x + 6 = 0"),
    ("example-3", "15% of 240"),
    ("example-4", "derivative of x sin(x)"),
];

fn selector(id: &str) -> Option<&'static str> {
    macro_rules! these {
        ($($one:literal)*) => { match id { $($one => Some(concat!(".rmhcalc-key[data-key=\"", $one, "\"]")),)* _ => None } };
    }
    these!("second" "sin" "cos" "tan" "asin" "acos" "atan" "ln" "log" "sqrt" "pow" "pi" "e" "open" "close" "fact" "clear" "back" "percent" "divide" "multiply" "minus" "plus" "point" "equals" "k0" "k1" "k2" "k3" "k4" "k5" "k6" "k7" "k8" "k9")
}

impl Scientific {
    fn press_down(&mut self, id: Option<&'static str>, cx: &mut Cx<Up>) {
        if let Some(id) = id {
            self.echo_n += 1;
            self.echoed = Some((id, self.echo_n));
            cx.later(T_EXIT, up(Msg::Unecho(self.echo_n)));
        }
    }

    fn typed(&mut self, now: String, cx: &mut Cx<Up>) {
        // The one character that went in or came out, to press its key on the pad.
        let (old, new): (Vec<char>, Vec<char>) = (self.expression.chars().collect(), now.chars().collect());
        let at = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        if new.len() == old.len() + 1 && new[at + 1..] == old[at..] {
            self.press_down(keys::for_input(&new[at].to_string()), cx);
        } else if new.len() + 1 == old.len() && old[at + 1..] == new[at..] {
            self.press_down(Some("back"), cx);
        }
        self.expression = now;
    }

    fn insert(&self, text: &str, focus: bool, cx: &mut Cx<Up>) {
        cx.edit(FIELD, &self.expression, Edit::Insert(text.to_owned()), focus, |now| up(Msg::Expression(now)));
    }

    fn backspace(&self, focus: bool, cx: &mut Cx<Up>) {
        cx.edit(FIELD, &self.expression, Edit::Backspace, focus, |now| up(Msg::Expression(now)));
    }

    fn run(&mut self, request: Request, still: bool, now: f64, cx: &mut Cx<Up>) {
        // The answer shown leaves as the new run starts.
        if let Some(result) = &self.result
            && !result.result.is_empty()
            && result.error.as_ref().is_none_or(String::is_empty)
            && !still
        {
            self.leaving = Some(result.result.clone());
        }
        self.result = None;
        self.error = None;
        self.shown = None;
        self.tape.begin(now);
        let run = self.tape.number;
        #[derive(Serialize)]
        struct Body<'a> {
            expression: &'a str,
            model: &'a str,
            #[serde(rename = "angleMode")]
            angle: &'a str,
        }
        let body = Body { expression: &request.expression, model: &request.model, angle: &request.angle };
        cx.stream(SCI, "/api/rmhcalculator/compute", &body, move |piece| up(Msg::Came(run, piece.into())));
        if self.leaving.is_some() {
            cx.later(T_EXIT, up(Msg::Left(run)));
        }
        cx.later(100.0, up(Msg::Tick(run)));
        self.last = Some(request);
    }

    fn land(&mut self, data: &str, cx: &mut Cx<Up>, now: f64) {
        let Some(result) = kit::json::read::<Answer>(data) else { return };
        let Some(request) = &self.last else { return };
        let seconds = (now - self.tape.started.unwrap_or(now)) / 1000.0;
        self.shown = Some((request.model.clone(), seconds));
        self.fresh = Some(self.tape.number);
        cx.later(LAND_MS, Up::Settle(0));
        if !result.result.is_empty() && result.error.as_ref().is_none_or(String::is_empty) {
            self.seq += 1;
            let item = Item {
                id: self.seq,
                expression: request.expression.clone(),
                result: result.result.clone(),
                model: request.model.clone(),
                seconds,
            };
            self.history.insert(0, item);
            self.history.truncate(HISTORY_MAX);
            self.fresh_item = Some(self.seq);
            cx.later(LAND_MS, Up::Settle(2));
        }
        self.result = Some(result);
    }

    fn came(&mut self, came: Came, now: f64, cx: &mut Cx<Up>) {
        let end = matches!(came, Came::End);
        match came {
            Came::Refused(status, text) => {
                self.error = Some(refused(status, &text));
                self.tape.end(Ended::Stopped, now);
                return;
            }
            Came::Text(text) => self.tape.buffer.push_str(&text),
            Came::End => {}
        }
        for event in events(&mut self.tape.buffer, end) {
            match event.kind.as_str() {
                "thinking" => self.tape.reasoning.push_str(event.text.as_deref().unwrap_or_default()),
                "result" => {
                    if let Some(data) = &event.data {
                        self.land(&data.0, cx, now);
                    }
                }
                "error" => {
                    self.error = Some(event.message.unwrap_or_default());
                    self.tape.end(Ended::Stopped, now);
                    cx.stop(SCI);
                    return;
                }
                _ => {}
            }
        }
        if end {
            self.tape.end(Ended::Done, now);
        }
    }

    fn compute(&mut self, model: &str, still: bool, now: f64, cx: &mut Cx<Up>) {
        let expression = js::trim(&self.expression).to_owned();
        if expression.is_empty() || self.tape.computing {
            return;
        }
        let request = Request { expression, model: model.to_owned(), angle: self.angle.clone() };
        self.run(request, still, now, cx);
    }

    /// AC: the field (undoably), the answer and the tape. A run in flight keeps going.
    fn clear(&mut self, pointer: bool, key: Option<&'static str>, cx: &mut Cx<Up>) {
        if !self.expression.is_empty() {
            cx.edit(FIELD, &self.expression, Edit::Clear, true, |now| up(Msg::Expression(now)));
        }
        match key.and_then(selector) {
            Some(key) if !pointer => cx.focus(key),
            _ if pointer => cx.focus(FIELD),
            _ => {}
        }
        self.result = None;
        self.error = None;
        self.tape.reasoning.clear();
        self.leaving = None;
        if !self.tape.computing {
            self.tape.started = None;
            self.tape.ended = Ended::Not;
            self.shown = None;
        }
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Up>) {
    let model = app.model.clone();
    let (still, now) = (app.still, cx.now);
    match msg {
        Msg::Expression(value) => app.sci.expression = value,
        Msg::Typed(value) => app.sci.typed(value, cx),
        Msg::FieldKey(key) => match key.as_str() {
            "Enter" => {
                let id = keys::for_input("Enter");
                app.sci.press_down(id, cx);
                app.sci.compute(&model, still, now, cx);
            }
            "Escape" if !app.sci.expression.is_empty() => {
                app.sci.press_down(Some("clear"), cx);
                cx.edit(FIELD, &app.sci.expression, Edit::Clear, true, |now| up(Msg::Expression(now)));
            }
            _ => {}
        },
        Msg::FieldPointer(what) => {
            if what.starts_with("down") {
                app.sci.no_keyboard = false;
            }
        }
        Msg::Angle(angle) => app.sci.angle = angle,
        Msg::At(block, id, what) => {
            let Some(key) = keys::def(&id).map(|key| key.id.0) else { return };
            if let Some(rest) = what.strip_prefix("down,") {
                app.sci.pressing = rest.split(',').nth(2).map(str::to_owned);
            } else if what.starts_with("focus") {
                *(if block { &mut app.sci.active_fn } else { &mut app.sci.active_main }) = key;
            }
        }
        Msg::Press(id) => {
            let pointer = app.sci.pressing.take();
            if matches!(pointer.as_deref(), Some("touch" | "pen")) {
                app.sci.no_keyboard = true;
            }
            let pointer = pointer.is_some();
            if id == "second" {
                app.sci.second = !app.sci.second;
                return;
            }
            let Some(key) = keys::def(&id) else { return };
            match key.action.map(|a| a.0) {
                Some("clear") => app.sci.clear(pointer, Some(key.id.0), cx),
                Some("back") => app.sci.backspace(pointer, cx),
                Some("equals") => app.sci.compute(&model, still, now, cx),
                _ => {
                    if let Some(text) = key.insert {
                        app.sci.insert(text.0, pointer, cx);
                    }
                }
            }
            if app.sci.second && key.func {
                app.sci.second = false;
            }
        }
        Msg::Toolbar(block, key) => {
            let s = &mut app.sci;
            let matrix = if !block {
                keys::PAD.main
            } else if s.wide {
                keys::PAD.fn_wide
            } else {
                keys::PAD.fn_narrow
            };
            let at = if block { s.active_fn } else { s.active_main };
            let (ctrl, name) = key.strip_prefix("Ctrl+").map_or((false, key.as_str()), |name| (true, name));
            if let Some(to) = keys::step(matrix, at, name, ctrl) {
                *(if block { &mut s.active_fn } else { &mut s.active_main }) = to;
                if let Some(selector) = selector(to) {
                    cx.focus(selector);
                }
            } else if ctrl {
            } else if name == "Backspace" {
                s.press_down(Some("back"), cx);
                s.backspace(false, cx);
            } else if name.chars().count() == 1 && name != " " {
                // A character typed while a key has the keyboard goes to the field's caret.
                s.press_down(keys::for_input(name), cx);
                s.insert(name, false, cx);
            }
        }
        Msg::Keys(size) => {
            let wide = size.split(',').nth(2).and_then(|w| w.parse::<f64>().ok()).is_none_or(|w| w >= 720.0);
            app.window = size.split(',').nth(2).and_then(|w| w.parse().ok()).unwrap_or(app.window);
            app.still = size.ends_with(",1");
            let s = &mut app.sci;
            s.wide = wide;
            if wide {
                s.second = false;
                if s.active_fn == "second" {
                    s.active_fn = "sin";
                }
            } else if let Some(base) = keys::base_of(s.active_fn) {
                s.active_fn = base;
            }
        }
        Msg::Unecho(n) => {
            if app.sci.echoed.is_some_and(|(_, at)| at == n) {
                app.sci.echoed = None;
            }
        }
        Msg::Came(run, came) => {
            if run == app.sci.tape.number && app.sci.tape.computing {
                app.sci.came(came, now, cx);
            }
        }
        Msg::Tick(run) => {
            if run == app.sci.tape.number && app.sci.tape.computing {
                cx.later(if still { 1000.0 } else { 100.0 }, up(Msg::Tick(run)));
            }
        }
        Msg::Example(i) => {
            let Some((key, english)) = EXAMPLES.get(i) else { return };
            let text = use_t("c-rmhcalculator").s(key, english).to_owned();
            app.sci.expression.clone_from(&text);
            cx.edit(FIELD, &text, Edit::End(text.clone()), true, |now| up(Msg::Expression(now)));
        }
        Msg::Pick(id) => {
            let Some(item) = app.sci.history.iter().find(|item| item.id == id) else { return };
            let text = item.expression.clone();
            app.sci.expression.clone_from(&text);
            app.sci.result = None;
            app.sci.error = None;
            cx.edit(FIELD, &text, Edit::End(text.clone()), true, |now| up(Msg::Expression(now)));
        }
        Msg::Retry => {
            if let Some(request) = app.sci.last.clone()
                && !app.sci.tape.computing
            {
                app.sci.run(request, still, now, cx);
            }
        }
        Msg::Copy => {
            if let Some(result) = app.sci.result.as_ref().filter(|r| !r.result.is_empty()) {
                cx.copy(&result.result, |done| up(Msg::Copied(done)));
            }
        }
        Msg::Copied(done) => {
            if done {
                app.sci.copy_shown = true;
                app.sci.copied += 1;
                cx.later(2000.0, up(Msg::Uncopy(app.sci.copied)));
                let words = use_t("c-rmhcalculator").s("copied", "Copied to clipboard");
                app.toast(words, false, cx);
            }
        }
        Msg::Uncopy(n) => {
            if n == app.sci.copied {
                app.sci.copy_shown = false;
            }
        }
        Msg::Steps => {
            let run = app.sci.tape.number;
            app.sci.steps = (app.sci.steps != Some(run)).then_some(run);
            if app.sci.steps.is_some() {
                app.sci.steps_fresh = true;
                cx.later(1100.0, Up::Settle(1));
            }
        }
        Msg::Tape => app.sci.tape.open = !app.sci.tape.open,
        Msg::Left(run) => {
            if run == app.sci.tape.number {
                app.sci.leaving = None;
            }
        }
    }
}

fn legend(key: &crate::engine::tables::KeyDef) -> Html {
    html! {
        @if let Some(glyph) = key.glyph { (icon(glyph.0)) }
        @else {
            span class="rmhcalc-key__legend" {
                (key.text.unwrap_or_default())
                @if let Some(sup) = key.sup { sup class="rmhcalc-key__sup" { (sup) } }
            }
        }
    }
}

fn key_name(id: &str) -> Option<&'static str> {
    let t = use_t("c-rmhcalculator");
    Some(match id {
        "second" => t.s("key-second", "Second functions"),
        "sin" => t.s("key-sin", "Sine"),
        "cos" => t.s("key-cos", "Cosine"),
        "tan" => t.s("key-tan", "Tangent"),
        "asin" => t.s("key-asin", "Inverse sine"),
        "acos" => t.s("key-acos", "Inverse cosine"),
        "atan" => t.s("key-atan", "Inverse tangent"),
        "ln" => t.s("key-ln", "Natural logarithm"),
        "log" => t.s("key-log", "Logarithm base 10"),
        "sqrt" => t.s("key-sqrt", "Square root"),
        "pow" => t.s("key-pow", "Power"),
        "pi" => t.s("key-pi", "Pi"),
        "e" => t.s("key-e", "Euler's number"),
        "open" => t.s("key-open", "Open bracket"),
        "close" => t.s("key-close", "Close bracket"),
        "fact" => t.s("key-fact", "Factorial"),
        "clear" => t.s("key-clear", "All clear"),
        "back" => t.s("key-back", "Delete one character"),
        "percent" => t.s("key-percent", "Percent"),
        "divide" => t.s("key-divide", "Divide"),
        "multiply" => t.s("key-multiply", "Multiply"),
        "minus" => t.s("key-minus", "Minus"),
        "plus" => t.s("key-plus", "Plus"),
        "point" => t.s("key-point", "Decimal point"),
        "equals" => t.s("key-equals", "Calculate"),
        // Digits are named by their legend.
        _ => return None,
    })
}

fn keycap(s: &Scientific, id: &'static str, block: bool) -> Html {
    let layered = (s.second && !s.wide).then(|| keys::second_layer(id)).flatten();
    let (Some(def), Some(base)) = (keys::def(layered.unwrap_or(id)), keys::def(id)) else { return html! {} };
    let active = if block { s.active_fn } else { s.active_main };
    let pad = keys::PAD;
    let row = keys::row_of(if block { pad.fn_wide } else { pad.main }, id).max(0);
    let narrow = keys::row_of(if block { pad.fn_narrow } else { pad.main }, id);
    let mut class = format!("keycap keycap--{}", base.tone);
    if base.wide {
        class.push_str(" keycap--span-2");
    }
    let _ = write!(class, " rmhcalc-key");
    let second = id == "second";
    let pressed = s.echoed.is_some_and(|(echoed, _)| echoed == id);
    let only = if second { Some("narrow") } else { keys::base_of(id).map(|_| "wide") };
    html! {
        button type="button" data-slot="keycap" data-tone=(base.tone) class=(class) data-key=(id)
            data-pressed=[(pressed && !second).then_some("")]
            aria-pressed=[second.then_some(if s.second { "true" } else { "false" })]
            data-only=[only] data-strong=[base.strong.then_some("")] data-fn=[block.then_some("")]
            aria-label=[key_name(def.id.0)] tabindex=(if id == active { "0" } else { "-1" })
            style={ "grid-area:" (id) ";--key-row:" (row) ";--key-row-n:" (narrow) }
            data-do=(act(&up(Msg::Press(layered.unwrap_or(id).to_owned()))))
            data-pointer=(act(&up(Msg::At(block, id.to_owned(), "$value".into())))) {
            (legend(def))
        }
    }
}

fn keypad(s: &Scientific) -> Html {
    let t = use_t("c-rmhcalculator");
    let pad = keys::PAD;
    let asked = "ArrowLeft ArrowRight ArrowUp ArrowDown Home End Ctrl+Home Ctrl+End Backspace *";
    html! {
        div class="rmhcalc-keys" dir="ltr" data-keep-focus="" data-measure=(act(&up(Msg::Keys("$value".into())))) {
            div role="toolbar" aria-label=(t.s("keys-functions", "Functions")) class="rmhcalc-keys__fn"
                data-second=[s.second.then_some("")] data-keys=(asked) data-onkey=(act(&up(Msg::Toolbar(true, "$value".into()))))
                style={ "--areas-wide:" (keys::areas(pad.fn_wide)) ";--areas-narrow:" (keys::areas(pad.fn_narrow)) } {
                @for id in pad.fn_keys.0 { (keycap(s, id.0, true)) }
            }
            div role="toolbar" aria-label=(t.s("keys-numbers", "Numbers and operators")) class="rmhcalc-keys__main"
                data-keys=(asked) data-onkey=(act(&up(Msg::Toolbar(false, "$value".into())))) style={ "--areas:" (keys::areas(pad.main)) } {
                @for id in pad.main_keys.0 { (keycap(s, id.0, false)) }
            }
        }
    }
}

fn ledger(s: &Scientific, as_tape: bool) -> Html {
    let t = use_t("c-rmhcalculator");
    let list = html! {
        @if s.history.is_empty() {
            p class="rmhcalc-ledger__empty rmhcalc-t-prose" { (t.s("history-empty", "Your calculations will appear here.")) }
        } @else {
            ul class="rmhcalc-ledger" {
                @for item in &s.history {
                    li data-key={ "item-" (item.id) } {
                        button type="button" data-slot="list-row" class={ (ui::LIST_ROW) " rmhcalc-ledger__row" }
                            data-fresh=[(s.fresh_item == Some(item.id)).then_some("")] data-do=(act(&up(Msg::Pick(item.id)))) {
                            bdi dir="ltr" class="rmhcalc-ledger__expr" { (item.expression) }
                            bdi dir="ltr" class="rmhcalc-ledger__res" { "=\u{a0}" (item.result) }
                            span class="rmhcalc-ledger__tag rmhcalc-t-label" {
                                (caps(&html! { (App::model_name(&item.model)) " " bdi { (seconds_words(item.seconds)) } }))
                            }
                        }
                    }
                }
            }
        }
    };
    if !as_tape {
        return list;
    }
    html! {
        section class="rmhcalc-tape rmhcalc-ledger-tape rmhcalc-sci__ledger" aria-labelledby="rmhcalc-ledger-title" {
            div class="rmhcalc-tape__head" {
                h2 id="rmhcalc-ledger-title" class="rmhcalc-tape__title rmhcalc-t-label" { (caps(&html! { (t.s("history", "History")) })) }
            }
            (list)
        }
    }
}

#[derive(PartialEq)]
enum Phase {
    Empty,
    Typing,
    Running,
    Result,
    NoAnswer,
    Error,
}

fn readout(app: &App) -> Html {
    let s = &app.sci;
    let t = use_t("c-rmhcalculator");
    let filled = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let answer = s.result.as_ref();
    let phase = if s.tape.computing {
        Phase::Running
    } else if s.error.as_ref().is_some_and(|e| !e.is_empty()) {
        Phase::Error
    } else if answer.is_some_and(|r| filled(&r.error).is_some()) {
        Phase::NoAnswer
    } else if answer.is_some_and(|r| !r.result.is_empty()) {
        Phase::Result
    } else if !js::trim(&s.expression).is_empty() {
        Phase::Typing
    } else {
        Phase::Empty
    };
    let value = if phase == Phase::Result { answer.map_or("", |r| r.result.as_str()) } else { "" };
    let steps: &[String] = match answer {
        Some(r) if phase == Phase::Result => r.steps.as_deref().unwrap_or_default(),
        _ => &[],
    };
    let exact = match answer {
        Some(r) if phase == Phase::Result => r.exact.as_deref().unwrap_or_default(),
        _ => "",
    };
    let sentence = match phase {
        Phase::Error => s.error.clone().unwrap_or_default(),
        Phase::NoAnswer => answer.and_then(|r| r.error.clone()).unwrap_or_default(),
        _ => String::new(),
    };
    let fresh = (s.fresh == Some(s.tape.number)).then_some("");
    let steps_open = s.steps == Some(s.tape.number);
    let state = match phase {
        Phase::Empty => "empty",
        Phase::Typing => "typing",
        Phase::Running => "running",
        Phase::Result => "result",
        Phase::NoAnswer => "no-answer",
        Phase::Error => "error",
    };
    let rows = rows(&s.tape.reasoning);
    let copy = if s.copy_shown { t.s("answer-copied", "Copied") } else { t.s("copy-answer", "Copy answer") };
    let angles = [
        ("rad", t.s("rad", "RAD"), t.s("rad-name", "Radians")),
        ("deg", t.s("deg", "DEG"), t.s("deg-name", "Degrees")),
    ];
    html! {
        div class="rmhcalc-paper rmhcalc-readout" data-grid="" data-arrive=[app.arrival.then_some("")] {
            (marks())
            div class="rmhcalc-readout__strip" {
                div class="rmhcalc-readout__choices" {
                    (ui::choice("rmhcalc-angle", t.s("angle-mode", "Angle mode"), &angles, &s.angle, None, |v| up(Msg::Angle(v))))
                    (app.model_toggle("rmhcalc-model-sci"))
                }
                @if let Some((model, seconds)) = &s.shown {
                    p class="rmhcalc-readout__tag rmhcalc-t-label" {
                        (caps(&html! { (App::model_name(model)) " " bdi class="rmhcalc-readout__secs" { (seconds_words(*seconds)) } }))
                    }
                }
            }
            textarea id="rmhcalc-expr" rows="1" inputmode=(if s.no_keyboard { "none" } else { "text" }) autocomplete="off"
                autocorrect="off" autocapitalize="off" spellcheck="false" dir="auto" data-slot="textarea"
                class={ (ui::TEXTAREA) " rmhcalc-readout__field" }
                placeholder=(t.s("expr-placeholder", "Enter an expression…")) aria-label=(t.s("expr-label", "Expression"))
                data-value=(s.expression) data-input=(act(&up(Msg::Typed("$value".into()))))
                data-keys="Enter Escape" data-onkey=(act(&up(Msg::FieldKey("$value".into()))))
                data-pointer=(act(&up(Msg::FieldPointer("$value".into())))) { (s.expression) }
            div class="rmhcalc-readout__echo" aria-hidden="true" { (echo(&s.expression, true, false, "")) }
            div class="rmhcalc-readout__rule" aria-hidden="true" {}
            div class="rmhcalc-readout__out" data-state=(state) {
                div class="rmhcalc-readout__answer" {
                    div class="rmhcalc-readout__slot"
                        style=[(!value.is_empty()).then(|| format!("--answer-len:{}", js::length(value) + 2))] {
                        output class="rmhcalc-readout__output" aria-label=(t.s("answer", "Answer")) {
                            @match phase {
                                Phase::Running if s.leaving.is_none() => span class="rmhcalc-readout__wait" aria-hidden="true" {
                                    span class="rmhcalc-readout__eq" { "=" }
                                    (chip(&s.tape, app.now, ""))
                                },
                                Phase::Result => bdi dir="ltr" class="rmhcalc-readout__value" data-fresh=[fresh] {
                                    span class="rmhcalc-readout__eq" { "=" }
                                    span class="rmhcalc-readout__num" { (value) }
                                },
                                Phase::NoAnswer => span class="rmhcalc-readout__flag" data-fresh=[fresh] {
                                    (icon("circle-slash"))
                                    span { (t.s("no-answer", "No answer")) }
                                    span class="sr-only" { (sentence) }
                                },
                                Phase::Error => span class="rmhcalc-readout__flag" {
                                    span class="rmhcalc-readout__glyph" data-danger="" { (icon("circle-alert")) }
                                    span { (t.s("not-computed", "Not computed")) }
                                    span class="sr-only" { (sentence) }
                                },
                                _ => {}
                            }
                        }
                        @if let Some(leaving) = &s.leaving {
                            bdi dir="ltr" class="rmhcalc-readout__value rmhcalc-readout__leaving" aria-hidden="true" {
                                span class="rmhcalc-readout__eq" { "=" }
                                span class="rmhcalc-readout__num" { (leaving) }
                            }
                        }
                        @if phase == Phase::Typing {
                            span class="rmhcalc-readout__hint" { (t.s("press-equals", "Press = to calculate")) }
                        }
                        @if phase == Phase::Empty {
                            div class="rmhcalc-readout__try" {
                                span class="rmhcalc-readout__try-label rmhcalc-t-label" aria-hidden="true" { (t.s("examples", "Try")) }
                                div data-slot="horizontal-scroller" class="group/scroll relative min-w-0 max-w-full rmhcalc-readout__chips" {
                                    div role="region" aria-label=(t.s("examples", "Try")) class="horizontal-scroller__viewport flex min-w-0 max-w-full gap-2 overflow-x-auto overscroll-x-contain" {
                                        @for (i, (key, english)) in EXAMPLES.iter().enumerate() {
                                            (button(Variant::Default, Size::Sm, "rmhcalc-readout__chip", &up(Msg::Example(i)), false,
                                                html! { span dir="auto" { (t.s(key, english)) } }))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if phase == Phase::Result && !value.is_empty() {
                        span role="presentation" class="inline-flex" {
                            button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm"
                                class=(ui::button_class(Variant::Ghost, Size::Icon, "rmhcalc-readout__copy")) data-copied=[s.copy_shown.then_some("")]
                                aria-label=(copy) title=(copy) data-do=(act(&up(Msg::Copy))) {
                                @if s.copy_shown { (icon("check")) } @else { (icon("copy")) }
                            }
                        }
                    } @else if phase == Phase::Error {
                        (button(Variant::Default, Size::Sm, "rmhcalc-readout__retry", &up(Msg::Retry), false, html! { (t.s("retry", "Try again")) }))
                    }
                }
                div class="rmhcalc-readout__meta" data-fresh=[fresh] {
                    @if phase == Phase::Running {
                        p class="rmhcalc-readout__ticker rmhcalc-t-prose" aria-hidden="true" {
                            @if rows.is_empty() { span {} }
                            @else { span class="rmhcalc-readout__ticker-n rmhcalc-t-label" { (format!("{:02}", rows.len())) } }
                            span class="rmhcalc-readout__ticker-line" { span dir="auto" { (rows.last().copied().unwrap_or_default()) } }
                        }
                    } @else if !sentence.is_empty() {
                        p class="rmhcalc-readout__sentence rmhcalc-t-prose" dir="auto" aria-hidden="true" { (sentence) }
                    } @else if phase == Phase::Result {
                        @if !exact.is_empty() {
                            p class="rmhcalc-readout__exact" {
                                span class="rmhcalc-t-label" { (caps(&html! { (t.s("exact", "Exact")) })) }
                                span class="rmhcalc-readout__exact-value" { (echo(exact, false, true, "")) }
                            }
                        }
                        @if !steps.is_empty() {
                            button type="button" data-slot="button" data-variant="ghost" data-size="default"
                                class=(ui::button_class(Variant::Ghost, Size::Default, "rmhcalc-readout__steps-toggle"))
                                aria-expanded=(if steps_open { "true" } else { "false" }) aria-controls="rmhcalc-steps"
                                data-do=(act(&up(Msg::Steps))) {
                                (if steps_open { t.s("steps-hide", "Hide steps") } else { t.s("steps-show", "Show steps") })
                            }
                        }
                    }
                }
            }
            @if !steps.is_empty() {
                ol id="rmhcalc-steps" class="rmhcalc-readout__steps" aria-label=(t.s("steps", "Steps")) hidden[!steps_open]
                    data-fresh=[(steps_open && s.steps_fresh).then_some("")] {
                    @for (i, step) in steps.iter().enumerate() {
                        li class="rmhcalc-readout__step" style={ "--i:" (i.min(5)) } {
                            span class="rmhcalc-readout__step-n rmhcalc-t-label" aria-hidden="true" { (format!("{:02}", i + 1)) }
                            p class="rmhcalc-readout__step-text rmhcalc-t-prose" dir="auto" { (step) }
                        }
                    }
                }
            }
        }
    }
}

/// The registration marks at a sheet's corners (`Paper`).
pub fn marks() -> Html {
    let marks = [
        ("0", "0", "M6 18V6H18"),
        ("100%", "0", "M-18 6H-6V18"),
        ("100%", "100%", "M-6 -18V-6H-18"),
        ("0", "100%", "M18 -6H6V-18"),
    ];
    html! {
        svg class="rmhcalc-paper__marks" aria-hidden="true" focusable="false" {
            @for (x, y, d) in marks {
                svg x=(x) y=(y) overflow="visible" { path class="rmhcalc-paper__mark" d=(d) pathLength="1" {} }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let s = &app.sci;
    html! {
        div class="rmhcalc-sci" {
            (status(s.tape.run()))
            div class="rmhcalc-sci__main" {
                (readout(app))
                (keypad(s))
            }
            (tape_view(&s.tape, app.now, app.chat(), "rmhcalc-sci-tape", true, "rmhcalc-sci__tape", Some(ledger(s, false)), &up(Msg::Tape)))
            (ledger(s, true))
        }
    }
}
