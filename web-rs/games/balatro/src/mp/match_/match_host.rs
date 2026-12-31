//! The host's referee driver (`match/match-host.ts`): feeds the pure `ref_step`, numbers its outcomes with the host
//! sequence `hs`, coalesces checkpoints and ticks at `wake_at`.

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::super::referee::referee::{RefState, ref_create, ref_step};
use super::super::seams::{Cancel, Scheduler};
use super::super::types::{GameEvent, Id, RefCheckpoint, RefInput, RefMsg, RefPresence, StartedMatch};
use super::super::value::Record;

pub const CHECKPOINT_COALESCE_MS: f64 = 250.0;

pub struct RefereeDriverOptions {
    pub sched: Rc<dyn Scheduler>,
    pub match_: StartedMatch,
    /// One numbered outcome to deliver (`to` is `*` or a player id).
    pub emit: Box<dyn Fn(&str, &RefMsg, u64)>,
    /// A coalesced checkpoint to broadcast.
    pub checkpoint: Box<dyn Fn(&RefCheckpoint)>,
    /// The match ended (first time only).
    pub on_over: Box<dyn Fn(&RefMsg)>,
    /// A unanimous seed vote changed the seed.
    pub on_reseed: Box<dyn Fn(&str)>,
    /// A successor passes its highest seen plus a margin.
    pub first_hs: u64,
}

pub struct RefereeDriver {
    me: Weak<RefereeDriver>,
    o: RefereeDriverOptions,
    state: RefCell<Option<Rc<RefState>>>,
    pub hs: Cell<u64>,
    latest: RefCell<Option<RefCheckpoint>>,
    over: RefCell<Option<RefMsg>>,
    cancel_tick: RefCell<Option<Cancel>>,
    cancel_cp: RefCell<Option<Cancel>>,
    cp_dirty: Cell<bool>,
    last_cp_at: Cell<f64>,
    stopped: Cell<bool>,
    running: Cell<bool>,
    queue: RefCell<VecDeque<RefInput>>,
}

impl RefereeDriver {
    pub fn new(o: RefereeDriverOptions) -> Rc<Self> {
        let hs = o.first_hs;
        Rc::new_cyclic(|me| Self {
            me: me.clone(),
            o,
            state: RefCell::default(),
            hs: Cell::new(hs),
            latest: RefCell::default(),
            over: RefCell::default(),
            cancel_tick: RefCell::default(),
            cancel_cp: RefCell::default(),
            cp_dirty: Cell::new(false),
            last_cp_at: Cell::new(f64::NEG_INFINITY),
            stopped: Cell::new(false),
            running: Cell::new(false),
            queue: RefCell::default(),
        })
    }

    pub fn state(&self) -> Option<Rc<RefState>> {
        self.state.borrow().clone()
    }

    pub fn match_started_at(&self) -> f64 {
        self.o.match_.started_at
    }

    pub fn latest(&self) -> Option<RefCheckpoint> {
        self.latest.borrow().clone()
    }

    pub fn is_over(&self) -> bool {
        self.over.borrow().is_some()
    }

    /// A new match: `rng_seed` from the host's CSPRNG.
    pub fn reset(&self, rng_seed: i64) {
        self.run(None, RefInput::Reset { at: self.o.sched.now(), started: Box::new(self.o.match_.clone()), rng_seed });
    }

    /// Takeover from a checkpoint; `present` is who is connected right now.
    pub fn restore(&self, checkpoint: RefCheckpoint, present: Vec<Id>) {
        let state = Rc::new(ref_create(&self.o.match_));
        self.run(Some(state), RefInput::Restore { at: self.o.sched.now(), checkpoint: Box::new(checkpoint), present });
    }

    pub fn event(&self, from: &str, e: GameEvent) {
        if self.state.borrow().is_some() {
            self.run(self.state(), RefInput::Event { at: self.o.sched.now(), from: from.to_owned(), e });
        }
    }

    pub fn presence(&self, id: &str, status: RefPresence) {
        if self.state.borrow().is_some() {
            self.run(self.state(), RefInput::Presence { at: self.o.sched.now(), id: id.to_owned(), status });
        }
    }

