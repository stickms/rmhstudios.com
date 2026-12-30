//! The replay and spectate service of one session (`service.ts`): records every player's log of the current match, saves
//! it to My Replays, plays stored matches back to Lua and brings a mid-match spectator up to date.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::{J2L, L2J, ReplayViewOp};
use super::super::seams::{BridgeLike, Cancel, Scheduler};
use super::super::types::{Id, ReplayEvent, StartedMatch, name_of};
use super::super::value::{Record, Value};
use super::canonical_hash::{ChkVerdict, make_chk, verify_chk};
use super::log::{PlayerLog, chunk_events, result_of};
use super::player_feed::{send_feed, send_list, send_open};
use super::store::{ReplayPlayer, ReplayRecord, ReplayStore};
use super::tap::{CatchUpSend, LogBatch, ReplayTap};

/// Re-save a finished match this long after the last late peer event.
pub const RESAVE_MS: f64 = 2_000.0;
/// Spectator catch-up pacing: frames sent at once, then per second (the receiver allows 1024 burst, 20/s).
pub const CATCHUP_BURST: u32 = 800;
pub const CATCHUP_PER_SEC: u32 = 15;

/// The spectator's side of one watched match (`SpectateFeed` in `spectate.ts`).
pub trait SpectateFeedLike {
    fn watched(&self) -> Option<&StartedMatch>;
    fn start(&mut self, m: &StartedMatch);
    fn add(&mut self, from: &str, run_id: &str, batch: &[ReplayEvent]);
    fn set_pov(&mut self, id: &str);
    /// Every player's log ended.
    fn finished(&self) -> bool;
    /// Each player's contiguous log, in roster order.
    fn logs(&self) -> Vec<(Id, Vec<ReplayEvent>)>;
    fn stop(&mut self);
}

/// The hub's spectatable lobbies (`SpectateDirectory`).
pub trait SpectateDirectoryLike {
    fn request(&self);
    fn stop(&self);
}

/// The match this peer plays now (a practice session too).
pub struct CurrentMatch {
    pub started: StartedMatch,
    pub practice: bool,
}

/// `me` and `current` are asked while a batch is handled: they must not need a borrow the caller of the tap holds.
pub struct ReplayServiceDeps {
    pub bridge: Rc<dyn BridgeLike>,
    pub sched: Rc<dyn Scheduler>,
    pub store: Rc<dyn ReplayStore>,
    pub me: Box<dyn Fn() -> Option<Id>>,
    pub current: Box<dyn Fn() -> Option<CurrentMatch>>,
    /// Send this player's own `log` frame to every peer.
    pub send_own: Box<dyn Fn(LogBatch)>,
    pub feed: Box<dyn SpectateFeedLike>,
    pub directory: Box<dyn SpectateDirectoryLike>,
}

struct Recording {
    started: StartedMatch,
    practice: bool,
    me: Id,
    /// In the order added: roster, then this player.
    logs: Vec<PlayerLog>,
    /// The own log ended and was saved once.
    finished: bool,
    chk_sent: bool,
    resave: Option<Cancel>,
}

impl Recording {
    fn log(&mut self, id: &str) -> Option<&mut PlayerLog> {
        self.logs.iter_mut().find(|l| l.id == id)
    }
}

struct CatchUp {
    queue: RefCell<VecDeque<(Id, LogBatch)>>,
    budget: Cell<u32>,
    send: RefCell<CatchUpSend>,
    cancel: Cell<Option<Cancel>>,
}

impl CatchUp {
    /// True when nothing is left to send.
    fn pump(&self) -> bool {
        while self.budget.get() >= 1 {
            let Some((from, d)) = self.queue.borrow_mut().pop_front() else { break };
            self.budget.set(self.budget.get() - 1);
            if !(self.send.borrow_mut())(&from, &d) {
                self.queue.borrow_mut().clear();
                break;
            }
        }
        self.queue.borrow().is_empty()
    }

    fn stop(&self) {
        if let Some(cancel) = self.cancel.take() {
            cancel();
        }
    }
}

#[derive(Default)]
struct State {
    rec: Option<Recording>,
    open: Option<Rc<ReplayRecord>>,
    speed: Option<f64>,
    stopped: bool,
    catch_ups: Vec<Rc<CatchUp>>,
    offs: Vec<Cancel>,
}

pub struct ReplayService {
    weak: Weak<ReplayService>,
    bridge: Rc<dyn BridgeLike>,
    sched: Rc<dyn Scheduler>,
    store: Rc<dyn ReplayStore>,
    me: Box<dyn Fn() -> Option<Id>>,
    current: Box<dyn Fn() -> Option<CurrentMatch>>,
    send_own: Box<dyn Fn(LogBatch)>,
    feed: RefCell<Box<dyn SpectateFeedLike>>,
    directory: Box<dyn SpectateDirectoryLike>,
    s: RefCell<State>,
}

