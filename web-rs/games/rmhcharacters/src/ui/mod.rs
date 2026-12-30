//! The screens (`features/rmhcharacters/ui/`): the roster, one character's editor, and the parties. The same markup and
//! classes as React's, so the same sheet draws both. Everything that is the server's to decide (who may see what, table
//! rolls) is asked of the same endpoints.

#[cfg(target_arch = "wasm32")]
mod browser;
mod build5e;
mod buildpf;
mod dialog;
mod editor;
mod edit;
mod icons;
mod markdown;
mod parties;
mod party;
mod rolls;
mod roster;
mod sheet5e;
mod sheetpf;
mod widgets;

use kit::{Cx, Game, Key, Start, act, use_t};
use maud::{Markup, html};
use serde::{Deserialize, Serialize};

use crate::engine::advisor::{AdvisorReply, Advisor, ADVISOR_PATH};
use crate::engine::store::{self, CharacterList, Roster, Status, Turn};
use crate::engine::types::*;
use crate::engine::value::Value;

pub use edit::Edit;

/// Which screen the address names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Route {
    #[default]
    Roster,
    Character {
        id: String,
        party: Option<String>,
    },
    Parties,
    Party {
        id: String,
    },
    Join {
        code: String,
    },
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Route {
    /// An invite code in the query (`?party=`), else the hash (`#c=`, `#p=`, `#parties`).
    pub fn read(search: &str, hash: &str) -> Self {
        let code = search
            .trim_start_matches('?')
            .split('&')
            .find_map(|pair| pair.strip_prefix("party="))
            .filter(|code| crate::engine::party::is_invite_code(code));
        if let Some(code) = code {
            return Self::Join { code: code.into() };
        }
        if let Some(rest) = hash.strip_prefix("#c=") {
            let (id, party) = match rest.split_once("&p=") {
                Some((id, party)) => (id, Some(party)),
                None => (rest, None),
            };
            if is_id(id) && party.is_none_or(is_id) {
                return Self::Character { id: id.into(), party: party.map(Into::into) };
            }
        }
        if let Some(id) = hash.strip_prefix("#p=").filter(|id| is_id(id)) {
            return Self::Party { id: id.into() };
        }
        if hash == "#parties" { Self::Parties } else { Self::Roster }
    }

    /// What follows the page's path.
    pub fn url(&self) -> String {
        match self {
            Self::Roster => String::new(),
            Self::Character { id, party } => {
                let party = party.as_ref().map(|p| format!("&p={p}")).unwrap_or_default();
                format!("#c={id}{party}")
            }
            Self::Parties => "#parties".into(),
            Self::Party { id } => format!("#p={id}"),
            Self::Join { code } => format!("?party={code}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Build,
    Sheet,
    Spells,
    Inventory,
    Story,
    Advisor,
}

impl Tab {
    pub const ALL: [Self; 6] = [Self::Build, Self::Sheet, Self::Spells, Self::Inventory, Self::Story, Self::Advisor];
    pub fn id(self) -> &'static str {
        ["build", "sheet", "spells", "inventory", "story", "advisor"][self as usize]
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Go(Route),
    /// The address changed under us (back, forward).
    Address(Route),
    Quit,
    Retry,
    Dark(bool),
    Visible(bool),
    /// The page is being left: what waits is saved now.
    Flush,
    #[serde(skip)]
    Loaded(u16, String),
    SaveDue(String, u32),
    #[serde(skip)]
    Saved(String, bool),
    RetrySave(String),
    Create(GameSystem),
    Duplicate(String),
    AskDelete(String),
    #[serde(skip)]
    Deleted(String, Vec<Character>, bool),
    /// A change to the open character.
    Edit(Edit),
    Tab(Tab),
    /// What is typed into a field that is not the character's yet.
    Draft(String, String),
    PickerQuery(String, String),
    PickerOpen(String, String),
    ExportAll,
    Print,
    Copy(String, String),
    Copied(String, bool),
    CopiedOver(u32),
    ToastGone(u32),
    Dialog(dialog::Msg),
    Editor(editor::Msg),
    Roll(rolls::Msg),
    Parties(parties::Msg),
    Party(party::Msg),
    Advice(AdviceMsg),
    Import(ImportMsg),
}

#[derive(Serialize, Deserialize)]
pub enum AdviceMsg {
    Ask(String),
    Send,
    Clear,
    /// The level-up dialog's "Ask the advisor".
    LevelUp,
    #[serde(skip)]
    Answered(String, u16, String),
}

#[derive(Serialize, Deserialize)]
pub enum ImportMsg {
    Open,
    Close,
    Choose,
    Pasted,
    Over(bool),
    File(String),
    TooBig,
    Unread,
}

/// A character's portrait, read and shrunk in the browser.
pub(crate) type Portrait = (String, Option<String>);

pub struct Import {
    pub over: bool,
    pub error: String,
}

pub struct Toast {
    id: u32,
    error: bool,
    text: String,
}

pub struct App {
    pub(crate) signed_in: bool,
    pub(crate) route: Route,
    dark: bool,
    pub(crate) visible: bool,
    pub(crate) roster: Roster,
    pub(crate) advisor: Advisor,
    pub(crate) drafts: Dict<String>,
    pickers: Dict<(String, String)>,
    pub(crate) toasts: Vec<Toast>,
    next_toast: u32,
    pub(crate) copied: Option<(String, u32)>,
    pub(crate) dialog: Option<dialog::Dialog>,
    pub(crate) import: Option<Import>,
    pub(crate) editor: editor::Editor,
    pub(crate) rolls: rolls::Rolls,
    pub(crate) parties: parties::Parties,
    pub(crate) party: party::Party,
    /// The old local roster, read before the list is asked for.
    legacy: Option<String>,
    query_code: Option<String>,
}

/// The clock and the dice the engine asks for.
pub(crate) struct Env<'a> {
    clock: f64,
    words: &'a mut dyn FnMut() -> u32,
}

impl crate::engine::types::Env for Env<'_> {
    fn now(&self) -> f64 {
        self.clock
    }
    fn word(&mut self) -> u32 {
        (self.words)()
    }
}

/// `$body` with `$env` an [`Env`] on `$cx`'s clock and dice.
macro_rules! with_env {
    ($cx:ident, $env:ident => $body:expr) => {{
        let clock = $cx.clock;
        let mut words = || ($cx.random() * 4_294_967_296.0) as u32;
        let mut $env = $crate::ui::Env::new(clock, &mut words);
        $body
    }};
}
pub(crate) use with_env;

impl<'a> Env<'a> {
    pub(crate) fn new(clock: f64, words: &'a mut dyn FnMut() -> u32) -> Self {
        Self { clock, words }
    }
}

/// What a refused request says: the server's own words, or that something went wrong.
pub(crate) fn refusal(text: &str) -> String {
    Value::parse(text)
        .and_then(|v| v.get("error").str().map(str::to_owned))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| use_t("errors").s("generic", "Something went wrong").into())
}

