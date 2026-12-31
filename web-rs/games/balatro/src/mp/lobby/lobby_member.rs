//! A lobby member or spectator (`lobby/lobby-member.ts`): joins through the hub, holds one link to the host, mirrors
//! its versioned lobby to Lua and forwards Lua's intents and game traffic.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::J2L;
use super::super::hub_gate::HubGate;
use super::super::seams::{Cancel, HubLike, HubStatus, IceServerConfig};
use super::super::transport::member::{MemberLink, MemberLinkOptions};
use super::super::types::{ConnKind, GameEvent, Id, LobbyState, OptionalPack, PlayerRole, Team, name_of};
use super::super::wire::{
    self, DraftChoose, Envelope, Game, Hello, PlayerInfo, Ready, RejoinRef, SetTeam, Visibility, VoteCast, Welcome,
    WireMsg,
};
use super::context::{HostIntent, Role, RoleKind, RuntimeDeps};
use super::lobby_reducer::start_block;
use super::runtime::MpRuntime;
use crate::net::events::{C2S, HubErrorCode, Join, S2C};

pub const RECONNECT_AFTER_MS: f64 = 3_000.0;
pub const PENDING_GAME_MAX: usize = 256;

pub struct JoinOptions {
    pub code: String,
    pub role: PlayerRole,
    /// Set when this peer holds a seat in that run but its Lua run is gone (reload).
    pub rejoin_run_id: Option<String>,
}

pub struct LobbyMember {
    me: Weak<LobbyMember>,
    rt: Weak<MpRuntime>,
    deps: RuntimeDeps,
    hub: Rc<HubGate>,
    my_id: Id,
    code: String,
    my_peer_id: RefCell<Option<String>>,
    host_id: RefCell<Option<Id>>,
    link: RefCell<Option<Rc<MemberLink>>>,
    state: RefCell<Option<LobbyState>>,
    welcomed: Cell<bool>,
    offs: RefCell<Vec<Cancel>>,
    pending_game: RefCell<VecDeque<GameEvent>>,
    reconnect_timer: RefCell<Option<Cancel>>,
    stopped: Cell<bool>,
    leaving: Cell<bool>,
    /// This tab is hidden.
    hidden: Cell<bool>,
    rejoin_run_id: RefCell<Option<String>>,
    /// The join was asked for before the hub socket was up: it goes out on the first connect.
    unsent: Cell<bool>,
    pub role: PlayerRole,
}