impl ReplayService {
    pub fn new(deps: ReplayServiceDeps) -> Rc<Self> {
        let service = Rc::new_cyclic(|weak| Self {
            weak: weak.clone(),
            bridge: deps.bridge,
            sched: deps.sched,
            store: deps.store,
            me: deps.me,
            current: deps.current,
            send_own: deps.send_own,
            feed: RefCell::new(deps.feed),
            directory: deps.directory,
            s: RefCell::default(),
        });
        let offs = ["log", "ui_replay", "ui_spectate_list", "ui_spectate", "ui_leave"]
            .into_iter()
            .map(|t| {
                let weak = Rc::downgrade(&service);
                service.bridge.on(
                    t,
                    Rc::new(move |msg: &L2J, _| {
                        if let Some(service) = weak.upgrade() {
                            service.on_lua(msg);
                        }
                    }),
                )
            })
            .collect();
        service.s.borrow_mut().offs = offs;
        service
    }

    fn on_lua(&self, msg: &L2J) {
        match msg {
            L2J::Log { batch } => self.own_batch(batch),
            L2J::UiReplay { op, id, value } => self.on_ui(*op, id.as_deref(), value.as_ref()),
            L2J::UiSpectateList {} => self.directory.request(),
            L2J::UiSpectate { .. } | L2J::UiLeave {} => self.left_spectate(),
            _ => {}
        }
    }

    /* ─── Recording ─── */

    /// Makes the recording for the current match (a different match finishes the old one).
    fn recording(&self) {
        let cur = (self.current)();
        let me = (self.me)().or_else(|| cur.as_ref().filter(|c| c.practice).map(|_| "me".to_owned()));
        let (Some(cur), Some(me)) = (cur, me) else { return };
        if self.s.borrow().rec.as_ref().is_some_and(|r| r.started.run_id == cur.started.run_id) {
            return;
        }
        let mut logs: Vec<PlayerLog> = Vec::new();
        for id in cur.started.roster.iter().map(|r| &r.id).chain([&me]) {
            if !logs.iter().any(|l| &l.id == id) {
                logs.push(PlayerLog::new(id.clone()));
            }
        }
        let next = Recording {
            started: cur.started,
            practice: cur.practice,
            me,
            logs,
            finished: false,
            chk_sent: false,
            resave: None,
        };
        let old = self.s.borrow_mut().rec.replace(next);
        if let Some(old) = old {
            self.save(&old);
        }
    }

    /// Lua's own log batch.
    pub fn own_batch(&self, batch: &[ReplayEvent]) {
        if self.s.borrow().stopped {
            return;
        }
        self.recording();
        let next = {
            let mut s = self.s.borrow_mut();
            let Some(rec) = s.rec.as_mut() else { return };
            let me = rec.me.clone();
            let chk_sent = rec.chk_sent;
            let Some(own) = rec.log(&me) else { return };
            own.add(batch);
            (!chk_sent && own.ended().is_some(), rec.finished)
        };
        match next {
            (true, _) => self.finish_own(),
            (false, true) => self.schedule_resave(),
            _ => {}
        }
    }

    fn finish_own(&self) {
        let frame = {
            let mut s = self.s.borrow_mut();
            let Some(rec) = s.rec.as_mut() else { return };
            rec.chk_sent = true;
            rec.finished = true;
            let (me, practice, run_id) = (rec.me.clone(), rec.practice, rec.started.run_id.clone());
            let Some(own) = rec.log(&me) else { return };
            let chk = make_chk(&own.events());
            own.add(std::slice::from_ref(&chk));
            (!practice).then(|| LogBatch { run_id, batch: vec![chk] })
        };
        if let Some(frame) = frame {
            (self.send_own)(frame);
        }
        self.save_current();
    }

    fn schedule_resave(&self) {
        if self.s.borrow().rec.as_ref().is_none_or(|r| r.resave.is_some()) {
            return;
        }
        let weak = self.weak.clone();
        let run_id = self.s.borrow().rec.as_ref().map(|r| r.started.run_id.clone()).unwrap_or_default();
        let cancel = self.sched.after(
            RESAVE_MS,
            Box::new(move || {
                let Some(service) = weak.upgrade() else { return };
                if let Some(rec) = service.s.borrow_mut().rec.as_mut().filter(|r| r.started.run_id == run_id) {
                    rec.resave = None;
                }
                service.save_current();
            }),
        );
        if let Some(rec) = self.s.borrow_mut().rec.as_mut() {
            rec.resave = Some(cancel);
        }
    }

