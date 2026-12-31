//! The screens, and what happens between them (`GabrielsHornGame.tsx`, `store.ts`, `net/client.ts`). The hub has the
//! game: this keeps the latest of what it sent and the few things that are the page's own, and says what a player does.

mod lobby;
mod menu;
mod parts;
mod results;
mod sheet;
mod table;
mod words;

use kit::json::{self, Raw};
use kit::{Answer, Cx, Game, Html, Key, Live, Start, html};
use serde::{Deserialize, Serialize};

use crate::engine::data::{BotLevel, RULES};
use crate::engine::protocol::{self as hub, c2s, s2c};
use crate::engine::rules::{self, Change};
use crate::engine::table_read::Acc;
use words::t;

const PATH: &str = "/socket/";
/// The table this tab was at, for a reload (`sessionStorage`).
const CODE: &str = "gh:table-code";
const BOARD: &str = "/api/gabriels-horn/leaderboard?limit=8";
const BOARD_FRESH_MS: f64 = 60_000.0;
const HOUSE_RULE: &str = "/api/gabriels-horn/house-rule";
const TABLE_READ: &str = "/api/gabriels-horn/table-read";
/// How many sends wait for the connection.
const OUTBOX: usize = 32;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Quick,
    Host,
    Browse,
    Refresh,
    Back,
    Code(String),
    JoinCode,
    Join(String),
    Rules(bool),
    Leave,
    CopyCode,
    CopyLink,
    Kick(String),
    Ready(bool),
    Public(bool),
    Start,
    Level(BotLevel),
    AddBot,
    RemoveBot(String),
    Wish(String),
    Ask,
    Apply,
    Discard,
    Select(String),
    /// The chosen card, on whom it needs.
    Play(Option<String>),
    Roll,
    Horn,
    Claim(i32),
    /// On whose claim, and whether it is called a lie.
    Call(String, bool),
    Pass,
    Typed(String),
    Say,
    Rematch,
    #[serde(skip)]
    Heard(Live),
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    Proposed(u32, Answer),
    #[serde(skip)]
    AskRead(u32),
    #[serde(skip)]
    Career(u32, Answer),
    /// `true` for the link.
    #[serde(skip)]
    Copied(bool, bool),
    #[serde(skip)]
    Uncopied(bool),
    #[serde(skip)]
    Tick(u32),
    #[serde(skip)]
    ErrorOver(u32),
    #[serde(skip)]
    ToastOver(u32),
    #[serde(skip)]
    ConnectOver,
    #[serde(skip)]
    ResumeOver,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Browse,
    Lobby,
    Table,
    Results,
}

#[derive(Clone, Copy, PartialEq)]
enum Wire {
    /// Not joined yet.
    Idle,
    Connecting,
    Connected,
    Lost,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    username: String,
    wins: i32,
    games_played: i32,
}

#[derive(Deserialize)]
struct Rows {
    rows: Vec<Row>,
}

struct Proposal {
    /// As it came, to be sent back.
    rules: Option<Raw>,
    changes: Vec<Change>,
    reasoning: String,
    source: String,
}

#[derive(Deserialize)]
struct Proposed {
    rules: Raw,
    changes: Vec<Change>,
    reasoning: String,
    source: String,
}

#[derive(Deserialize)]
struct Career {
    career: Option<Acc>,
}

#[derive(Serialize)]
struct Wish<'a> {
    prompt: &'a str,
    current: crate::engine::data::HouseRules,
    state: Snapshot,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    player_count: usize,
    round: i32,
    turns_taken: i32,
    hand_counts: [i32; 0],
    calls_made: i32,
    calls_correct: i32,
}