pub(crate) fn summary(c: &Character) -> String {
    match c {
        Character::Dnd5e(c) => {
            let level: i32 = c.classes.iter().map(|k| k.level).sum();
            if level == 0 {
                return String::new();
            }
            let classes: Vec<String> = c.classes.iter().map(|k| format!("{} {}", k.class_id, k.level)).collect();
            format!("Level {level} · {}", classes.join(" / "))
        }
        Character::Pf2e(c) if !c.class_id.is_empty() => {
            format!("Level {} · {} {}", c.level, c.ancestry_id, c.class_id)
        }
        Character::Pf2e(_) => String::new(),
    }
}

impl App {
    pub(crate) fn draft(&self, key: &str) -> &str {
        self.drafts.get(key).map_or("", String::as_str)
    }

    pub(crate) fn picker_state(&self, key: &str) -> (&str, &str) {
        self.pickers.get(key).map_or(("", ""), |(q, o)| (q, o))
    }

    pub(crate) fn toast(&mut self, error: bool, text: impl Into<String>, cx: &mut Cx<Msg>) {
        self.next_toast += 1;
        self.toasts.push(Toast { id: self.next_toast, error, text: text.into() });
        cx.later(if error { 6000.0 } else { 4000.0 }, Msg::ToastGone(self.next_toast));
    }