    fn record_of(&self, rec: &Recording) -> ReplayRecord {
        let mut logs = Record::new();
        let mut truncated = Record::new();
        for log in &rec.logs {
            if log.contiguous > 0 {
                logs.insert(log.id.clone(), log.events());
            }
            if log.truncated {
                truncated.insert(log.id.clone(), true);
            }
        }
        let roster = &rec.started.roster;
        let name = |id: &str| roster.iter().rfind(|r| r.id == id).map_or("Player", |r| r.name.as_str()).to_owned();
        let own = rec.logs.iter().find(|l| l.id == rec.me);
        ReplayRecord {
            id: rec.started.run_id.clone(),
            at: rec.started.started_at,
            saved_at: self.sched.now(),
            kind: if rec.practice { "practice" } else { "match" }.to_owned(),
            me: rec.me.clone(),
            queue_mode: name_of(&rec.started.queue_mode),
            ruleset: rec.started.ruleset.clone(),
            players: rec.logs.iter().map(|l| ReplayPlayer { id: l.id.clone(), name: name(&l.id) }).collect(),
            result: result_of(own.and_then(PlayerLog::ended)),
            logs,
            truncated: Some(truncated),
        }
    }

    fn save(&self, rec: &Recording) {
        let record = self.record_of(rec);
        if !record.logs.is_empty() {
            self.store.put(record);
        }
    }

    fn save_current(&self) {
        let s = self.s.borrow();
        if let Some(rec) = &s.rec {
            let record = self.record_of(rec);
            drop(s);
            if !record.logs.is_empty() {
                self.store.put(record);
            }
        }
    }

    fn save_spectated(&self) {
        let record = {
            let feed = self.feed.borrow();
            let (Some(m), Some(me)) = (feed.watched(), (self.me)()) else { return };
            let logs: Record<Vec<ReplayEvent>> = feed.logs().into_iter().filter(|(_, e)| !e.is_empty()).collect();
            if logs.is_empty() {
                return;
            }
            ReplayRecord {
                id: m.run_id.clone(),
                at: m.started_at,
                saved_at: self.sched.now(),
                kind: "spectated".to_owned(),
                me,
                queue_mode: name_of(&m.queue_mode),
                ruleset: m.ruleset.clone(),
                players: m.roster.iter().map(|r| ReplayPlayer { id: r.id.clone(), name: r.name.clone() }).collect(),
                result: None,
                logs,
                truncated: None,
            }
        };
        self.store.put(record);
    }

    /* ─── Spectating ─── */

    fn left_spectate(&self) {
        if self.feed.borrow().watched().is_some() {
            self.save_spectated();
        }
        self.feed.borrow_mut().stop();
    }

    /* ─── Playback intents ─── */

    pub fn on_ui(&self, op: ReplayViewOp, id: Option<&str>, value: Option<&Value>) {
        if self.s.borrow().stopped {
            return;
        }
        match op {
            ReplayViewOp::List => {
                let bridge = self.bridge.clone();
                self.store.list(Box::new(move |list| send_list(&*bridge, &list)));
            }
            ReplayViewOp::Open => {
                if let Some(id) = id {
                    self.open_replay(id);
                }
            }
            ReplayViewOp::Pov => {
                let Some(pov) = value.and_then(Value::as_str).filter(|v| !v.is_empty()) else { return };
                if self.feed.borrow().watched().is_some() {
                    self.feed.borrow_mut().set_pov(pov);
                    return;
                }
                let rec = self.s.borrow().open.clone();
                if let Some(rec) = rec.filter(|r| r.logs.contains_key(pov)) {
                    self.feed_open(rec, pov);
                }
            }
            ReplayViewOp::Speed => {
                if let Some(v) = value.and_then(Value::as_f64).filter(|v| [0.0, 1.0, 2.0, 4.0].contains(v)) {
                    self.s.borrow_mut().speed = Some(v);
                }
            }
            // Lua seeks in the log it holds.
            ReplayViewOp::Seek => {}
            ReplayViewOp::Close => self.s.borrow_mut().open = None,
        }
    }

    fn open_replay(&self, id: &str) {
        let weak = self.weak.clone();
        self.store.get(
            id,
            Box::new(move |rec| {
                let Some(service) = weak.upgrade() else { return };
                let toast = |key: &str| {
                    service.bridge.send(&J2L::Toast { key: key.to_owned(), vars: None });
                };
                let Some(rec) = rec else { return toast("rmh_mp_replay_missing") };
                let who = if rec.logs.contains_key(&rec.me) {
                    Some(rec.me.clone())
                } else {
                    rec.logs.keys().next().cloned()
                };
                let Some(who) = who else { return };
                let rec = Rc::new(rec);
                service.feed_open(rec.clone(), &who);
                if rec.logs.values().any(|events| verify_chk(events) == ChkVerdict::Mismatch) {
                    toast("rmh_mp_replay_inaccurate");
                }
            }),
        );
    }

