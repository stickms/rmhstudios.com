//! Keeps the session's hub emits in the order the player acted (`lobby/hub-gate.ts`): a host's deliberate leave is sent
//! late, so what the player does meanwhile waits for it.

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::seams::{Cancel, HubAccount, HubLike, HubStatus, OnS2c, OnStatus, Scheduler};
use crate::net::events::C2S;

pub struct HubGate {
    me: Weak<HubGate>,
    inner: Rc<dyn HubLike>,
    sched: Rc<dyn Scheduler>,
    holds: Cell<u32>,
    queue: RefCell<VecDeque<C2S>>,
}

impl HubGate {
    pub fn new(inner: Rc<dyn HubLike>, sched: Rc<dyn Scheduler>) -> Rc<Self> {
        Rc::new_cyclic(|me| Self { me: me.clone(), inner, sched, holds: Cell::new(0), queue: RefCell::default() })
    }

    /// True while a deferred send is pending.
    pub fn holding(&self) -> bool {
        self.holds.get() > 0
    }

    /// Runs `send` on the inner hub after `ms`, holding every later emit until it has run.
    pub fn after(&self, ms: f64, send: Box<dyn FnOnce(&dyn HubLike)>) {
        self.holds.set(self.holds.get() + 1);
        let me = self.me.clone();
        let inner = self.inner.clone();
        drop(self.sched.after(
            ms,
            Box::new(move || {
                send(&*inner);
                let Some(me) = me.upgrade() else { return };
                me.holds.set(me.holds.get() - 1);
                while me.holds.get() == 0 {
                    let next = me.queue.borrow_mut().pop_front();
                    let Some(next) = next else { break };
                    me.inner.emit(next);
                }
            }),
        ));
    }
}

impl HubLike for HubGate {
    fn status(&self) -> HubStatus {
        self.inner.status()
    }
    fn emit(&self, msg: C2S) {
        if self.holding() {
            self.queue.borrow_mut().push_back(msg);
        } else {
            self.inner.emit(msg);
        }
    }
    fn on(&self, event: &'static str, f: OnS2c) -> Cancel {
        self.inner.on(event, f)
    }
    fn on_status(&self, f: OnStatus) -> Cancel {
        self.inner.on_status(f)
    }
    fn account(&self, done: Box<dyn FnOnce(Option<HubAccount>)>) {
        self.inner.account(done);
    }
    fn destroy(&self) {
        self.inner.destroy();
    }
}
