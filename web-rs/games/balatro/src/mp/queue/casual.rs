//! A matchmade (casual) lobby from both seats (`casual.ts`). The elected host runs the votes and the draft and starts
//! the match; a member re-sends READY. The host's lobby has no change event, so it is polled.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::seams::{Cancel, Scheduler};
use super::super::setup::host_driver::SetupResult;
use super::super::setup::host_driver::{SetupDriverDeps, SetupDriverOptions, SetupHostDriver, SetupInputKind};
use super::super::types::{Id, LobbyKind, LobbyState, PlayerRole, SetupView};
use super::super::value::Value;

pub mod casual_timing {
    pub const POLL_MS: f64 = 250.0;
    /// Start setup with whoever is here (two or more, all ready) after this long.
    pub const GATHER_MS: f64 = 20_000.0;
    /// Give up a lobby that never reaches two players.
    pub const ABANDON_MS: f64 = 45_000.0;
    /// Stop retrying START after this long past the end of setup.
    pub const START_RETRY_MS: f64 = 15_000.0;
    pub const AUTO_READY_TIMES: u32 = 6;
    pub const AUTO_READY_EVERY_MS: f64 = 1_200.0;
}
use casual_timing as timing;

/// A player's vote or draft choice: `(from, kind, step_id, value)`.
pub type OnSetupInput = Rc<dyn Fn(&str, SetupInputKind, &str, &str)>;

/// The slice of the host's lobby the casual host drives.
pub trait CasualLobbyHost {
    fn lobby(&self) -> Option<LobbyState>;
    /// `onSetupInput =`: None clears it.
    fn set_on_setup_input(&self, f: Option<OnSetupInput>);
    fn publish_setup(&self, view: Option<SetupView>);
    /// `hostIntent({t: 'set_option', key, value})`.
    fn set_option(&self, key: &str, value: Value);
    /// `hostIntent({t: 'set_deck', ..})` with no mp stake and no challenge.
    fn set_deck(&self, deck: &str, stake: u32);
    /// `hostIntent({t: 'start'})`.
    fn start_match(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasualPhase {
    Gather,
    Setup,
    Starting,
    Started,
    Ended,
}

/// Why the controller ended: the lobby was given up, the host role went away, or the match began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasualEnd {
    NoPlayers,
    Gone,
    Started,
}

pub struct CasualHostDeps {
    pub sched: Rc<dyn Scheduler>,
    pub random_int: Rc<dyn Fn() -> u32>,
    pub log: Box<dyn Fn(&str)>,
    pub on_end: Box<dyn Fn(CasualEnd)>,
}

struct Inner {
    host: Rc<dyn CasualLobbyHost>,
    deps: CasualHostDeps,
    /// Players the hub matched together, the host included.
    expected: i64,
    opened_at: f64,
    setup_done_at: Cell<f64>,
    phase: Cell<CasualPhase>,
    driver: RefCell<Option<SetupHostDriver>>,
    stop_poll: RefCell<Option<Cancel>>,
    listening: Cell<bool>,
}

pub struct CasualHost(Rc<Inner>);

fn seated_ids(s: &LobbyState) -> Vec<Id> {
    let mut players: Vec<_> = s.players.iter().filter(|p| p.role == PlayerRole::Player).collect();
    players.sort_by(|a, b| a.joined_at.total_cmp(&b.joined_at));
    players.into_iter().map(|p| p.id.clone()).collect()
}

fn connected_ids(s: &LobbyState) -> Vec<Id> {
    let seated = s.players.iter().filter(|p| p.role == PlayerRole::Player && p.connected && !p.away);
    seated.map(|p| p.id.clone()).collect()
}

fn all_ready(s: &LobbyState) -> bool {
    let mut players = s.players.iter().filter(|p| p.role == PlayerRole::Player);
    players.all(|p| p.id == s.host_id || (p.ready && p.connected && !p.away))
}

struct DriverDeps(Weak<Inner>);

impl SetupDriverDeps for DriverDeps {
    fn now(&self) -> f64 {
        self.0.upgrade().map_or(0.0, |i| i.deps.sched.now())
    }
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel {
        match self.0.upgrade() {
            Some(i) => i.deps.sched.after(ms, f),
            None => Box::new(|| {}),
        }
    }
    fn random_int(&self) -> u32 {
        self.0.upgrade().map_or(0, |i| (i.deps.random_int)())
    }
    fn publish(&self, view: SetupView) {
        if let Some(i) = self.0.upgrade() {
            i.host.publish_setup(Some(view));
        }
    }
    fn done(&self, result: SetupResult) {
        if let Some(i) = self.0.upgrade() {
            i.apply_result(result);
        }
    }
}

impl CasualHost {
    pub fn new(host: Rc<dyn CasualLobbyHost>, deps: CasualHostDeps, expected: i64) -> Self {
        let opened_at = deps.sched.now();
        let inner = Rc::new(Inner {
            host,
            deps,
            expected,
            opened_at,
            setup_done_at: Cell::new(0.0),
            phase: Cell::new(CasualPhase::Gather),
            driver: RefCell::new(None),
            stop_poll: RefCell::new(None),
            listening: Cell::new(true),
        });
        let weak = Rc::downgrade(&inner);
        inner.host.set_on_setup_input(Some(Rc::new(move |from, kind, step_id, value| {
            let driver = weak.upgrade().and_then(|i| i.driver.borrow().clone());
            if let Some(driver) = driver {
                driver.input(from, kind, step_id, value);
            }
        })));
        let weak = Rc::downgrade(&inner);
        let stop = inner.deps.sched.every(
            timing::POLL_MS,
            Box::new(move || {
                if let Some(i) = weak.upgrade() {
                    i.poll();
                }
            }),
        );
        inner.stop_poll.replace(Some(stop));
        Self(inner)
    }

