//! The screens, and what happens between them (`LaundryGame.tsx`, `store.ts`): the round, the way to one alone, the
//! sending of its score, and what is shown. The hub's part is `hub`.

pub mod arcade;
mod hand;
mod hub;
mod hud;
mod lobby;
mod menu;
mod parts;
mod results;
mod scene;
#[cfg(target_arch = "wasm32")]
mod weave;

use kit::cx::Touch;
use kit::{Answer, Cx, Game, Html, Key, Live, Start, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::assist::{Assists, Profile, Settings};
use crate::engine::data::{DEFAULT_DURATION, Difficulty, RULES};
use crate::engine::protocol::{self as said, Out, Report, c2s};
use crate::engine::round::Round;
use arcade::{Kind, Pending, Plan};
use hand::Hand;
use hub::Wire;
use menu::Read;
pub use menu::Which;
use parts::t;
use results::{Alone, Note, Sent};
use scene::Room;

const PAGE: &str = "/laundry-sort";
const SCORE: &str = "/api/laundry-sort/score";
const ASSISTS: &str = "/api/settings/game-assists";
const ASSIST_RUN: &str = "/api/games/laundry-sort/assist-run";
const BASKET: &str = "/api/arcade/basket";
const RUNS: &str = "/api/arcade/runs";
/// How long a race's end is waited for before the player is offered the way out.
const PATIENCE_MS: f64 = 20_000.0;
/// The room is drawn when something happens, and this often besides: a graphics card that was away is back.
const LOOK_MS: f64 = 2_000.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Seconds(i32),
    Pace(Difficulty),
    Solo,
    Basket,
    Again,
    Menu,
    Finish,
    Share,
    Which(Which),
    Quick,
    Create,
    Browse,
    Refresh,
    Back,
    Code(String),
    JoinCode,
    Join(String),
    CopyCode,
    CopyLink,
    Leave,
    Kick(String),
    Ready(bool),
    Public(bool),
    RoomSeconds(i32),
    RoomPace(Difficulty),
    Start,
    Retry,
    Reload,
    CopyByHand,
    CloseCopy,
    CloseHint,
    // What follows is never written into the page.
    #[serde(skip)]
    Press(i32),
    #[serde(skip)]
    Lift(i32),
    #[serde(skip)]
    Pinch,
    #[serde(skip)]
    Away,
    #[serde(skip)]
    Look,
    #[serde(skip)]
    Heard(Live),
    #[serde(skip)]
    Profile(u32, Answer),
    #[serde(skip)]
    Planned(u32, Kind, Answer),
    #[serde(skip)]
    Settings(Answer),
    #[serde(skip)]
    RaceSettings(u32, Answer),
    #[serde(skip)]
    Board(Which, Answer),
    #[serde(skip)]
    Today(Answer),
    #[serde(skip)]
    Scored(u32, Answer),
    #[serde(skip)]
    Filed(u32, Answer),
    #[serde(skip)]
    SeedBoard(u32, Answer),
    #[serde(skip)]
    Copied(Copied, bool),
    #[serde(skip)]
    LinkTickOver,
    #[serde(skip)]
    ToastOver(u32),
    #[serde(skip)]
    ErrorOver(u32),
    #[serde(skip)]
    PopupsOver(u32),
    #[serde(skip)]
    ConnectOver,
    #[serde(skip)]
    LostLong(u32),
    #[serde(skip)]
    WaitedLong(u32),
}

/// What was put on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Copied {
    Code,
    Link,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Screen {
    Menu,
    Browse,
    Lobby,
    Playing,
    Results,
}

struct Toast {
    text: String,
    bad: bool,
}

/// How the graphics card is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Card {
    /// There is no WebGL 2 here.
    missing: bool,
    /// The browser took it away for a while.
    lost: bool,
}

pub struct Laundry {
    signed_in: bool,
    screen: Screen,
    /// Of the menu: what a round alone is played with, and a lobby begins with.
    seconds: i32,
    difficulty: Difficulty,
    code: String,
    settings: Settings,
    basket: Option<arcade::Board>,
    which: Which,
    board: Read<Vec<menu::Row>>,

    // A round.
    round: Option<Round>,
    room: Room,
    hand: Hand,
    assists: Assists,
    popups: Vec<hud::Popup>,
    /// Garments that counted so far, for the popups' names.
    counted: u32,
    /// The last frame's time, and when the score was last sent and said.
    last: Option<f64>,
    sent_at: f64,
    said_at: f64,
    said: String,

