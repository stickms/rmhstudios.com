//! A live match: `ui/multiplayer/MultiplayerGameScreen.tsx`, `CoopHud.tsx` and the co-op `LevelUpPicker`.
//!
//! The host's page runs the one simulation (`HostDriver`, by the metronome, so that a hidden tab keeps feeding the
//! others) and sends a snapshot every third step through the hub. Every client, the host included, draws what the
//! snapshots say, a little behind. Guests send movement intent at 20 Hz; they never send positions.

use kit::{Cx, Hands, Html, Key, html, json};
use serde::{Deserialize, Serialize};

use super::super::icons::icon;
use super::super::store::Settings;
use super::super::web;
use super::lobby::clock;
use super::{Lobby, Msg, Player, on, words};
use crate::engine::camera::update_camera;
use crate::engine::data::{self, CATALYSTS, CLASSES, PASSIVES, SPRITES};
use crate::engine::input::{create_input_state, get_movement_vector, set_mobile_input};
use crate::engine::multiplayer::host_driver::{HostDriver, HostDriverOptions, HostEnd, HostOut};
use crate::engine::multiplayer::host_sim::HostPlayerInit;
use crate::engine::multiplayer::snapshot::decode_snapshot;
use crate::engine::multiplayer::snapshot_buffer::{GUEST_RENDER_DELAY_MS, HOST_RENDER_DELAY_MS, SnapshotBuffer};
use crate::engine::multiplayer::snapshot_view::{RosterEntry, SnapshotView};
use crate::engine::multiplayer::types::{GameStateSnapshot, PLAYER_ALIVE, PLAYER_DEAD, PLAYER_DOWNED};
use crate::engine::rng::Rng;
use crate::engine::run_log::RunLog;
use crate::engine::store::UpgradeChoice;
use crate::engine::tile_generator::TileGenerator;
use crate::engine::types::PlayerEntity;
use crate::render::{self, Scene, sprite_icon};

const SNAPSHOT: &str = "altair:game:state_snapshot";
/// Both ways: a guest says it, the host hears it.
const INPUT: &str = "altair:game:input";
const CHOICE: &str = "altair:game:level_up_choice";
const OFFER: &str = "altair:game:level_up_offer";
const END: &str = "altair:game:end";
const EVENT: &str = "altair:game:event";
const CLASS: &str = "altair:class:select";

/// The host's steps are of this; guests report every third (20 Hz).
const BEAT_MS: f64 = 1000.0 / 60.0;
const HUD_MS: f64 = 150.0;
/// `MAX_ENCODED_LOG_CHARS`.
const MOST_LOG: usize = 900_000;

#[derive(Serialize)]
struct Intent {
    seq: u32,
    dx: f64,
    dy: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choose {
    choice_index: usize,
}

/// One upgrade on offer, as it travels.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Choice {
    #[serde(rename = "type")]
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    weapon_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    passive_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalyst_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<f64>,
}

impl Choice {
    fn of(choice: &UpgradeChoice) -> Self {
        json::write(choice).and_then(|text| json::read(&text)).unwrap_or_default()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offered<'a> {
    user_id: &'a str,
    level: f64,
    remaining: f64,
    choices: &'a [Choice],
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    user_id: String,
    level: f64,
    kills: f64,
    coins: f64,
    time_survived: f64,
    revives_given: f64,
    revives_received: f64,
    was_downed: bool,
    was_alive_at_end: bool,
}

#[derive(Clone, Serialize)]
pub struct Encoded {
    enc: &'static str,
    data: String,
}

/// The end of a run as the host reports it, with the log while it is being packed.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packed {
    victory: bool,
    time: f64,
    shared_kills: f64,
    bosses_defeated: Vec<String>,
    players: Vec<Claim>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_log: Option<Encoded>,
    #[serde(skip)]
    json: String,
}

/// The log is packed, or could not be: it goes as it is where that still fits.
pub(super) fn packed<M: From<Msg> + 'static>(mut report: Packed, gzipped: Option<String>, cx: &mut Cx<M>) {
    let json = std::mem::take(&mut report.json);
    report.run_log = match gzipped {
        Some(data) => (data.len() <= MOST_LOG).then_some(Encoded { enc: "gzip-b64", data }),
        None => (json.len() <= MOST_LOG).then_some(Encoded { enc: "json", data: json }),
    };
    cx.emit(END, &report);
}

fn report<M: From<Msg> + 'static>(end: HostEnd, cx: &mut Cx<M>) {
    let log: Option<String> = end.log.as_ref().and_then(|log: &RunLog| json::write(log));
    let report = Packed {
        victory: end.victory,
        time: end.time,
        shared_kills: end.shared_kills,
        bosses_defeated: end.bosses_defeated.iter().map(|id| id.to_string()).collect(),
        players: end
            .stats
            .into_iter()
            .map(|s| Claim {
                user_id: s.player_id,
                level: s.level,
                kills: s.kills,
                coins: s.coins,
                time_survived: s.time_survived,
                revives_given: s.revives_given,
                revives_received: s.revives_received,
                was_downed: s.was_downed,
                was_alive_at_end: s.was_alive_at_end,
            })
            .collect(),
        run_log: None,
        json: log.clone().unwrap_or_default(),
    };
    match log {
        Some(log) => cx.gzip(log, |packed| M::from(Msg::Packed(report, packed))),
        None => cx.emit(END, &report),
    }
}