    fn feed_open(&self, rec: Rc<ReplayRecord>, pov: &str) {
        let speed = {
            let mut s = self.s.borrow_mut();
            s.open = Some(rec.clone());
            s.speed.unwrap_or(1.0)
        };
        let events = rec.logs.get(pov).map_or(&[][..], Vec::as_slice);
        send_open(&*self.bridge, &rec.id, pov, events.len(), Some(speed));
        send_feed(&*self.bridge, pov, events);
    }

    /* ─── Lifecycle ─── */

    pub fn stop(&self) {
        if self.s.borrow().stopped {
            return;
        }
        let resave = self.s.borrow_mut().rec.as_mut().and_then(|r| r.resave.take());
        if let Some(cancel) = resave {
            cancel();
        }
        self.save_current();
        if self.feed.borrow().watched().is_some() {
            self.save_spectated();
        }
        let (catch_ups, offs) = {
            let mut s = self.s.borrow_mut();
            s.stopped = true;
            (std::mem::take(&mut s.catch_ups), std::mem::take(&mut s.offs))
        };
        for c in catch_ups {
            c.stop();
        }
        for off in offs {
            off();
        }
        self.directory.stop();
        self.feed.borrow_mut().stop();
    }
}

impl ReplayTap for ReplayService {
    fn peer_log(&self, from: &str, d: &LogBatch) {
        if self.s.borrow().stopped {
            return;
        }
        if self.feed.borrow().watched().is_some_and(|m| m.run_id == d.run_id) {
            self.feed.borrow_mut().add(from, &d.run_id, &d.batch);
            if self.feed.borrow().finished() {
                self.save_spectated();
            }
            return;
        }
        self.recording();
        let next = {
            let mut s = self.s.borrow_mut();
            let Some(rec) = s.rec.as_mut().filter(|r| r.started.run_id == d.run_id) else { return };
            let (own, chk_sent) = (from == rec.me, rec.chk_sent);
            let Some(log) = rec.log(from) else { return };
            log.add(&d.batch);
            // A crash rejoiner's own log from before the reload comes back in the host's catch-up.
            (own && !chk_sent && log.ended().is_some(), rec.finished)
        };
        match next {
            (true, _) => self.finish_own(),
            (false, true) => self.schedule_resave(),
            _ => {}
        }
    }

    fn catch_up(&self, run_id: &str, send: CatchUpSend) {
        let mut queue = VecDeque::new();
        {
            let s = self.s.borrow();
            let Some(rec) = s.rec.as_ref().filter(|r| r.started.run_id == run_id) else { return };
            for log in &rec.logs {
                for batch in chunk_events(&log.events()) {
                    queue.push_back((log.id.clone(), LogBatch { run_id: run_id.to_owned(), batch }));
                }
            }
        }
        if queue.is_empty() {
            return;
        }
        let job = Rc::new(CatchUp {
            queue: RefCell::new(queue),
            budget: Cell::new(CATCHUP_BURST),
            send: RefCell::new(send),
            cancel: Cell::new(None),
        });
        if job.pump() {
            return;
        }
        let weak = self.weak.clone();
        let tick = job.clone();
        let cancel = self.sched.every(
            f64::from(1000) / f64::from(CATCHUP_PER_SEC),
            Box::new(move || {
                tick.budget.set((tick.budget.get() + 1).min(CATCHUP_BURST));
                if tick.pump() {
                    if let Some(service) = weak.upgrade() {
                        service.s.borrow_mut().catch_ups.retain(|c| !Rc::ptr_eq(c, &tick));
                    }
                    tick.stop();
                }
            }),
        );
        job.cancel.set(Some(cancel));
        self.s.borrow_mut().catch_ups.push(job);
    }

    fn log_length(&self, run_id: &str, id: &str) -> Option<u32> {
        let s = self.s.borrow();
        let rec = s.rec.as_ref().filter(|r| r.started.run_id == run_id)?;
        rec.logs.iter().find(|l| l.id == id).map(|l| l.contiguous as u32)
    }

    fn spectate(&self, m: &StartedMatch) {
        if self.s.borrow().stopped {
            return;
        }
        if self.feed.borrow().watched().is_some_and(|w| w.run_id != m.run_id) {
            self.save_spectated();
        }
        self.feed.borrow_mut().start(m);
    }
}