    // Alone.
    pending: Option<Pending>,
    /// A round is being prepared by the server.
    starting: Option<Assists>,
    starts: u32,
    plan: Option<Plan>,
    alone: Option<Alone>,

    // With others.
    has_hub: bool,
    wire: Wire,
    /// A first connection is waited for: the ways that need it are held.
    waiting: bool,
    losses: u32,
    outbox: Vec<(&'static str, Out)>,
    invite: Option<String>,
    /// The room to go back into after the connection was gone.
    remembered: Option<String>,
    self_id: Option<String>,
    versus: bool,
    lobby: Option<said::Lobby>,
    lobbies: Vec<said::PublicLobby>,
    browsing: bool,
    countdown: Option<i32>,
    race: Option<said::Start>,
    live: Vec<said::Live>,
    results: Option<said::Results>,
    /// The own clock has run out, and the standings are not there yet; and then for long.
    awaiting: bool,
    too_long: bool,
    races: u32,

    error: Option<String>,
    errors: u32,
    toast: Option<Toast>,
    toasts: u32,
    link_copied: u32,
    /// What the clipboard would not take, for the reader to copy.
    by_hand: Option<(&'static str, String)>,
    hint_closed: bool,
    card: Card,
    #[cfg(target_arch = "wasm32")]
    renderer: gl::Renderer,
    #[cfg(target_arch = "wasm32")]
    governor: gl::Governor,
}

/// `sanitizeLobbyCode`: what of an address could join anything.
fn invite_code(raw: &str) -> Option<String> {
    let code = raw.trim();
    let fits = (3..=32).contains(&code.len())
        && code.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    fits.then(|| code.to_owned())
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AssistView {
    assists: Settings,
}

#[derive(Deserialize)]
struct AssistRun {
    profile: Profile,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Scored {
    personal_best: bool,
    ranked: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Score {
    score: i32,
    sorted: i32,
    wrong: i32,
    missed: i32,
    best_combo: i32,
    duration_sec: i32,
    difficulty: Difficulty,
}

const NOTHING: Option<&()> = None;

impl Laundry {
    fn show(&mut self, screen: Screen, cx: &mut Cx<Msg>) {
        let came = screen != self.screen;
        self.screen = screen;
        if came && screen == Screen::Menu {
            self.which = Which::Solo;
            self.open_menu(cx);
        }
    }

    fn open_menu(&mut self, cx: &mut Cx<Msg>) {
        self.read_board(cx);
        cx.get(BASKET, Msg::Today);
    }

    fn read_board(&mut self, cx: &mut Cx<Msg>) {
        let which = self.which;
        self.board = Read::Reading;
        let mode = if which == Which::Solo { "solo" } else { "versus" };
        let path = ["/api/laundry-sort/leaderboard?mode=", mode, "&limit=10"].concat();
        cx.get(&path, move |answer| Msg::Board(which, answer));
    }

    fn say(&mut self, text: impl Into<String>, bad: bool, cx: &mut Cx<Msg>) {
        self.toast = Some(Toast { text: text.into(), bad });
        self.toasts += 1;
        cx.later(4_000.0, Msg::ToastOver(self.toasts));
    }

    /// The round is being played: the hand and the clock go.
    fn running(&self) -> bool {
        self.screen == Screen::Playing && !self.awaiting && self.round.as_ref().is_some_and(|round| !round.finished)
    }

    fn begin(&mut self, round: Round) {
        self.round = Some(round);
        self.hand = self.hand.anew();
        self.popups.clear();
        self.last = None;
        #[cfg(target_arch = "wasm32")]
        self.governor.rest();
        (self.sent_at, self.said_at) = (0.0, 0.0);
        self.said.clear();
        self.awaiting = false;
        self.too_long = false;
        self.results = None;
        self.screen = Screen::Playing;
    }

    // ── A round alone ───────────────────────────────────────────────────────────────────────────────────────────

    /// The server says first whether it is an assisted round, and notes it: such a one is kept off the boards.
    fn solo(&mut self, cx: &mut Cx<Msg>) {
        if !self.signed_in || self.starting.is_some() {
            return;
        }
        self.starts += 1;
        let start = self.starts;
        self.starting = Some(Assists::default());
        cx.send("POST", ASSIST_RUN, NOTHING, move |answer| Msg::Profile(start, answer));
    }

    /// The seed: of a link, of the day, or any.
    fn plan(&mut self, assists: Assists, cx: &mut Cx<Msg>) {
        self.starting = Some(assists);
        let start = self.starts;
        match self.pending.clone() {
            Some(Pending::Daily) => cx.send("POST", "/api/arcade/daily/start", NOTHING, move |answer| {
                Msg::Planned(start, Kind::Daily, answer)
            }),
            Some(Pending::Basket) => {
                // The next round is a free one again.
                self.pending = None;
                cx.send("POST", "/api/arcade/basket/start", NOTHING, move |answer| {
                    Msg::Planned(start, Kind::Basket, answer)
                });
            }
            Some(Pending::Seed { seed, variant }) => {
                let plan = arcade::variant(&variant).map(|(difficulty, seconds)| Plan {
                    kind: Kind::Seed,
                    seed,
                    variant: arcade::variant_of(difficulty, seconds),
                    forced: Some((difficulty, seconds)),
                    counted: false,
                });
                self.begin_alone(plan, cx);
            }
            None => self.begin_alone(None, cx),
        }
    }

    fn begin_alone(&mut self, plan: Option<Plan>, cx: &mut Cx<Msg>) {
        let assists = self.starting.take().unwrap_or_default();
        let plan = plan.unwrap_or_else(|| Plan {
            kind: Kind::Free,
            seed: ((cx.random() * f64::from(u32::MAX)) as u32).max(1),
            variant: arcade::variant_of(self.difficulty, self.seconds),
            forced: None,
            counted: false,
        });
        if let Some((difficulty, seconds)) = plan.forced {
            (self.difficulty, self.seconds) = (difficulty, seconds);
        }
        self.assists = assists;
        self.versus = false;
        self.alone = None;
        self.begin(Round::new(plan.seed, self.seconds, self.difficulty, assists.untimed));
        self.plan = Some(plan);
    }

    fn finish_alone(&mut self, cx: &mut Cx<Msg>) {
        let Some(round) = &self.round else { return };
        let stats = round.stats;
        let score = Score {
            score: stats.score,
            sorted: stats.sorted,
            wrong: stats.wrong,
            missed: stats.missed,
            best_combo: stats.best_combo,
            duration_sec: round.seconds,
            difficulty: round.difficulty,
        };
        let run = self.starts;
        cx.send("POST", SCORE, Some(&score), move |answer| Msg::Scored(run, answer));
        self.alone = Some(Alone {
            stats,
            sent: Sent::Sending,
            best: false,
            ranked: None,
            note: None,
            board: Vec::new(),
            filed: false,
        });
        self.screen = Screen::Results;
        self.file(cx);
    }

    /// Sends a seeded run to its board.
    fn file(&mut self, cx: &mut Cx<Msg>) {
        let (Some(plan), Some(alone)) = (&self.plan, &mut self.alone) else { return };
        let run = self.starts;
        let stats = alone.stats;
        match plan.kind {
            Kind::Free => {}
            Kind::Daily | Kind::Basket if !plan.counted => {
                alone.note = Some(Note::Practice);
                if plan.kind == Kind::Basket {
                    cx.get(BASKET, move |answer| Msg::SeedBoard(run, answer));
                }
            }
            Kind::Basket => {
                let body = arcade::Basket { score: stats.score, detail: stats.into() };
                cx.send("POST", "/api/arcade/basket/finish", Some(&body), move |answer| Msg::Filed(run, answer));
            }
            Kind::Daily => send_run(plan, alone, "daily", arcade::day_of(cx.clock), run, cx),
            Kind::Seed => send_run(plan, alone, "seed", plan.seed_key(), run, cx),
        }
    }

    fn filed(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let (Some(plan), Some(alone)) = (&self.plan, &mut self.alone) else { return };
        let run = self.starts;
        match plan.kind {
            Kind::Daily => {
                alone.note = Some(match answer.found::<arcade::Filed>() {
                    Some(filed) if filed.counted => Note::Saved,
                    Some(_) => Note::Assisted,
                    None => Note::Failed,
                });
            }
            Kind::Basket => {
                alone.note = Some(if answer.ok() { Note::Saved } else { Note::Failed });
                cx.get(BASKET, move |answer| Msg::SeedBoard(run, answer));
            }
            Kind::Seed | Kind::Free => {
                let key = parts::encoded(&plan.seed_key());
                let path = [RUNS, "?gameId=", arcade::ID, "&seedKey=", &key].concat();
                cx.get(&path, move |answer| Msg::SeedBoard(run, answer));
            }
        }
    }

    /// Passes the run on: a basket as its squares, any other as a link to its seed.
    fn share(&mut self, cx: &mut Cx<Msg>) {
        let run = self.starts;
        let (Some(plan), Some(alone)) = (&self.plan, &mut self.alone) else { return };
        // A free run is put on its seed's board with the first link to it.
        if self.signed_in && plan.kind == Kind::Free && !alone.filed {
            send_run(plan, alone, "seed", plan.seed_key(), run, cx);
        }
        cx.copy_then(&run_text(plan, alone), |done| Msg::Copied(Copied::Run, done));
    }

    fn copied(&mut self, what: Copied, done: bool, cx: &mut Cx<Msg>) {
        let basket = self.plan.as_ref().is_some_and(|plan| plan.kind == Kind::Basket);
        let (arcade, party) = (use_t("f-arcade"), use_t("f-party"));
        match (what, done) {
            (Copied::Code, true) => self.say(t().s("code-copied", "Room code copied"), false, cx),
            (Copied::Code, false) => {
                if let Some(code) = self.lobby.as_ref().map(|lobby| lobby.code.clone()) {
                    self.say(code, false, cx);
                }
            }
            (Copied::Link, true) => {
                self.link_copied += 1;
                cx.later(2_000.0, Msg::LinkTickOver);
                self.say(t().s("link-copied", "Invite link copied"), false, cx);
            }
            (Copied::Link, false) => self.say(t().s("copy-link-failed", "Could not copy the link."), true, cx),
            (Copied::Run, true) => {
                self.by_hand = None;
                let text = if basket {
                    party.s("basket-copied", "Result copied")
                } else {
                    arcade.s("link-copied", "Seed link copied")
                };
                self.say(text, false, cx);
            }
            (Copied::Run, false) => {
                let title = if basket {
                    party.s("basket-copy", "Copy your result:")
                } else {
                    arcade.s("copy-link", "Copy this link:")
                };
                if let (Some(plan), Some(alone)) = (&self.plan, &self.alone) {
                    self.by_hand = Some((title, run_text(plan, alone)));
                }
            }
        }
    }

    /// Leaves the round's end: into the room of a race, or to the menu.
    fn leave_round(&mut self, cx: &mut Cx<Msg>) {
        self.round = None;
        self.awaiting = false;
        self.results = None;
        if self.versus && self.lobby.is_some() {
            self.show(Screen::Lobby, cx);
            return;
        }
        self.countdown = None;
        self.race = None;
        self.live.clear();
        self.alone = None;
        self.error = None;
        self.show(Screen::Menu, cx);
    }

    /// The round is over by its clock, or the player ended it.
    fn over(&mut self, cx: &mut Cx<Msg>) {
        let Some(round) = &self.round else { return };
        if !self.versus {
            self.finish_alone(cx);
            return;
        }
        // The hub has the standings: nothing is guessed.
        let report = Report::from(round.stats);
        self.emit(c2s::FINISH, Out::Report(report), true, cx);
        self.awaiting = true;
        cx.later(PATIENCE_MS, Msg::WaitedLong(self.races));
    }
}

/// What is copied of a run.
fn run_text(plan: &Plan, alone: &Alone) -> String {
    if plan.kind == Kind::Basket {
        let url = Start::address_of(&[PAGE, "?basket=1"].concat());
        return arcade::basket_text(&plan.variant, &alone.stats, &url);
    }
    Start::address_of(&[PAGE, "?seed=", &plan.seed.to_string(), "&v=", &plan.variant].concat())
}

fn send_run(plan: &Plan, alone: &mut Alone, kind: &'static str, seed_key: String, run: u32, cx: &mut Cx<Msg>) {
    debug_assert!(plan.kind != Kind::Basket);
    alone.filed = true;
    let detail = arcade::Detail { sorted: alone.stats.sorted };
    let body = arcade::Run { kind, game_id: arcade::ID, seed_key, score: alone.stats.score, detail };
    cx.send("POST", RUNS, Some(&body), move |answer| Msg::Filed(run, answer));
}

impl Game for Laundry {
    const ID: &'static str = "laundry-sort";
    const NAME: &'static str = "Laundry Sort";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! { main class="fixed inset-0 overflow-hidden bg-black" { div class="laundry-root ls-letterbox absolute inset-0 overscroll-none" {} } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        #[derive(Deserialize)]
        struct Ticket {
            token: String,
        }
        let signed_in = start.user.is_some();
        let ticket = start.history("partyTicket").and_then(|text| json::read::<Ticket>(&text));
        #[cfg(target_arch = "wasm32")]
        let governor = gl::Governor::for_device();
        let mut game = Self {
            signed_in,
            screen: Screen::Menu,
            seconds: DEFAULT_DURATION,
            difficulty: Difficulty::Standard,
            code: String::new(),
            settings: Settings::default(),
            basket: None,
            which: Which::Solo,
            board: Read::Reading,
            round: None,
            room: Room::new(),
            hand: Hand::default(),
            assists: Assists::default(),
            popups: Vec::new(),
            counted: 0,
            last: None,
            sent_at: 0.0,
            said_at: 0.0,
            said: String::new(),
            pending: arcade::pending(start),
            starting: None,
            starts: 0,
            plan: None,
            alone: None,
            has_hub: start.has_hub(),
            wire: Wire::Idle,
            waiting: false,
            losses: 0,
            outbox: Vec::new(),
            invite: start.query("lobby").and_then(invite_code),
            remembered: None,
            self_id: None,
            versus: false,
            lobby: None,
            lobbies: Vec::new(),
            browsing: false,
            countdown: None,
            race: None,
            live: Vec::new(),
            results: None,
            awaiting: false,
            too_long: false,
            races: 0,
            error: None,
            errors: 0,
            toast: None,
            toasts: 0,
            link_copied: 0,
            by_hand: None,
            hint_closed: false,
            card: Card::default(),
            #[cfg(target_arch = "wasm32")]
            renderer: gl::Renderer::new(governor.quality()),
            #[cfg(target_arch = "wasm32")]
            governor,
        };
        #[cfg(target_arch = "wasm32")]
        game.room.quality(game.governor.quality());
        game.open_menu(cx);
        match &game.pending {
            Some(Pending::Daily) => game.say(
                use_t("f-arcade")
                    .s("notice-daily", "Today's mutator is loaded. Start a solo run to take your one counted attempt."),
                false,
                cx,
            ),
            Some(_) => game.say(
                use_t("f-arcade").s("notice-seed", "Shared seed loaded. Start a solo run to play it."),
                false,
                cx,
            ),
            None => {}
        }
        if signed_in {
            cx.get(ASSISTS, Msg::Settings);
            // A party's leader queued this game, and the hub made a ticket for this seat.
            if let Some(ticket) = ticket
                && game.connect(cx)
            {
                game.emit(c2s::TICKET, Out::Ticket { token: ticket.token }, true, cx);
            }
            if let Some(code) = game.invite.clone() {
                if game.connect(cx) {
                    game.emit(c2s::JOIN, Out::Code { code: code.to_uppercase() }, true, cx);
                }
                // It has done its job: a reload after leaving must not walk back in.
                cx.address(PAGE);
            }
        }
        cx.later(0.0, Msg::Look);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Seconds(seconds) => self.seconds = seconds,
            Msg::Pace(difficulty) => self.difficulty = difficulty,
            Msg::Solo => self.solo(cx),
            Msg::Basket => {
                self.pending = Some(Pending::Basket);
                self.solo(cx);
            }
            Msg::Again if self.versus => {
                self.emit(c2s::REMATCH, Out::Nothing {}, true, cx);
                self.results = None;
                self.round = None;
                self.show(Screen::Lobby, cx);
            }
            Msg::Again => self.solo(cx),
            Msg::Menu => self.leave_round(cx),
            Msg::Finish => {
                if let Some(round) = self.round.as_mut().filter(|round| round.untimed && !round.finished) {
                    round.finish();
                    self.over(cx);
                }
            }
            Msg::Share => self.share(cx),
            Msg::Which(which) => {
                if which != self.which {
                    self.which = which;
                    self.read_board(cx);
                }
            }
            Msg::Code(text) => self.code = text.to_uppercase().chars().take(8).collect(),
            Msg::Press(id) if self.running() => {
                if let Some(round) = &mut self.round {
                    self.hand.press(round, &cx.hands, id);
                }
            }
            Msg::Lift(id) => {
                if let Some(round) = &mut self.round {
                    self.hand.lift(round, id);
                }
            }
            Msg::Pinch if self.running() => {
                if let Some(round) = &mut self.round {
                    self.hand.toggle(round);
                }
            }
            Msg::Press(_) | Msg::Pinch => {}
            Msg::Away => {
                if let Some(round) = &mut self.round {
                    self.hand.open(round);
                }
            }
            Msg::Look => cx.later(LOOK_MS, Msg::Look),
            Msg::Profile(start, answer) if start == self.starts && self.starting.is_some() => {
                // Without an answer it is the plain game: the server still keeps an assisted run off the board.
                let run = answer.found::<AssistRun>().map(|run| run.profile.alone());
                self.plan(run.unwrap_or_default(), cx);
            }
            Msg::Planned(start, kind, answer) if start == self.starts && self.starting.is_some() => {
                let read = if kind == Kind::Daily { arcade::daily } else { arcade::basket };
                let plan = answer.ok().then(|| read(&answer.text)).flatten();
                self.begin_alone(plan, cx);
            }
            Msg::Settings(answer) => {
                self.settings = answer.found::<AssistView>().unwrap_or_default().assists;
            }
            Msg::Board(which, answer) if which == self.which => {
                self.board = answer.found().map_or(Read::Failed, Read::Here);
            }
            Msg::Today(answer) => {
                if let Some(today) = answer.found() {
                    self.basket = Some(today);
                }
            }
            Msg::Scored(run, answer) if run == self.starts => {
                if let Some(alone) = &mut self.alone {
                    match answer.found::<Scored>() {
                        Some(scored) => {
                            alone.sent = Sent::Done;
                            (alone.best, alone.ranked) = (scored.personal_best, scored.ranked);
                        }
                        None => alone.sent = Sent::Failed,
                    }
                }
            }
            Msg::Filed(run, answer) if run == self.starts => self.filed(answer, cx),
            Msg::SeedBoard(run, answer) if run == self.starts => {
                if let (Some(alone), Some(found)) = (&mut self.alone, answer.found::<arcade::Board>()) {
                    alone.board = found.board;
                }
            }
            Msg::Copied(what, done) => self.copied(what, done, cx),
            Msg::CopyByHand => {
                if let Some((_, text)) = &self.by_hand {
                    cx.copy_then(text, |done| Msg::Copied(Copied::Run, done));
                }
            }
            Msg::CloseCopy => self.by_hand = None,
            Msg::CloseHint => self.hint_closed = true,
            Msg::Reload => cx.go(PAGE),
            Msg::LinkTickOver => self.link_copied = self.link_copied.saturating_sub(1),
            Msg::ToastOver(n) if n == self.toasts => self.toast = None,
            Msg::ErrorOver(n) if n == self.errors => self.error = None,
            Msg::PopupsOver(key) => self.popups.retain(|popup| popup.key > key),
            Msg::WaitedLong(race) if race == self.races => self.too_long = self.awaiting,
            Msg::Profile(..)
            | Msg::Planned(..)
            | Msg::Board(..)
            | Msg::Scored(..)
            | Msg::Filed(..)
            | Msg::SeedBoard(..)
            | Msg::ToastOver(_)
            | Msg::ErrorOver(_)
            | Msg::WaitedLong(_) => {}
            other => self.with_others(other, cx),
        }
        self.room.mark(self.assists.color_safe);
        self.room.show(self.round.as_ref(), &self.hand);
    }

    fn view(&self) -> Html {
        let running = self.screen == Screen::Playing;
        html! {
            main class="fixed inset-0 overflow-hidden bg-black" {
                div class="laundry-root ls-letterbox absolute inset-0 overscroll-none" {
                    div class="ls-stage-frame relative h-full w-full overflow-hidden" data-key="stage" {
                        div class="ls-stage-inset flex items-center justify-center" {
                            div data-slot="laundry-stage" class="ls-stage-box relative overflow-hidden rounded-site bg-black" {
                                (self.stage(running))
                            }
                        }
                    }
                    @match self.screen {
                        Screen::Menu => (menu::view(self)),
                        Screen::Browse => (lobby::browse(self)),
                        Screen::Lobby => @if let Some(room) = &self.lobby { (lobby::view(self, room)) },
                        Screen::Results => (results::view(self)),
                        Screen::Playing => {}
                    }
                    @if running && !self.hint_closed { (rotate_hint()) }
                    @if self.versus { (self.banner()) }
                    div class="ls-toasts" aria-live="polite" data-key="toasts" {
                        @if let Some(Toast { text, bad }) = &self.toast {
                            div class="ls-toast" role="status" data-key=(self.toasts) data-bad=(bad) { (text) }
                        }
                    }
                    @if let Some((title, text)) = &self.by_hand { (copy_dialog(title, text)) }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.dialog {
            return (key.key == "Escape").then_some(Msg::CloseCopy);
        }
        let pinch = matches!(key.code.as_str(), "Space" | "Enter") && !key.repeat && self.running();
        pinch.then_some(Msg::Pinch)
    }

    fn touch(&self, touch: &Touch) -> Option<Msg> {
        let ours = touch.on == hand::ROOM && self.screen == Screen::Playing;
        ours.then_some(if touch.up { Msg::Lift(touch.id) } else { Msg::Press(touch.id) })
    }

    /// A garment must not stay in a hand nobody holds.
    fn away(&self) -> Option<Msg> {
        self.running().then_some(Msg::Away)
    }

    fn playing(&self) -> bool {
        self.running()
    }

    fn moving(&self) -> bool {
        self.running() || self.card.lost
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        if !self.running() {
            self.last = None;
            return;
        }
        let seconds = self.last.replace(cx.now).map_or(0.0, |last| (cx.now - last) / 1000.0);
        #[cfg(target_arch = "wasm32")]
        if self.governor.tick(cx.now) {
            let quality = self.governor.quality();
            self.renderer.quality = quality;
            self.room.quality(quality);
        }
        let Some(round) = &mut self.round else { return };
        self.hand.frame(round, &cx.hands, seconds);
        round.advance(seconds);
        if !round.events.is_empty() {
            for event in &round.events {
                self.counted += 1;
                self.popups.push(hud::Popup::of(self.counted, *event));
            }
            let over = self.popups.len().saturating_sub(hud::POPUPS);
            self.popups.drain(..over);
            cx.later(hud::POPUP_MS, Msg::PopupsOver(self.counted));
        }
        // Read out once a second, and not sixty times.
        if let Some(left) = round.remaining().filter(|_| cx.now - self.said_at >= 1_000.0) {
            self.said_at = cx.now;
            let left = hud::seconds(left);
            let (one, many) =
                ("{{seconds}} second left. Score {{score}}.", "{{seconds}} seconds left. Score {{score}}.");
            let said = t().count("sr-status", one, many, left.into());
            let score = round.stats.score.to_string();
            self.said = said.replace("{{seconds}}", &left.to_string()).replace("{{score}}", &score);
        }
        let (finished, stats) = (round.finished, round.stats);
        if finished {
            self.over(cx);
        } else if self.versus && cx.now - self.sent_at >= RULES.score_publish_ms {
            self.sent_at = cx.now;
            self.emit(c2s::SCORE, Out::Report(stats.into()), false, cx);
        }
        self.room.show(self.round.as_ref(), &self.hand);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.hand.size = (on.width, on.height);
        let drawn = self.renderer.draw(on, &mut self.room.scene, &self.room.frame);
        let missing = self.renderer.missing();
        self.card = Card { missing, lost: !drawn && !missing };
    }

    #[cfg(target_arch = "wasm32")]
    fn sharpness(&self) -> f64 {
        self.governor.quality().scale
    }
}

impl Laundry {
    /// What is inside the frame of 16 by 9.
    fn stage(&self, running: bool) -> Html {
        let t = t();
        html! {
            @if self.card.missing { (no_webgl()) } @else {
                canvas data-canvas="" data-touch=(hand::ROOM) data-jelly-zone="playfield" data-key="room" role="img"
                    aria-label=(t.s("rule-controls", "Drag with mouse, finger or pen. Or steer with the arrow keys and pinch with Space."))
                    class="h-full w-full" style="display:block;touch-action:none;outline:none" {}
            }
            @if let Some(round) = self.round.as_ref().filter(|_| running) { (hud::view(self, round)) }
            @if let Some(seconds) = self.countdown.filter(|_| self.screen != Screen::Lobby) {
                div class="absolute inset-0 z-40 flex items-center justify-center bg-black/50" data-key="countdown" {
                    p class="ls-accent text-7xl font-black" role="status" aria-live="assertive" { (seconds) }
                }
            }
            @if self.awaiting {
                div class="absolute inset-0 z-40 flex items-center justify-center bg-black/60 p-4" data-key="awaiting" {
                    div class="ls-panel-strong px-5 py-4 text-center text-sm" role="status" {
                        (t.s("waiting-for-others", "Your round is done — waiting for the rest of the room."))
                        @if self.too_long {
                            span class="mt-3 flex flex-col items-center gap-2" {
                                span class="text-xs opacity-80" { (t.s("waiting-timeout", "This is taking longer than it should.")) }
                                (parts::PLAIN.size("sm").class("pointer-coarse:min-h-11")
                                    .does(kit::act(&Msg::Leave), html! { (t.s("leave-room", "Leave room")) }))
                            }
                        }
                    }
                }
            }
            @if self.card.lost {
                div class="absolute inset-0 z-50 flex items-center justify-center bg-black/80 p-4" data-key="lost" {
                    div class="ls-panel-strong px-5 py-4 text-center text-sm" role="alert" {
                        (t.s("context-lost", "The browser reset this page’s graphics. It should come back on its own — reload if it does not."))
                        " "
                        (parts::PLAIN.size("sm").class("mt-3 pointer-coarse:min-h-11")
                            .does(kit::act(&Msg::Reload), html! { (t.s("reload-page", "Reload")) }))
                    }
                }
            }
        }
    }
}

/// `components/shared/WebGLUnavailable.tsx`.
fn no_webgl() -> Html {
    let t = use_t("shared");
    html! {
        div role="alert" data-key="no-webgl" class="flex h-full w-full items-center-safe justify-center-safe overflow-y-auto bg-black px-6 text-center" {
            div class="max-w-sm space-y-3" {
                h2 class="text-xl font-bold text-white" { (t.s("webgl-unavailable-title", "3D graphics are not available")) }
                p class="text-sm text-white/60" {
                    (t.with("webgl-unavailable-body", "{{gameName}} needs WebGL, and this browser could not start it. Try another browser, or turn on hardware acceleration in your browser settings.", &[("gameName", &Laundry::NAME)]))
                }
                button type="button" data-do=(kit::act(&Msg::Reload))
                    class="min-h-11 rounded-site-sm bg-white/10 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-white/20" {
                    (t.s("webgl-unavailable-retry", "Try again"))
                }
            }
        }
    }
}

/// On a phone held upright (the sheet decides which one is): the room is four times as large on its side.
fn rotate_hint() -> Html {
    let t = t();
    html! {
        div class="ls-rotate pointer-events-auto absolute inset-x-0 z-40 justify-center px-3" data-key="rotate" role="status" {
            div class="ls-panel flex items-center gap-2 px-3 py-2 text-xs" {
                (parts::icon("again", "size-4 shrink-0 text-[var(--ls-accent)]", None))
                span { (t.s("rotate-hint", "Turn your phone sideways for a bigger playfield.")) }
                button type="button" data-do=(kit::act(&Msg::CloseHint)) aria-label=(t.s("dismiss", "Dismiss"))
                    class="-m-2 flex size-11 items-center justify-center rounded-full" { (parts::icon("x", "size-4", None)) }
            }
        }
    }
}

/// Where the clipboard is refused: the text in a field, to be copied by hand.
fn copy_dialog(title: &str, text: &str) -> Html {
    let t = use_t("c-ui");
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4" data-key="copy" {
            div role="dialog" aria-modal="true" aria-label=(title) class="ls-panel-strong w-full max-w-sm space-y-3 p-4 text-sm" {
                h2 class="font-bold" { (title) }
                textarea readonly rows="4" aria-label=(title) class="w-full rounded-site border border-site-border bg-site-surface p-2 text-xs" { (text) }
                div class="flex justify-end gap-2" {
                    (parts::PLAIN.does(kit::act(&Msg::CloseCopy), html! { (t.s("close", "Close")) }))
                    (parts::PLAIN.does(kit::act(&Msg::CopyByHand), html! { (t.s("copy", "Copy")) }))
                }
            }
        }
    }
}