    /// Steps are serialised: an outcome handled on loopback may produce another input while a step's outputs are still
    /// being delivered; that input waits.
    fn run(&self, state: Option<Rc<RefState>>, input: RefInput) {
        if self.stopped.get() {
            return;
        }
        if self.running.get() {
            self.queue.borrow_mut().push_back(input);
            return;
        }
        self.running.set(true);
        self.step(state, &input);
        while !self.stopped.get() {
            let next = self.queue.borrow_mut().pop_front();
            let Some(next) = next else { break };
            // Re-read the state when it runs: the step before replaces it.
            self.step(self.state(), &next);
        }
        self.running.set(false);
        self.queue.borrow_mut().clear();
    }

    fn step(&self, state: Option<Rc<RefState>>, input: &RefInput) {
        if self.stopped.get() || (state.is_none() && !matches!(input, RefInput::Reset { .. })) {
            return;
        }
        let Some(step) = ref_step(state.as_deref(), input) else { return };
        self.state.replace(Some(Rc::new(step.state)));
        for out in &step.out {
            self.hs.set(self.hs.get() + 1);
            if let RefMsg::Reseed { seed } = &out.msg {
                (self.o.on_reseed)(seed.as_str());
            }
            (self.o.emit)(&out.to, &out.msg, self.hs.get());
        }
        if let Some(cp) = step.checkpoint {
            self.latest.replace(Some(cp));
            self.schedule_checkpoint();
        }
        if let Some(over) = step.over
            && self.over.borrow().is_none()
        {
            self.over.replace(Some(over.clone()));
            (self.o.on_over)(&over);
        }
        self.schedule_tick(step.wake_at);
    }

    fn schedule_tick(&self, wake_at: Option<f64>) {
        if let Some(cancel) = self.cancel_tick.take() {
            cancel();
        }
        let Some(wake_at) = wake_at.filter(|_| !self.stopped.get()) else { return };
        let delay = (wake_at - self.o.sched.now()).max(0.0);
        let me = self.me.clone();
        let cancel = self.o.sched.after(
            delay,
            Box::new(move || {
                let Some(me) = me.upgrade() else { return };
                me.cancel_tick.take();
                if me.state.borrow().is_some() {
                    me.run(me.state(), RefInput::Tick { at: wake_at.max(me.o.sched.now()) });
                }
            }),
        );
        self.cancel_tick.replace(Some(cancel));
    }

    fn schedule_checkpoint(&self) {
        self.cp_dirty.set(true);
        if self.cancel_cp.borrow().is_some() {
            return;
        }
        let wait = (self.last_cp_at.get() + CHECKPOINT_COALESCE_MS - self.o.sched.mono()).max(0.0);
        if wait == 0.0 {
            self.flush();
            return;
        }
        let me = self.me.clone();
        let cancel = self.o.sched.after(
            wait,
            Box::new(move || {
                let Some(me) = me.upgrade() else { return };
                me.cancel_cp.take();
                me.flush();
            }),
        );
        self.cancel_cp.replace(Some(cancel));
    }

    /// Broadcasts the pending checkpoint now.
    pub fn flush(&self) {
        if let Some(cancel) = self.cancel_cp.take() {
            cancel();
        }
        let Some(cp) = self.latest().filter(|_| self.cp_dirty.get()) else { return };
        self.cp_dirty.set(false);
        self.last_cp_at.set(self.o.sched.mono());
        (self.o.checkpoint)(&cp);
    }

    /// Lives per player from the referee's state.
    pub fn lives(&self) -> Record<u64> {
        self.state()
            .map_or_else(Record::new, |s| s.cp.players.iter().map(|(id, p)| (id.clone(), u64::from(p.lives))).collect())
    }

    /// The highest ante any player reported.
    pub fn ante(&self) -> Option<u64> {
        self.state()?.cp.players.values().map(|p| p.ante).max()
    }

    pub fn stop(&self) {
        self.stopped.set(true);
        if let Some(cancel) = self.cancel_tick.take() {
            cancel();
        }
        if let Some(cancel) = self.cancel_cp.take() {
            cancel();
        }
    }
}
