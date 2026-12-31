//! The screens. The app is one page of the kit's with the React app's addresses in it: moving between them keeps the
//! hub's connection and the room, as React's store does.

pub mod chart;
pub mod intl;
pub mod lessons;
pub mod library;
pub mod net;
pub mod parts;
pub mod race;
pub mod solo;

use kit::{Cx, Game, Html, Key, Live, Start, html, use_t};
use serde::{Deserialize, Serialize};

/// `zustand`'s `persist` under `rmhtype-settings`.
const SETTINGS_KEY: &str = "rmhtype-settings";
/// `lib/core/persist.ts`'s envelope.
const LAYOUT_KEY: &str = "rmh:rmhtype:layout";
const TOAST_MS: f64 = 5_000.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub show_chat: bool,
    pub sound_effects: bool,
    pub solo_difficulty: String,
    pub solo_passage_length: String,
    pub race_ghost: bool,
    pub record_key_stats: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            show_chat: true,
            sound_effects: true,
            solo_difficulty: "medium".into(),
            solo_passage_length: "medium".into(),
            race_ghost: true,
            record_key_stats: true,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    state: KeptState,
    version: u32,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct KeptState {
    settings: Settings,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    v: u32,
    d: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Status {
    #[default]
    Idle,
    Connecting,
    Connected,
    Lost,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Success,
    Error,
    Warning,
    Info,
}

pub struct Toast {
    pub id: u32,
    pub kind: Kind,
    pub text: String,
}

/// `useConfirm`'s question, and what yes does.
pub struct Confirm {
    pub title: String,
    pub description: String,
    pub confirm: String,
    pub danger: bool,
    pub yes: Msg,
}

/// What every page has: what React keeps in its store, and the frame's own.
#[derive(Default)]
pub struct Shared {
    pub user_id: String,
    pub settings: Settings,
    pub layout: String,
    pub status: Status,
    pub joined: bool,
    pub waiting: Option<net::Waiting>,
    pub room: Option<net::Room>,
    pub pending_room: Option<String>,
    pub pending_practice: Option<String>,
    pub toasts: Vec<Toast>,
    toast_id: u32,
    pub confirm: Option<Confirm>,
    /// `Date.now()` and `performance.now()` of the message being handled.
    pub clock: f64,
    pub now: f64,
}

impl Shared {
    pub fn toast(&mut self, cx: &mut Cx<Msg>, kind: Kind, text: impl Into<String>) {
        self.toast_id += 1;
        self.toasts.push(Toast { id: self.toast_id, kind, text: text.into() });
        cx.later(TOAST_MS, Msg::Dismiss(self.toast_id));
    }

    pub fn keep_settings(&self, cx: &mut Cx<Msg>) {
        cx.store_json(SETTINGS_KEY, &Kept { state: KeptState { settings: self.settings.clone() }, version: 0 });
    }

    pub fn set_layout(&mut self, cx: &mut Cx<Msg>, layout: &str) {
        if crate::engine::LAYOUTS.contains(&layout) {
            self.layout = layout.into();
            cx.store_json(LAYOUT_KEY, &Envelope { v: 1, d: layout.into() });
        }
    }

    /// Connects to the hub, once for the page.
    pub fn connect(&mut self, cx: &mut Cx<Msg>) {
        if !self.joined {
            self.joined = true;
            self.status = Status::Connecting;
            cx.join("/socket/", |live| Msg::Heard(Heard::from(live)));
        }
    }

    pub fn connected(&self) -> bool {
        self.status == Status::Connected
    }

    /// Sends the hub an event; false while there is no connection to send it on.
    pub fn emit(&self, cx: &mut Cx<Msg>, name: &str, data: &impl Serialize) -> bool {
        if !self.connected() {
            return false;
        }
        cx.emit(name, data);
        true
    }

    pub fn ask(&mut self, title: String, description: String, confirm: String, danger: bool, yes: Msg) {
        self.confirm = Some(Confirm { title, description, confirm, danger, yes });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Landing,
    Solo { text: Option<String>, challenge: Option<String> },
    Multiplayer,
    Room(String),
    Texts,
    Progress,
    Challenges,
    Daily,
    Lessons,
    Lesson(String),
}

impl Page {
    /// The React routes under `/rmhtype`. None for an address that is not one of them.
    pub fn at(path: &str, query: &str) -> Option<Self> {
        let param = |name: &str| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
                .map(intl::decode)
                .filter(|value| !value.is_empty() && value.len() <= 40)
        };
        let rest = path.strip_prefix("/rmhtype")?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        Some(match rest {
            "" => Self::Landing,
            "/solo" => Self::Solo { text: param("text"), challenge: param("challenge") },
            "/multiplayer" => Self::Multiplayer,
            "/texts" => Self::Texts,
            "/progress" => Self::Progress,
            "/challenges" => Self::Challenges,
            "/daily" => Self::Daily,
            "/lessons" => Self::Lessons,
            _ => {
                if let Some(id) = rest.strip_prefix("/lessons/") {
                    Self::Lesson(id.into())
                } else {
                    let code = rest.strip_prefix('/').filter(|code| !code.contains('/'))?;
                    Self::Room(intl::decode(code).to_uppercase())
                }
            }
        })
    }

    /// The document's title, as `noindexHead` has it.
    fn title(&self) -> &'static str {
        match self {
            Self::Landing => "RMH Type | RMH Studios",
            Self::Solo { .. } => "Typing Practice | RMH Studios",
            Self::Multiplayer => "Typing Multiplayer | RMH Studios",
            Self::Room(_) => "Typing Room | RMH Studios",
            Self::Texts => "Your Typing Texts | RMH Studios",
            Self::Progress => "Typing Progress | RMH Studios",
            Self::Challenges => "Typing Challenges | RMH Studios",
            Self::Daily => "Daily Typing Challenge | RMH Studios",
            Self::Lessons => "Touch-typing Lessons | RMH Studios",
            Self::Lesson(_) => "Typing Lesson | RMH Studios",
        }
    }
}