pub struct Horn {
    signed_in: bool,
    has_hub: bool,
    screen: Screen,
    wire: Wire,
    /// A first connection is being waited for: the ways in are held.
    waiting: bool,
    /// Sends made while the connection is gone, that still mean the same later.
    outbox: Vec<(&'static str, hub::Out)>,
    /// The table's code, as the tab keeps it.
    remembered: Option<String>,
    invite: Option<String>,
    resuming: bool,
    lobby: Option<hub::Lobby>,
    tables: Vec<hub::PublicLobby>,
    new_tables: Vec<String>,
    browsing: bool,
    self_id: Option<String>,
    countdown: Option<i32>,
    view: Option<hub::View>,
    results: Option<hub::Results>,
    chat: Vec<hub::Chat>,
    selected: Option<String>,
    rules_open: bool,
    error: Option<String>,
    errors: u32,
    toast: Option<String>,
    toasts: u32,
    code: String,
    say: String,
    wish: String,
    asking: bool,
    asks: u32,
    proposal: Option<Proposal>,
    level: BotLevel,
    code_copied: u32,
    link_copied: u32,
    /// What is left of the phase, and when it ends by the hub's clock.
    seconds: Option<i32>,
    ends_at: Option<f64>,
    ticks: u32,
    /// None while it is being read, Some(None) when it cannot be.
    board: Option<Option<Vec<Row>>>,
    board_at: f64,
    career: Option<Acc>,
    games: u32,
}

fn longest_phase() -> i32 {
    let p = &RULES.phase_ms;
    let ms = p.action.max(p.claim).max(p.call).max(p.reveal).max(p.last);
    kit::js::ceil(f64::from(ms) / 1000.0)
}

/// `sanitizeLobbyCode`: what of an address could join anything.
fn invite_code(raw: &str) -> Option<String> {
    let code = raw.trim();
    let fits = (3..=32).contains(&code.len())
        && code.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    fits.then(|| code.to_owned())
}

#[derive(Deserialize)]
struct PartyTicket {
    token: String,
}

impl Horn {
    fn ask(&mut self, cx: &mut Cx<Msg>) {
        let prompt = self.wish.trim();
        let Some(lobby) = self.lobby.as_ref().filter(|_| !prompt.is_empty()) else { return };
        self.asks += 1;
        let ask = self.asks;
        let wish = Wish {
            prompt,
            current: rules::of(lobby.rules.as_ref()),
            state: Snapshot {
                player_count: lobby.players.len(),
                round: 1,
                turns_taken: 0,
                hand_counts: [],
                calls_made: 0,
                calls_correct: 0,
            },
        };
        cx.send("POST", HOUSE_RULE, Some(&wish), move |answer| Msg::Proposed(ask, answer));
        self.asking = true;
        self.proposal = None;
    }

    fn connecting(&self) -> bool {
        self.waiting
    }

    fn is_host(&self) -> bool {
        self.self_id.is_some() && self.lobby.as_ref().map(|l| &l.host_socket_id) == self.self_id.as_ref()
    }

    /// Joins the hub, once. False when there is none to join.
    fn connect(&mut self, cx: &mut Cx<Msg>) -> bool {
        if !self.signed_in {
            return false;
        }
        if !self.has_hub {
            self.say_toast(t().s("error-connect", "Could not reach the game server.").to_owned(), cx);
            return false;
        }
        if self.wire == Wire::Idle {
            self.wire = Wire::Connecting;
            self.waiting = true;
            cx.join(PATH, Msg::Heard);
            cx.later(12_000.0, Msg::ConnectOver);
        }
        true
    }

    /// An event to the hub. One that still means the same later (`queue`) waits for the connection; a turn does not,
    /// which the phase's clock will have settled by then.
    fn emit(&mut self, name: &'static str, data: hub::Out, queue: bool, cx: &mut Cx<Msg>) {
        if self.wire == Wire::Connected {
            cx.emit(name, &data);
        } else if queue && self.wire != Wire::Idle {
            if self.outbox.len() >= OUTBOX {
                self.outbox.remove(0);
            }
            self.outbox.push((name, data));
        }
    }

    fn remember(&mut self, code: Option<String>, cx: &mut Cx<Msg>) {
        cx.session(CODE, code.as_deref());
        self.remembered = code;
    }

    fn say_toast(&mut self, text: String, cx: &mut Cx<Msg>) {
        self.toast = Some(text);
        self.toasts += 1;
        cx.later(4_000.0, Msg::ToastOver(self.toasts));
    }

    /// The lobby says its error where it stands; elsewhere it is a toast, or a refused press looks like a dead one.
    fn refuse(&mut self, code: String, cx: &mut Cx<Msg>) {
        if self.screen != Screen::Lobby {
            self.say_toast(words::error(&code).into_owned(), cx);
        }
        self.error = Some(code);
        self.errors += 1;
        self.resuming = false;
        cx.later(5_000.0, Msg::ErrorOver(self.errors));
    }