/// The level-up of this player: opened by the host's offer, and nothing waits for it.
struct Offer {
    choices: Vec<Choice>,
    level: f64,
    /// When the host picks for them.
    deadline: f64,
    opened: f64,
}

#[derive(Default)]
struct Hud {
    state: u8,
    down_timer: f64,
    spectating: Option<String>,
    rows: Vec<Row>,
    kills: f64,
    time: f64,
    /// (name, fraction, colour)
    boss: Option<(&'static str, f64, &'static str)>,
}

struct Row {
    id: String,
    name: String,
    color: String,
    level: f64,
    hp: f64,
    max_hp: f64,
    state: u8,
    down_timer: f64,
    choosing: bool,
    local: bool,
}

/// What exists once the simulation or the picture runs.
struct Run {
    driver: Option<HostDriver>,
    buffer: SnapshotBuffer,
    view: SnapshotView,
    tiles: TileGenerator,
    scene: Scene,
    cosmetic: Rng,
    last: f64,
    beats: u32,
    seq: u32,
}

pub(super) struct Match {
    me: String,
    host: bool,
    /// The host's page came without having seen the start: the run died with the old one.
    lost: bool,
    loaded: (usize, usize),
    run: Option<Run>,
    offer: Option<Offer>,
    focus: usize,
    menu: bool,
    host_gone: bool,
    hud: Option<Hud>,
    hud_at: f64,
    /// The thumb is on the stick, and where it leans.
    held: bool,
    stick: (f64, f64),
    /// The side the stick is on, as the settings last said.
    right: bool,
    now: f64,
}

impl Match {
    pub(super) fn new(lobby: &Lobby, started: bool) -> Self {
        let host = lobby.is_host();
        Self {
            me: lobby.my_user_id.clone(),
            host,
            lost: host && !started,
            loaded: render::loading(),
            run: None,
            offer: None,
            focus: 0,
            menu: false,
            host_gone: false,
            hud: None,
            hud_at: f64::NEG_INFINITY,
            held: false,
            stick: (0.0, 0.0),
            right: false,
            now: 0.0,
        }
    }

    fn ready(&self) -> bool {
        self.loaded.0 >= self.loaded.1
    }

