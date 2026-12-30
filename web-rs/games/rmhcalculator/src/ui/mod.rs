//! The calculator's screens (`components/rmhcalculator/`): the state, what happens to it and the page.

pub mod graph;
mod html;
pub mod notebook;
mod plot;
pub mod sci;

use kit::{Answer, Cx, Game, Html, Key, Piece, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use html::{Size as Sz, Variant, button, icon};

pub use graph::{Graphing, Saved, Summary};
pub use notebook::{Notebooks, Row};
pub use sci::Scientific;

const MODEL_KEY: &str = "rmhcalc:model";

/// How the two streams are told apart.
pub const SCI: u8 = 0;
pub const GRAPH: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Scientific,
    Graphing,
    Notebook,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Scientific, Self::Graphing, Self::Notebook];

    fn id(self) -> &'static str {
        match self {
            Self::Scientific => "scientific",
            Self::Graphing => "graphing",
            Self::Notebook => "notebook",
        }
    }

    fn tab(self) -> &'static str {
        match self {
            Self::Scientific => "#rmhcalc-mode-tab-scientific",
            Self::Graphing => "#rmhcalc-mode-tab-graphing",
            Self::Notebook => "#rmhcalc-mode-tab-notebook",
        }
    }
}

/// What a stream said.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Came {
    Text(String),
    End,
    Refused(u16, String),
}

impl From<Piece> for Came {
    fn from(piece: Piece) -> Self {
        match piece {
            Piece::Text(text) => Self::Text(text),
            Piece::End => Self::End,
            Piece::Refused(answer) => Self::Refused(answer.status, answer.text),
        }
    }
}

/// One event of a stream (`CalcStreamEvent`).
#[derive(Debug, Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub data: Option<kit::json::Raw>,
    #[serde(default)]
    pub message: Option<String>,
}

/// The events that are whole in `buffer`, which keeps the rest; all of it at the end.
pub fn events(buffer: &mut String, end: bool) -> Vec<Event> {
    let mut frames = Vec::new();
    while let Some(at) = buffer.find("\n\n") {
        frames.push(buffer[..at].to_owned());
        buffer.drain(..at + 2);
    }
    if end && !crate::engine::js::trim(buffer).is_empty() {
        frames.push(std::mem::take(buffer));
    }
    let one = |frame: String| {
        let line = frame.split('\n').find_map(|line| line.strip_prefix("data:"))?;
        kit::json::read(crate::engine::js::trim(line))
    };
    frames.into_iter().filter_map(one).collect()
}

/// What a refused stream says: the server's own words, or the client's (`client.ts`).
pub fn refused(status: u16, text: &str) -> String {
    #[derive(Deserialize)]
    struct Refusal {
        #[serde(default)]
        error: Option<String>,
    }
    if status == 0 {
        return use_t("c-rmhcalculator").s("error-generic", "Something went wrong.").to_owned();
    }
    let said = kit::json::read::<Refusal>(text).and_then(|r| r.error).filter(|e| !e.is_empty());
    said.unwrap_or_else(|| "Something went wrong. Please try again.".to_owned())
}

