//! The pages. Each address is a document of its own (`Route::of`), which asks for what its page shows; the sidebar,
//! the banner and the Sahur overlay are on all of them as React's layout has them.

pub mod api;
mod incidents;
mod parts;
mod play;
mod profile;
mod puzzles;
mod safehouse;
mod sahur;
mod sfx;
mod shell;

use std::collections::BTreeSet;

use kit::{Answer, Cx, Game, Html, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::host;
pub use play::{Phase, Player};
pub use profile::{Ledger, Settings};
pub use safehouse::Recruiting;

pub const MODES: [&str; 5] = ["ALIBI", "SPECTRUM", "OUTCAST", "CHAINLINK", "IMPOSTOR"];
/// Which day's Sahur greeting this device has shown.
pub const GREETED: &str = "rmh:doctrine:sahur-greeted";

const SAHUR_POLL_MS: f64 = 30_000.0;
const REPUTATION_POLL_MS: f64 = 120_000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Dashboard,
    Puzzles,
    Play(String),
    Archive,
    Leaderboard,
    Safehouse,
    Drops,
    Recruit,
    Incidents,
    Sahur,
    Profile,
    Standings,
    Xp,
    Settings,
}

impl Route {
    pub fn of(path: &str) -> Self {
        match path.trim_end_matches('/').strip_prefix("/strategies").unwrap_or("") {
            "/puzzles" => Self::Puzzles,
            "/puzzles/archive" => Self::Archive,
            "/puzzles/leaderboard" => Self::Leaderboard,
            "/safehouse" => Self::Safehouse,
            "/safehouse/drops" => Self::Drops,
            "/safehouse/recruit" => Self::Recruit,
            "/incidents" => Self::Incidents,
            "/sahur" => Self::Sahur,
            "/profile" => Self::Profile,
            "/profile/reputation" => Self::Standings,
            "/profile/xp" => Self::Xp,
            "/profile/settings" => Self::Settings,
            other => other.strip_prefix("/puzzles/").map_or(Self::Dashboard, |mode| Self::Play(mode.into())),
        }
    }
}

/// Something the server was asked for.
#[derive(Debug)]
pub enum Load<T> {
    Wait,
    Had(T),
    /// It refused or did not answer.
    No,
}

impl<T> Load<T> {
    pub fn had(&self) -> Option<&T> {
        match self {
            Self::Had(had) => Some(had),
            _ => None,
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self, Self::Wait)
    }

    /// An answer. One that fails leaves what was already had.
    fn take(&mut self, answer: Answer)
    where
        T: for<'de> Deserialize<'de>,
    {
        match answer.found() {
            Some(found) => *self = Self::Had(found),
            None if self.waits() => *self = Self::No,
            None => {}
        }
    }
}

/// What an answer is to.
#[derive(Debug)]
pub enum What {
    Sahur,
    Reputation,
    Today,
    Incidents,
    Scores(usize),
    Standings,
    Activity,
    Content,
    Disclosures,
    /// The answer to the puzzle played since the `n`th start.
    Submitted(u32),
    Replay(u32),
    Reacted(String),
    Recruited,
    Ledger(bool),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Enter,
    Select(String),
    /// An item of a chain or a spectrum, one place up or down.
    Move(usize, bool),
    Grab(usize),
    Over(usize),
    Drop,
    Submit,
    PlayAgain,
    Share,
    Tab(usize),
    /// The target's kind, its id and the reaction.
    React(u8, String, usize),
    Message(String),
    Skills(String),
    Generate,
    Copy,
    CopyOver(u32),
    Another,
    Language(String),
    Zone(String),
    Retry,
    More,
    #[serde(skip)]
    Second,
    #[serde(skip)]
    PollSahur,
    #[serde(skip)]
    PollReputation,
    #[serde(skip)]
    Greeted,
    #[serde(skip)]
    Copied(bool),
    #[serde(skip)]
    Answered(What, Answer),
}

pub struct Doctrine {
    pub route: Route,
    pub member: bool,
    /// `Date.now()` at the last message.
    pub now: f64,
    pub sahur_active: bool,
    pub sahur_minutes: i64,
    /// The greeting that covers the page as the window opens.
    pub greeting: bool,
    greeted: Option<String>,
    pub reputation: Load<api::Reputation>,
    pub today: Load<Vec<api::Puzzle>>,
    pub incidents: Load<Vec<api::Incident>>,
    pub tab: usize,
    pub scores: [Load<Vec<api::Score>>; 5],
    pub standings: Load<Vec<api::Standing>>,
    pub activity: Load<api::Activity>,
    pub content: Load<api::Feed>,
    pub disclosures: Load<Vec<api::Disclosure>>,
    pub player: Player,
    pub recruiting: Recruiting,
    pub ledger: Ledger,
    pub settings: Settings,
    /// The things whose reaction is on its way.
    pub reacting: BTreeSet<String>,
    pub origin: String,
}