    pub fn phase(&self) -> CasualPhase {
        self.0.phase.get()
    }

    /// One step of the controller (also run by the poll).
    pub fn poll(&self) {
        self.0.clone().poll();
    }

    pub fn stop(&self) {
        self.0.stop();
    }
}

impl Inner {
    fn poll(self: Rc<Self>) {
        if matches!(self.phase.get(), CasualPhase::Ended | CasualPhase::Started) {
            return;
        }
        let Some(s) = self.host.lobby() else { return self.end(CasualEnd::Gone) };
        if s.started.is_some() {
            self.phase.set(CasualPhase::Started);
            return self.end(CasualEnd::Started);
        }
        let now = self.deps.sched.now();
        match self.phase.get() {
            CasualPhase::Gather => {
                let seated = seated_ids(&s).len();
                let waited = now - self.opened_at;
                let ready = seated >= 2 && all_ready(&s);
                if ready && (seated as i64 >= self.expected || waited >= timing::GATHER_MS) {
                    self.begin_setup(&s);
                } else if seated < 2 && waited >= timing::ABANDON_MS {
                    self.end(CasualEnd::NoPlayers);
                }
            }
            CasualPhase::Setup => {
                let driver = self.driver.borrow().clone();
                if let Some(driver) = driver {
                    driver.presence(&connected_ids(&s));
                }
            }
            CasualPhase::Starting => {
                if now - self.setup_done_at.get() > timing::START_RETRY_MS {
                    (self.deps.log)("[mp casual] the lobby never became startable");
                    return;
                }
                self.host.start_match();
            }
            CasualPhase::Started | CasualPhase::Ended => {}
        }
    }

    fn begin_setup(self: &Rc<Self>, s: &LobbyState) {
        self.phase.set(CasualPhase::Setup);
        let driver = SetupHostDriver::new(
            Rc::new(DriverDeps(Rc::downgrade(self))),
            SetupDriverOptions {
                kind: LobbyKind::Casual,
                queue_mode: s.queue_mode,
                players: seated_ids(s),
                connected: Some(connected_ids(s)),
                default_ruleset: Some(s.options.ruleset.clone()),
                vote_window_ms: None,
                max_stake: None,
            },
        );
        self.driver.replace(Some(driver.clone()));
        driver.start();
    }

    fn apply_result(&self, r: SetupResult) {
        self.phase.set(CasualPhase::Starting);
        self.setup_done_at.set(self.deps.sched.now());
        let h = &self.host;
        h.set_option("ruleset", Value::Str(r.ruleset));
        if let Some(trap) = r.trap_cards {
            h.set_option("trapCards", Value::Bool(trap));
        }
        h.set_deck(&r.deck, r.stake);
        h.start_match();
        if h.lobby().is_some_and(|s| s.started.is_some()) {
            self.phase.set(CasualPhase::Started);
            self.end(CasualEnd::Started);
        }
    }

    fn end(&self, why: CasualEnd) {
        let was_ended = self.phase.get() == CasualPhase::Ended;
        if why != CasualEnd::Started {
            self.phase.set(CasualPhase::Ended);
        }
        self.stop();
        if !was_ended {
            (self.deps.on_end)(why);
        }
    }

    fn stop(&self) {
        let cancel = self.stop_poll.borrow_mut().take();
        if let Some(cancel) = cancel {
            cancel();
        }
        let driver = self.driver.borrow().clone();
        if let Some(driver) = driver {
            driver.stop();
        }
        if self.listening.replace(false) {
            self.host.set_on_setup_input(None);
        }
    }
}

struct AutoReady {
    sched: Rc<dyn Scheduler>,
    send: Box<dyn Fn() -> bool>,
    left: Cell<u32>,
    timer: RefCell<Option<Cancel>>,
}

fn fire(a: &Rc<AutoReady>) {
    a.timer.borrow_mut().take();
    if !(a.send)() {
        return;
    }
    a.left.set(a.left.get() - 1);
    if a.left.get() > 0 {
        let next = a.clone();
        let cancel = a.sched.after(timing::AUTO_READY_EVERY_MS, Box::new(move || fire(&next)));
        a.timer.replace(Some(cancel));
    }
}

/// A matched member re-sends READY, six times at 1.2 s. Returns a cancel function.
pub fn auto_ready(sched: Rc<dyn Scheduler>, send: Box<dyn Fn() -> bool>) -> Cancel {
    let left = Cell::new(timing::AUTO_READY_TIMES);
    let a = Rc::new(AutoReady { sched, send, left, timer: RefCell::new(None) });
    fire(&a);
    Box::new(move || {
        let cancel = a.timer.borrow_mut().take();
        if let Some(cancel) = cancel {
            cancel();
        }
    })
}