    /// The character that is open, if it has arrived.
    pub(crate) fn character(&self) -> Option<&Character> {
        match &self.route {
            Route::Character { id, .. } => self.roster.get(id),
            _ => None,
        }
    }

    pub(crate) fn schedule(&mut self, turn: Turn, cx: &mut Cx<Msg>) {
        cx.later(store::SAVE_DELAY_MS, Msg::SaveDue(turn.0, turn.1));
    }

    fn put(&mut self, id: &str, body: &store::SaveBody, cx: &mut Cx<Msg>) {
        let id = id.to_owned();
        cx.send("PUT", &store::character_path(&id), Some(body), move |a| Msg::Saved(id, a.ok()));
    }

    fn flush(&mut self, cx: &mut Cx<Msg>) {
        for (id, body) in self.roster.flush() {
            self.put(&id, &body, cx);
        }
    }

    fn load(&mut self, cx: &mut Cx<Msg>) {
        if self.roster.begin_load() {
            cx.get(store::CHARACTERS_PATH, |a| Msg::Loaded(a.status, a.text));
        }
    }

    /// Sets the screen up for where it now is.
    fn arrive(&mut self, cx: &mut Cx<Msg>) {
        self.drafts = Dict::new();
        self.pickers = Dict::new();
        self.dialog = None;
        self.import = None;
        self.editor = editor::Editor::default();
        self.rolls = rolls::Rolls::default();
        self.parties.leave();
        self.party.leave();
        match self.route.clone() {
            Route::Roster => {}
            Route::Character { id, party } => self.open_character(&id, party, cx),
            Route::Parties => self.parties.open(cx),
            Route::Party { id } => self.party.open(&id, cx),
            Route::Join { code } => self.parties.preview(&code, cx),
        }
    }

    fn open_character(&mut self, id: &str, party: Option<String>, cx: &mut Cx<Msg>) {
        let Some(c) = self.roster.get(id) else { return };
        let begun = match c {
            Character::Dnd5e(c) => !c.classes.is_empty(),
            Character::Pf2e(c) => !c.class_id.is_empty(),
        };
        self.editor.tab = if begun { Tab::Sheet } else { Tab::Build };
        self.rolls.open(id, party);
        self.rolls.read_log(id, cx);
    }

    pub(crate) fn go(&mut self, route: Route, cx: &mut Cx<Msg>) {
        self.route = route;
        let _url = self.route.url();
        #[cfg(target_arch = "wasm32")]
        cx.run(move |_| browser::push(&_url));
        self.arrive(cx);
    }

    fn advise(&mut self, id: &str, question: &str, cx: &mut Cx<Msg>) {
        let Some(c) = self.roster.get(id) else { return };
        let Some(ask) = self.advisor.ask(c, question) else { return };
        let id = id.to_owned();
        cx.send("POST", ADVISOR_PATH, Some(&ask), move |a| Msg::Advice(AdviceMsg::Answered(id, a.status, a.text)));
    }

