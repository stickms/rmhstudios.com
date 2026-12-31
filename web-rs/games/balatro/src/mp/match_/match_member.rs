//! Every player's match controller (`match/match-member.ts`; the host runs one too): outcomes from the host applied
//! once each, Lua's events sent on, the local timer model and the result watchdog.

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::{Flags, J2L, PeerIn, TimerColor, TimerInputOp, TimerModelMode, TimerState};
use super::super::referee::score::parse_score;
use super::super::seams::{BridgeLike, Cancel, Scheduler};
use super::super::timer::timer_model::TimerColor as ViewColor;
use super::super::timer::timer_model::{
    CueMode, FlagsPatch, TimerEmit, TimerInput, TimerModelState, TimerOp, TimerView, TimerViewMode, timer_config_from,
    timer_init, timer_step, timer_view,
};
use super::super::types::{GameEvent, Id, RefMsg, StartedMatch};
use super::super::value::Record;
use super::super::wire::{self, NemesisInfo, PeerMsg, WireMsg};
use super::routing::{Route, Routing};

pub const TIMER_TICK_MS: f64 = 100.0;
pub const RESULT_WATCHDOG_MS: f64 = 5_000.0;
pub const RESULT_WATCHDOG_TRIES: u32 = 6;

pub use super::super::history::MatchResultKind as ResultKind;

pub struct MatchClientOptions {
    pub sched: Rc<dyn Scheduler>,
    pub bridge: Rc<dyn BridgeLike>,
    pub match_: StartedMatch,
    pub me: Id,
    pub cue: CueMode,
    /// To the referee (host: direct; member: a `game` envelope).
    pub send_game: Box<dyn Fn(GameEvent)>,
    /// One peer message to one destination (`*` is everyone).
    pub send_peer: Box<dyn Fn(PeerMsg, &str)>,
    /// The match ended for me.
    pub on_result: Box<dyn Fn(ResultKind)>,
    /// Every relayed peer message, after Lua got it.
    pub on_peer: Box<dyn Fn(&str, &PeerMsg)>,
}

pub struct MatchClient {
    me: Weak<MatchClient>,
    o: MatchClientOptions,
    pub routing: RefCell<Routing>,
    pub last_hs: Cell<i64>,
    pub result: Cell<Option<ResultKind>>,
    timer: RefCell<Option<TimerModelState>>,
    last_view: RefCell<Option<TimerState>>,
    stop_timer: RefCell<Option<Cancel>>,
    first_player: RefCell<Id>,
    my_score: Cell<f64>,
    their_score: Cell<f64>,
    got_info: Cell<bool>,
    watchdog: RefCell<Option<Cancel>>,
    watchdog_tries: Cell<u32>,
    stopped: Cell<bool>,
    /// Latest display sync per sender (handed over when the target changes).
    last_info: RefCell<Record<NemesisInfo>>,
}

fn state_of(v: &TimerView) -> TimerState {
    TimerState {
        value: v.value,
        mode: match v.mode {
            TimerViewMode::Ante => TimerModelMode::Ante,
            TimerViewMode::Pvp => TimerModelMode::Pvp,
            TimerViewMode::Speedlatro => TimerModelMode::Speedlatro,
        },
        ticking: v.ticking,
        being_timered: v.being_timered,
        timering: v.timering,
        pressable: v.pressable,
        auto: v.auto,
        color: match v.color {
            ViewColor::Normal => TimerColor::Normal,
            ViewColor::Orange => TimerColor::Orange,
            ViewColor::Important => TimerColor::Important,
        },
        display: v.display.map(str::to_owned),
    }
}

