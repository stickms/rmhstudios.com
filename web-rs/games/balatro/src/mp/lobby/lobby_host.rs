//! The lobby host (`lobby/lobby-host.ts`): the authority for the lobby and the match. It admits who the hub vouches
//! for, broadcasts the versioned lobby, runs the referee, relays peer traffic with `f` stamped, watches presence and
//! hidden tabs, and takes over a room when promoted.
//!
//! No borrow is held across a call out: most calls can come back in.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::J2L;
use super::super::hub_gate::HubGate;
use super::super::identity::{GlyphBits, sanitize_name, sanitize_text};
use super::super::match_::match_host::{RefereeDriver, RefereeDriverOptions};
use super::super::migration::{TakeoverCache, successor_hs, takeover_checkpoint};
use super::super::rulesets::max_players_for;
use super::super::seams::{Cancel, HubLike, HubStatus, IceServerConfig};
use super::super::transport::host_star::{HostStar, HostStarOptions, StarMember};
use super::super::types::{
    GameEvent, HandResult, Id, LobbyKind, LobbyState, PlayerRole, QueueMode, RefMsg, RefPresence, SetupView,
    StartedMatch, Team,
};
use super::super::value::Record;
use super::super::wire::{
    self, Bye, CheckpointMsg, Envelope, HostChangedFrom, HostChangedMsg, LobbyMsg, Outcome, PeerMsg, Presence,
    PresenceStatus, SetupMsg, Welcome, WireMsg, limits,
};
use super::context::{HostIntent, MatchMemory, Role, RoleKind, RuntimeDeps};
use super::lobby_reducer::{
    PlayerSeed, StartInputs, add_player, build_match, create_lobby, has_forfeited, kick, mark_forfeited, packs_patch,
    patch_player, player, remove_player, reseed_lobby, return_to_lobby, seated, set_deck, set_option, set_ready,
    set_setup, set_team, start_block, start_lobby, with_successor,
};
use super::runtime::MpRuntime;
use crate::net::events::{
    AdmitReason, C2S, ForfeitSeat, Host, HubErrorCode, JoinRequest, Kick, LeftReason, MatchResult, Resume, RoomState,
    S2C, Summary,
};
use crate::net::limits::balatro;

pub const AWAY_AFTER_MS: f64 = 5_000.0;
pub const PRESENCE_POLL_MS: f64 = 1_000.0;
/// A tab hidden this long is announced away.
pub const HIDDEN_AWAY_AFTER_MS: f64 = 2_000.0;
pub const OUTCOME_LOG_MAX: usize = 4_096;
pub const TAIL_MAX: usize = 256;
/// A deliberate host leave waits this long before the hub hands the room over.
pub const LEAVE_DRAIN_MS: f64 = 500.0;
/// A version jump for a successor's first lobby, so members accept it over the old host's.
pub const LOBBY_VERSION_GAP: u64 = 1_000;

pub use super::super::setup::host_driver::SetupInputKind;

#[derive(Clone, Debug, PartialEq)]
pub struct SetupInput {
    pub from: Id,
    pub kind: SetupInputKind,
    pub step_id: String,
    pub value: String,
}

struct Tail {
    id: Id,
    ante: u64,
    results: Vec<HandResult>,
}

type Timers = RefCell<Vec<(Id, Cancel)>>;

fn take_timer(list: &Timers, id: &str) -> Option<Cancel> {
    let mut list = list.borrow_mut();
    let i = list.iter().position(|e| e.0 == id)?;
    Some(list.remove(i).1)
}

fn set_timer(list: &Timers, id: &str, cancel: Cancel) {
    if let Some(old) = take_timer(list, id) {
        old();
    }
    list.borrow_mut().push((id.to_owned(), cancel));
}

fn has_timer(list: &Timers, id: &str) -> bool {
    list.borrow().iter().any(|e| e.0 == id)
}

fn cancel_all(list: &Timers) {
    for (_, cancel) in list.take() {
        cancel();
    }
}

type OnSetupInput = Rc<dyn Fn(SetupInput)>;

pub struct LobbyHost {
    me: Weak<LobbyHost>,
    rt: Weak<MpRuntime>,
    deps: RuntimeDeps,
    hub: Rc<HubGate>,
    my_id: Id,
    code: RefCell<Option<String>>,
    token: RefCell<Option<String>>,
    ice: RefCell<Vec<IceServerConfig>>,
    state: RefCell<Option<LobbyState>>,
    star: RefCell<Option<Rc<HostStar>>>,
    driver: RefCell<Option<Rc<RefereeDriver>>>,
    offs: RefCell<Vec<Cancel>>,
    away: Timers,
    catch_up: Timers,
    /// Hidden tabs waiting out the debounce, and the ones announced away.
    hidden_pending: Timers,
    hidden_shown: RefCell<Vec<Id>>,
    tails: RefCell<Vec<Tail>>,
    out_log: RefCell<Vec<(String, RefMsg, u64)>>,
    /// Peers that said hello on the current link.
    greeted: RefCell<Vec<String>>,
    stop_poll: RefCell<Option<Cancel>>,
    migrated_from: RefCell<Option<Id>>,
    stopped: Cell<bool>,
    hub_key: RefCell<Option<RoomState>>,
    /// The hub has confirmed this room at least once.
    confirmed: Cell<bool>,
    /// Reclaiming a former code that the hub has not confirmed yet.
    reclaiming: Cell<bool>,
    on_setup_input: RefCell<Option<OnSetupInput>>,
}