    /// Changes screens. What a screen alone held begins anew.
    fn show(&mut self, screen: Screen, cx: &mut Cx<Msg>) {
        if screen == self.screen {
            return;
        }
        self.screen = screen;
        self.resuming &= screen == Screen::Menu;
        match screen {
            Screen::Menu => {
                self.code.clear();
                if self.board.as_ref().is_none_or(Option::is_none) || cx.now - self.board_at > BOARD_FRESH_MS {
                    self.read_board(cx);
                }
            }
            Screen::Lobby => {
                self.wish.clear();
                self.proposal = None;
                self.asking = false;
                self.asks += 1;
                self.level = BotLevel::Steady;
                (self.code_copied, self.link_copied) = (0, 0);
            }
            Screen::Table => self.say.clear(),
            Screen::Results => {
                self.career = None;
                self.games += 1;
                cx.later(1_500.0, Msg::AskRead(self.games));
            }
            Screen::Browse => {}
        }
    }

    fn read_board(&mut self, cx: &mut Cx<Msg>) {
        self.board_at = cx.now;
        cx.get(BOARD, Msg::Board);
    }

    /// Forgets the table and goes back to the menu, staying on the hub.
    fn back_to_menu(&mut self, cx: &mut Cx<Msg>) {
        self.lobby = None;
        self.countdown = None;
        self.view = None;
        self.count(cx);
        self.show(Screen::Menu, cx);
    }

    fn leave(&mut self, cx: &mut Cx<Msg>) {
        self.remember(None, cx);
        self.emit(c2s::LEAVE, hub::Out::Nothing {}, true, cx);
        self.results = None;
        self.chat.clear();
        self.selected = None;
        self.error = None;
        self.back_to_menu(cx);
    }

    /// What is left of the phase by this device's clock, held to what a phase can be: the end is the hub's time.
    fn left(&self, clock: f64) -> Option<i32> {
        let ends = self.ends_at.filter(|ends| *ends != 0.0)?;
        Some(kit::js::ceil((ends - clock) / 1000.0).clamp(0, longest_phase()))
    }

    /// Starts counting anew when the phase's end is another.
    fn count(&mut self, cx: &mut Cx<Msg>) {
        let ends = self.view.as_ref().and_then(|view| view.phase_ends_at);
        if ends != self.ends_at {
            self.ends_at = ends;
            self.ticks += 1;
            self.seconds = self.left(cx.clock);
            if self.seconds.is_some() {
                cx.later(1_000.0, Msg::Tick(self.ticks));
            }
        }
    }

    fn heard(&mut self, what: Live, cx: &mut Cx<Msg>) {
        match what {
            Live::Connected { .. } => {
                self.wire = Wire::Connected;
                self.waiting = false;
                // A new connection is a stranger to the hub: joining by code is what finds the held seat again.
                let code = self.lobby.as_ref().map(|l| l.code.clone()).or_else(|| self.remembered.clone());
                if let Some(code) = code {
                    cx.emit(c2s::JOIN, &hub::Out::Code { code });
                }
                for (name, data) in std::mem::take(&mut self.outbox) {
                    cx.emit(name, &data);
                }
            }
            Live::Lost => self.wire = Wire::Lost,
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        match name {
            s2c::LOBBY => {
                let Some(lobby) = json::read::<hub::Lobby>(data) else { return };
                self.remember(Some(lobby.code.clone()), cx);
                let waiting = lobby.state == "waiting";
                self.lobby = Some(lobby);
                self.error = None;
                if waiting && self.screen != Screen::Results {
                    self.show(Screen::Lobby, cx);
                }
            }
            s2c::JOINED => {
                let Some(joined) = json::read::<hub::Joined>(data) else { return };
                self.remember(Some(joined.code), cx);
                self.self_id = Some(joined.socket_id);
                if self.screen != Screen::Table {
                    self.show(Screen::Lobby, cx);
                }
            }
            s2c::BROWSE_RESULT => {
                let tables: Vec<hub::PublicLobby> = json::read(data).unwrap_or_default();
                let new = |t: &&hub::PublicLobby| !self.tables.iter().any(|had| had.code == t.code);
                self.new_tables = if self.tables.is_empty() {
                    Vec::new()
                } else {
                    tables.iter().filter(new).map(|t| t.code.clone()).collect()
                };
                self.tables = tables;
                self.browsing = false;
            }
            s2c::COUNTDOWN => {
                if let Some(countdown) = json::read::<hub::Countdown>(data) {
                    self.countdown = Some(countdown.seconds);
                }
            }
            s2c::STATE => {
                let Some(view) = json::read::<hub::View>(data) else { return };
                self.countdown = None;
                // A card that left the hand must not stay picked up.
                if !view.hand.iter().any(|card| Some(&card.id) == self.selected.as_ref()) {
                    self.selected = None;
                }
                self.self_id = Some(view.self_socket_id.clone());
                let over = view.phase == "over";
                let grown =
                    self.view.as_ref().and_then(|v| v.log.last()).map(|e| e.id) != view.log.last().map(|e| e.id);
                self.view = Some(view);
                self.count(cx);
                if !over && self.screen != Screen::Table {
                    self.results = None;
                    self.show(Screen::Table, cx);
                }
                if grown && self.screen == Screen::Table {
                    cx.to_end(".gh-log");
                }
            }
            s2c::RESULTS => {
                let Some(results) = json::read::<hub::Results>(data) else { return };
                self.results = Some(results);
                self.show(Screen::Results, cx);
            }
            s2c::CHAT => {
                let Some(message) = json::read::<hub::Chat>(data) else { return };
                // The tail of the room's talk is sent again on every join.
                if !message.id.is_empty() && !self.chat.iter().any(|had| had.id == message.id) {
                    self.chat.push(message);
                    let over = self.chat.len().saturating_sub(RULES.chat_history as usize);
                    self.chat.drain(..over);
                    cx.to_end(".gh-chat");
                }
            }
            s2c::KICKED => {
                self.remember(None, cx);
                self.back_to_menu(cx);
                self.refuse("kicked".into(), cx);
            }
            s2c::ERROR => {
                let code = json::read::<hub::Refusal>(data).and_then(|e| e.message).unwrap_or_else(|| "error".into());
                // The two answers that say the seat is gone for good: the wait ran out, or the table did.
                if code == "game-in-progress" || code == "lobby-not-found" {
                    self.remember(None, cx);
                    if matches!(self.screen, Screen::Table | Screen::Lobby) {
                        self.back_to_menu(cx);
                    }
                }
                self.refuse(code, cx);
            }
            // `gh:houseRules` and `gh:hostChanged`: the lobby and the state that follow carry it.
            _ => {}
        }
    }

    fn turn(&mut self, name: &'static str, data: hub::Out, cx: &mut Cx<Msg>) {
        self.emit(name, data, false, cx);
    }
}

impl Game for Horn {
    const ID: &'static str = "gabriels-horn";
    const NAME: &'static str = "Gabriel's Horn";
    type Msg = Msg;

