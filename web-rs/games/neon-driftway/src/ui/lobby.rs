//! `NDWMultiplayerLobby.tsx`, the race's traffic with the hub, and the race's end. The hub gives the lobby, the start
//! and the ranking: nothing here decides them.

use kit::cx::User;
use kit::{Cx, Html, Live, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::net::{self, PATH};
use super::view::{BUTTON, OVERLAY, svg};
use super::{ASSISTS_PATH, Driftway, Msg as Game, Screen, device};
use crate::engine::assist;
use crate::engine::constants::{ICONS, level};
use crate::engine::game::Engine;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Back,
    Create,
    Code(String),
    Join,
    Leave,
    Ready,
    Level(u8),
    Start,
    Copy,
    CopyLink,
    CopiedOver(u32),
    /// A second of the countdown.
    Count(u32),
    MainMenu,
    PlayAgain,
}

#[derive(Default)]
pub struct Lobby {
    /// The hub was joined: it stays joined for as long as the page lasts.
    joined: bool,
    connected: bool,
    pub my_id: String,
    /// In a room's screen, not the one that asks for a room.
    pub in_room: bool,
    pub room: String,
    pub code: String,
    pub state: Option<net::LobbyState>,
    pub countdown: Option<i32>,
    counting: u32,
    pub level: u8,
    /// Which was copied: the code (false) or the link (true).
    copied: Option<bool>,
    copies: u32,
    /// The seat to take again after a reconnect: until the race starts or the player leaves.
    pending: Option<(String, String)>,
    /// The room of the race that is on.
    pub race: Option<String>,
    pub rankings: Vec<net::Rank>,
    position_tick: f64,
    score_tick: f64,
}

/// `Date.now().toString(36)`.
fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().map(|b| char::from(*b)).collect()
}

/// `sanitizeLobbyCode`: what an invite link may name.
fn lobby_code(raw: &str) -> Option<&str> {
    let code = raw.trim();
    let first = code.bytes().next()?;
    let ok = (3..=32).contains(&code.len())
        && first.is_ascii_alphanumeric()
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then_some(code)
}