impl LobbyMember {
    pub(super) fn new(rt: Rc<MpRuntime>, opts: JoinOptions) -> Rc<Self> {
        let member = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            rt: Rc::downgrade(&rt),
            deps: rt.deps.clone(),
            hub: rt.role_hub(),
            my_id: rt.me().unwrap_or_default(),
            code: opts.code,
            my_peer_id: RefCell::default(),
            host_id: RefCell::default(),
            link: RefCell::default(),
            state: RefCell::default(),
            welcomed: Cell::new(false),
            offs: RefCell::default(),
            pending_game: RefCell::default(),
            reconnect_timer: RefCell::default(),
            stopped: Cell::new(false),
            leaving: Cell::new(false),
            hidden: Cell::new(false),
            rejoin_run_id: RefCell::new(opts.rejoin_run_id),
            unsent: Cell::new(false),
            role: opts.role,
        });
        member.bind_hub();
        member.join();
        member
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
        self.listen("balatro:p2p:joining", |me, msg| {
            let S2C::Joining(d) = msg else { return };
            if d.code != me.code {
                return;
            }
            me.my_peer_id.replace(Some(d.peer_id.clone()));
            me.host_id.replace(Some(d.host_user_id.clone()));
        });
        self.listen("balatro:p2p:admitted", |me, msg| {
            let S2C::Admitted(d) = msg else { return };
            if d.code == me.code {
                let ice = if d.ice.is_empty() { crate::p2p::ice::default_ice_servers() } else { d.ice.clone() };
                me.connect(&d.host_peer_id, ice);
            }
        });
        self.listen("balatro:p2p:rejected", |me, msg| {
            if let S2C::Rejected(d) = msg
                && d.code == me.code
            {
                me.end(&d.reason);
            }
        });
        self.listen("balatro:p2p:error", |me, msg| {
            let S2C::Error(d) = msg else { return };
            if d.event != "balatro:p2p:join" || me.welcomed.get() {
                return;
            }
            match d.held_code.as_deref().filter(|c| d.code == HubErrorCode::SeatHeld && !c.is_empty()) {
                Some(held) => me.end(&["seat-held:", held].concat()),
                None => me.end(&name_of(&d.code)),
            }
        });
        self.listen("balatro:p2p:closed", |me, msg| {
            if let S2C::Closed(d) = msg
                && d.code == me.code
            {
                me.end(&name_of(&d.reason));
            }
        });
        self.listen("balatro:p2p:host-changed", |me, msg| {
            let S2C::HostChanged(d) = msg else { return };
            if d.code != me.code {
                return;
            }
            me.host_id.replace(Some(d.host_user_id.clone()));
            me.cancel_reconnect();
            // The new host re-admits us (the hub re-sends our join request); drop the dead link.
            me.drop_link();
            me.deps.bridge.send(&J2L::HostChanged { host_id: d.host_user_id.clone() });
        });
        self.listen("balatro:p2p:promote", |me, msg| {
            let S2C::Promote(d) = msg else { return };
            if d.code != me.code {
                return;
            }
            let Some(lobby) = me.state.borrow().clone() else { return };
            Role::stop(me);
            if let Some(rt) = me.rt.upgrade() {
                let ice = if d.ice.is_empty() { crate::p2p::ice::default_ice_servers() } else { d.ice.clone() };
                rt.promoted(&d.code, &d.token, ice, lobby);
            }
        });
        let weak = self.me.clone();
        let status = self.hub.on_status(Rc::new(move |s, reconnect, _| {
            // Our hub socket came back: a relayed link needs the hub, so join again; a direct one does not.
            let Some(me) = weak.upgrade() else { return };
            if s == HubStatus::Connected && !me.stopped.get() && me.unsent.get() {
                me.join();
            } else if s == HubStatus::Connected && reconnect && !me.stopped.get() && !me.leaving.get() {
                let link = me.link();
                if link.is_none_or(|l| !l.link.is_open() || l.kind() == Some(ConnKind::Relay)) {
                    me.rejoin();
                }
            }
        }));
        self.offs.borrow_mut().push(status);
    }

    fn link(&self) -> Option<Rc<MemberLink>> {
        self.link.borrow().clone()
    }

    fn client(&self) -> Option<Rc<super::super::match_::match_member::MatchClient>> {
        self.rt.upgrade()?.client()
    }

    fn send(&self, msg: WireMsg) -> bool {
        self.link().is_some_and(|l| l.send(msg, None))
    }

    fn join(&self) {
        // The hub drops an emit made before its socket is up, and an invite link joins as the page opens: by then
        // the account has answered and the socket has not (`lobby-member.ts` sends it and loses it).
        self.unsent.set(self.hub.status() == HubStatus::Connecting);
        if self.unsent.get() {
            return;
        }
        self.hub.emit(C2S::Join(Join {
            code: self.code.clone(),
            content_hash: self.deps.content_hash.clone(),
            role: self.role,
        }));
    }

    fn rejoin(&self) {
        self.drop_link();
        self.join();
    }

    fn connect(&self, host_peer_id: &str, ice: Vec<IceServerConfig>) {
        let Some(my_peer_id) = self.my_peer_id.borrow().clone().filter(|_| !self.stopped.get()) else { return };
        self.drop_link();
        (self.deps.log)(&["[mp member] admitted; host peer ", host_peer_id].concat(), false);
        let (envelope, open, close, log) = (self.me.clone(), self.me.clone(), self.me.clone(), self.deps.log.clone());
        let link = MemberLink::new(MemberLinkOptions {
            hub: self.hub.clone(),
            connector: self.deps.connector.clone(),
            sched: self.deps.sched.clone(),
            ice,
            my_peer_id,
            on_envelope: Box::new(move |env| {
                if let Some(me) = envelope.upgrade() {
                    me.on_envelope(env);
                }
            }),
            on_open: Box::new(move || {
                if let Some(me) = open.upgrade() {
                    me.hello();
                }
            }),
            on_close: Box::new(move || {
                if let Some(me) = close.upgrade() {
                    me.on_link_lost();
                }
            }),
            log: Rc::new(move |m| log(&["[mp member] ", m].concat(), false)),
        });
        self.link.replace(Some(link));
    }

    fn drop_link(&self) {
        self.welcomed.set(false);
        if let Some(link) = self.link.take() {
            link.close();
        }
    }

    fn info(&self) -> Option<PlayerInfo> {
        let rt = self.rt.upgrade()?;
        let settings = rt.settings();
        let packs: Vec<OptionalPack> = rt.packs_held();
        Some(PlayerInfo {
            avatar_joker: settings.avatar_joker,
            blind_col: settings.blind_col,
            lang: rt.lang().chars().take(16).collect(),
            packs: (!packs.is_empty()).then_some(packs),
        })
    }

    fn hello(&self) {
        let (Some(link), Some(info)) = (self.link(), self.info()) else { return };
        let live = self.client();
        // Only a peer whose run is gone asks for the rejoin resync; a live run just reconnects.
        let rejoin = self
            .rejoin_run_id
            .borrow()
            .clone()
            .filter(|run_id| !live.is_some_and(|c| c.run_id() == run_id))
            .map(|run_id| RejoinRef { run_id });
        link.send(
            WireMsg::Hello(Hello {
                content_hash: self.deps.content_hash.clone(),
                protocol: u64::from(wire::WIRE_PROTOCOL),
                info,
                rejoin,
            }),
            None,
        );
    }

    fn on_link_lost(&self) {
        if self.stopped.get() || self.leaving.get() {
            return;
        }
        self.welcomed.set(false);
        if let Some(c) = self.client() {
            c.suspend(true);
        }
        self.cancel_reconnect();
        let me = self.me.clone();
        let cancel = self.deps.sched.after(
            RECONNECT_AFTER_MS,
            Box::new(move || {
                let Some(me) = me.upgrade() else { return };
                me.reconnect_timer.take();
                if !me.stopped.get() && !me.link().is_some_and(|l| l.link.is_open()) {
                    me.rejoin();
                }
            }),
        );
        self.reconnect_timer.replace(Some(cancel));
    }

    fn cancel_reconnect(&self) {
        if let Some(cancel) = self.reconnect_timer.take() {
            cancel();
        }
    }

    /* ─── From the host ─── */

    fn on_envelope(&self, env: Envelope) {
        if self.stopped.get() {
            return;
        }
        let Some(rt) = self.rt.upgrade() else { return };
        let from = env.f.clone().or_else(|| self.host_id.borrow().clone()).unwrap_or_default();
        let bridge = &self.deps.bridge;
        match env.msg {
            WireMsg::Welcome(d) => self.on_welcome(*d),
            WireMsg::Lobby(d) => self.apply_lobby(d.state),
            WireMsg::StartGame(m) => {
                if self.role == PlayerRole::Player {
                    if m.roster.iter().any(|r| r.id == self.my_id) {
                        rt.begin_match(&m, "start", None);
                    }
                } else if let Some(tap) = rt.replay_tap() {
                    tap.spectate(&m);
                }
            }
            WireMsg::Reseed(_) => {}
            WireMsg::Log(d) => {
                if let Some(tap) = rt.replay_tap() {
                    tap.peer_log(&from, &d);
                }
            }
            WireMsg::Outcome(d) => match rt.client() {
                Some(c) => {
                    c.outcome(&d.o, d.hs);
                }
                None => {
                    if self.role == PlayerRole::Spectator {
                        bridge.send(&J2L::Outcome { o: d.o, hs: d.hs });
                    }
                }
            },
            WireMsg::Checkpoint(d) => {
                rt.hold_checkpoint(&d.blob);
                self.apply_lobby(d.lobby);
            }
            WireMsg::Presence(d) => {
                bridge.send(&J2L::Presence(d.clone()));
                // Only a graced (link) away suspends the timer; a hidden tab's away is display only.
                if let Some(c) = rt.client()
                    && c.target().as_deref() == Some(&d.id)
                {
                    c.suspend(d.status == wire::PresenceStatus::Away && d.grace_ms_left.is_some());
                }
                // The host heard us again after a silent link: say where the tab stands now.
                if d.id == self.my_id && d.status == wire::PresenceStatus::Back {
                    self.send_visibility();
                }
            }
            WireMsg::HostChanged(d) => {
                bridge.send(&J2L::HostChanged { host_id: d.host_id });
            }
            WireMsg::Setup(d) => {
                bridge.send(&J2L::SetupView(Box::new(d.step)));
            }
            WireMsg::Chat(d) => {
                let system = d.system == Some(true);
                let name: String = self
                    .state
                    .borrow()
                    .as_ref()
                    .and_then(|s| s.players.iter().find(|p| p.id == from))
                    .map_or_else(|| if system { "System" } else { "Player" }.to_owned(), |p| p.name.clone())
                    .chars()
                    .take(64)
                    .collect();
                rt.chat_received(&from, &name, &d.text, system && env.f.is_none());
            }
            WireMsg::Bye(d) => {
                if d.reason == "version-mismatch" || d.reason == "kicked" {
                    self.end(&d.reason);
                }
            }
            msg => {
                if let Some(msg) = msg.into_peer()
                    && let Some(c) = rt.client()
                {
                    c.peer_in(&from, &msg);
                }
            }
        }
    }

    fn apply_lobby(&self, state: LobbyState) {
        if self.state.borrow().as_ref().is_some_and(|held| state.version <= held.version) {
            return;
        }
        self.state.replace(Some(state.clone()));
        self.host_id.replace(Some(state.host_id.clone()));
        if let Some(rt) = self.rt.upgrade() {
            rt.view(&state, false, start_block(&state).map(|b| b.as_str()));
        }
    }

    fn on_welcome(&self, d: Welcome) {
        let Some(rt) = self.rt.upgrade() else { return };
        self.welcomed.set(true);
        self.state.take(); // a welcome is a full snapshot, whatever version we held
        let forfeited = d.lobby.forfeited.contains_key(&self.my_id);
        self.apply_lobby(d.lobby);
        let before = rt.client();
        if let Some(cp) = &d.checkpoint {
            rt.hold_checkpoint(cp);
        }
        let playing = self.role == PlayerRole::Player;
        if let Some(m) = d.started.as_ref().filter(|m| playing && m.roster.iter().any(|r| r.id == self.my_id)) {
            if before.is_some_and(|c| c.run_id() == m.run_id) {
                rt.begin_match(m, "live", None);
            } else if !forfeited {
                rt.begin_match(m, "rejoin", d.log_next);
            }
            if let Some(c) = rt.client() {
                for (id, lives) in d.lives.iter() {
                    c.routing.borrow_mut().lives.insert(id.clone(), *lives);
                }
                for (id, results) in d.tail.iter() {
                    if !results.is_empty() {
                        self.deps.bridge.send(&J2L::Tail { id: id.clone(), results: results.clone() });
                    }
                }
                c.suspend(false);
            }
        }
        if self.role == PlayerRole::Spectator
            && let Some(m) = &d.started
            && let Some(tap) = rt.replay_tap()
        {
            tap.spectate(m);
        }
        self.rejoin_run_id.take();
        // What Lua reported while the link was down.
        let pending = self.pending_game.take();
        for e in pending {
            self.send(WireMsg::Game(Game { e }));
        }
        // A new link (or a new host) does not know whether this tab is hidden.
        self.send_visibility();
    }

    fn send_visibility(&self) {
        if self.role != PlayerRole::Player || !self.welcomed.get() {
            return;
        }
        self.send(WireMsg::Visibility(Visibility { hidden: self.hidden.get() }));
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

impl Role for LobbyMember {
    fn kind(&self) -> RoleKind {
        RoleKind::Member
    }

    fn code(&self) -> Option<String> {
        Some(self.code.clone())
    }

    fn lobby(&self) -> Option<LobbyState> {
        self.state.borrow().clone()
    }

    fn send_game(&self, e: GameEvent) {
        if self.role != PlayerRole::Player {
            return;
        }
        if self.link().is_some_and(|l| l.link.is_open())
            && self.welcomed.get()
            && self.send(WireMsg::Game(Game { e: e.clone() }))
        {
            return;
        }
        let mut pending = self.pending_game.borrow_mut();
        pending.push_back(e);
        if pending.len() > PENDING_GAME_MAX {
            pending.pop_front();
        }
    }

    fn send_peer(&self, msg: WireMsg, to: &str) {
        if self.role != PlayerRole::Player || !self.welcomed.get() {
            return;
        }
        if let Some(link) = self.link() {
            link.send(msg, Some(to).filter(|&to| to != "*"));
        }
    }

    fn chat(&self, text: &str) {
        let Some(rt) = self.rt.upgrade() else { return };
        let Some(clean) = rt.chat_state().borrow_mut().prepare_own(text) else { return };
        if !self.welcomed.get() || !self.send(WireMsg::Chat(wire::Chat { text: clean.clone(), system: None })) {
            return;
        }
        let name = self
            .state
            .borrow()
            .as_ref()
            .and_then(|s| s.players.iter().find(|p| p.id == self.my_id))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| rt.name());
        rt.chat_own(&name, &clean);
    }

    fn ready(&self, on: bool) {
        self.send(WireMsg::Ready(Ready { ready: on }));
    }

    fn set_team(&self, team: Team) {
        self.send(WireMsg::SetTeam(SetTeam { team }));
    }

    fn player_info(&self) {
        if let Some(info) = self.info() {
            self.send(WireMsg::PlayerInfo(info));
        }
    }

    fn vote(&self, step_id: &str, option: &str) {
        self.send(WireMsg::VoteCast(VoteCast { step_id: step_id.to_owned(), option: option.to_owned() }));
    }

    fn draft(&self, step_id: &str, key: &str) {
        self.send(WireMsg::DraftChoose(DraftChoose { step_id: step_id.to_owned(), key: key.to_owned() }));
    }

    fn host_intent(&self, _: HostIntent) {
        // Members cannot change the lobby.
    }

    /// After a rejoin restore the run is live: `player_info` tells the host we caught up.
    fn caught_up(&self) {
        self.player_info();
    }

    fn set_hidden(&self, hidden: bool) {
        if self.hidden.replace(hidden) != hidden {
            self.send_visibility();
        }
    }

    fn leave(&self) {
        if self.stopped.get() {
            return;
        }
        self.leaving.set(true);
        if let Some(c) = self.client()
            && c.result.get().is_none()
        {
            c.lua_event(GameEvent::Forfeit);
        }
        self.send(WireMsg::Leave {});
        self.hub.emit(C2S::Leave);
        // Give the leave a moment on the wire before the link goes.
        let link = self.link.take();
        drop(self.deps.sched.after(
            500.0,
            Box::new(move || {
                if let Some(link) = link {
                    link.close();
                }
            }),
        ));
        self.end("left");
    }

    fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        self.cancel_reconnect();
        for off in self.offs.take() {
            off();
        }
        self.drop_link();
    }
}