/// What goes into a query.
pub(crate) fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let hex = b"0123456789ABCDEF";
            out.push('%');
            out.push(char::from(hex[usize::from(byte >> 4)]));
            out.push(char::from(hex[usize::from(byte & 15)]));
        }
    }
    out
}

pub(crate) fn ask(cx: &mut Cx<Msg>, path: &str, what: What) {
    cx.get(path, move |answer| Msg::Answered(what, answer));
}

impl Doctrine {
    fn scores(&self, cx: &mut Cx<Msg>) {
        let path = [
            "/api/doctrine/puzzles/leaderboard?mode=",
            MODES[self.tab],
            "&date=",
            &crate::engine::utc_day(cx.clock),
            "&limit=50",
        ]
        .concat();
        ask(cx, &path, What::Scores(self.tab));
    }

    fn answered(&mut self, what: What, answer: Answer, cx: &mut Cx<Msg>) {
        match what {
            What::Sahur => {
                if let Some(api::SahurAnswer { status }) = answer.found() {
                    self.sahur_minutes = status.minutes_remaining;
                    let opened = status.active && !self.sahur_active;
                    self.sahur_active = status.active;
                    let day = crate::engine::day_key(host::today(cx.clock));
                    if opened && self.greeted.as_ref() != Some(&day) {
                        self.greeting = true;
                        self.greeted = Some(day.clone());
                        cx.store(GREETED, &day);
                        cx.later(3_000.0, Msg::Greeted);
                    }
                    if !status.active {
                        self.greeting = false;
                    }
                }
            }
            What::Reputation => self.reputation.take(answer),
            What::Today => self.today.take(answer),
            What::Incidents => self.incidents.take(answer),
            What::Scores(tab) => self.scores[tab].take(answer),
            What::Standings => self.standings.take(answer),
            What::Activity => self.activity.take(answer),
            What::Content => self.content.take(answer),
            What::Disclosures => self.disclosures.take(answer),
            What::Submitted(start) => self.submitted(start, answer, cx),
            What::Replay(start) => self.replayed(start, answer),
            What::Reacted(id) => {
                self.reacting.remove(&id);
            }
            What::Recruited => self.recruiting.answered(answer),
            What::Ledger(more) => self.ledger.answered(more, answer),
        }
    }
}