    fn toaster(&self) -> Markup {
        let t = use_t("shared");
        html! {
            div class="pointer-events-none fixed inset-x-0 top-0 z-100 flex flex-col items-center gap-2 px-3 pt-[calc(var(--app-safe-top)+1rem)] rmhc-noprint"
                role="region" aria-label=(t.s("notifications", "Notifications")) {
                @for toast in &self.toasts {
                    @let stripe = if toast.error { "var(--app-danger)" } else { "var(--app-success)" };
                    div data-key=(toast.id) role=(if toast.error { "alert" } else { "status" })
                        class="pointer-events-auto flex w-full max-w-sm items-center gap-2 rounded-app border border-app-border bg-app-surface px-3 py-2 text-sm text-app-text"
                        style={ "border-inline-start: 4px solid " (stripe) } {
                        span class="min-w-0 flex-1" { (toast.text) }
                        button type="button" class="inline-flex size-9 shrink-0 items-center justify-center rounded-app-sm pointer-coarse:size-11"
                            aria-label=(t.s("dismiss", "Dismiss")) data-do=(act(&Msg::ToastGone(toast.id))) { (icons::x("size-4")) }
                    }
                }
            }
        }
    }

    fn signed_out(&self) -> Markup {
        let t = widgets::tc();
        let back = match &self.query_code {
            Some(code) => format!("%2Frmhcharacters%3Fparty%3D{code}"),
            None => "%2Frmhcharacters".into(),
        };
        html! {
            div class="rmhc-page" {
                div class="flex justify-end" {
                    (widgets::button(widgets::V::Ghost, widgets::S::Default, &Msg::Quit,
                        html! { (icons::log_out("")) " " (t.s("roster.exit", "Exit")) }))
                }
                div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" {
                    p class="t-heading text-site-text" { (t.s("signin.title", "Sign in to build your characters")) }
                    p class="t-body max-w-prose text-site-text-muted" {
                        (t.s("signin.body-v2", "RMH Dungeons & Finders builds and runs D&D 5e (2024) and Pathfinder 2e (Remaster) characters, with a rules advisor you can ask anything. Characters are saved to your account, so they open on any device."))
                    }
                    div class="mt-2" {
                        a data-slot="button" class=(widgets::btn(widgets::V::Default, widgets::S::Default)) href={ "/login?callbackURL=" (back) } {
                            (use_t("common").s("sign-in", "Sign in"))
                        }
                    }
                }
            }
        }
    }

    fn page(&self) -> Markup {
        let t = widgets::tc();
        let loading = matches!(self.roster.status, Status::Idle | Status::Loading);
        if loading {
            return match self.route {
                Route::Roster => roster::view(self, true),
                _ => html! { p role="status" class="py-8 text-sm text-app-text-muted" { (t.s("app.loading", "Loading your characters…")) } },
            };
        }
        if self.roster.status == Status::Error {
            return html! {
                div class="flex flex-col items-start gap-3 py-8" {
                    p role="alert" class="text-sm text-app-text" { (t.s("app.loadFailed", "Your characters could not be loaded.")) }
                    (widgets::button(widgets::V::Default, widgets::S::Default, &Msg::Retry, html! { (t.s("app.retry", "Try again")) }))
                }
            };
        }
        match &self.route {
            Route::Join { .. } => parties::join_view(self),
            Route::Party { .. } => party::view(self),
            Route::Parties => parties::view(self),
            Route::Character { .. } => match self.character() {
                Some(c) => editor::view(self, c),
                None => roster::view(self, false),
            },
            Route::Roster => roster::view(self, false),
        }
    }
}