/// What came from the hub, as a message.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Heard {
    Connected,
    Lost,
    Event(String, String),
}

impl From<Live> for Heard {
    fn from(live: Live) -> Self {
        match live {
            Live::Connected { .. } => Self::Connected,
            Live::Lost => Self::Lost,
            Live::Event(name, data) => Self::Event(name, data),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    /// A link or a button that leads to a page.
    Go(String),
    /// Back or Forward.
    Address(String, String),
    Dismiss(u32),
    Heard(Heard),
    ConfirmYes,
    ConfirmNo,
    CopyInvite,
    Copied(u8, bool),
    Solo(solo::SoloMsg),
    Race(race::RaceMsg),
    Lessons(lessons::LessonsMsg),
    Library(library::LibraryMsg),
}

pub struct App {
    pub s: Shared,
    pub page: Page,
    pub solo: solo::Solo,
    pub race: race::Race,
    pub lessons: lessons::Lessons,
    pub library: library::Library,
}

impl App {
    /// Goes to a page of this app, or leaves for one of the site's.
    pub fn go(&mut self, url: &str, cx: &mut Cx<Msg>) {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        match Page::at(path, query) {
            Some(page) => {
                cx.push(url, page.title());
                self.enter(page, cx);
            }
            None => cx.go(url),
        }
    }

    /// What React does as a page's component mounts and the one before unmounts.
    fn enter(&mut self, page: Page, cx: &mut Cx<Msg>) {
        self.s.confirm = None;
        solo::leave(self, cx);
        self.page = page;
        match self.page.clone() {
            Page::Landing => race::enter_landing(self, cx),
            Page::Multiplayer => race::enter_multiplayer(self, cx),
            Page::Room(code) => race::enter_room(self, &code, cx),
            Page::Solo { text, challenge } => solo::enter(self, text, challenge, cx),
            Page::Lessons => lessons::enter_index(self, cx),
            Page::Lesson(id) => lessons::enter_lesson(self, &id, cx),
            Page::Daily => lessons::enter_daily(self, cx),
            Page::Texts => library::enter_texts(self, cx),
            Page::Progress => library::enter_progress(self, cx),
            Page::Challenges => library::enter_challenges(self, cx),
        }
    }

    fn heard(&mut self, heard: Heard, cx: &mut Cx<Msg>) {
        match heard {
            Heard::Connected => {
                self.s.status = Status::Connected;
                let code =
                    self.s.room.as_ref().map(|room| room.room_code.clone()).or_else(|| self.s.pending_room.clone());
                if let Some(code) = code {
                    cx.emit("rmhtype:room:join", &net::Code { room_code: &code });
                }
                race::connected(self, cx);
            }
            Heard::Lost => {
                self.s.status = Status::Lost;
                self.s.waiting = None;
            }
            Heard::Event(name, data) => match &*name {
                "rmhtype:peers:waiting" => {
                    self.s.waiting = kit::json::read::<net::Waiting>(&data).filter(|w| !w.peers.is_empty());
                    cx.later(250.0, Msg::Race(race::RaceMsg::PeerTick));
                }
                name if name.starts_with("rmhtype:solo:") => solo::heard(self, name, &data, cx),
                "rmhtype:error" => {
                    let error: net::HubError = kit::json::read(&data).unwrap_or_default();
                    let message = error.message.unwrap_or_else(|| "An error occurred.".into());
                    match error.code {
                        Some(code) => self.solo.refusal = Some((message, code)),
                        None => self.s.toast(cx, Kind::Error, message),
                    }
                }
                name => race::heard(self, name, &data, cx),
            },
        }
    }
}

impl Game for App {
    const ID: &'static str = "rmhtype";
    const NAME: &'static str = "RMH Type";
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let settings = start.read_json::<Kept>(SETTINGS_KEY).map(|kept| kept.state.settings).unwrap_or_default();
        let layout = start
            .read_json::<Envelope>(LAYOUT_KEY)
            .filter(|env| env.v <= 1 && crate::engine::LAYOUTS.contains(&&*env.d))
            .map_or_else(|| "qwerty".into(), |env| env.d);
        let user_id = start.user.as_ref().map(|user| user.id.clone()).unwrap_or_default();
        let mut app = Self {
            s: Shared { user_id, settings, layout, clock: cx.clock, now: cx.now, ..Shared::default() },
            page: Page::Landing,
            solo: solo::Solo::default(),
            race: race::Race::default(),
            lessons: lessons::Lessons::default(),
            library: library::Library::default(),
        };
        // Not for an address the server does not draw.
        let query = ["text", "challenge"]
            .iter()
            .filter_map(|name| Some([name, "=", start.query(name)?].concat()))
            .collect::<Vec<_>>()
            .join("&");
        let page = Page::at(start.path(), &query).unwrap_or(Page::Landing);
        app.enter(page, cx);
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        (self.s.clock, self.s.now) = (cx.clock, cx.now);
        match msg {
            Msg::Go(url) => self.go(&url, cx),
            Msg::Address(path, query) => {
                if let Some(page) = Page::at(&path, &query) {
                    self.enter(page, cx);
                }
            }
            Msg::Dismiss(id) => self.s.toasts.retain(|toast| toast.id != id),
            Msg::Heard(heard) => self.heard(heard, cx),
            Msg::ConfirmYes => {
                if let Some(confirm) = self.s.confirm.take() {
                    self.update(confirm.yes, cx);
                }
            }
            Msg::ConfirmNo => self.s.confirm = None,
            Msg::CopyInvite => race::copy_invite(self, cx),
            Msg::Copied(what, done) => {
                let t = use_t("c-rmhtype");
                match (what, done) {
                    (0, true) => self.s.toast(cx, Kind::Success, t.s("result-copied", "Result copied")),
                    (0, false) => self.s.toast(cx, Kind::Error, t.s("result-copy-failed", "Could not copy the result")),
                    (1, _) => self.s.toast(cx, Kind::Info, t.s("invite-link-copied", "Invite link copied!")),
                    (_, done) => lessons::copied(self, done),
                }
            }
            Msg::Solo(msg) => solo::update(self, msg, cx),
            Msg::Race(msg) => race::update(self, msg, cx),
            Msg::Lessons(msg) => lessons::update(self, msg, cx),
            Msg::Library(msg) => library::update(self, msg, cx),
        }
    }

    fn view(&self) -> Html {
        let inner = match &self.page {
            Page::Landing => race::landing(self),
            Page::Multiplayer => race::multiplayer(self),
            Page::Room(_) => race::room(self),
            Page::Solo { .. } => solo::view(self),
            Page::Lessons => lessons::index(self),
            Page::Lesson(_) => lessons::lesson(self),
            Page::Daily => lessons::daily(self),
            Page::Texts => library::texts(self),
            Page::Progress => library::progress(self),
            Page::Challenges => library::challenges(self),
        };
        parts::shell(&self.s, html! { (inner) (library::dialogs(self)) (confirm(&self.s)) })
    }

    fn address(&self, path: &str, query: &str) -> Option<Msg> {
        Some(Msg::Address(path.into(), query.into()))
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.key == "Escape" {
            if self.s.confirm.is_some() {
                return Some(Msg::ConfirmNo);
            }
            if let Some(msg) = library::escape(self).or_else(|| race::escape(self)) {
                return Some(msg);
            }
        }
        match &self.page {
            Page::Solo { .. } if !key.dialog => solo::key(self, key),
            Page::Lesson(_) => lessons::lesson_key(self, key),
            Page::Daily => lessons::daily_key(self, key),
            _ => library::key(self, key),
        }
    }

    fn playing(&self) -> bool {
        solo::typing(self) || self.s.room.as_ref().is_some_and(|room| room.status == "TYPING")
    }

    #[cfg(target_arch = "wasm32")]
    fn shown(&mut self, root: &kit::browser::web_sys::Element) {
        shown::after(self, root);
    }
}

fn confirm(s: &Shared) -> Html {
    let t = use_t("c-ui");
    let Some(ask) = &s.confirm else { return html! {} };
    let look = if ask.danger { parts::Look::Danger } else { parts::Look::Default };
    parts::dialog(
        &Msg::ConfirmNo,
        "confirm-title",
        false,
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="confirm-title" class="flex items-center gap-2 text-lg font-semibold" {
                    @if ask.danger { (parts::icon("AlertTriangle", "h-5 w-5 shrink-0 text-site-danger")) }
                    (ask.title)
                }
                @if !ask.description.is_empty() { p class="text-sm text-site-text-muted" { (ask.description) } }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                (parts::button(parts::Look::Default, parts::Size::Default, &Msg::ConfirmNo, false, html! { (t.s("cancel", "Cancel")) }))
                (parts::button(look, parts::Size::Default, &Msg::ConfirmYes, false, html! { (ask.confirm) }))
            }
        },
    )
}

/// What only the browser can do: keep the typed place in sight, keep the chat at its end, and publish the height of a
/// software keyboard (`hooks/useKeyboardInset.ts`).
#[cfg(target_arch = "wasm32")]
mod shown;