    /// Begins once the pictures are in and the hub has said the match plays (with it, the host's seed).
    pub(super) fn settle<M: From<Msg> + 'static>(&mut self, lobby: &Lobby, settings: &Settings, cx: &mut Cx<M>) {
        if self.run.is_some() || self.lost || !self.ready() || lobby.state != "PLAYING" {
            return;
        }
        let class_of = |p: &Player| data::intern(p.class_id.as_deref().unwrap_or("knight"));
        let driver = if self.host {
            let seed = lobby.run_seed.map_or_else(|| (cx.random() * 4_294_967_296.0) as u32, |seed| seed as u32);
            let players = lobby
                .players
                .iter()
                .filter_map(|p| {
                    Some(HostPlayerInit { player_id: p.user_id.clone(), class_id: class_of(p)?, slot: p.slot })
                })
                .collect();
            let options = HostDriverOptions { players, double_time: lobby.settings.double_time, seed };
            match HostDriver::new(options) {
                Ok(driver) => Some(driver),
                Err(_) => {
                    self.lost = true;
                    return;
                }
            }
        } else {
            None
        };
        let mut view = SnapshotView::new();
        let class = lobby.me().and_then(|p| p.class_id.clone()).unwrap_or_else(|| "knight".into());
        view.set_local(&self.me, &class);
        let mut run = Run {
            driver,
            buffer: SnapshotBuffer::default(),
            view,
            tiles: TileGenerator::new(),
            scene: Scene::default(),
            cosmetic: Rng::new((cx.random() * 4_294_967_296.0) as u32),
            last: cx.now,
            beats: 0,
            seq: 0,
        };
        size(&mut run.view, settings);
        self.right = settings.joystick_right();
        self.run = Some(run);
        cx.metronome(Some(BEAT_MS));
    }

    pub(super) fn update<M: From<Msg> + 'static>(&mut self, msg: Msg, cx: &mut Cx<M>) {
        match msg {
            Msg::Pick(at) => self.pick(at, cx),
            Msg::Focus(at) => self.focus = at,
            Msg::Menu => {
                self.menu = !self.menu;
                if self.menu {
                    cx.focus("[data-coop-resume]");
                }
            }
            Msg::StickDown => self.held = true,
            Msg::StickUp | Msg::Hidden => {
                self.held = false;
                self.stick = (0.0, 0.0);
            }
            // A drop-in joins without a class, and picks exactly once.
            Msg::DropInClass(class_id) => {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Pick {
                    class_id: String,
                }
                cx.emit(CLASS, &Pick { class_id });
            }
            _ => {}
        }
    }

    fn pick<M: From<Msg> + 'static>(&mut self, at: usize, cx: &mut Cx<M>) {
        if self.offer.as_ref().is_none_or(|offer| at >= offer.choices.len()) {
            return;
        }
        match self.run.as_mut().and_then(|run| run.driver.as_mut()) {
            Some(driver) => {
                driver.choose_upgrade(&self.me, at);
            }
            None => cx.emit(CHOICE, &Choose { choice_index: at }),
        }
        self.offer = None;
    }

    fn open(&mut self, choices: Vec<Choice>, level: f64, remaining: f64) {
        self.focus = 0;
        self.offer = Some(Offer { choices, level, deadline: self.now + remaining * 1000.0, opened: self.now });
    }

    /// A player let into the running match.
    pub(super) fn joined(&mut self, player: &Player) {
        let class = player.class_id.as_deref().and_then(data::intern);
        if let (Some(driver), Some(class_id)) = (self.run.as_mut().and_then(|run| run.driver.as_mut()), class) {
            driver.sim.add_player(HostPlayerInit { player_id: player.user_id.clone(), class_id, slot: player.slot });
        }
    }

    pub(super) fn left(&mut self, user: &str) {
        if let Some(driver) = self.run.as_mut().and_then(|run| run.driver.as_mut()) {
            driver.sim.remove_player(user);
        }
    }

    pub(super) fn event<M: From<Msg> + 'static>(&mut self, name: &str, data: &str, cx: &mut Cx<M>) {
        self.now = cx.now;
        match name {
            EVENT => {
                #[derive(Deserialize)]
                struct Said {
                    #[serde(rename = "type")]
                    kind: String,
                }
                match json::read::<Said>(data).map(|said| said.kind).as_deref() {
                    Some("host_disconnected") => self.host_gone = true,
                    Some("host_reconnected") => self.host_gone = false,
                    _ => {}
                }
            }
            SNAPSHOT => {
                if let Some(run) = self.run.as_mut().filter(|_| !self.host) {
                    let snapshot = json::read::<GameStateSnapshot>(data);
                    if let Some(decoded) = snapshot.as_ref().and_then(decode_snapshot) {
                        run.buffer.push(decoded, cx.now);
                    }
                }
            }
            INPUT => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Heard {
                    user_id: String,
                    dx: f64,
                    dy: f64,
                }
                if let Some(driver) = self.run.as_mut().and_then(|run| run.driver.as_mut())
                    && let Some(m) = json::read::<Heard>(data)
                {
                    driver.input(&m.user_id, m.dx, m.dy, cx.now);
                }
            }
            CHOICE => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Heard {
                    user_id: String,
                    choice_index: f64,
                }
                if let Some(driver) = self.run.as_mut().and_then(|run| run.driver.as_mut())
                    && let Some(m) = json::read::<Heard>(data)
                {
                    driver.choose_upgrade(&m.user_id, m.choice_index as usize);
                }
            }
            OFFER if !self.host => {
                #[derive(Deserialize)]
                #[serde(default)]
                struct Heard {
                    level: f64,
                    remaining: f64,
                    choices: Vec<Choice>,
                }
                impl Default for Heard {
                    fn default() -> Self {
                        Self { level: 1.0, remaining: 10.0, choices: Vec::new() }
                    }
                }
                if let Some(o) = json::read::<Heard>(data).filter(|o| !o.choices.is_empty()) {
                    self.open(o.choices, o.level, o.remaining);
                }
            }
            _ => {}
        }
    }

    /// Which way the thumb and the keys say to go.
    fn movement(&mut self, hands: &Hands) -> (f64, f64) {
        if self.held
            && hands.down
            && let Some((x, y)) = hands.at
        {
            let (cx, cy, half) = web::stick_centre(self.right, render::window_size());
            let (dx, dy) = ((x - cx) / half, (y - cy) / half);
            let len = dx.hypot(dy);
            self.stick = if len > 0.1 { (dx / len * len.min(1.0), dy / len * len.min(1.0)) } else { (0.0, 0.0) };
        }
        let mut input = create_input_state();
        input.keys = hands
            .keys
            .iter()
            .filter_map(|code| {
                let key = match code.as_str() {
                    "KeyW" => "w",
                    "KeyA" => "a",
                    "KeyS" => "s",
                    "KeyD" => "d",
                    "ArrowUp" => "arrowup",
                    "ArrowDown" => "arrowdown",
                    "ArrowLeft" => "arrowleft",
                    "ArrowRight" => "arrowright",
                    _ => return None,
                };
                Some(key.to_owned())
            })
            .collect();
        set_mobile_input(&mut input, self.stick.0, self.stick.1);
        get_movement_vector(&input)
    }

    /// A step of the metronome: the host simulates, a guest says where it wants to go.
    pub(super) fn beat<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        self.now = cx.now;
        let hands = cx.hands.clone();
        let (dx, dy) = self.movement(&hands);
        let Some(run) = &mut self.run else { return };
        run.beats += 1;
        let mut offers = Vec::new();
        let mut ended = None;
        match &mut run.driver {
            Some(driver) => {
                driver.local_input(&self.me, dx, dy);
                driver.advance(cx.now);
                for out in driver.drain() {
                    match out {
                        HostOut::Send(snapshot) => {
                            cx.emit(SNAPSHOT, &snapshot);
                            if let Some(decoded) = decode_snapshot(&snapshot) {
                                run.buffer.push(decoded, cx.now);
                            }
                        }
                        HostOut::Events(_) => {}
                        HostOut::LevelUpOffer(player, offer) => offers.push((player, offer)),
                        HostOut::End(end) => ended = Some(*end),
                    }
                }
            }
            None => {
                if run.beats % 3 == 0 {
                    cx.emit(INPUT, &Intent { seq: run.seq, dx, dy });
                    run.seq += 1;
                }
            }
        }
        for (player, offer) in offers {
            let choices: Vec<Choice> = offer.pending.choices.iter().map(Choice::of).collect();
            if player == self.me {
                self.open(choices, offer.level, offer.pending.remaining);
            } else {
                let remaining = offer.pending.remaining;
                cx.emit(OFFER, &Offered { user_id: &player, level: offer.level, remaining, choices: &choices });
            }
        }
        if let Some(end) = ended {
            report(end, cx);
        }
    }

    /// A frame: what the snapshots say a moment ago, for the canvas and the HUD.
    pub(super) fn frame<M: From<Msg> + 'static>(&mut self, lobby: &Lobby, settings: &Settings, cx: &mut Cx<M>) {
        self.now = cx.now;
        if !self.ready() {
            self.loaded = render::loading();
        }
        if self.run.is_none() {
            self.settle(lobby, settings, cx);
        }
        let delay = if self.host { HOST_RENDER_DELAY_MS } else { GUEST_RENDER_DELAY_MS };
        let Some(run) = &mut self.run else { return };
        let dt = ((cx.now - run.last) / 1000.0).clamp(0.001, 0.1);
        run.last = cx.now;
        let Some(snapshot) = run.buffer.sample(cx.now - delay) else { return };
        let roster: Vec<(String, RosterEntry)> = lobby
            .players
            .iter()
            .map(|p| (p.user_id.clone(), RosterEntry { name: p.user_name.clone(), color: p.color.clone() }))
            .collect();
        size(&mut run.view, settings);
        run.view.apply(&snapshot, &roster, dt);
        // A dead player's camera follows a living teammate.
        let dead = run.view.markers.iter().any(|m| m.is_local && m.state == PLAYER_DEAD);
        let follow = run
            .view
            .markers
            .iter()
            .find(|m| dead && !m.is_local && m.state == PLAYER_ALIVE)
            .map(|m| m.player_id.clone());
        match follow {
            Some(mate) => run.view.set_follow(&mate),
            None if !dead => run.view.set_follow(&self.me),
            None => {}
        }
        if let Some((x, y)) = run.view.follow_target() {
            let at = PlayerEntity { x, y, ..PlayerEntity::default() };
            update_camera(&mut run.view.world.camera, &at, dt, &mut run.cosmetic);
        }
        run.tiles.update(&run.view.world.camera);
        // The host's simulation owns what the structures hold.
        run.tiles.drain_pending_pickups();

        if cx.now - self.hud_at < HUD_MS {
            return;
        }
        self.hud_at = cx.now;
        let view = &run.view;
        let me = view.players.iter().find(|p| p.player_id == self.me);
        // The host closed it by itself: drop ours, once the snapshots have had time to say so.
        if self.offer.as_ref().is_some_and(|offer| cx.now - offer.opened > 1500.0)
            && me.is_some_and(|me| !me.level_up_pending)
        {
            self.offer = None;
        }
        let entry = |id: &str| roster.iter().find(|(had, _)| had == id).map(|(_, entry)| entry);
        let followed = view.followed_id();
        self.hud = Some(Hud {
            state: me.map_or(PLAYER_ALIVE, |p| p.state),
            down_timer: me.map_or(0.0, |p| p.down_timer),
            spectating: (followed != self.me).then(|| entry(followed).map(|e| e.name.clone())).flatten(),
            rows: view
                .players
                .iter()
                .map(|p| Row {
                    id: p.player_id.clone(),
                    name: entry(&p.player_id).map_or_else(|| p.player_id.chars().take(6).collect(), |e| e.name.clone()),
                    color: entry(&p.player_id).map_or_else(|| "#ffffff".into(), |e| e.color.clone()),
                    level: p.level,
                    hp: p.hp,
                    max_hp: p.max_hp,
                    state: p.state,
                    down_timer: p.down_timer,
                    choosing: p.level_up_pending,
                    local: p.player_id == self.me,
                })
                .collect(),
            kills: view.shared_kills,
            time: view.time,
            boss: view.boss.as_ref().map(|boss| (boss.name.0, boss.hp_frac, boss.color.0)),
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn draw(&mut self, on: &kit::browser::Canvas) {
        if let Some(run) = self.run.as_mut().filter(|_| self.hud.is_some()) {
            run.scene.draw_game(on, &run.view.world, &run.tiles, &run.view.markers);
        }
    }

    /// Esc opens the menu over a world that keeps running; the level-up takes its own keys.
    pub(super) fn key(&self, key: &Key, settings: &Settings) -> Option<Msg> {
        if key.key.eq_ignore_ascii_case(&settings.bind("pause")) {
            return (!key.repeat).then_some(Msg::Menu);
        }
        let count = self.offer.as_ref()?.choices.len();
        let at = self.focus.min(count.checked_sub(1)?);
        match key.key.as_str() {
            "ArrowLeft" | "a" | "A" => Some(Msg::Focus((at + count - 1) % count)),
            "ArrowRight" | "d" | "D" | "Tab" => Some(Msg::Focus((at + 1) % count)),
            " " | "Enter" => Some(Msg::Pick(at)),
            other => {
                let number: usize = other.parse().ok()?;
                (1..=count.min(9)).contains(&number).then(|| Msg::Pick(number - 1))
            }
        }
    }

    pub(super) fn view(&self, lobby: Option<&Lobby>, id: &str, connected: bool, settings: &Settings) -> Html {
        let (c, _) = words();
        if self.lost {
            return html! {
                div class="app-safe-pad fixed inset-0 flex items-center-safe justify-center-safe overflow-y-auto bg-(--altair-bg) px-6" data-key="lost" {
                    div role="alert" class="flex max-w-md flex-col items-center gap-4 text-center" {
                        h1 class="text-2xl font-bold text-(--altair-text)" { (c.s("coop-match-lost-title", "This match was lost")) }
                        p class="text-(--altair-text-muted)" {
                            (c.s("coop-match-lost-body", "The host page was reloaded, and the match lives in the host page, so it cannot continue. Leave the lobby to start a new one."))
                        }
                        p class="font-mono text-xs text-(--altair-text-muted)" { (c.s("lobby-label", "Lobby")) " " (id) }
                        button type="button" data-do=(on(Msg::Leave))
                            class="min-h-11 rounded-(--altair-radius) bg-(--altair-accent) px-6 py-2 font-semibold text-(--altair-accent-fg) transition-colors hover:bg-(--altair-accent-hover)" {
                            (c.s("leave-lobby", "Leave Lobby"))
                        }
                    }
                }
            };
        }
        if !self.ready() {
            let (loaded, total) = self.loaded;
            let part = loaded as f64 / total.max(1) as f64;
            return html! {
                div class="fixed inset-0 flex flex-col items-center justify-center gap-4 bg-(--altair-hud-scrim)" data-key="loading" {
                    h1 class="text-3xl font-bold tracking-wider text-(--altair-accent)" style="font-family:var(--altair-font-display)" { "ALTAIR" }
                    p class="text-sm text-(--altair-text-muted)" {
                        (c.with("loading-assets", "Loading assets... {{loaded}}/{{total}}", &[("loaded", &loaded), ("total", &total)]))
                    }
                    div class="h-2 w-48 overflow-hidden rounded-full bg-(--altair-surface)" {
                        div class="h-full w-full origin-left bg-(--altair-accent) transition-transform duration-150"
                            style={ "transform:scaleX(" (kit::js::short(part)) ")" } {}
                    }
                }
            };
        }
        let host = lobby.is_some_and(Lobby::is_host);
        let classless = lobby.and_then(Lobby::me).is_some_and(|me| me.class_id.is_none());
        let menu = c.s("coop-menu", "Menu");
        let gone = !self.run.as_ref().is_none_or(|run| !run.scene.lost());
        html! {
            div class="fixed inset-0 overflow-hidden bg-(--altair-hud-scrim)" data-key="match" data-testid="coop-match"
                data-role=(if host { "host" } else { "guest" })
                style="width:100vw;height:100dvh;touch-action:none;overscroll-behavior:none" {
                (render::game_canvas())
                @if let Some(hud) = &self.hud { div class="contents" data-key="hud" { (hud_view(hud)) } }
                @if classless {
                    div class="absolute inset-0 z-50 flex items-center-safe justify-center-safe overflow-y-auto bg-black/60 px-4" data-key="drop-in" {
                        div role="region" aria-label=(c.s("coop-dropin-title", "Join the run"))
                            class="flex w-full max-w-lg flex-col gap-3 rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) p-5" {
                            h2 class="text-center text-xl font-bold text-(--altair-text)" { (c.s("coop-dropin-title", "Join the run")) }
                            p class="text-center text-sm text-(--altair-text-muted)" {
                                (c.s("coop-dropin-body", "The match is already under way. Pick a class and you appear next to the team."))
                            }
                            div class="grid grid-cols-2 gap-2" {
                                @for class in CLASSES.iter() {
                                    button type="button" data-testid={ "dropin-class-" (class.id) }
                                        data-do=(on(Msg::DropInClass(class.id.to_string())))
                                        class="min-h-11 rounded-(--altair-radius) border border-(--altair-border) px-3 py-2 text-left text-sm font-semibold hover:bg-(--altair-surface-hover)"
                                        style={ "color:" (class.color) } { (class.name) }
                                }
                            }
                        }
                    }
                }
                @if let Some(offer) = &self.offer { div class="contents" data-key="offer" { (self.picker(offer)) } }
                @if self.hud.is_none() {
                    div class="absolute inset-0 flex items-center justify-center" data-key="waiting" {
                        p role="status" class="font-mono text-sm tracking-widest text-(--altair-text-muted)" {
                            (c.s("coop-waiting-snapshot", "Waiting for the host..."))
                        }
                    }
                }
                @if gone {
                    div role="alert" class="absolute inset-x-0 bottom-20 z-40 mx-auto w-fit max-w-[90vw] rounded-(--altair-radius) border border-(--altair-danger) bg-(--altair-hud-scrim) px-4 py-2 text-center text-sm text-(--altair-danger)" data-key="context" {
                        (c.s("webgl-context-lost", "WebGL context lost! Please reload the page."))
                    }
                }
                @if !connected || self.host_gone && !host {
                    div role="status" data-testid="coop-banner" data-key="banner"
                        class="absolute inset-x-0 z-40 mx-auto w-fit max-w-[90vw] rounded-(--altair-radius) border border-(--altair-warning) bg-(--altair-hud-scrim) px-4 py-2 text-center text-sm text-(--altair-warning)"
                        style="top:max(4.5rem, calc(env(safe-area-inset-top) + 3.5rem))" {
                        @if !connected {
                            (c.s("coop-reconnecting", "Connection lost. Reconnecting..."))
                        } @else {
                            (c.s("coop-host-lost-connection", "The host lost connection. Waiting for them to come back..."))
                        }
                    }
                }
                @if web::coarse() { (self.pad(settings.joystick_right())) }
                button type="button" data-do=(on(Msg::Menu)) aria-label=(menu) data-key="menu-button"
                    class="absolute z-40 min-h-11 min-w-11 rounded-(--altair-radius) border border-(--altair-border) bg-(--altair-hud-scrim) px-3 text-xs font-semibold text-(--altair-text-muted)"
                    style="right:max(0.75rem, env(safe-area-inset-right));bottom:max(0.75rem, env(safe-area-inset-bottom))" {
                    (menu)
                }
                @if self.menu {
                    div class="absolute inset-0 z-50 flex items-center-safe justify-center-safe overflow-y-auto bg-black/50 px-6" data-key="menu" {
                        div role="region" aria-label=(menu)
                            class="flex w-full max-w-sm flex-col gap-4 rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) p-6 text-center" {
                            p class="text-sm text-(--altair-text-muted)" { (c.s("coop-menu-note", "The run keeps going while this is open.")) }
                            button type="button" data-coop-resume data-do=(on(Msg::Menu))
                                class="min-h-11 rounded-(--altair-radius) bg-(--altair-accent) px-6 py-2 font-semibold text-(--altair-accent-fg) hover:bg-(--altair-accent-hover)" {
                                (c.s("coop-resume", "Back to the match"))
                            }
                            button type="button" data-do=(on(Msg::Leave))
                                class="min-h-11 rounded-(--altair-radius) border border-(--altair-border) px-6 py-2 font-semibold text-(--altair-text-muted) hover:bg-(--altair-surface-hover)" {
                                @if host {
                                    (c.s("coop-leave-host", "Leave and end the run for everyone"))
                                } @else {
                                    (c.s("leave-lobby", "Leave Lobby"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// `MobileDPad`.
    fn pad(&self, right: bool) -> Html {
        let side = if right { "right" } else { "left" };
        let (x, y) = (kit::js::short(self.stick.0 * 40.0), kit::js::short(self.stick.1 * 40.0));
        html! {
            div class="absolute z-40 pointer-events-auto" data-key="pad"
                style={ "bottom:calc(env(safe-area-inset-bottom, 0px) + 32px);" (side) ":calc(env(safe-area-inset-" (side) ", 0px) + 32px)" } {
                div data-stick data-gesture data-down=(on(Msg::StickDown)) data-up=[self.held.then(|| on(Msg::StickUp))]
                    class="w-32 h-32 rounded-full border-2 border-(--altair-hud-ink)/20 bg-(--altair-hud-scrim)/30 flex items-center justify-center touch-none" {
                    div class="w-12 h-12 rounded-full bg-(--altair-hud-ink)/20 border border-(--altair-hud-ink)/30"
                        style={ "will-change:transform;transform:translate(" (x) "px, " (y) "px)" } {}
                }
            }
        }
    }

    fn picker(&self, offer: &Offer) -> Html {
        let (c, _) = words();
        let count = offer.choices.len();
        let seconds = ((offer.deadline - self.now) / 1000.0).max(0.0).ceil();
        html! {
            div class="absolute inset-0 z-50 flex items-center-safe justify-center-safe altair-overlay overflow-y-auto" {
                div class="absolute inset-0 bg-(--altair-hud-scrim)/70" {}
                div class="relative z-10 w-full max-w-2xl mx-4 my-4 sm:my-0" {
                    div class="text-center mb-4 sm:mb-6" {
                        h2 class="text-3xl font-black text-(--altair-info) tracking-wider" {
                            (c.with("level-heading", "LEVEL {{level}}", &[("level", &offer.level)]))
                        }
                        p class="text-sm text-(--altair-text-muted) mt-1" { (c.s("choose-upgrade", "Choose an upgrade")) }
                        p data-testid="levelup-countdown" class="mt-1 font-mono text-xs text-(--altair-warning)" {
                            (c.with("coop-levelup-countdown", "The first option is picked in {{seconds}}s. The game keeps running; you are protected.", &[("seconds", &seconds)]))
                        }
                    }
                    div class="flex gap-2 sm:gap-3 justify-center flex-wrap" {
                        @for (i, choice) in offer.choices.iter().enumerate() {
                            (card(choice, i, self.focus == i))
                        }
                    }
                    div class="text-center mt-3 text-xs text-(--altair-text-dim) font-mono hidden sm:block" {
                        (c.count(
                            "keyboard-hint-level-up-screen",
                            "[A/D] or [←/→] navigate · [Space] select · [1-{{count}}] quick pick",
                            "[A/D] or [←/→] navigate · [Space] select · [1-{{count}}] quick pick",
                            count as i64,
                        ))
                    }
                }
            }
        }
    }
}

/// What the camera shows: of the window and the zoom, not of the canvas.
fn size(view: &mut SnapshotView, settings: &Settings) {
    let (w, h) = render::window_size();
    (view.world.camera.width, view.world.camera.height) = render::view_size(w, h, settings.zoom());
}

/// One upgrade's card (`getChoiceInfo`).
fn card(choice: &Choice, i: usize, focused: bool) -> Html {
    let new = choice.kind.starts_with("new_");
    let level = choice.new_level.unwrap_or(1.0);
    let step = if new { "NEW".to_owned() } else { format!("Lv.{} → {level}", level - 1.0) };
    let weapon = choice.weapon_id.as_deref();
    let passive = choice.passive_id.as_deref().and_then(|id| PASSIVES.iter().find(|p| &*p.id == id));
    let catalyst = choice.catalyst_id.as_deref().and_then(|id| CATALYSTS.iter().find(|c| &*c.id == id));
    let unknown = weapon.or(choice.passive_id.as_deref()).or(choice.catalyst_id.as_deref()).unwrap_or_default();
    // (name, description, level, colour, the icon's sheet and frame)
    let (name, about, step, color, art) = match choice.kind.as_str() {
        "new_weapon" | "upgrade_weapon" => {
            let found = weapon
                .and_then(data::weapon)
                .map(|w| (w.name.0, w.description.0, w.color.0, w.icon_frame))
                .or_else(|| {
                    weapon.and_then(data::evolved_weapon).map(|w| (w.name.0, w.description.0, w.color.0, w.icon_frame))
                });
            let (name, about, color, frame) = found.unwrap_or((unknown, "", "#888", 0));
            let about = if new { about } else { "+15% damage, enhanced effects" };
            (name, about, step, color, Some((SPRITES.weapon_icons.0, frame)))
        }
        "new_passive" | "upgrade_passive" => (
            passive.map_or(unknown, |p| p.name.0),
            passive.map_or("", |p| p.description.0),
            step,
            passive.map_or("#a86ad4", |p| p.color.0),
            Some((SPRITES.passive_icons.0, passive.map_or(0, |p| p.icon_frame))),
        ),
        "new_catalyst" | "upgrade_catalyst" => {
            let at = if new { 0 } else { (level as usize).saturating_sub(1) };
            (
                catalyst.map_or(unknown, |c| c.name.0),
                catalyst.and_then(|c| c.descriptions.get(at)).map_or("", |d| d.0),
                step,
                catalyst.map_or("#c084fc", |c| c.color.0),
                Some((SPRITES.catalyst_icons.0, catalyst.map_or(0, |c| c.icon_frame))),
            )
        }
        _ => ("+25 Gold", "Add 25 coins to your run total", String::new(), "#d9b44a", None),
    };
    let border = if focused {
        "border-2 border-(--altair-accent) ring-2 ring-(--altair-accent)/30 scale-[1.03]"
    } else {
        "border-(--altair-border)"
    };
    html! {
        div class="relative group" data-key=(i) {
            button type="button" data-do=(on(Msg::Pick(i)))
                class={ "altair-scan-surface w-36 sm:w-44 p-3 sm:p-4 rounded-(--altair-radius-lg) border bg-(--altair-surface) hover:bg-(--altair-surface-hover) hover:border-(--altair-border-bright) transition-colors text-left altair-modal " (border) }
                style={ "animation-delay:" (kit::js::short(i as f64 * 0.05)) "s" } {
                div class="w-10 h-10 rounded-(--altair-radius) mb-3 flex items-center justify-center"
                    style={ "background-color:" (color) "20;border:1px solid " (color) "40" } {
                    @match art {
                        Some((sheet, frame)) => { (sprite_icon(sheet, frame, 28, "")) }
                        None => { span style={ "color:" (color) } { (icon("Coins", 20, "")) } }
                    }
                }
                h3 class="font-bold text-sm text-(--altair-text) mb-0.5" { (name) }
                @if !step.is_empty() {
                    span class="text-xs font-bold uppercase tracking-wider"
                        style={ "color:" (if step == "NEW" { "var(--altair-success)" } else { color }) } { (step) }
                }
                p class="text-xs text-(--altair-text-muted) mt-1 leading-tight" { (about) }
            }
        }
    }
}

fn hud_view(hud: &Hud) -> Html {
    let (c, _) = words();
    let seconds = |timer: f64| timer.ceil().max(0.0);
    html! {
        div class="pointer-events-none absolute inset-x-0 top-0 z-30 flex items-start justify-between gap-3 px-3"
            style="padding-top:max(0.5rem, env(safe-area-inset-top));padding-left:max(0.75rem, env(safe-area-inset-left));padding-right:max(0.75rem, env(safe-area-inset-right))" {
            ul class="flex w-44 flex-col gap-1.5 sm:w-56" aria-label=(c.s("coop-team", "Team")) {
                @for p in &hud.rows {
                    @let part = if p.max_hp > 0.0 { (p.hp / p.max_hp).clamp(0.0, 1.0) } else { 0.0 };
                    @let down = p.state == PLAYER_DOWNED;
                    @let dead = p.state == PLAYER_DEAD;
                    @let bar = if down || part <= 0.25 {
                        "var(--altair-danger)"
                    } else if part > 0.5 {
                        "var(--altair-success)"
                    } else {
                        "var(--altair-warning)"
                    };
                    li data-key=(p.id) data-testid="coop-hud-player" data-player-id=(p.id)
                        data-state=(if dead { "dead" } else if down { "downed" } else { "alive" })
                        class="rounded-(--altair-radius) border border-(--altair-border) bg-(--altair-hud-scrim) px-2 py-1"
                        style={ "border-left:3px solid " (p.color) } {
                        div class="flex items-center justify-between gap-2 text-xs" {
                            span class="truncate font-semibold" style={ "color:" (p.color) } {
                                (p.name)
                                @if p.local { " (" (c.s("coop-you", "you")) ")" }
                            }
                            span class="shrink-0 font-mono text-(--altair-text-muted)" {
                                @if dead {
                                    span role="img" aria-label=(c.s("coop-dead", "Dead")) { (icon("Skull", 12, "")) }
                                } @else if p.choosing {
                                    (c.s("coop-choosing", "Choosing..."))
                                } @else if down {
                                    (c.with("coop-downed-timer", "Down {{seconds}}s", &[("seconds", &seconds(p.down_timer))]))
                                } @else {
                                    (c.with("coop-level", "Lv {{level}}", &[("level", &p.level)]))
                                }
                            }
                        }
                        div class="mt-1 h-1.5 overflow-hidden rounded-full bg-(--altair-surface)" {
                            div class="h-full origin-left"
                                style={ "transform:scaleX(" (kit::js::short(if dead { 0.0 } else { part })) ");background-color:" (bar) } {}
                        }
                    }
                }
            }
            div class="flex flex-col items-center gap-1" {
                div class="flex items-center gap-3 rounded-(--altair-radius) border border-(--altair-border) bg-(--altair-hud-scrim) px-3 py-1 font-mono text-sm text-(--altair-text)" {
                    span data-testid="coop-time" { (clock(hud.time)) }
                    span class="flex items-center gap-1" {
                        (icon("Swords", 14, ""))
                        span data-testid="coop-kills" { (hud.kills) }
                        span class="sr-only" { (c.s("coop-kills", "team kills")) }
                    }
                }
                @if let Some((name, part, color)) = hud.boss {
                    div class="w-56 sm:w-80" data-testid="coop-boss" {
                        div class="text-center text-xs font-bold tracking-wider" style={ "color:" (color) } { (name) }
                        div class="h-2 overflow-hidden rounded-full bg-(--altair-surface)" {
                            div class="h-full origin-left" style={ "transform:scaleX(" (kit::js::short(part)) ");background-color:" (color) } {}
                        }
                    }
                }
            }
            div class="w-44 sm:w-56" aria-hidden="true" {}
            @if hud.state != PLAYER_ALIVE {
                div role="status" data-testid="coop-self-state"
                    class="absolute inset-x-0 mx-auto w-fit max-w-[90vw] rounded-(--altair-radius) border border-(--altair-danger) bg-(--altair-hud-scrim) px-4 py-2 text-center text-sm text-(--altair-text)"
                    style="top:5.5rem" {
                    @if hud.state == PLAYER_DOWNED {
                        (c.with("coop-you-downed", "You are down. Stay put: a teammate can revive you ({{seconds}}s left).", &[("seconds", &seconds(hud.down_timer))]))
                    } @else if let Some(name) = &hud.spectating {
                        (c.with("coop-spectating", "You are out. Watching {{name}}.", &[("name", name)]))
                    } @else {
                        (c.s("coop-you-dead", "You are out."))
                    }
                }
            }
        }
    }
}