    fn cover() -> Html {
        frame(html! { div class="ghm-scene app-page app-safe-x" data-key="menu" { (menu::backdrop()) } })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let signed_in = start.user.is_some();
        let invite = start.query("lobby").and_then(invite_code);
        let ticket = start.history("partyTicket").and_then(|text| json::read::<PartyTicket>(&text));
        let mut game = Self {
            signed_in,
            has_hub: start.has_hub(),
            screen: Screen::Menu,
            wire: Wire::Idle,
            waiting: false,
            outbox: Vec::new(),
            remembered: start.session(CODE).filter(|code| !code.is_empty()),
            invite,
            resuming: false,
            lobby: None,
            tables: Vec::new(),
            new_tables: Vec::new(),
            browsing: false,
            self_id: None,
            countdown: None,
            view: None,
            results: None,
            chat: Vec::new(),
            selected: None,
            rules_open: false,
            error: None,
            errors: 0,
            toast: None,
            toasts: 0,
            code: String::new(),
            say: String::new(),
            wish: String::new(),
            asking: false,
            asks: 0,
            proposal: None,
            level: BotLevel::Steady,
            code_copied: 0,
            link_copied: 0,
            seconds: None,
            ends_at: None,
            ticks: 0,
            board: None,
            board_at: 0.0,
            career: None,
            games: 0,
        };
        game.read_board(cx);
        if signed_in {
            // A party's leader queued this game, and the hub made a ticket for this seat.
            if let Some(ticket) = &ticket
                && game.connect(cx)
            {
                game.emit(c2s::TICKET, hub::Out::Ticket { token: ticket.token.clone() }, true, cx);
            }
            if let Some(code) = game.invite.clone() {
                if game.connect(cx) {
                    game.emit(c2s::JOIN, hub::Out::Code { code: code.to_uppercase() }, true, cx);
                }
                // It has done its job: a reload after leaving must not walk back in.
                cx.address("/gabriels-horn");
            } else if ticket.is_none()
                && let Some(code) = game.remembered.clone()
            {
                // A reload, which a phone does to a tab it put away: the hub holds the seat for a while.
                if game.connect(cx) {
                    game.resuming = true;
                    game.emit(c2s::JOIN, hub::Out::Code { code }, true, cx);
                    cx.later(12_000.0, Msg::ResumeOver);
                }
            }
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Quick => {
                if self.connect(cx) {
                    self.emit(c2s::QUICKPLAY, hub::Out::Nothing {}, true, cx);
                }
            }
            Msg::Host => {
                if self.connect(cx) {
                    self.emit(c2s::CREATE, hub::Out::Settings { is_public: true }, true, cx);
                }
            }
            Msg::Browse => {
                if self.connect(cx) {
                    self.browsing = true;
                    self.show(Screen::Browse, cx);
                    self.emit(c2s::BROWSE, hub::Out::Nothing {}, true, cx);
                }
            }
            Msg::Refresh => {
                self.browsing = true;
                self.emit(c2s::BROWSE, hub::Out::Nothing {}, false, cx);
            }
            Msg::Back => self.show(Screen::Menu, cx),
            Msg::Code(text) => self.code = text.to_uppercase().chars().take(8).collect(),
            Msg::JoinCode => {
                let code = self.code.trim().to_uppercase();
                if !code.is_empty() && self.connect(cx) {
                    self.emit(c2s::JOIN, hub::Out::Code { code }, true, cx);
                }
            }
            Msg::Join(code) => self.emit(c2s::JOIN, hub::Out::Code { code }, true, cx),
            Msg::Rules(open) => self.rules_open = open,
            Msg::Leave => self.leave(cx),
            Msg::CopyCode => {
                if let Some(lobby) = &self.lobby {
                    cx.copy(&lobby.code, |done| Msg::Copied(false, done));
                }
            }
            Msg::CopyLink => {
                if let Some(lobby) = &self.lobby {
                    let link = Start::address_of(&["/gabriels-horn?lobby=", &lobby.code].concat());
                    cx.copy(&link, |done| Msg::Copied(true, done));
                }
            }
            Msg::Copied(link, true) => {
                let count = if link { &mut self.link_copied } else { &mut self.code_copied };
                *count += 1;
                cx.later(2_000.0, Msg::Uncopied(link));
            }
            Msg::Copied(link, false) => {
                let text = if link {
                    t().s("copy-link-failed", "Could not copy the link.")
                } else {
                    t().s("copy-failed", "Could not copy the code.")
                };
                self.say_toast(text.to_owned(), cx);
            }
            // The last of the copies takes the tick away.
            Msg::Uncopied(link) => {
                let count = if link { &mut self.link_copied } else { &mut self.code_copied };
                *count = count.saturating_sub(1);
            }
            Msg::Kick(socket_id) => self.emit(c2s::KICK, hub::Out::Socket { socket_id }, true, cx),
            Msg::Ready(ready) => self.emit(c2s::READY, hub::Out::Ready { ready }, true, cx),
            Msg::Public(is_public) => self.emit(c2s::SETTINGS, hub::Out::Settings { is_public }, true, cx),
            Msg::Start => self.emit(c2s::START, hub::Out::Nothing {}, true, cx),
            Msg::Level(level) => self.level = level,
            Msg::AddBot => self.turn(c2s::ADD_BOT, hub::Out::Level { level: self.level }, cx),
            Msg::RemoveBot(seat_id) => self.turn(c2s::REMOVE_BOT, hub::Out::Seat { seat_id }, cx),
            Msg::Wish(text) => self.wish = text,
            Msg::Ask => self.ask(cx),
            Msg::Proposed(ask, answer) if ask == self.asks => {
                self.asking = false;
                self.proposal = Some(match answer.found::<Proposed>() {
                    Some(p) => {
                        Proposal { rules: Some(p.rules), changes: p.changes, reasoning: p.reasoning, source: p.source }
                    }
                    // The endpoint does not fail, so it is the network that did.
                    None => Proposal {
                        rules: None,
                        changes: Vec::new(),
                        reasoning: t()
                            .s("house-rules-offline", "Could not reach the server. Try again in a moment.")
                            .to_owned(),
                        source: "fallback".to_owned(),
                    },
                });
            }
            Msg::Apply => {
                if let Some(proposal) = self.proposal.take() {
                    let rules = rules::of(proposal.rules.as_ref());
                    self.emit(c2s::HOUSE_RULES, hub::Out::Rules { rules }, true, cx);
                    self.wish.clear();
                }
            }
            Msg::Discard => self.proposal = None,
            Msg::Select(card) => {
                self.selected = if self.selected.as_ref() == Some(&card) { None } else { Some(card) };
            }
            Msg::Play(target_socket_id) => {
                if let Some(card_id) = self.selected.take() {
                    self.turn(c2s::PLAY, hub::Out::Card { card_id, target_socket_id }, cx);
                }
            }
            Msg::Roll => self.turn(c2s::ROLL, hub::Out::Nothing {}, cx),
            Msg::Horn => self.turn(c2s::SOUND_END, hub::Out::Nothing {}, cx),
            Msg::Claim(total) => self.turn(c2s::CLAIM, hub::Out::Total { total }, cx),
            Msg::Call(target_socket_id, lie) => {
                let verdict = if lie { "lie" } else { "truth" };
                self.turn(c2s::CALL, hub::Out::Call { target_socket_id, verdict }, cx);
            }
            Msg::Pass => self.turn(c2s::PASS, hub::Out::Nothing {}, cx),
            Msg::Typed(text) => self.say = text,
            Msg::Say => {
                let text = self.say.trim().to_owned();
                if !text.is_empty() {
                    self.emit(c2s::CHAT, hub::Out::Say { text }, true, cx);
                    self.say.clear();
                }
            }
            Msg::Rematch => {
                self.emit(c2s::REMATCH, hub::Out::Nothing {}, true, cx);
                self.results = None;
                self.view = None;
                self.count(cx);
                self.show(Screen::Lobby, cx);
            }
            Msg::Heard(what) => self.heard(what, cx),
            Msg::Board(answer) => {
                self.board = Some(answer.found::<Rows>().map(|r| r.rows));
            }
            Msg::AskRead(game) if game == self.games && self.screen == Screen::Results => {
                cx.get(TABLE_READ, move |answer| Msg::Career(game, answer));
            }
            // A guest gets a 401, and has no career column.
            Msg::Career(game, answer) if game == self.games => {
                self.career = answer.found::<Career>().and_then(|c| c.career);
            }
            Msg::Tick(tick) if tick == self.ticks => {
                self.seconds = self.left(cx.clock);
                if self.seconds.is_some() {
                    cx.later(1_000.0, Msg::Tick(tick));
                }
            }
            Msg::ErrorOver(n) if n == self.errors => self.error = None,
            Msg::ToastOver(n) if n == self.toasts => self.toast = None,
            Msg::ConnectOver => self.waiting = false,
            Msg::ResumeOver => self.resuming = false,
            Msg::Proposed(..)
            | Msg::AskRead(_)
            | Msg::Career(..)
            | Msg::Tick(_)
            | Msg::ErrorOver(_)
            | Msg::ToastOver(_) => {}
        }
    }