impl Game for App {
    const ID: &'static str = "rmhcharacters";
    const NAME: &'static str = "RMH Dungeons & Finders";
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            div class="app-theme rmhc-app app-light" data-app-theme="light" data-tier="app" {
                main class="app-page" { div class="rmhc-page" {} }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let code = start.query("party").filter(|c| crate::engine::party::is_invite_code(c)).map(str::to_owned);
        let mut app = App {
            signed_in: start.user.is_some(),
            route: code.clone().map(|code| Route::Join { code }).unwrap_or_default(),
            dark: false,
            visible: true,
            roster: Roster::default(),
            advisor: Advisor::default(),
            drafts: Dict::new(),
            pickers: Dict::new(),
            toasts: Vec::new(),
            next_toast: 0,
            copied: None,
            dialog: None,
            import: None,
            editor: editor::Editor::default(),
            rolls: rolls::Rolls::default(),
            parties: parties::Parties::default(),
            party: party::Party::default(),
            legacy: start.read(store::LEGACY_KEY),
            query_code: code,
        };
        #[cfg(target_arch = "wasm32")]
        cx.run(browser::install);
        if app.signed_in {
            app.load(cx);
            if matches!(app.route, Route::Join { .. }) {
                app.arrive(cx);
            }
        }
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Go(route) => {
                self.flush_if_leaving(&route, cx);
                self.go(route, cx);
                #[cfg(target_arch = "wasm32")]
                cx.run(|_| browser::top());
            }
            Msg::Address(route) => {
                if route != self.route {
                    self.route = route;
                    self.arrive(cx);
                }
            }
            Msg::Quit => {
                self.flush(cx);
                cx.go("/games");
            }
            Msg::Retry => {
                self.roster.status = Status::Idle;
                self.load(cx);
            }
            Msg::Dark(dark) => self.dark = dark,
            Msg::Visible(visible) => {
                self.visible = visible;
                if visible {
                    self.party.refocus(cx);
                }
            }
            Msg::Flush => self.flush(cx),
            Msg::Loaded(status, text) => {
                match (status, kit::json::read::<CharacterList>(&text)) {
                    (200..=299, Some(list)) => {
                        let stored = self.legacy.take();
                        let local = with_env!(cx, env => store::legacy_roster(stored.as_deref(), &mut env));
                        for id in self.roster.loaded(list.characters, local) {
                            if let Some(body) = self.roster.body(&id) {
                                self.put(&id, &body, cx);
                            }
                        }
                        self.arrive(cx);
                    }
                    _ => self.roster.load_failed(),
                }
            }
            Msg::SaveDue(id, turn) => {
                if let Some(body) = self.roster.due(&id, turn) {
                    self.put(&id, &body, cx);
                }
            }
            Msg::Saved(id, ok) => {
                if self.roster.saved(&id, ok) {
                    cx.forget(store::LEGACY_KEY);
                }
            }
            Msg::RetrySave(id) => {
                if let Some(body) = self.roster.body(&id) {
                    self.put(&id, &body, cx);
                }
            }
            Msg::Create(system) => {
                let turn = with_env!(cx, env => self.roster.create(system, &mut env));
                let id = turn.0.clone();
                self.schedule(turn, cx);
                self.go(Route::Character { id, party: None }, cx);
            }
            Msg::Duplicate(id) => {
                if let Some(turn) = with_env!(cx, env => self.roster.duplicate(&id, &mut env)) {
                    self.schedule(turn, cx);
                }
            }
            Msg::AskDelete(id) => self.dialog = Some(dialog::Dialog::DeleteCharacter(id)),
            Msg::Deleted(_, before, ok) => {
                if !ok {
                    self.roster.restore(before);
                    let text = widgets::tc().s("roster.deleteFailed", "That character could not be deleted. Try again.");
                    self.toast(true, text, cx);
                }
            }
            Msg::Edit(change) => edit::apply(self, change, cx),
            Msg::Tab(tab) => {
                self.editor.tab = tab;
                self.pickers = Dict::new();
            }
            Msg::Draft(key, value) => self.drafts.insert(key, value),
            Msg::PickerQuery(key, q) => {
                let open = self.picker_state(&key).1.to_owned();
                self.pickers.insert(key, (q, open));
            }
            Msg::PickerOpen(key, open) => {
                let q = self.picker_state(&key).0.to_owned();
                self.pickers.insert(key, (q, open));
            }
            Msg::ExportAll => {
                let _file = crate::engine::formats::roster_bundle(&self.roster.characters);
                #[cfg(target_arch = "wasm32")]
                cx.run(move |_| browser::download(&_file.filename, _file.mime, &_file.body));
            }
            Msg::Print => {
                self.editor.tab = Tab::Sheet;
                #[cfg(target_arch = "wasm32")]
                cx.run(|_| browser::print());
            }
            Msg::Copy(key, _text) => {
                #[cfg(target_arch = "wasm32")]
                cx.run(move |send| browser::copy(&_text, key, send));
                #[cfg(not(target_arch = "wasm32"))]
                let _ = key;
            }
            Msg::Copied(key, ok) => {
                if key == "invite" {
                    let t = use_t("character-party");
                    if ok {
                        self.toast(false, t.s("invite.copied", "Link copied."), cx);
                    } else {
                        let text = t.s("invite.copyFailed", "The link could not be copied. Select it and copy it by hand.");
                        self.toast(true, text, cx);
                    }
                } else if ok {
                    self.next_toast += 1;
                    self.copied = Some((key, self.next_toast));
                    cx.later(2000.0, Msg::CopiedOver(self.next_toast));
                }
            }
            Msg::CopiedOver(n) => {
                if self.copied.as_ref().is_some_and(|c| c.1 == n) {
                    self.copied = None;
                }
            }
            Msg::ToastGone(id) => self.toasts.retain(|t| t.id != id),
            Msg::Dialog(msg) => dialog::update(self, msg, cx),
            Msg::Editor(msg) => editor::update(self, msg, cx),
            Msg::Roll(msg) => rolls::update(self, msg, cx),
            Msg::Parties(msg) => parties::update(self, msg, cx),
            Msg::Party(msg) => party::update(self, msg, cx),
            Msg::Advice(msg) => self.advice(msg, cx),
            Msg::Import(msg) => roster::import(self, msg, cx),
        }
    }

    fn view(&self) -> Markup {
        let theme = if self.dark { "app-theme rmhc-app" } else { "app-theme rmhc-app app-light" };
        html! {
            div class=(theme) data-app-theme=(if self.dark { "dark" } else { "light" }) data-tier="app" {
                (self.toaster())
                main class="app-page" {
                    @if !self.signed_in {
                        (self.signed_out())
                    } @else {
                        div class="rmhc-page" { (self.page()) }
                    }
                }
                (dialog::view(self))
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.dialog && key.key == "Escape" {
            return Some(Msg::Dialog(dialog::Msg::Close));
        }
        None
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Flush)
    }
}