/// A refused save, rename or delete in the reader's words (`useRefusalText`).
pub fn refusal(answer: &Answer) -> Option<String> {
    #[derive(Deserialize)]
    struct Refusal {
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        code: Option<String>,
        #[serde(default)]
        max: Option<u32>,
    }
    if answer.status == 0 {
        return None;
    }
    let said: Refusal = kit::json::read(&answer.text)?;
    let t = use_t("errors");
    Some(match said.code.as_deref() {
        Some("CALC_GRAPH_LIMIT") => t
            .with(
                "calcGraphLimit",
                "You can keep up to {{max}} saved graphs. Delete one to save another",
                &[("max", &said.max.unwrap_or(50))],
            )
            .into_owned(),
        Some("NOT_FOUND") => t.s("notFound", "That doesn't exist (or was removed)").to_owned(),
        Some("INVALID_INPUT") => t.s("invalidInput", "Check the form and try again").to_owned(),
        _ => said.error?,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    /// Save the plotted graph, or rename the saved one with this id.
    Name {
        rename: Option<String>,
        value: String,
        error: Option<String>,
    },
    DeleteGraph {
        id: String,
        title: String,
    },
    DeleteNotebook,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Msg {
    Mode(Mode),
    TabKey(String),
    /// A radio group's arrows: what forward and back would send, and the key.
    ChoiceKey(Box<Msg>, Box<Msg>, String),
    Model(String),
    Settle(u32),
    Arrived,
    Toasted(u32),
    Sci(sci::Msg),
    Graph(graph::Msg),
    Note(notebook::Msg),
    DialogValue(String),
    DialogKey(String),
    DialogOk,
    DialogCancel,
}

pub struct App {
    pub mode: Mode,
    opened: [bool; 3],
    land: Option<&'static str>,
    arrival: bool,
    pub model: String,
    pub sci: Scientific,
    pub graph: Graphing,
    pub notes: Notebooks,
    pub dialog: Option<Dialog>,
    pub toasts: Vec<(u32, String, bool)>,
    toast_n: u32,
    /// The window's width and whether motion is stilled, as the drawn page last said.
    pub window: f64,
    pub still: bool,
    pub now: f64,
}

impl App {
    pub fn chat(&self) -> bool {
        self.model == "chat"
    }

    pub fn model_name(model: &str) -> &'static str {
        let t = use_t("c-rmhcalculator");
        if model == "chat" { t.s("model-chat", "Chat") } else { t.s("model-reasoner", "Reasoner") }
    }

    /// The choice of model, which stands in the readout and above Plot.
    fn model_toggle(&self, id: &str) -> Html {
        let t = use_t("c-rmhcalculator");
        let options = [
            ("reasoner", Self::model_name("reasoner"), Self::model_name("reasoner")),
            ("chat", Self::model_name("chat"), Self::model_name("chat")),
        ];
        let hint = if self.chat() {
            t.s("model-chat-hint", "Faster. Shows no working.")
        } else {
            t.s("model-reasoner-hint", "Most accurate. Shows its working.")
        };
        html::choice(id, t.s("model-label", "Calculation model"), &options, &self.model, Some(hint), Msg::Model)
    }

    pub fn toast(&mut self, words: impl Into<String>, error: bool, cx: &mut Cx<Msg>) {
        self.toast_n += 1;
        self.toasts.push((self.toast_n, words.into(), error));
        cx.later(4000.0, Msg::Toasted(self.toast_n));
    }

    fn open(&mut self, next: Mode, cx: &mut Cx<Msg>) {
        if next != self.mode {
            self.land = Some(if next as usize > self.mode as usize { "next" } else { "prev" });
        }
        self.mode = next;
        if !std::mem::replace(&mut self.opened[next as usize], true) {
            match next {
                Mode::Graphing => graph::fetch(cx),
                Mode::Notebook => notebook::fetch(cx),
                Mode::Scientific => {}
            }
        }
    }

    fn dialog_ok(&mut self, cx: &mut Cx<Msg>) {
        match self.dialog.take() {
            Some(Dialog::Name { rename, value, .. }) => graph::named(self, rename, value, cx),
            Some(Dialog::DeleteGraph { id, .. }) => graph::delete(id, cx),
            Some(Dialog::DeleteNotebook) => notebook::delete(self, cx),
            None => {}
        }
    }

    fn dialog_view(&self) -> Html {
        let Some(dialog) = &self.dialog else { return html! {} };
        let g = use_t("calc-graphs");
        let f = use_t("f-tools");
        let ui = use_t("c-ui");
        let (title, description, confirm, danger) = match dialog {
            Dialog::Name { rename: None, .. } => {
                (g.s("save-title", "Save this graph").to_owned(), None, g.s("save-confirm", "Save"), false)
            }
            Dialog::Name { .. } => {
                (g.s("rename-title", "Rename graph").to_owned(), None, g.s("rename-confirm", "Rename"), false)
            }
            Dialog::DeleteGraph { title, .. } => (
                g.s("delete-title", "Delete this graph?").to_owned(),
                Some(
                    g.with(
                        "delete-description",
                        "“{{title}}” is removed from your saved graphs. This cannot be undone.",
                        &[("title", &format!("\u{2068}{title}\u{2069}"))],
                    )
                    .into_owned(),
                ),
                g.s("delete-confirm", "Delete"),
                true,
            ),
            Dialog::DeleteNotebook => (
                f.s("calc-delete-title", "Delete this notebook?").to_owned(),
                Some(f.s("calc-delete-body", "This cannot be undone.").to_owned()),
                f.s("calc-delete", "Delete notebook"),
                true,
            ),
        };
        let footer = "flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4";
        let ok = if danger {
            Variant::Danger
        } else if matches!(dialog, Dialog::Name { .. }) {
            Variant::Primary
        } else {
            Variant::Default
        };
        html! {
            div data-slot="dialog-overlay" data-state="open" class="glass-scrim fixed inset-0 z-50" data-do=(act(&Msg::DialogCancel)) {}
            div role="dialog" aria-modal="true" aria-labelledby="rmhcalc-dialog-title" data-slot="dialog-content" data-state="open"
                class="surface-overlay fixed left-1/2 top-1/2 z-50 grid w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-sm -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6" {
                div class="flex flex-col gap-2 text-start" {
                    h2 id="rmhcalc-dialog-title" class="t-heading flex items-center gap-2" {
                        @if danger { span class="text-site-danger" { (icon("warning")) } }
                        (title)
                    }
                    @if let Some(description) = description { p class="text-sm text-site-text-muted" { (description) } }
                }
                @if let Dialog::Name { value, error, .. } = dialog {
                    div class="grid gap-2" {
                        label class="text-sm font-medium" for="rmhcalc-dialog-input" { (g.s("name-label", "Graph name")) }
                        input id="rmhcalc-dialog-input" type="text" class=(html::INPUT) value=(value) autocomplete="off"
                            aria-invalid=[error.as_ref().map(|_| "true")] data-input=(act(&Msg::DialogValue("$value".into())))
                            data-keys="Enter" data-onkey=(act(&Msg::DialogKey("$value".into())));
                        @if let Some(error) = error { p role="alert" class="t-meta text-site-danger" { (error) } }
                    }
                }
                div class=(footer) {
                    (button(Variant::Default, Sz::Default, "", &Msg::DialogCancel, false, html! { (ui.s("cancel", "Cancel")) }))
                    (button(ok, Sz::Default, "", &Msg::DialogOk, false, html! { (confirm) }))
                }
            }
        }
    }

    fn rail(&self) -> Html {
        let t = use_t("c-rmhcalculator");
        let f = use_t("f-tools");
        let back = t.s("back-to-builds", "Builds");
        let label = |mode: Mode| match mode {
            Mode::Scientific => t.s("tab-scientific", "Scientific"),
            Mode::Graphing => t.s("tab-graphing", "Graphing"),
            Mode::Notebook => f.s("calc-tab-notebook", "Notebook"),
        };
        let index = Mode::ALL.iter().position(|m| *m == self.mode).unwrap_or_default();
        html! {
            header class="rmhcalc-rail" {
                div class="rmhcalc-rail__brand" {
                    svg class="rmhcalc-rail__mark" viewBox="0 0 20 20" aria-hidden="true" focusable="false" {
                        rect class="rmhcalc-rail__mark-paper" x="0.5" y="0.5" width="19" height="19" stroke-width="1" {}
                        path class="rmhcalc-rail__mark-grid" d="M5 1v18M10 1v18M15 1v18M1 5h18M1 10h18M1 15h18" stroke-width="1" {}
                        path class="rmhcalc-rail__mark-curve" d="M3.5 3Q10 27 16.5 3" fill="none" stroke-width="1.75" stroke-linecap="round" {}
                    }
                    h1 class="rmhcalc-rail__name" { "RMH Calculator" }
                }
                div class="rmhcalc-rail__tabs" {
                    div role="tablist" aria-label=(t.s("mode", "Calculator mode")) data-slot="liquid-tabs" data-tab-size="default"
                        data-tab-fit="content" data-tab-appearance="rule" class="relative flex w-full min-w-0"
                        data-keys="ArrowLeft ArrowRight Home End" data-onkey=(act(&Msg::TabKey("$value".into())))
                        style={ "--tab-i:" (index) ";--tab-n:3" } {
                        @for mode in Mode::ALL {
                            @let on = mode == self.mode;
                            button id={ "rmhcalc-mode-tab-" (mode.id()) } type="button" role="tab"
                                aria-selected=(if on { "true" } else { "false" }) aria-controls={ "rmhcalc-mode-panel-" (mode.id()) }
                                tabindex=(if on { "0" } else { "-1" }) data-tab-active=(if on { "true" } else { "false" })
                                data-do=(act(&Msg::Mode(mode)))
                                class=(if on {
                                    "min-h-9 items-center gap-1.5 px-3 py-2.5 text-sm font-medium transition-colors pointer-coarse:min-h-11 text-site-text relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] after:opacity-100"
                                } else {
                                    "min-h-9 items-center gap-1.5 px-3 py-2.5 text-sm font-medium transition-colors pointer-coarse:min-h-11 text-site-text-muted hover:text-site-text relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] after:opacity-0"
                                }) {
                                span class="liquid-tabs__label relative z-1" { (label(mode)) }
                            }
                        }
                    }
                }
                div class="rmhcalc-rail__back" {
                    a data-slot="button" data-variant="ghost" href="/games?kind=app"
                        class={ (html::button_class(Variant::Ghost, Sz::Default, "rmhcalc-rail__back-text")) } {
                        (icon("arrow-left")) (back)
                    }
                    a data-slot="button" data-variant="ghost" href="/games?kind=app" aria-label=(back)
                        class=(html::button_class(Variant::Ghost, Sz::Icon, "rmhcalc-rail__back-icon")) {
                        (icon("arrow-left"))
                    }
                }
            }
        }
    }
}

impl Game for App {
    const ID: &'static str = "rmhcalculator";
    const NAME: &'static str = "RMH Calculator";
    type Msg = Msg;

    /// The frame and the rail, which the view draws first.
    fn cover() -> Html {
        html! { div class="rmhcalc" data-no-reveal="" { div class="rmhcalc__frame" {} } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let model = start.read(MODEL_KEY).filter(|m| m == "reasoner" || m == "chat");
        let mut app = Self {
            mode: Mode::Scientific,
            opened: [true, false, false],
            land: None,
            arrival: true,
            model: model.unwrap_or_else(|| "reasoner".into()),
            sci: Scientific::default(),
            graph: Graphing::default(),
            notes: Notebooks::default(),
            dialog: None,
            toasts: Vec::new(),
            toast_n: 0,
            window: 1280.0,
            still: false,
            now: cx.now,
        };
        // The arrival plays once, and then nothing replays it.
        cx.later(900.0, Msg::Arrived);
        // The query as it was written: a graph link fills the Graphing tab, and waits for Plot.
        let query = start.search();
        match crate::engine::link::parse(query) {
            Ok(content) => {
                app.graph = Graphing::linked(content);
                app.open(Mode::Graphing, cx);
                app.land = None;
            }
            Err("none") => {}
            Err(_) => {
                let words = use_t("calc-graphs")
                    .s("link-invalid", "That graph link could not be read, so nothing was filled in.");
                app.toast(words, true, cx);
            }
        }
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.now;
        match msg {
            Msg::Mode(mode) => self.open(mode, cx),
            Msg::TabKey(key) => {
                let at = self.mode as usize;
                let to = match key.as_str() {
                    "ArrowRight" => (at + 1) % 3,
                    "ArrowLeft" => (at + 2) % 3,
                    "Home" => 0,
                    _ => 2,
                };
                self.open(Mode::ALL[to], cx);
                cx.focus(Mode::ALL[to].tab());
            }
            Msg::ChoiceKey(next, back, key) => {
                let msg = if matches!(key.as_str(), "ArrowRight" | "ArrowDown") { next } else { back };
                self.update(*msg, cx);
            }
            Msg::Model(model) => {
                cx.store(MODEL_KEY, &model);
                self.model = model;
            }
            Msg::Arrived => self.arrival = false,
            Msg::Settle(n) => sci::settle(self, n),
            Msg::Toasted(n) => self.toasts.retain(|toast| toast.0 != n),
            Msg::Sci(msg) => sci::update(self, msg, cx),
            Msg::Graph(msg) => graph::update(self, msg, cx),
            Msg::Note(msg) => notebook::update(self, msg, cx),
            Msg::DialogValue(now) => {
                if let Some(Dialog::Name { value, error, .. }) = &mut self.dialog {
                    *value = now;
                    *error = None;
                }
            }
            Msg::DialogKey(_) | Msg::DialogOk => {
                if let Some(Dialog::Name { value, error, .. }) = &mut self.dialog {
                    let g = use_t("calc-graphs");
                    let name = crate::engine::js::trim(value);
                    let wrong = if name.is_empty() {
                        Some(g.s("name-required", "Enter a name for the graph").to_owned())
                    } else if crate::engine::js::length(name) > graph::NAME_MAX {
                        Some(
                            g.with("name-too-long", "Use {{max}} characters or fewer", &[("max", &graph::NAME_MAX)])
                                .into_owned(),
                        )
                    } else {
                        None
                    };
                    if wrong.is_some() {
                        *error = wrong;
                        return;
                    }
                }
                self.dialog_ok(cx);
            }
            Msg::DialogCancel => self.dialog = None,
        }
    }

    fn view(&self) -> Html {
        let t = use_t("common");
        html! {
            div class="rmhcalc" data-arrival=[self.arrival.then_some("")] data-no-reveal="" {
                a href="#main-content" class="site-skip" { (t.s("skipToContent", "Skip to content")) }
                div class="rmhcalc__frame" {
                    (self.rail())
                    main id="main-content" tabindex="-1" class="rmhcalc__main" data-land=[self.land] {
                        @for mode in Mode::ALL {
                            div class="rmhcalc__panel" id={ "rmhcalc-mode-panel-" (mode.id()) } role="tabpanel"
                                aria-labelledby={ "rmhcalc-mode-tab-" (mode.id()) } hidden[self.mode != mode] data-key=(mode.id()) {
                                @if self.opened[mode as usize] {
                                    @match mode {
                                        Mode::Scientific => (sci::view(self)),
                                        Mode::Graphing => (graph::view(self)),
                                        Mode::Notebook => (notebook::view(self)),
                                    }
                                }
                            }
                        }
                    }
                }
                (self.dialog_view())
                div class="fixed inset-x-0 bottom-4 z-[90] mx-auto flex w-fit max-w-[calc(100%-2rem)] flex-col gap-2" role="status" aria-live="polite" {
                    @for (n, words, error) in &self.toasts {
                        p data-key={ "toast-" (n) } class="surface-overlay flex items-center gap-2 rounded-site border border-site-border px-4 py-3 text-sm text-site-text" {
                            @if *error { (icon("circle-alert")) } @else { (icon("check")) }
                            (words)
                        }
                    }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape" && self.dialog.is_some()).then_some(Msg::DialogCancel)
    }
}