impl Game for Doctrine {
    const ID: &'static str = "rmh-strategies";
    const NAME: &'static str = "RMH Strategies";
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="doctrine-layout flex flex-col" {} }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let route = Route::of(start.path());
        let mut it = Self {
            route: route.clone(),
            member: start.user.is_some(),
            now: cx.clock,
            sahur_active: false,
            sahur_minutes: 0,
            greeting: false,
            greeted: start.read(GREETED),
            reputation: Load::Wait,
            today: Load::Wait,
            incidents: Load::Wait,
            tab: 0,
            scores: [Load::Wait, Load::Wait, Load::Wait, Load::Wait, Load::Wait],
            standings: Load::Wait,
            activity: Load::Wait,
            content: Load::Wait,
            disclosures: Load::Wait,
            player: Player::default(),
            recruiting: Recruiting::default(),
            ledger: Ledger::default(),
            settings: Settings::default(),
            reacting: BTreeSet::new(),
            origin: Start::address_of(""),
        };
        ask(cx, "/api/doctrine/sahur/status", What::Sahur);
        cx.later(SAHUR_POLL_MS, Msg::PollSahur);
        // A visitor has none, and is not asked about: React asks, hears 401 and shows the same nothing.
        if start.user.is_some() && matches!(route, Route::Dashboard | Route::Puzzles | Route::Profile) {
            ask(cx, "/api/doctrine/reputation", What::Reputation);
            cx.later(REPUTATION_POLL_MS, Msg::PollReputation);
        }
        match route {
            Route::Dashboard => {
                ask(cx, "/api/doctrine/incidents?limit=3", What::Incidents);
                ask(cx, "/api/doctrine/puzzles/today", What::Today);
            }
            Route::Puzzles => ask(cx, "/api/doctrine/puzzles/today", What::Today),
            Route::Play(_) => {
                ask(cx, "/api/doctrine/puzzles/today", What::Today);
                cx.later(1_000.0, Msg::Second);
            }
            Route::Leaderboard => it.scores(cx),
            Route::Safehouse => ask(cx, "/api/doctrine/safehouse/content", What::Content),
            Route::Drops => ask(cx, "/api/doctrine/safehouse/disclosures", What::Disclosures),
            Route::Incidents => ask(cx, "/api/doctrine/incidents?limit=20", What::Incidents),
            Route::Profile => {
                let path = ["/api/doctrine/reputation/activity?tz=", &encode(&host::zone())].concat();
                ask(cx, &path, What::Activity);
            }
            Route::Standings => ask(cx, "/api/doctrine/reputation/leaderboard?limit=50", What::Standings),
            Route::Xp => it.ledger.ask(cx, None),
            Route::Settings => it.settings = Settings::read(),
            Route::Archive | Route::Recruit | Route::Sahur => {}
        }
        it
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.clock;
        match msg {
            Msg::Enter | Msg::Greeted => self.greeting = false,
            Msg::Select(name) => self.select(name),
            Msg::Move(from, up) => {
                let to = if up { from.checked_sub(1) } else { Some(from + 1) };
                if let Some(to) = to {
                    self.reorder(from, to);
                }
            }
            Msg::Grab(at) => self.player.held = Some(at),
            Msg::Over(at) => {
                if let Some(from) = self.player.held
                    && from != at
                    && at < self.player.order.len()
                {
                    self.reorder(from, at);
                    self.player.held = Some(at);
                }
            }
            Msg::Drop => self.player.held = None,
            Msg::Submit => self.submit(cx),
            Msg::PlayAgain => self.play_again(cx),
            Msg::Share => self.share(cx),
            Msg::Tab(tab) => {
                if tab < MODES.len() && tab != self.tab {
                    self.tab = tab;
                    self.scores(cx);
                }
            }
            Msg::React(kind, id, reaction) => self.react(kind, id, reaction, cx),
            Msg::Message(text) => self.recruiting.message = text,
            Msg::Skills(text) => self.recruiting.skills = text,
            Msg::Generate => self.recruiting.generate(cx),
            Msg::Copy => {
                if let Some(code) = &self.recruiting.code {
                    cx.copy(&safehouse::link(&self.origin, code), Msg::Copied);
                }
            }
            Msg::Copied(done) => {
                if done {
                    self.recruiting.copied += 1;
                    self.recruiting.shows_copied = true;
                    cx.later(2_000.0, Msg::CopyOver(self.recruiting.copied));
                }
            }
            Msg::CopyOver(n) => {
                if n == self.recruiting.copied {
                    self.recruiting.shows_copied = false;
                }
            }
            Msg::Another => (self.recruiting.code, self.recruiting.message) = (None, String::new()),
            Msg::Language(code) => host::speak(&code),
            Msg::Zone(zone) => self.settings.zone = zone,
            Msg::Retry => self.ledger.retry(cx),
            Msg::More => self.ledger.more(cx),
            Msg::Second => cx.later(1_000.0, Msg::Second),
            Msg::PollSahur => {
                ask(cx, "/api/doctrine/sahur/status", What::Sahur);
                cx.later(SAHUR_POLL_MS, Msg::PollSahur);
            }
            Msg::PollReputation => {
                ask(cx, "/api/doctrine/reputation", What::Reputation);
                cx.later(REPUTATION_POLL_MS, Msg::PollReputation);
            }
            Msg::Answered(what, answer) => self.answered(what, answer, cx),
        }
        self.settle(cx.now);
    }

    fn view(&self) -> Html {
        let theme = match self.route {
            Route::Safehouse => Some("safehouse"),
            Route::Sahur if self.sahur_active => Some("sahur"),
            _ => None,
        };
        let c = use_t("c-doctrine");
        // A puzzle is drawn without the sidebar, edge to edge.
        if let Route::Play(mode) = &self.route {
            return html! {
                div class="doctrine-layout" data-theme=[theme] {
                    (sahur::overlay(self, c))
                    (play::page(self, mode))
                }
            };
        }
        let page = match &self.route {
            Route::Dashboard => shell::dashboard(self),
            Route::Puzzles => puzzles::index(self),
            Route::Archive => puzzles::archive(),
            Route::Leaderboard => puzzles::leaderboard(self),
            Route::Safehouse => safehouse::feed(self),
            Route::Drops => safehouse::drops(self),
            Route::Recruit => safehouse::recruit(self),
            Route::Incidents => incidents::page(self),
            Route::Sahur => sahur::page(self),
            Route::Profile => profile::page(self),
            Route::Standings => profile::standings(self),
            Route::Xp => profile::ledger(self),
            Route::Settings => profile::settings(self),
            Route::Play(_) => html! {},
        };
        html! {
            div class="doctrine-layout flex flex-col" data-theme=[theme] {
                (shell::banner(c))
                div class="flex flex-1 min-h-0" {
                    aside class="hidden md:block w-56 shrink-0 doctrine-sidebar sticky top-0 h-[calc(100dvh-1.75rem)] overflow-y-auto" {
                        (shell::nav(self, c))
                    }
                    main class="flex-1 min-w-0" { (page) }
                }
                (shell::mobile_nav(self))
                (sahur::overlay(self, c))
            }
        }
    }
}