impl App {
    fn flush_if_leaving(&mut self, next: &Route, cx: &mut Cx<Msg>) {
        if *next != self.route {
            self.flush(cx);
        }
    }

    fn advice(&mut self, msg: AdviceMsg, cx: &mut Cx<Msg>) {
        let open = self.character().map(|c| c.id.clone());
        match msg {
            AdviceMsg::Ask(question) => {
                if let Some(id) = open {
                    self.drafts.remove("advisor");
                    self.advise(&id, &question, cx);
                }
            }
            AdviceMsg::Send => {
                let question = self.draft("advisor").to_owned();
                if let Some(id) = open {
                    if question.trim().is_empty() || self.advisor.thread(&id).busy {
                        return;
                    }
                    self.drafts.remove("advisor");
                    self.advise(&id, &question, cx);
                }
            }
            AdviceMsg::Clear => {
                if let Some(id) = open {
                    self.advisor.clear(&id);
                }
            }
            AdviceMsg::LevelUp => {
                self.editor.level_up = None;
                self.editor.tab = Tab::Advisor;
                if let Some(id) = open {
                    let q = widgets::tc().s("advisor.q.levelUp", "What should I take when I level up?");
                    self.advise(&id, q, cx);
                }
            }
            AdviceMsg::Answered(id, status, text) => {
                let reply = if (200..300).contains(&status) { kit::json::read::<AdvisorReply>(&text) } else { None };
                self.advisor.answered(&id, status, reply);
            }
        }
    }
}