    fn view(&self) -> Html {
        let t = t();
        let shared = kit::use_t("shared");
        let banner = match self.wire {
            Wire::Connecting => Some(("text-app-info", shared.s("connecting", "Connecting…"))),
            Wire::Lost => Some(("text-app-warning", shared.s("reconnecting", "Reconnecting…"))),
            Wire::Idle | Wire::Connected => None,
        };
        frame(html! {
            @if let Some((tone, label)) = banner {
                div role="status" aria-live="polite" data-key="banner" class={ "gh-banner " (tone) } {
                    (parts::icon("loader", "h-3.5 w-3.5 shrink-0 app-spin", None))
                    span { (label) }
                }
            }
            @match self.screen {
                Screen::Menu if self.resuming => {
                    div class="app-screen bg-app-bg text-app-text" data-key="resuming" {
                        p class="text-center text-sm text-app-text-muted" role="status" {
                            (t.s("resuming", "Returning you to your table…"))
                        }
                    }
                }
                Screen::Menu => (menu::view(self)),
                Screen::Browse => (lobby::browse(self)),
                Screen::Lobby => (lobby::view(self)),
                Screen::Table => (table::view(self)),
                Screen::Results => (results::view(self)),
            }
            @if self.rules_open { (sheet::view()) }
            div class="gh-toasts" aria-live="polite" data-key="toasts" {
                @if let Some(toast) = &self.toast {
                    div class="gh-toast" role="status" data-key=(self.toasts) { (toast) }
                }
            }
        })
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape" && self.rules_open).then_some(Msg::Rules(false))
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Table
    }
}

/// The page around every screen (`app/routes/gabriels-horn.tsx`, `AppShell`).
fn frame(inside: Html) -> Html {
    html! {
        main class="app-ground bg-black" {
            div class="app-theme gabriels-horn-theme" data-app-theme="dark" data-tier="app" data-fluid-press-scope="true" {
                (inside)
            }
        }
    }
}