impl LobbyHost {
    pub(super) fn new(rt: Rc<MpRuntime>) -> Rc<Self> {
        let host = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            rt: Rc::downgrade(&rt),
            deps: rt.deps.clone(),
            hub: rt.role_hub(),
            my_id: rt.me().unwrap_or_default(),
            code: RefCell::default(),
            token: RefCell::default(),
            ice: RefCell::default(),
            state: RefCell::default(),
            star: RefCell::default(),
            driver: RefCell::default(),
            offs: RefCell::default(),
            away: RefCell::default(),
            catch_up: RefCell::default(),
            hidden_pending: RefCell::default(),
            hidden_shown: RefCell::default(),
            tails: RefCell::default(),
            out_log: RefCell::default(),
            greeted: RefCell::default(),
            stop_poll: RefCell::default(),
            migrated_from: RefCell::default(),
            stopped: Cell::new(false),
            hub_key: RefCell::default(),
            confirmed: Cell::new(false),
            reclaiming: Cell::new(false),
            on_setup_input: RefCell::default(),
        });
        host.bind_hub();
        let weak = host.me.clone();
        let poll = host.deps.sched.every(
            PRESENCE_POLL_MS,
            Box::new(move || {
                if let Some(me) = weak.upgrade() {
                    me.poll_presence();
                }
            }),
        );
        host.stop_poll.replace(Some(poll));
        host
    }

    fn listen(&self, event: &'static str, f: impl Fn(&Self, &S2C) + 'static) {
        let weak = self.me.clone();
        let off = self.hub.on(
            event,
            Rc::new(move |msg| {
                if let Some(me) = weak.upgrade() {
                    f(&me, msg);
                }
            }),
        );
        self.offs.borrow_mut().push(off);
    }

    fn bind_hub(&self) {
        self.listen("balatro:p2p:hosted", |me, msg| {
            if let S2C::Hosted(d) = msg {
                me.on_hosted(&d.code, &d.token, &d.ice);
            }
        });
        self.listen("balatro:p2p:promote", |me, msg| {
            if let S2C::Promote(d) = msg {
                me.on_hosted(&d.code, &d.token, &d.ice);
            }
        });
        self.listen("balatro:p2p:join-request", |me, msg| {
            if let S2C::JoinRequest(d) = msg {
                me.on_join_request(d);
            }
        });
        self.listen("balatro:p2p:member-left", |me, msg| {
            let S2C::MemberLeft(d) = msg else { return };
            let m = me.star().and_then(|s| s.member(&d.peer_id));
            match d.reason {
                LeftReason::Kicked => {}
                LeftReason::Left => me.left(&d.user_id),
                LeftReason::Disconnected => {
                    if let (Some(m), Some(star)) = (m, me.star()) {
                        star.drop_member(&m.peer_id, "hub-disconnected");
                        if me.has_greeted(&m.peer_id) {
                            me.mark_away(&d.user_id, false);
                        }
                    }
                }
            }
        });
        self.listen("balatro:p2p:member-away", |me, msg| {
            let S2C::MemberAway(d) = msg else { return };
            if let Some(m) = me.star().and_then(|s| s.member(&d.peer_id))
                && d.away
                && !m.link.is_open()
            {
                me.mark_away(&m.user_id, false);
            }
        });
        self.listen("balatro:p2p:host-changed", |me, msg| {
            let S2C::HostChanged(d) = msg else { return };
            if d.host_user_id != me.my_id
                && me.code.borrow().as_deref() == Some(&d.code)
                && let Some(rt) = me.rt.upgrade()
            {
                rt.demoted(&d.code);
            }
        });
        self.listen("balatro:p2p:closed", |me, msg| {
            let S2C::Closed(d) = msg else { return };
            if me.code.borrow().as_deref() == Some(&d.code) {
                me.end("closed");
            }
        });
        self.listen("balatro:p2p:error", |me, msg| {
            let S2C::Error(d) = msg else { return };
            if d.event != "balatro:p2p:host" {
                return;
            }
            if me.reclaiming.get() && !me.confirmed.get() && d.code == HubErrorCode::NotHost {
                // Someone holds the old code now: open the party under a fresh one.
                me.reclaiming.set(false);
                me.code.take();
                me.token.take();
                (me.deps.log)("[mp host] reclaim refused; hosting under a new code", false);
                me.claim(false);
                return;
            }
            // Refused before the room existed: the role ends and Lua is told once, with the held room's code so the
            // seat-held prompt can rejoin it.
            let code = super::super::types::name_of(&d.code);
            if me.confirmed.get() {
                if let Some(rt) = me.rt.upgrade() {
                    rt.error(&code);
                }
            } else {
                match d.held_code.as_deref().filter(|c| d.code == HubErrorCode::SeatHeld && !c.is_empty()) {
                    Some(held) => me.end(&["seat-held:", held].concat()),
                    None => me.end(&code),
                }
            }
        });
        let weak = self.me.clone();
        let status = self.hub.on_status(Rc::new(move |s, reconnect, _| {
            // A hub blip: re-claim the room (resume), or re-create it after a hub restart.
            let Some(me) = weak.upgrade() else { return };
            if s == HubStatus::Connected
                && reconnect
                && me.code.borrow().is_some()
                && me.token.borrow().is_some()
                && me.state.borrow().is_some()
            {
                me.claim(true);
            }
        }));
        self.offs.borrow_mut().push(status);
    }

    fn star(&self) -> Option<Rc<HostStar>> {
        self.star.borrow().clone()
    }

    pub fn driver(&self) -> Option<Rc<RefereeDriver>> {
        self.driver.borrow().clone()
    }

    fn started(&self) -> Option<StartedMatch> {
        self.state.borrow().as_ref()?.started.clone()
    }

    fn driver_running(&self) -> bool {
        self.driver().is_some_and(|d| !d.is_over())
    }

    fn has_greeted(&self, peer_id: &str) -> bool {
        self.greeted.borrow().iter().any(|p| p == peer_id)
    }

    fn name_of_player(&self, id: &str) -> Option<String> {
        self.state.borrow().as_ref().and_then(|s| player(s, id)).map(|p| p.name.clone())
    }

    /* ─── Creating and adopting ─── */

    pub(super) fn create(&self, queue_mode: QueueMode, kind: LobbyKind, reclaim: Option<(String, String)>) {
        let now = self.deps.sched.now();
        let code = reclaim.as_ref().map_or("AAAAAA", |r| r.0.as_str()).to_owned();
        let seed = self.host_seed(now);
        self.state.replace(Some(create_lobby(&code, kind, queue_mode, seed)));
        let resume = reclaim.is_some();
        if let Some((code, token)) = reclaim {
            self.code.replace(Some(code));
            self.token.replace(Some(token));
            self.reclaiming.set(true);
        }
        self.claim(resume);
    }

    /// The hub's resume token for this room (None until hosted); a party remembers it.
    pub fn host_token(&self) -> Option<String> {
        self.token.borrow().clone()
    }

    /// Takes over: the lobby this peer held, the match and the newest checkpoint.
    pub(super) fn adopt(
        &self,
        code: &str,
        token: &str,
        ice: Vec<IceServerConfig>,
        lobby: LobbyState,
        memory: Option<MatchMemory>,
        previous_host: &str,
    ) {
        let Some(rt) = self.rt.upgrade() else { return };
        self.migrated_from.replace(Some(previous_host.to_owned()));
        self.confirmed.set(true);
        self.code.replace(Some(code.to_owned()));
        self.token.replace(Some(token.to_owned()));
        self.ice.replace(ice);
        let mut s = lobby.clone();
        s.host_id.clone_from(&self.my_id);
        s.version += LOBBY_VERSION_GAP;
        s.players.retain(|p| p.id != previous_host || lobby.started.is_some());
        for p in &mut s.players {
            if p.id == self.my_id {
                (p.connected, p.away, p.ready) = (true, false, false);
            } else {
                (p.connected, p.away) = (false, true);
            }
        }
        self.state.replace(Some(s));
        self.start_star();
        match memory.filter(|m| lobby.started.as_ref().is_some_and(|s| s.run_id == m.match_.run_id)) {
            Some(memory) => {
                let m = memory.match_;
                self.new_driver(m.clone(), successor_hs(memory.last_hs));
                let mut cache = TakeoverCache::default();
                if let Some(c) = rt.client() {
                    let routing = c.routing.borrow();
                    if memory.checkpoint.is_none() {
                        cache.lives = routing
                            .lives
                            .iter()
                            .map(|(k, v)| (k.clone(), u32::try_from(*v).unwrap_or(u32::MAX)))
                            .collect();
                    }
                    cache.pairing = routing.pairing.clone();
                }
                let (checkpoint, rebuilt) = takeover_checkpoint(
                    &m,
                    memory.checkpoint.as_ref(),
                    cache,
                    self.deps.sched.now(),
                    (self.deps.random_int)(),
                );
                if rebuilt {
                    (self.deps.log)("[mp] takeover without a checkpoint: rebuilt from the local cache", true);
                }
                if let Some(driver) = self.driver() {
                    driver.restore(checkpoint, vec![self.my_id.clone()]);
                }
                // Everyone else is away until they reconnect: their seat grace starts now.
                for r in &m.roster {
                    if r.id != self.my_id && !lobby.forfeited.contains_key(&r.id) {
                        self.mark_away(&r.id, true);
                    }
                }
            }
            None => {
                let others: Vec<Id> = self.state.borrow().as_ref().map_or_else(Vec::new, |s| {
                    s.players.iter().filter(|p| p.id != self.my_id).map(|p| p.id.clone()).collect()
                });
                for id in others {
                    self.mark_away(&id, true);
                }
            }
        }
        self.update(|s| {
            s.version += 1;
            true
        });
        self.deps.bridge.send(&J2L::HostChanged { host_id: self.my_id.clone() });
    }

    fn host_seed(&self, now: f64) -> PlayerSeed {
        let rt = self.rt.upgrade();
        let settings = rt.as_ref().map(|rt| rt.settings()).unwrap_or_default();
        let name = rt.as_ref().map_or_else(
            || "Player".to_owned(),
            |rt| {
                let name = rt.name();
                rt.with_glyphs(|bits| sanitize_name(&name, bits.into()))
            },
        );
        PlayerSeed {
            id: self.my_id.clone(),
            name,
            avatar_url: rt.and_then(|rt| rt.avatar_url()),
            avatar_joker: settings.avatar_joker,
            blind_col: settings.blind_col,
            role: PlayerRole::Player,
            joined_at: now,
            conn: None,
        }
    }

    fn claim(&self, resume: bool) {
        let Some((kind, queue_mode)) = self.state.borrow().as_ref().map(|s| (s.kind, s.queue_mode)) else { return };
        let resume = match (self.code.borrow().clone(), self.token.borrow().clone()) {
            (Some(code), Some(token)) if resume => Some(Resume { code, token }),
            _ => None,
        };
        self.hub.emit(C2S::Host(Host {
            kind,
            queue_mode,
            max_players: max_players_for(queue_mode, kind),
            content_hash: self.deps.content_hash.clone(),
            spectatable: true,
            resume,
        }));
    }

    fn on_hosted(&self, code: &str, token: &str, ice: &[IceServerConfig]) {
        if self.stopped.get() || self.state.borrow().is_none() {
            return;
        }
        // A reclaimed code is already ours locally: the first `hosted` still publishes the lobby.
        let first = !self.confirmed.replace(true);
        self.reclaiming.set(false);
        self.token.replace(Some(token.to_owned()));
        self.ice.replace(if ice.is_empty() { crate::p2p::ice::default_ice_servers() } else { ice.to_vec() });
        if self.code.borrow().as_deref() != Some(code) || first {
            self.code.replace(Some(code.to_owned()));
            self.update(|s| {
                s.code = code.to_owned();
                s.version += 1;
                true
            });
        }
        self.start_star();
        self.hub_key.take();
        self.push_hub_state();
    }

    fn start_star(&self) {
        if self.star.borrow().is_some() {
            return;
        }
        let (ice, envelope, close, log) = (self.me.clone(), self.me.clone(), self.me.clone(), self.deps.log.clone());
        let star = HostStar::new(HostStarOptions {
            hub: self.hub.clone(),
            connector: self.deps.connector.clone(),
            sched: self.deps.sched.clone(),
            ice: Box::new(move || ice.upgrade().map(|me| me.ice.borrow().clone()).unwrap_or_default()),
            on_envelope: Box::new(move |m, env| {
                if let Some(me) = envelope.upgrade() {
                    me.on_envelope(&m, env);
                }
            }),
            on_close: Box::new(move |m| {
                let Some(me) = close.upgrade() else { return };
                me.greeted.borrow_mut().retain(|p| *p != m.peer_id);
                me.mark_away(&m.user_id, false);
            }),
            log: Rc::new(move |msg| log(&["[mp host] ", msg].concat(), false)),
        });
        self.star.replace(Some(star));
    }

    /* ─── Lobby state ─── */

    /// Changes the lobby; when something changed, publishes it.
    fn update(&self, change: impl FnOnce(&mut LobbyState) -> bool) -> bool {
        let next = {
            let mut state = self.state.borrow_mut();
            let Some(s) = state.as_mut() else { return false };
            if !change(s) {
                return false;
            }
            with_successor(s);
            s.clone()
        };
        if let Some(star) = self.star() {
            let msg = WireMsg::Lobby(Box::new(LobbyMsg { version: next.version, state: next.clone() }));
            star.broadcast(&msg, None, None);
        }
        if let Some(rt) = self.rt.upgrade() {
            rt.view(&next, true, start_block(&next).map(|b| b.as_str()));
        }
        self.push_hub_state();
        true
    }

    fn push_hub_state(&self) {
        if self.code.borrow().is_none() || !self.confirmed.get() {
            return;
        }
        let ante = self.driver().and_then(|d| d.ante());
        let (payload, successor) = {
            let state = self.state.borrow();
            let Some(s) = state.as_ref() else { return };
            let players = seated(s).len();
            let mut members: Vec<_> = seated(s);
            members.sort_by(|a, b| a.joined_at.total_cmp(&b.joined_at));
            let payload = RoomState {
                open: s.open,
                started: s.started.is_some(),
                run_id: s.started.as_ref().map(|m| m.run_id.clone()),
                members: members.into_iter().take(24).map(|p| p.id.clone()).collect(),
                successor: None,
                spectatable: true,
                summary: Summary { players: players as u64, ante },
            };
            (payload, s.successor_id.clone())
        };
        let successor = successor.and_then(|id| self.star()?.by_user(&id).map(|m| m.peer_id.clone()));
        let payload = RoomState { successor, ..payload };
        if self.hub_key.borrow().as_ref() == Some(&payload) {
            return;
        }
        self.hub_key.replace(Some(payload.clone()));
        self.hub.emit(C2S::State(payload));
    }

    /* ─── Admission ─── */

    fn on_join_request(&self, d: &JoinRequest) {
        let Some(star) = self.star() else { return };
        if self.stopped.get() {
            return;
        }
        let refusal = {
            let state = self.state.borrow();
            let Some(s) = state.as_ref() else { return };
            if s.kicked.contains(&d.user_id) {
                Some(AdmitReason::HostRefused)
            } else if d.role == PlayerRole::Player {
                let in_match = s.started.as_ref().is_some_and(|m| m.roster.iter().any(|r| r.id == d.user_id));
                let known = player(s, &d.user_id).is_some();
                if s.started.is_some() && (!in_match || has_forfeited(s, &d.user_id)) {
                    Some(AdmitReason::Started)
                } else if s.started.is_none()
                    && !known
                    && (seated(s).len() >= max_players_for(s.queue_mode, s.kind) as usize || !s.open)
                {
                    Some(AdmitReason::Full)
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(reason) = refusal {
            star.refuse(&d.peer_id, reason);
            return;
        }
        // A newer connection from the same account replaces the old one.
        for m in star.members() {
            if m.user_id == d.user_id {
                star.drop_member(&m.peer_id, "replaced");
            }
        }
        let Some(rt) = self.rt.upgrade() else { return };
        let name = rt.with_glyphs(|bits| sanitize_name(&d.name, bits.into()));
        star.admit(d, name);
    }

    /* ─── Envelopes from members ─── */

    fn on_envelope(&self, m: &Rc<StarMember>, env: Envelope) {
        if self.stopped.get() {
            return;
        }
        // Members never speak for the host, and never for someone else (`f` ignored).
        if wire::is_host_only(env.msg.kind()) {
            return;
        }
        let from = m.user_id.as_str();
        let hello = matches!(env.msg, WireMsg::Hello(_));
        if !hello && !self.has_greeted(&m.peer_id) {
            return;
        }
        if has_timer(&self.away, from) && m.link.is_open() {
            self.back(from);
        }
        let playing = m.role == PlayerRole::Player;
        match env.msg {
            WireMsg::Hello(d) => self.on_hello(m, d),
            WireMsg::PlayerInfo(d) => {
                if self.state.borrow().is_none() {
                    return;
                }
                let packs = packs_patch(d.packs.as_deref());
                self.update(|s| {
                    patch_player(s, from, |p| {
                        p.avatar_joker = d.avatar_joker;
                        p.blind_col = d.blind_col;
                        p.packs = packs;
                    })
                });
                if has_timer(&self.catch_up, from) {
                    self.caught_up_for(from);
                }
            }
            WireMsg::Ready(d) => {
                self.update(|s| set_ready(s, from, d.ready));
            }
            WireMsg::SetTeam(d) => {
                self.update(|s| set_team(s, from, d.team));
            }
            WireMsg::Leave {} | WireMsg::Bye(_) => self.left(from),
            WireMsg::VoteCast(d) => self.setup_input(from, SetupInputKind::Vote, &d.step_id, &d.option),
            WireMsg::DraftChoose(d) => self.setup_input(from, SetupInputKind::Draft, &d.step_id, &d.key),
            WireMsg::Game(d) => {
                if playing {
                    self.game_event(from, d.e);
                }
            }
            WireMsg::Chat(d) => self.relay_chat(from, &d.text),
            WireMsg::Visibility(d) => {
                if playing {
                    self.on_visibility(from, d.hidden);
                }
            }
            WireMsg::Log(d) => {
                if !playing {
                    return;
                }
                if let Some(star) = self.star() {
                    star.broadcast(&WireMsg::Log(d.clone()), Some(from), Some(&m.peer_id));
                }
                if let Some(tap) = self.rt.upgrade().and_then(|rt| rt.replay_tap()) {
                    tap.peer_log(from, &d);
                }
            }
            msg => {
                if playing && let Some(msg) = msg.into_peer() {
                    self.relay_peer(m, msg, env.to.as_deref());
                }
            }
        }
    }

    fn on_hello(&self, m: &Rc<StarMember>, d: wire::Hello) {
        let (Some(star), Some(rt)) = (self.star(), self.rt.upgrade()) else { return };
        if self.state.borrow().is_none() {
            return;
        }
        if d.content_hash != self.deps.content_hash || d.protocol != u64::from(wire::WIRE_PROTOCOL) {
            star.send(&m.peer_id, WireMsg::Bye(Bye { reason: "version-mismatch".to_owned() }), None, None);
            let (star, peer) = (Rc::downgrade(&star), m.peer_id.clone());
            drop(self.deps.sched.after(
                200.0,
                Box::new(move || {
                    if let Some(star) = star.upgrade() {
                        star.drop_member(&peer, "version-mismatch");
                    }
                }),
            ));
            return;
        }
        if !self.has_greeted(&m.peer_id) {
            self.greeted.borrow_mut().push(m.peer_id.clone());
        }
        let now = self.deps.sched.now();
        let conn = star.conn_kind(m);
        let user = m.user_id.as_str();
        let (next, changed, started, in_match, fresh) = {
            let state = self.state.borrow();
            let Some(s0) = state.as_ref() else { return };
            let mut s = s0.clone();
            let known = player(s0, user).map(|p| (p.role, p.joined_at));
            let mut changed = add_player(
                &mut s,
                PlayerSeed {
                    id: user.to_owned(),
                    name: m.name.clone(),
                    avatar_url: m.avatar_url.clone(),
                    avatar_joker: d.info.avatar_joker.clone(),
                    blind_col: d.info.blind_col,
                    role: known.map_or(m.role, |k| k.0),
                    joined_at: known.map_or(now, |k| k.1),
                    conn: Some(conn),
                },
            );
            let packs = packs_patch(d.info.packs.as_deref());
            changed |= patch_player(&mut s, user, |p| {
                p.avatar_joker.clone_from(&d.info.avatar_joker);
                p.blind_col = d.info.blind_col;
                p.packs = packs;
            });
            let started = s.started.clone();
            let in_match = started.as_ref().is_some_and(|x| x.roster.iter().any(|r| r.id == user));
            let fresh =
                in_match && d.rejoin.as_ref().is_some_and(|r| started.as_ref().is_some_and(|x| x.run_id == r.run_id));
            if fresh {
                changed |= patch_player(&mut s, user, |p| p.catching_up = true);
            }
            (s, changed, started, in_match, fresh)
        };
        self.cancel_away(user);
        if changed {
            self.update(|s| {
                *s = next;
                true
            });
        }

        let driver = self.driver();
        let checkpoint = driver.as_ref().and_then(|d| d.latest());
        let tail: Record<Vec<HandResult>> = self
            .tails
            .borrow()
            .iter()
            .filter(|t| t.id != user && !t.results.is_empty())
            .map(|t| (t.id.clone(), t.results.clone()))
            .collect();
        // A seated player: where its replay log continues if its page reloaded (a live run ignores it).
        let tap = rt.replay_tap();
        let log_next = match (&started, &tap) {
            (Some(x), Some(tap)) if in_match => tap.log_length(&x.run_id, user),
            _ => None,
        };
        let Some(lobby) = self.state.borrow().clone() else { return };
        let run_id = started.as_ref().map(|x| x.run_id.clone());
        let welcome = Welcome {
            you: user.to_owned(),
            lobby,
            checkpoint: checkpoint.filter(|cp| run_id.as_ref() == Some(&cp.run_id)),
            started,
            lives: driver.as_ref().map(|d| d.lives()).unwrap_or_default(),
            tail,
            logs: None,
            log_next,
        };
        star.send(&m.peer_id, WireMsg::Welcome(Box::new(welcome)), None, None);
        if self.migrated_from.borrow().is_some() {
            let msg = HostChangedMsg { host_id: self.my_id.clone(), from: HostChangedFrom::Migration };
            star.send(&m.peer_id, WireMsg::HostChanged(msg), None, None);
        }
        // The hidden tabs already announced (a presence is not part of the welcome).
        let hidden = self.hidden_shown.borrow().clone();
        for id in hidden {
            if id != user && !has_timer(&self.away, &id) {
                let msg = Presence { id, status: PresenceStatus::Away, grace_ms_left: None };
                star.send(&m.peer_id, WireMsg::Presence(msg), None, None);
            }
        }
        if let (Some(run_id), Some(tap)) = (&run_id, &tap)
            && (m.role == PlayerRole::Spectator || fresh)
        {
            // A spectator joining a running match gets every replay log so far; so does a crash rejoiner.
            let (star, peer) = (Rc::downgrade(&star), m.peer_id.clone());
            tap.catch_up(
                run_id,
                Box::new(move |from, d| {
                    star.upgrade().is_some_and(|s| s.send(&peer, WireMsg::Log(d.clone()), Some(from), None))
                }),
            );
        }
        let (true, Some(driver)) = (in_match, self.driver()) else { return };
        if fresh {
            // A crash rejoin: the referee resyncs this player; it has 3 minutes to catch up.
            self.presence(user, PresenceStatus::CatchingUp, None);
            driver.presence(user, RefPresence::Rejoined);
            self.arm_catch_up(user);
        } else {
            // Back with its run still live (a network drop, or a host migration): what it missed.
            let missed: Vec<(RefMsg, u64)> = self
                .out_log
                .borrow()
                .iter()
                .filter(|e| e.0 == "*" || e.0 == user)
                .map(|e| (e.1.clone(), e.2))
                .collect();
            for (o, hs) in missed {
                star.send(&m.peer_id, WireMsg::Outcome(Outcome { o, hs }), None, None);
            }
            driver.presence(user, RefPresence::Back);
        }
    }

    /* ─── Presence ─── */

    fn poll_presence(&self) {
        let Some(star) = self.star() else { return };
        for m in star.members() {
            if !self.has_greeted(&m.peer_id) || m.role != PlayerRole::Player {
                continue;
            }
            if m.link.silent_for_ms() > AWAY_AFTER_MS {
                self.mark_away(&m.user_id, false);
            } else if m.link.is_open() && has_timer(&self.away, &m.user_id) {
                self.back(&m.user_id);
            }
        }
        self.push_hub_state();
    }

    fn grace(&self) -> f64 {
        f64::from(self.state.borrow().as_ref().map_or(balatro::SEAT_GRACE_MS, |s| s.options.seat_grace_ms))
    }

    fn mark_away(&self, id: &str, quiet: bool) {
        if id == self.my_id || has_timer(&self.away, id) {
            return;
        }
        let started = {
            let state = self.state.borrow();
            let Some(s) = state.as_ref() else { return };
            if player(s, id).is_none() || has_forfeited(s, id) {
                return;
            }
            s.started.is_some()
        };
        let grace = if started { self.grace() } else { self.grace().min(30_000.0) };
        let (me, of) = (self.me.clone(), id.to_owned());
        let cancel = self.deps.sched.after(
            grace,
            Box::new(move || {
                if let Some(me) = me.upgrade() {
                    me.grace_expired(&of);
                }
            }),
        );
        set_timer(&self.away, id, cancel);
        let open = self.star().and_then(|s| s.by_user(id)).is_some_and(|m| m.link.is_open());
        self.update(|s| {
            patch_player(s, id, |p| {
                p.away = true;
                p.connected = open;
            })
        });
        if !quiet {
            self.presence(id, PresenceStatus::Away, Some(grace as u64));
        }
        if let Some(driver) = self.driver() {
            driver.presence(id, RefPresence::Away);
        }
    }

    fn cancel_away(&self, id: &str) -> bool {
        take_timer(&self.away, id).map(|cancel| cancel()).is_some()
    }

    fn back(&self, id: &str) {
        if !self.cancel_away(id) || self.state.borrow().is_none() {
            return;
        }
        self.update(|s| {
            patch_player(s, id, |p| {
                p.away = false;
                p.connected = true;
            })
        });
        self.presence(id, PresenceStatus::Back, None);
        if let Some(driver) = self.driver() {
            driver.presence(id, RefPresence::Back);
        }
        // The link is back but the tab is still hidden: the display-only away again.
        if self.is_hidden_shown(id) {
            self.hidden_presence(id, PresenceStatus::Away);
        }
    }

    /* ─── Hidden tabs ─── */

    fn is_hidden_shown(&self, id: &str) -> bool {
        self.hidden_shown.borrow().iter().any(|i| i == id)
    }

    /// A player's tab was hidden or shown: a member's `visibility`, or the host's own.
    fn on_visibility(&self, id: &str, hidden: bool) {
        if self.stopped.get() || self.state.borrow().is_none() {
            return;
        }
        if !hidden {
            return self.clear_hidden(id, true);
        }
        if has_timer(&self.hidden_pending, id) || self.is_hidden_shown(id) {
            return;
        }
        let (me, of) = (self.me.clone(), id.to_owned());
        let cancel = self.deps.sched.after(
            HIDDEN_AWAY_AFTER_MS,
            Box::new(move || {
                let Some(me) = me.upgrade() else { return };
                take_timer(&me.hidden_pending, &of);
                me.show_hidden(&of);
            }),
        );
        set_timer(&self.hidden_pending, id, cancel);
    }

    fn show_hidden(&self, id: &str) {
        let gone = self.state.borrow().as_ref().is_none_or(|s| player(s, id).is_none() || has_forfeited(s, id));
        if self.stopped.get() || gone {
            return;
        }
        if !self.is_hidden_shown(id) {
            self.hidden_shown.borrow_mut().push(id.to_owned());
        }
        // A link-away already shows (with its grace); `back` shows this one again when the link returns.
        if !has_timer(&self.away, id) {
            self.hidden_presence(id, PresenceStatus::Away);
        }
    }

    /// Forgets a hidden tab; `announce` tells everyone it is back (unless a link-away still shows).
    fn clear_hidden(&self, id: &str, announce: bool) {
        if let Some(cancel) = take_timer(&self.hidden_pending, id) {
            cancel();
        }
        let shown = self.is_hidden_shown(id);
        if shown {
            self.hidden_shown.borrow_mut().retain(|i| i != id);
        }
        if shown && announce && !has_timer(&self.away, id) {
            self.hidden_presence(id, PresenceStatus::Back);
        }
    }

    /// A display-only presence: never a grace, never to the hidden player itself.
    fn hidden_presence(&self, id: &str, status: PresenceStatus) {
        let d = Presence { id: id.to_owned(), status, grace_ms_left: None };
        if let Some(star) = self.star() {
            let own = star.by_user(id).map(|m| m.peer_id.clone());
            star.broadcast(&WireMsg::Presence(d.clone()), None, own.as_deref());
        }
        if id != self.my_id {
            self.deps.bridge.send(&J2L::Presence(d));
        }
    }

    fn grace_expired(&self, id: &str) {
        take_timer(&self.away, id);
        self.clear_hidden(id, false);
        if self.state.borrow().is_none() {
            return;
        }
        if self.started().is_none() || self.driver().is_some_and(|d| d.is_over()) {
            self.update(|s| remove_player(s, id));
            return;
        }
        self.forfeit_seat(id, RefPresence::GraceExpired);
    }

    fn forfeit_seat(&self, id: &str, why: RefPresence) {
        let Some(run_id) = self.started().map(|m| m.run_id) else { return };
        self.clear_hidden(id, false);
        if let Some(driver) = self.driver() {
            driver.presence(id, why);
        }
        self.update(|s| {
            let marked = mark_forfeited(s, id, &run_id);
            patch_player(s, id, |p| {
                p.connected = false;
                p.catching_up = false;
            }) || marked
        });
        self.hub.emit(C2S::ForfeitSeat(ForfeitSeat { user_id: id.to_owned(), run_id }));
        let status = if why == RefPresence::Left { PresenceStatus::Left } else { PresenceStatus::Forfeited };
        self.presence(id, status, None);
        if let Some(star) = self.star()
            && let Some(m) = star.by_user(id)
        {
            star.drop_member(&m.peer_id, &super::super::types::name_of(&why));
        }
    }

    fn presence(&self, id: &str, status: PresenceStatus, grace_ms_left: Option<u64>) {
        let d = Presence { id: id.to_owned(), status, grace_ms_left };
        if let Some(star) = self.star() {
            star.broadcast(&WireMsg::Presence(d.clone()), None, None);
        }
        self.deps.bridge.send(&J2L::Presence(d));
    }

    fn arm_catch_up(&self, id: &str) {
        let (me, of) = (self.me.clone(), id.to_owned());
        let cancel = self.deps.sched.after(
            f64::from(balatro::CATCH_UP_LIMIT_MS),
            Box::new(move || {
                let Some(me) = me.upgrade() else { return };
                take_timer(&me.catch_up, &of);
                me.forfeit_seat(&of, RefPresence::CatchupExpired);
            }),
        );
        set_timer(&self.catch_up, id, cancel);
    }

    fn caught_up_for(&self, id: &str) {
        if let Some(cancel) = take_timer(&self.catch_up, id) {
            cancel();
        }
        self.update(|s| patch_player(s, id, |p| p.catching_up = false));
        self.presence(id, PresenceStatus::CaughtUp, None);
    }

    /// A deliberate leave (wire `leave`/`bye`, hub `member-left: left`).
    fn left(&self, id: &str) {
        if self.state.borrow().is_none() {
            return;
        }
        self.cancel_away(id);
        self.clear_hidden(id, false);
        let member = self.star().and_then(|s| s.by_user(id));
        let in_match = self.started().is_some_and(|m| m.roster.iter().any(|r| r.id == id));
        if in_match && !self.driver().is_some_and(|d| d.is_over()) {
            self.forfeit_seat(id, RefPresence::Left);
            return;
        }
        if let (Some(m), Some(star)) = (member, self.star()) {
            star.drop_member(&m.peer_id, "left");
        }
        self.update(|s| remove_player(s, id));
    }

    /* ─── The match ─── */

    fn new_driver(&self, m: StartedMatch, first_hs: u64) {
        if let Some(old) = self.driver() {
            old.stop();
        }
        self.out_log.borrow_mut().clear();
        self.tails.borrow_mut().clear();
        let (emit, checkpoint, over, reseed) = (self.me.clone(), self.me.clone(), self.me.clone(), self.me.clone());
        let run_id = m.run_id.clone();
        let driver = RefereeDriver::new(RefereeDriverOptions {
            sched: self.deps.sched.clone(),
            match_: m,
            first_hs,
            emit: Box::new(move |to, msg, hs| {
                if let Some(me) = emit.upgrade() {
                    me.deliver_outcome(to, msg, hs);
                }
            }),
            checkpoint: Box::new(move |cp| {
                let Some(me) = checkpoint.upgrade() else { return };
                if let Some(rt) = me.rt.upgrade() {
                    rt.hold_checkpoint(cp);
                }
                let lobby = me.state.borrow().clone();
                if let (Some(lobby), Some(star)) = (lobby, me.star()) {
                    let msg = CheckpointMsg { run_id: cp.run_id.clone(), version: cp.seq, blob: cp.clone(), lobby };
                    star.broadcast(&WireMsg::Checkpoint(Box::new(msg)), None, None);
                }
                me.push_hub_state();
            }),
            on_reseed: Box::new(move |seed| {
                let Some(me) = reseed.upgrade() else { return };
                me.update(|s| reseed_lobby(s, seed));
                me.tails.borrow_mut().clear();
            }),
            // The hub tells roster players who left how it ended (once per run; a successor too).
            on_over: Box::new(move |o| {
                if let Some(me) = over.upgrade() {
                    me.report_result(&run_id, o);
                }
            }),
        });
        self.driver.replace(Some(driver));
    }

    fn report_result(&self, run_id: &str, o: &RefMsg) {
        // A 1v1 forfeit ends as `player_won`.
        let (winner, team, draw, places) = match o {
            RefMsg::Win { winner_id, winner_team_id, draw, places } => {
                (winner_id.clone(), *winner_team_id, draw.unwrap_or(false), places.clone())
            }
            RefMsg::PlayerWon { player_id } => (Some(player_id.clone()), None, false, None),
            _ => return,
        };
        let winners = match winner.filter(|w| !w.is_empty()) {
            Some(w) => vec![w],
            None => self.driver().and_then(|d| d.state()).map_or_else(Vec::new, |s| {
                s.cp.players
                    .iter()
                    .filter(|(_, p)| team.is_some() && p.team == team)
                    .map(|(id, _)| id.clone())
                    .collect()
            }),
        };
        let places =
            places.unwrap_or_default().into_iter().map(|(id, p)| (id, u32::try_from(p).unwrap_or(u32::MAX))).collect();
        self.hub.emit(C2S::MatchResult(MatchResult { run_id: run_id.to_owned(), draw, winners, places }));
    }

    fn deliver_outcome(&self, to: &str, msg: &RefMsg, hs: u64) {
        {
            let mut log = self.out_log.borrow_mut();
            log.push((to.to_owned(), msg.clone(), hs));
            let extra = log.len().saturating_sub(OUTCOME_LOG_MAX);
            log.drain(..extra);
        }
        let wire = || WireMsg::Outcome(Outcome { o: msg.clone(), hs });
        if let Some(star) = self.star() {
            if to == "*" {
                star.broadcast(&wire(), None, None);
            } else if to != self.my_id
                && let Some(m) = star.by_user(to)
            {
                star.send(&m.peer_id, wire(), None, None);
            }
        }
        if (to == "*" || to == self.my_id)
            && let Some(c) = self.rt.upgrade().and_then(|rt| rt.client())
        {
            c.outcome(msg, hs);
        }
    }

    fn game_event(&self, from: &str, e: GameEvent) {
        let Some(driver) = self.driver() else { return };
        {
            let mut tails = self.tails.borrow_mut();
            let at = tails.iter().position(|t| t.id == from);
            if let GameEvent::SetAnte { ante } = e {
                let tail = Tail { id: from.to_owned(), ante, results: Vec::new() };
                match at {
                    Some(i) => tails[i] = tail,
                    None => tails.push(tail),
                }
            }
            if let GameEvent::PlayHand { score, hands_left, skips, lives }
            | GameEvent::Skip { score, hands_left, skips, lives } = &e
            {
                let i = at.unwrap_or_else(|| {
                    tails.push(Tail { id: from.to_owned(), ante: 0, results: Vec::new() });
                    tails.len() - 1
                });
                let t = &mut tails[i];
                t.results.push(HandResult {
                    ante: t.ante,
                    score: score.clone(),
                    hands_left: *hands_left,
                    skips: *skips,
                    lives: *lives,
                    at: (self.deps.sched.now() - driver.match_started_at()).max(0.0),
                });
                if t.results.len() > TAIL_MAX {
                    t.results.remove(0);
                }
            }
        }
        driver.event(from, e);
    }

    fn start(&self) {
        let (Some(star), Some(rt)) = (self.star(), self.rt.upgrade()) else { return };
        let Some(s) = self.state.borrow().clone() else { return };
        if let Some(block) = start_block(&s) {
            rt.error(&["start-", block.as_str()].concat());
            return;
        }
        let d = &self.deps;
        let built = build_match(
            &s,
            StartInputs {
                run_id: (d.random_id)(),
                seed: (d.random_seed)(),
                rng_seed: (d.random_int)(),
                now: d.sched.now(),
                content_hash: d.content_hash.clone(),
            },
        );
        let Ok(m) = built else { return rt.error("invalid") };
        let mine = m.clone();
        self.update(|s| {
            start_lobby(s, mine);
            true
        });
        star.broadcast(&WireMsg::StartGame(Box::new(m.clone())), None, None);
        rt.begin_match(&m, "start", None);
        let last = rt.client().map_or(0, |c| c.last_hs.get().max(0));
        self.new_driver(m, last as u64 + 1);
        if let Some(driver) = self.driver() {
            driver.reset((d.random_int)());
        }
    }

    /* ─── Peer traffic ─── */

    fn relay_peer(&self, m: &StarMember, msg: PeerMsg, to: Option<&str>) {
        let from = m.user_id.as_str();
        let wire = WireMsg::from(msg.clone());
        let to_all = wire::meta(wire.kind()).is_some_and(|x| x.dir == wire::Direction::PeerToAll);
        let mine = || self.rt.upgrade().and_then(|rt| rt.client());
        let to = to.filter(|&to| !to_all && to != "*");
        let Some(to) = to else {
            if let Some(star) = self.star() {
                star.broadcast(&wire, Some(from), Some(&m.peer_id));
            }
            if let Some(c) = mine() {
                c.peer_in(from, &msg);
            }
            return;
        };
        if to == self.my_id {
            if let Some(c) = mine() {
                c.peer_in(from, &msg);
            }
            return;
        }
        if to == from {
            return;
        }
        if let Some(star) = self.star()
            && let Some(target) = star.by_user(to)
        {
            star.send(&target.peer_id, wire, Some(from), Some(to));
        }
    }

    fn relay_chat(&self, from: &str, text: &str) {
        let Some(rt) = self.rt.upgrade() else { return };
        if !rt.chat_state().borrow_mut().allow_relay(from) {
            return;
        }
        let clean = sanitize_text(text, GlyphBits::All, limits::CHAT_MAX_CHARS);
        if clean.is_empty() {
            return;
        }
        if let Some(star) = self.star() {
            let sender = star.by_user(from).map(|m| m.peer_id.clone());
            let msg = WireMsg::Chat(wire::Chat { text: clean.clone(), system: None });
            star.broadcast(&msg, Some(from), sender.as_deref());
        }
        let name = self.name_of_player(from).unwrap_or_else(|| "Player".to_owned());
        rt.chat_received(from, &name, &clean, false);
    }

    /// A system line from the host (vote results, joins).
    pub fn system(&self, text: &str) {
        if let Some(star) = self.star() {
            star.broadcast(&WireMsg::Chat(wire::Chat { text: text.to_owned(), system: Some(true) }), None, None);
        }
        if let Some(rt) = self.rt.upgrade() {
            rt.chat_received(&self.my_id, "System", text, true);
        }
    }

    /* ─── Casual setup ─── */

    pub fn set_on_setup_input(&self, f: Option<OnSetupInput>) {
        self.on_setup_input.replace(f);
    }

    fn setup_input(&self, from: &str, kind: SetupInputKind, step_id: &str, value: &str) {
        let f = self.on_setup_input.borrow().clone();
        if let Some(f) = f {
            f(SetupInput { from: from.to_owned(), kind, step_id: step_id.to_owned(), value: value.to_owned() });
        }
    }

    /// The setup driver publishes its view through the lobby (`setup` and the lobby state).
    pub fn publish_setup(&self, view: Option<SetupView>) {
        if self.state.borrow().is_none() {
            return;
        }
        let next = view.clone();
        self.update(|s| set_setup(s, next));
        if let Some(view) = view {
            if let Some(star) = self.star() {
                star.broadcast(&WireMsg::Setup(SetupMsg { step: view.clone() }), None, None);
            }
            self.deps.bridge.send(&J2L::SetupView(Box::new(view)));
        }
    }

    fn end(&self, why: &str) {
        if self.stopped.get() {
            return;
        }
        Role::stop(self);
        if let Some(rt) = self.rt.upgrade() {
            rt.role_ended(why);
        }
    }
}

impl Role for LobbyHost {
    fn kind(&self) -> RoleKind {
        RoleKind::Host
    }

    fn code(&self) -> Option<String> {
        self.code.borrow().clone()
    }

    fn lobby(&self) -> Option<LobbyState> {
        self.state.borrow().clone()
    }

    fn send_game(&self, e: GameEvent) {
        self.game_event(&self.my_id, e);
    }

    fn send_peer(&self, msg: WireMsg, to: &str) {
        let Some(star) = self.star() else { return };
        if to == "*" {
            star.broadcast(&msg, None, None);
        } else if let Some(m) = star.by_user(to) {
            star.send(&m.peer_id, msg, None, Some(to));
        }
    }

    fn chat(&self, text: &str) {
        let Some(rt) = self.rt.upgrade() else { return };
        let Some(clean) = rt.chat_state().borrow_mut().prepare_own(text) else { return };
        if let Some(star) = self.star() {
            star.broadcast(&WireMsg::Chat(wire::Chat { text: clean.clone(), system: None }), None, None);
        }
        let name = self.name_of_player(&self.my_id).unwrap_or_else(|| rt.name());
        rt.chat_own(&name, &clean);
    }

    fn ready(&self, _on: bool) {
        // The host is always ready.
    }

    fn set_team(&self, team: Team) {
        self.update(|s| set_team(s, &self.my_id, team));
    }

    fn player_info(&self) {
        let Some(rt) = self.rt.upgrade() else { return };
        let settings = rt.settings();
        let packs = packs_patch(Some(&rt.packs_held()));
        self.update(|s| {
            patch_player(s, &self.my_id, |p| {
                p.avatar_joker = settings.avatar_joker;
                p.blind_col = settings.blind_col;
                p.packs = packs;
            })
        });
    }

    fn vote(&self, step_id: &str, option: &str) {
        self.setup_input(&self.my_id, SetupInputKind::Vote, step_id, option);
    }

    fn draft(&self, step_id: &str, key: &str) {
        self.setup_input(&self.my_id, SetupInputKind::Draft, step_id, key);
    }

    fn host_intent(&self, i: HostIntent) {
        if self.state.borrow().is_none() {
            return;
        }
        match i {
            HostIntent::SetOption { key, value } => {
                let test = self.deps.test_build;
                self.update(|s| set_option(s, &key, &value, test));
            }
            HostIntent::SetDeck { deck, stake, mp_stake, challenge } => {
                self.update(|s| set_deck(s, &deck, stake, mp_stake, challenge.as_deref()));
            }
            HostIntent::Start => self.start(),
            HostIntent::Kick { user_id } => {
                if user_id == self.my_id {
                    return;
                }
                if let Some(star) = self.star()
                    && let Some(m) = star.by_user(&user_id)
                {
                    self.hub.emit(C2S::Kick(Kick { peer_id: m.peer_id.clone() }));
                    star.send(&m.peer_id, WireMsg::Bye(Bye { reason: "kicked".to_owned() }), None, None);
                    star.drop_member(&m.peer_id, "kicked");
                }
                self.cancel_away(&user_id);
                self.clear_hidden(&user_id, false);
                let in_match = self.started().is_some_and(|m| m.roster.iter().any(|r| r.id == user_id));
                if in_match && let Some(driver) = self.driver().filter(|d| !d.is_over()) {
                    driver.presence(&user_id, RefPresence::Left);
                }
                self.update(|s| kick(s, &user_id));
            }
            HostIntent::ReturnLobby => {
                let private = self.state.borrow().as_ref().is_some_and(|s| s.kind == LobbyKind::Private);
                if !private || self.started().is_none() || self.driver_running() {
                    return;
                }
                if let Some(driver) = self.driver.take() {
                    driver.stop();
                }
                self.update(return_to_lobby);
            }
        }
    }

    fn caught_up(&self) {
        // The host never catches up: it is the authority.
    }

    fn set_hidden(&self, hidden: bool) {
        if !self.my_id.is_empty() {
            self.on_visibility(&self.my_id, hidden);
        }
    }

    /// Hands the room over at once (the hub promotes the successor), forfeiting first.
    fn leave(&self) {
        if self.stopped.get() {
            return;
        }
        if self.started().is_some()
            && let Some(driver) = self.driver().filter(|d| !d.is_over())
        {
            // Forfeit first, so the successor's checkpoint already has it.
            driver.event(&self.my_id, GameEvent::Forfeit);
            driver.flush();
        }
        let star = self.star.take();
        if let Some(star) = &star {
            star.broadcast(&WireMsg::Bye(Bye { reason: "host-left".to_owned() }), None, None);
        }
        // The forfeit, its checkpoint and the bye go out over P2P before the hub promotes the successor; whatever the
        // player does next reaches the hub after this leave.
        self.hub.after(
            LEAVE_DRAIN_MS,
            Box::new(move |hub| {
                hub.emit(C2S::Leave);
                if let Some(star) = star {
                    star.stop();
                }
            }),
        );
        self.end("left");
    }

    fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        if let Some(driver) = self.driver() {
            driver.stop();
        }
        if let Some(stop) = self.stop_poll.take() {
            stop();
        }
        cancel_all(&self.away);
        cancel_all(&self.catch_up);
        cancel_all(&self.hidden_pending);
        self.hidden_shown.borrow_mut().clear();
        for off in self.offs.take() {
            off();
        }
        if let Some(star) = self.star.take() {
            star.stop();
        }
    }
}