fn player_name(user: Option<&User>) -> String {
    user.and_then(|u| u.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Driver".into())
}

impl Lobby {
    /// The screen that asks for a room, as it first stands.
    pub fn open(&mut self, cx: &mut Cx<Game>) {
        if !self.joined {
            self.joined = true;
            cx.join(PATH, Game::Heard);
        }
        self.in_room = false;
        self.room.clear();
        self.code.clear();
        self.state = None;
        self.countdown = None;
        self.level = 1;
        self.copied = None;
    }

    pub fn invite(&mut self, code: &str, user: Option<&User>, cx: &mut Cx<Game>) {
        self.open(cx);
        if let Some(code) = lobby_code(code) {
            let code = code.to_owned();
            self.enter(code, player_name(user), cx);
        }
        // The link has done its work: left there, a reload would pull the player back in.
        device::replace_path("/neon-driftway");
    }

    fn enter(&mut self, room: String, name: String, cx: &mut Cx<Game>) {
        self.room.clone_from(&room);
        self.in_room = true;
        if self.connected {
            cx.emit("ndw:joinLobby", &net::Join { room_id: &room, player_name: &name });
        }
        self.pending = Some((room, name));
    }

    /// Where the car is, ten times a second, and its score twice.
    pub fn report(&mut self, engine: &Engine, dt: f64, cx: &mut Cx<Game>) {
        let Some(room) = &self.race else { return };
        self.position_tick += dt;
        if self.position_tick >= 0.1 {
            self.position_tick = 0.0;
            let body = net::Position {
                room_id: room,
                x: engine.car.x,
                speed: engine.car.speed,
                distance: engine.distance,
                score: engine.score,
                lane: engine.current_lane(),
            };
            cx.emit("ndw:playerUpdate", &body);
        }
        self.score_tick += dt;
        if self.score_tick >= 0.5 {
            self.score_tick = 0.0;
            cx.emit("ndw:scoreUpdate", &net::Score { room_id: room, score: engine.score });
        }
    }

    pub fn finished(&mut self, score: f64, cx: &mut Cx<Game>) {
        if let Some(room) = &self.race {
            cx.emit("ndw:playerFinished", &net::Finished { room_id: room, final_score: score });
        }
    }

    /// A pickup was collected: the hub counts it, and spends from that count.
    pub fn pickup(&mut self, cx: &mut Cx<Game>) {
        if let Some(room) = &self.race {
            cx.emit("ndw:abilityPickup", &net::Room { room_id: room });
        }
    }

    /// Asks the hub to slow somebody. It picks whom, and may refuse.
    pub fn ability(&mut self, cx: &mut Cx<Game>) -> bool {
        let Some(room) = &self.race else { return false };
        cx.emit("ndw:abilityUsed", &net::Room { room_id: room });
        true
    }
}

impl Driftway {
    pub(super) fn lobby_msg(&mut self, msg: Msg, cx: &mut Cx<Game>) {
        let name = player_name(self.user.as_ref());
        let lobby = &mut self.lobby;
        match msg {
            Msg::Back => {
                lobby.race = None;
                self.screen = Screen::Menu;
                self.fetch_board(cx);
            }
            Msg::Create => {
                let id = format!("ndw-{}", base36(cx.clock as u64));
                lobby.enter(id, name, cx);
            }
            Msg::Code(code) => lobby.code = code,
            Msg::Join => {
                let code = lobby.code.trim().to_owned();
                if !code.is_empty() {
                    lobby.enter(code, name, cx);
                }
            }
            Msg::Leave => {
                if !lobby.room.is_empty() {
                    cx.emit("ndw:leaveLobby", &net::Room { room_id: &lobby.room });
                }
                lobby.pending = None;
                lobby.in_room = false;
                lobby.state = None;
                lobby.countdown = None;
                lobby.room.clear();
            }
            Msg::Ready => {
                if !lobby.room.is_empty() {
                    cx.emit("ndw:toggleReady", &net::Room { room_id: &lobby.room });
                }
            }
            Msg::Level(level) => lobby.level = level.clamp(1, 3),
            Msg::Start => {
                if !lobby.room.is_empty() {
                    cx.emit("ndw:startGame", &net::Start { room_id: &lobby.room, level_id: lobby.level });
                }
            }
            Msg::Copy | Msg::CopyLink => {
                let link = matches!(msg, Msg::CopyLink);
                let text = if link {
                    // Rooms are letters, digits and dashes of this page's own making, or what a friend typed.
                    let room = super::encode(&lobby.room);
                    format!("{}/neon-driftway?lobby={room}", device::origin())
                } else {
                    lobby.room.clone()
                };
                lobby.copied = Some(link);
                lobby.copies += 1;
                let n = lobby.copies;
                cx.later(2000.0, Game::Lobby(Msg::CopiedOver(n)));
                // One that did not take it is no longer said to have.
                cx.copy(&text, move |done| Game::Lobby(Msg::CopiedOver(if done { 0 } else { n })));
            }
            Msg::CopiedOver(n) => {
                if n == lobby.copies {
                    lobby.copied = None;
                }
            }
            Msg::Count(n) => {
                if n == lobby.counting
                    && let Some(left) = lobby.countdown.filter(|left| *left > 0)
                {
                    lobby.countdown = Some(left - 1);
                    if left > 1 {
                        cx.later(1000.0, Game::Lobby(Msg::Count(n)));
                    }
                }
            }
            Msg::MainMenu => {
                self.screen = Screen::Menu;
                self.fetch_board(cx);
            }
            Msg::PlayAgain => {
                self.screen = Screen::Multiplayer;
                lobby.open(cx);
            }
        }
    }

    pub(super) fn heard(&mut self, live: Live, cx: &mut Cx<Game>) {
        match live {
            Live::Connected { .. } => {
                self.lobby.connected = true;
                // The seat is keyed by the connection, so a new one takes it again. A race under way refuses.
                if let Some((room, name)) = &self.lobby.pending {
                    cx.emit("ndw:joinLobby", &net::Join { room_id: room, player_name: name });
                }
            }
            Live::Lost => self.lobby.connected = false,
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Game>) {
        let waiting = self.screen == Screen::Multiplayer;
        match name {
            "$id" => self.lobby.my_id = kit::json::read(data).unwrap_or_default(),
            "ndw:lobbyState" => {
                if waiting && let Some(state) = kit::json::read(data) {
                    self.lobby.state = Some(state);
                }
            }
            "ndw:startCountdown" => {
                self.lobby.pending = None;
                if waiting && let Some(count) = kit::json::read::<net::Countdown>(data) {
                    let seconds = count.countdown_seconds.clamp(0.0, 60.0) as i32;
                    self.lobby.countdown = Some(seconds);
                    self.lobby.counting += 1;
                    cx.later(1000.0, Game::Lobby(Msg::Count(self.lobby.counting)));
                }
            }
            "ndw:gameStarted" => {
                self.lobby.pending = None;
                if waiting
                    && !self.lobby.room.is_empty()
                    && let Some(started) = kit::json::read::<net::Started>(data)
                {
                    let room = self.lobby.room.clone();
                    self.start_race(room, started.level_id as u8, cx);
                }
            }
            "ndw:playerUpdate" => {
                if let Some(update) = kit::json::read(data) {
                    self.heard_car(&update, cx.clock);
                }
            }
            "ndw:scoreUpdate" => {
                if let Some(update) = kit::json::read::<net::Update>(data)
                    && let Some(car) = self.engine.remote.iter_mut().find(|car| car.id == update.id)
                {
                    car.score = update.score;
                }
            }
            "ndw:slowdownApplied" => {
                if let Some(slow) = kit::json::read::<net::Slowdown>(data)
                    && !self.lobby.my_id.is_empty()
                    && slow.target_id == self.lobby.my_id
                {
                    self.engine.apply_slowdown();
                }
            }
            "ndw:playerDisconnected" => {
                if let Some(gone) = kit::json::read::<net::Gone>(data) {
                    self.engine.remote.retain(|car| car.id != gone.id);
                }
            }
            "ndw:gameOver" => {
                // A late word after leaving must not take the screen.
                if matches!(self.screen, Screen::Racing | Screen::RaceOver)
                    && let Some(over) = kit::json::read::<net::Over>(data)
                {
                    self.lobby.rankings = over.rankings;
                    self.screen = Screen::RaceOver;
                }
            }
            _ => {}
        }
    }

    fn start_race(&mut self, room: String, level: u8, cx: &mut Cx<Game>) {
        self.lobby.race = Some(room);
        (self.lobby.position_tick, self.lobby.score_tick) = (0.0, 0.0);
        self.lobby.rankings.clear();
        self.engine.is_multiplayer = true;
        self.ghost = None;
        self.engine.remote.clear();
        // Online races take only the visual assists. Until they are read the race runs plain, so that a slow read never
        // holds the countdown.
        self.engine.set_assist(assist::NONE);
        self.assist = assist::NONE;
        self.new_road(level, cx);
        if self.signed_in() {
            let run = self.run;
            cx.get(ASSISTS_PATH, move |a| Game::OnlineAssists { run, status: a.status, text: a.text });
        }
        self.screen = Screen::Racing;
    }
}

pub fn view(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    let lobby = &game.lobby;
    let say = |msg: Msg| act(&Game::Lobby(msg));
    if let Some(left) = lobby.countdown.filter(|left| *left > 0) {
        return html! {
            div data-key="count" class={ (OVERLAY) " bg-black/80" } {
                div class="space-y-4 text-center" role="status" {
                    p class="text-sm uppercase tracking-wider text-zinc-400" { (t.s("race-starting-in", "Race starting in")) }
                    div class="text-8xl font-black text-cyan-400 animate-pulse" { (left) }
                }
            }
        };
    }
    let back = "flex min-h-11 items-center gap-1 text-sm text-zinc-400 transition-colors hover:text-white";
    if !lobby.in_room {
        return html! {
            div data-key="multiplayer" class={ (OVERLAY) " bg-black/70" } {
                div class="w-full max-w-md space-y-4 px-4 py-6" {
                    button type="button" data-do=(say(Msg::Back)) class=(back) { (svg(&ICONS.arrow_left, "w-4 h-4 rtl:rotate-180")) (t.s("back", "Back")) }
                    h2 class="text-center text-3xl font-black tracking-tight text-white" {
                        (svg(&ICONS.users, "inline w-7 h-7 me-2 text-cyan-400")) (t.s("multiplayer", "Multiplayer"))
                    }
                    div class="flex flex-col gap-3" {
                        button type="button" data-do=(say(Msg::Create)) class={ (BUTTON) " w-full bg-linear-to-r from-cyan-500 to-purple-500 py-3 text-lg text-white" } { (t.s("create-lobby", "Create Lobby")) }
                        div class="text-center text-xs text-zinc-400" { (t.s("or-divider", "— or —")) }
                        form class="flex gap-2" data-submit=(say(Msg::Join)) {
                            input value=(lobby.code) data-input=(say(Msg::Code("$value".into()))) aria-label=(t.s("field-lobby-code", "Lobby code"))
                                placeholder=(t.s("enter-lobby-code", "Enter lobby code...")) autocomplete="off" class="min-h-11 min-w-0 flex-1 rounded-md border border-zinc-700 bg-zinc-900 px-3 text-white placeholder:text-zinc-500";
                            button type="submit" disabled[lobby.code.trim().is_empty()] class={ (BUTTON) " bg-cyan-600 px-6 text-white" } { (t.s("join", "Join")) }
                        }
                    }
                }
            }
        };
    }
    let players = lobby.state.as_ref().map_or(&[][..], |state| &state.players);
    let me = &lobby.my_id;
    let host = players.iter().any(|p| p.id == *me && p.is_host);
    let tool = "min-h-11 min-w-11 flex items-center justify-center text-zinc-400 transition-colors hover:text-white";
    let count = players.len() as i64;
    html! {
        div data-key="lobby" class={ (OVERLAY) " bg-black/70" } {
            div class="w-full max-w-lg space-y-4 px-4 py-6" {
                button type="button" data-do=(say(Msg::Leave)) class=(back) { (svg(&ICONS.arrow_left, "w-4 h-4 rtl:rotate-180")) (t.s("leave-lobby", "Leave Lobby")) }
                h2 class="text-center text-2xl font-black tracking-tight text-white" { (t.s("lobby", "LOBBY")) }
                div class="flex items-center justify-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900/80 p-3" {
                    span class="text-xs text-zinc-400" { (t.s("code-label", "Code:")) }
                    span class="min-w-0 truncate font-mono text-sm font-bold text-cyan-400" dir="ltr" { (lobby.room) }
                    button type="button" data-do=(say(Msg::Copy)) class=(tool) aria-label=(t.s("copy-code", "Copy lobby code")) {
                        @if lobby.copied == Some(false) { (svg(&ICONS.check, "w-4 h-4 text-green-400")) } @else { (svg(&ICONS.copy, "w-4 h-4")) }
                    }
                    button type="button" data-do=(say(Msg::CopyLink)) class=(tool) aria-label=(t.s("copy-invite-link", "Copy invite link")) {
                        @if lobby.copied == Some(true) { (svg(&ICONS.check, "w-4 h-4 text-green-400")) } @else { (svg(&ICONS.link, "w-4 h-4")) }
                    }
                }
                div class="space-y-2 rounded-lg border border-zinc-700 bg-zinc-900/80 p-4" {
                    div class="mb-2 text-xs uppercase tracking-wider text-zinc-400" { (t.count("players-count", "Players ({{count}}/6)", "Players ({{count}}/6)", count)) }
                    ul class="space-y-2" aria-live="polite" {
                        @for player in players {
                            li class="flex items-center justify-between rounded bg-zinc-800/50 p-2" {
                                div class="flex items-center gap-2" {
                                    @if player.is_host { (svg(&ICONS.crown, "w-4 h-4 text-yellow-400")) }
                                    span class={ "text-sm font-bold " (if player.id == *me { "text-cyan-400" } else { "text-white" }) } {
                                        bdi { (player.name) } " " @if player.id == *me { (t.s("you-label", "(You)")) }
                                    }
                                }
                                span class={ "rounded px-2 py-0.5 text-xs font-bold " (if player.ready { "bg-green-500/20 text-green-400" } else { "bg-zinc-700 text-zinc-300" }) } {
                                    (if player.ready { t.s("ready", "READY") } else { t.s("not-ready", "NOT READY") })
                                }
                            }
                        }
                    }
                }
                @if host {
                    div class="rounded-lg border border-zinc-700 bg-zinc-900/80 p-4" {
                        div class="mb-2 text-xs uppercase tracking-wider text-zinc-400" { (t.s("select-level-ndwmultiplayer-lobby", "Select Level")) }
                        div class="flex gap-2" role="radiogroup" aria-label=(t.s("select-level-ndwmultiplayer-lobby", "Select Level")) {
                            @for id in [1_u8, 2, 3] {
                                @let on = lobby.level == id;
                                button type="button" role="radio" aria-checked=(if on { "true" } else { "false" }) data-do=(say(Msg::Level(id)))
                                    class={ "min-h-11 flex-1 rounded p-2 text-sm font-bold transition-colors " (if on { "bg-cyan-500 text-black" } else { "bg-zinc-800 text-zinc-300 hover:bg-zinc-700" }) } {
                                    "L" (id) ": " (level(id).name)
                                }
                            }
                        }
                    }
                }
                div class="flex gap-2" {
                    button type="button" data-do=(say(Msg::Ready)) class={ (BUTTON) " flex-1 border border-zinc-600 text-zinc-300 hover:bg-zinc-800" } { (t.s("toggle-ready", "Toggle Ready")) }
                    @if host {
                        button type="button" data-do=(say(Msg::Start)) class={ (BUTTON) " flex-1 bg-linear-to-r from-green-500 to-emerald-500 text-white" } { (t.s("start-race", "Start Race")) }
                    }
                }
            }
        }
    }
}

pub fn race_over(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    let lobby = &game.lobby;
    html! {
        div data-key="race-over" role="region" aria-live="polite" class={ (OVERLAY) " bg-black/80" } {
            div class="w-full max-w-md space-y-4 px-4 py-6" {
                h2 class="text-center text-4xl font-black tracking-tight text-cyan-400" { (t.s("race-over", "RACE OVER")) }
                @if let Some(stats) = &game.stats {
                    div class="rounded-lg border border-zinc-700 bg-zinc-900/80 p-5 text-center" {
                        div class="text-xs uppercase tracking-wider text-zinc-400" { (t.s("your-score", "Your Score")) }
                        div class="text-3xl font-black tabular-nums text-cyan-400" { (number(stats.score)) }
                    }
                }
                @if !lobby.rankings.is_empty() {
                    div class="space-y-2 rounded-lg border border-zinc-700 bg-zinc-900/80 p-4" {
                        div class="mb-2 text-xs uppercase tracking-wider text-zinc-400" { (t.s("final-rankings", "Final Rankings")) }
                        @for rank in &lobby.rankings {
                            @let own = rank.id == lobby.my_id;
                            div class={ "flex items-center justify-between rounded p-2 " (if own { "border border-cyan-500/40 bg-cyan-500/20" } else { "bg-zinc-800/50" }) } {
                                div class="flex items-center gap-2" {
                                    span class={ "text-lg font-black " (if rank.rank == 1.0 { "text-yellow-400" } else { "text-zinc-400" }) } { "#" (rank.rank as i64) }
                                    span class={ "text-sm font-bold " (if own { "text-cyan-400" } else { "text-white" }) } {
                                        bdi { (rank.name) } " " @if own { (t.s("you-label", "(You)")) }
                                    }
                                }
                                span class="font-bold tabular-nums text-cyan-300" { (number(rank.score)) }
                            }
                        }
                    }
                }
                div class="flex gap-2" {
                    button type="button" data-do=(act(&Game::Lobby(Msg::MainMenu))) class={ (BUTTON) " flex-1 bg-zinc-700 text-white hover:bg-zinc-600" } { (t.s("main-menu", "Main Menu")) }
                    button type="button" data-do=(act(&Game::Lobby(Msg::PlayAgain))) class={ (BUTTON) " flex-1 bg-cyan-600 text-white hover:bg-cyan-700" } { (t.s("play-again", "Play Again")) }
                }
            }
        }
    }
}