impl MatchClient {
    pub fn new(o: MatchClientOptions) -> Rc<Self> {
        let routing = Routing::new(o.me.clone(), o.match_.roster.iter().map(|r| r.id.clone()).collect());
        let cfg = timer_config_from(&o.match_.resolved, Some(&o.match_.options), o.cue);
        let timer =
            (cfg.enabled && o.match_.shape.practice != Some(true)).then(|| timer_init(&cfg, Some(o.sched.mono())));
        let this = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            o,
            routing: RefCell::new(routing),
            last_hs: Cell::new(-1),
            result: Cell::new(None),
            timer: RefCell::new(timer),
            last_view: RefCell::default(),
            stop_timer: RefCell::default(),
            first_player: RefCell::default(),
            my_score: Cell::new(0.0),
            their_score: Cell::new(0.0),
            got_info: Cell::new(false),
            watchdog: RefCell::default(),
            watchdog_tries: Cell::new(0),
            stopped: Cell::new(false),
            last_info: RefCell::default(),
        });
        if this.timer.borrow().is_some() {
            let weak = this.me.clone();
            let stop = this.o.sched.every(
                TIMER_TICK_MS,
                Box::new(move || {
                    if let Some(me) = weak.upgrade() {
                        me.timer_input(&TimerInput::Tick { now: me.o.sched.mono() });
                    }
                }),
            );
            this.stop_timer.replace(Some(stop));
            this.push_view(true, None);
        }
        this
    }

    pub fn me(&self) -> &str {
        &self.o.me
    }

    pub fn match_(&self) -> &StartedMatch {
        &self.o.match_
    }

    pub fn run_id(&self) -> &str {
        &self.o.match_.run_id
    }

    pub fn target(&self) -> Option<Id> {
        self.routing.borrow().target.clone()
    }

    /* ─── Timers ─── */

    fn timer_input(&self, input: &TimerInput) {
        if self.stopped.get() {
            return;
        }
        let step = match &*self.timer.borrow() {
            Some(timer) => timer_step(timer, input),
            None => return,
        };
        self.timer.replace(Some(step.state));
        for e in &step.emits {
            self.on_timer_emit(e);
        }
        self.push_view(false, Some(step.view));
    }

    fn push_view(&self, force: bool, view: Option<TimerView>) {
        let view = match (&*self.timer.borrow(), view) {
            (Some(timer), view) => view.unwrap_or_else(|| timer_view(timer)),
            (None, _) => return,
        };
        let v = state_of(&view);
        let key = TimerState { value: (v.value * 10.0 + 0.5).floor() / 10.0, ..v.clone() };
        if !force && self.last_view.borrow().as_ref() == Some(&key) {
            return;
        }
        self.last_view.replace(Some(key));
        self.o.bridge.send(&J2L::TimerState(TimerState { value: v.value.max(0.0), ..v }));
    }

    fn on_timer_emit(&self, e: &TimerEmit) {
        match e {
            TimerEmit::SendTimer { op, time, is_pvp } => {
                let d = PeerMsg::Timer(wire::Timer {
                    op: match op {
                        TimerOp::Start => wire::TimerOp::Start,
                        TimerOp::Pause => wire::TimerOp::Pause,
                    },
                    time: *time,
                    is_pvp: *is_pvp,
                });
                let route = self.routing.borrow_mut().route("timer", Some(&d));
                match route {
                    Route::All => (self.o.send_peer)(d, "*"),
                    Route::To(ids) => {
                        for id in ids {
                            (self.o.send_peer)(d.clone(), &id);
                        }
                    }
                }
            }
            TimerEmit::FailTimer => (self.o.send_game)(GameEvent::FailTimer),
            TimerEmit::FailPvpTimer => (self.o.send_game)(GameEvent::FailPvpTimer),
            TimerEmit::Cue => {
                self.o.bridge.send(&J2L::TimerCue {});
            }
        }
    }

    fn push_score(&self) {
        let first = *self.first_player.borrow() == self.o.me;
        self.timer_input(&TimerInput::Score {
            me: self.my_score.get(),
            them: self.their_score.get(),
            first,
            got_info: Some(self.got_info.get()),
        });
    }

    /// Disconnect overlays stop the clock.
    pub fn suspend(&self, on: bool) {
        self.timer_input(&TimerInput::Suspend { on });
    }

    /// Re-sends what Lua shows (after a hidden tab came back).
    pub fn refresh(&self) {
        self.push_view(true, None);
    }

    /* ─── From the host ─── */

    /// One numbered outcome; false when it was a duplicate.
    pub fn outcome(&self, o: &RefMsg, hs: u64) -> bool {
        if self.stopped.get() || i64::try_from(hs).unwrap_or(i64::MAX) <= self.last_hs.get() {
            return false;
        }
        self.last_hs.set(i64::try_from(hs).unwrap_or(i64::MAX));
        let before = self.target();
        self.routing.borrow_mut().apply(o);
        self.o.bridge.send(&J2L::Outcome { o: o.clone(), hs });
        if let RefMsg::VoteProgress { kind, k, n } = o {
            self.o.bridge.send(&J2L::VoteProgress { kind: *kind, k: *k, n: *n });
        }
        if let Some(target) = self.target().filter(|t| Some(t) != before.as_ref()) {
            // The new target's latest display sync, so the HUD is not blank until its next hand.
            let info = self.last_info.borrow().get(&target).cloned();
            if let Some(info) = info {
                self.o.bridge.send(&J2L::Peer(PeerIn { from: target, msg: PeerMsg::NemesisInfo(info) }));
            }
        }
        self.on_outcome(o);
        true
    }

    fn on_outcome(&self, o: &RefMsg) {
        let me = self.o.me.as_str();
        match o {
            RefMsg::StartBlind { first_player, starting_hands } => {
                if !starting_hands.contains_key(me) {
                    return;
                }
                self.first_player.replace(first_player.clone());
                self.my_score.set(0.0);
                self.their_score.set(0.0);
                self.got_info.set(false);
                self.timer_input(&TimerInput::PvpStart);
                self.push_score();
            }
            RefMsg::EndPvp { .. } => self.timer_input(&TimerInput::PvpEnd),
            RefMsg::TimerHandLost { player_id } => {
                if player_id == me {
                    self.timer_input(&TimerInput::HandLost);
                }
            }
            RefMsg::PlayerLives { player_id, lives, .. } => {
                if (player_id == me || player_id == "*all*") && *lives == 0 {
                    self.arm_watchdog();
                }
            }
            RefMsg::Eliminated { player_id } => {
                if player_id == me {
                    self.finish(ResultKind::Lose);
                }
            }
            RefMsg::Win { winner_id, winner_team_id, draw, places } => {
                let kind = if let Some(places) = places {
                    let firsts = places.values().filter(|&&p| p == 1).count();
                    match places.get(me) {
                        Some(1) if firsts == 1 => ResultKind::Win,
                        Some(1) => ResultKind::Draw,
                        _ => ResultKind::Lose,
                    }
                } else if *draw == Some(true) {
                    ResultKind::Draw
                } else {
                    let won = match winner_team_id {
                        Some(team) => self.routing.borrow().teams.get(me) == Some(team),
                        None => winner_id.as_deref() == Some(me),
                    };
                    if won { ResultKind::Win } else { ResultKind::Lose }
                };
                self.finish(kind);
            }
            RefMsg::PlayerWon { player_id } => {
                self.finish(if player_id == me { ResultKind::Win } else { ResultKind::Lose });
            }
            _ => {}
        }
    }

    fn finish(&self, kind: ResultKind) {
        self.disarm_watchdog();
        // An eliminated player still learns the final standings; history counts the first verdict.
        if self.result.get().is_some() {
            return;
        }
        self.result.set(Some(kind));
        (self.o.on_result)(kind);
    }

    fn arm_watchdog(&self) {
        if self.watchdog.borrow().is_some() || self.result.get().is_some() {
            return;
        }
        self.watchdog_tries.set(0);
        self.wait_for_result();
    }

    fn wait_for_result(&self) {
        let weak = self.me.clone();
        let cancel = self.o.sched.after(
            RESULT_WATCHDOG_MS,
            Box::new(move || {
                let Some(me) = weak.upgrade() else { return };
                me.watchdog.take();
                if me.result.get().is_some() || me.stopped.get() || me.watchdog_tries.get() >= RESULT_WATCHDOG_TRIES {
                    return;
                }
                me.watchdog_tries.set(me.watchdog_tries.get() + 1);
                (me.o.send_game)(GameEvent::ResultRequest);
                me.wait_for_result();
            }),
        );
        self.watchdog.replace(Some(cancel));
    }

    fn disarm_watchdog(&self) {
        if let Some(cancel) = self.watchdog.take() {
            cancel();
        }
    }

    /// A relayed peer message (the host stamped who it is from).
    pub fn peer_in(&self, from: &str, msg: &PeerMsg) {
        if self.stopped.get() || from == self.o.me {
            return;
        }
        match msg {
            PeerMsg::DeckReq {} => self.routing.borrow_mut().note_request(true, from),
            PeerMsg::StatsReq {} => self.routing.borrow_mut().note_request(false, from),
            PeerMsg::NemesisInfo(info) => {
                self.last_info.borrow_mut().insert(from, info.clone());
                if self.target().as_deref() == Some(from) {
                    self.their_score.set(parse_score(&info.score));
                    self.got_info.set(true);
                    self.push_score();
                }
            }
            PeerMsg::Timer(t) => self.timer_input(&TimerInput::Remote {
                op: match t.op {
                    wire::TimerOp::Start => TimerOp::Start,
                    wire::TimerOp::Pause => TimerOp::Pause,
                },
                time: t.time,
                is_pvp: t.is_pvp,
            }),
            _ => {}
        }
        self.o.bridge.send(&J2L::Peer(PeerIn { from: from.to_owned(), msg: msg.clone() }));
        (self.o.on_peer)(from, msg);
    }

    /* ─── From Lua ─── */

    pub fn lua_event(&self, e: GameEvent) {
        if self.stopped.get() {
            return;
        }
        if let GameEvent::PlayHand { score, .. } | GameEvent::Skip { score, .. } = &e
            && self.timer.borrow().as_ref().is_some_and(|t| t.on_pvp)
        {
            self.my_score.set(parse_score(score));
            self.push_score();
        }
        (self.o.send_game)(e);
    }

    pub fn lua_peer(&self, msg: PeerMsg) {
        if self.stopped.get() {
            return;
        }
        let whole = WireMsg::from(msg.clone());
        let route = self.routing.borrow_mut().route(whole.kind(), Some(&msg));
        match route {
            Route::All => (self.o.send_peer)(msg, "*"),
            Route::To(ids) => {
                for id in ids {
                    if id != self.o.me {
                        (self.o.send_peer)(msg.clone(), &id);
                    }
                }
            }
        }
    }

    pub fn lua_flags(&self, f: &Flags) {
        let flags = FlagsPatch {
            ready: Some(f.ready),
            countdown: Some(f.countdown),
            anim_busy: Some(f.anim_busy),
            paused: Some(f.paused),
            round_eval: Some(f.round_eval),
            new_round: None,
            hands_left: Some(u32::try_from(f.hands_left).unwrap_or(u32::MAX)),
            state: Some(f.state.clone()),
        };
        self.timer_input(&TimerInput::Flags { flags });
    }

    pub fn lua_timer_input(&self, op: TimerInputOp) {
        self.timer_input(&match op {
            TimerInputOp::Press => TimerInput::Press,
            TimerInputOp::Skip => TimerInput::Skip,
            TimerInputOp::HandPlayed => TimerInput::HandPlayed,
            TimerInputOp::OppSkip => TimerInput::OppSkip,
            TimerInputOp::Preview => TimerInput::Preview,
        });
    }

    pub fn stop(&self) {
        self.stopped.set(true);
        if let Some(stop) = self.stop_timer.take() {
            stop();
        }
        self.disarm_watchdog();
    }
}
