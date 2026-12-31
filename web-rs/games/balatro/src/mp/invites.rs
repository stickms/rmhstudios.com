//! Lobby invites through the hub (`mp/invites.ts`): one at a time, since the hub only answers with an error, and a
//! small inbox of what arrived.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::seams::{Cancel, HubLike, HubStatus, Scheduler};
use crate::net::events::{C2S, HubErrorCode, Invite, Invited as HubInvited, S2C};

pub use crate::engine::entry::Invited as InviteOutcome;

pub const INVITE_SETTLE_MS: f64 = 2_500.0;
pub const INBOX_MAX: usize = 8;
/// An invite older than this is dropped from the inbox.
pub const INBOX_TTL_MS: f64 = 600_000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ReceivedInvite {
    pub code: String,
    pub from_user_id: String,
    pub from_name: String,
    pub at: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InviterState {
    /// User id to the last outcome, for the lobby `code`.
    pub sent: Vec<(String, InviteOutcome)>,
    pub code: Option<String>,
    pub inbox: Vec<ReceivedInvite>,
}

type Resolve = Box<dyn FnOnce(InviteOutcome)>;

struct Job {
    code: String,
    to_user_id: String,
    resolve: Resolve,
}

fn outcome_for(code: HubErrorCode) -> InviteOutcome {
    match code {
        HubErrorCode::Invalid => InviteOutcome::NotFriends,
        HubErrorCode::NotFound => InviteOutcome::NotFound,
        HubErrorCode::RateLimited => InviteOutcome::RateLimited,
        HubErrorCode::AuthRequired => InviteOutcome::AuthRequired,
        _ => InviteOutcome::Failed,
    }
}

fn put(sent: &mut Vec<(String, InviteOutcome)>, user: &str, outcome: InviteOutcome) {
    match sent.iter_mut().find(|e| e.0 == user) {
        Some(e) => e.1 = outcome,
        None => sent.push((user.to_owned(), outcome)),
    }
}

type Listener = Rc<dyn Fn(&InviterState)>;

pub struct Inviter {
    me: Weak<Inviter>,
    hub: Rc<dyn HubLike>,
    sched: Rc<dyn Scheduler>,
    state: RefCell<InviterState>,
    listeners: RefCell<Vec<(u32, Listener)>>,
    ids: Cell<u32>,
    offs: RefCell<Vec<Cancel>>,
    jobs: RefCell<VecDeque<Job>>,
    current: RefCell<Option<(Job, Cancel)>>,
    stopped: Cell<bool>,
}

impl Inviter {
    pub fn new(hub: Rc<dyn HubLike>, sched: Rc<dyn Scheduler>) -> Rc<Self> {
        let this = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            hub,
            sched,
            state: RefCell::default(),
            listeners: RefCell::default(),
            ids: Cell::new(0),
            offs: RefCell::default(),
            jobs: RefCell::default(),
            current: RefCell::default(),
            stopped: Cell::new(false),
        });
        let weak = this.me.clone();
        let error = this.hub.on(
            "balatro:p2p:error",
            Rc::new(move |msg| {
                let (Some(me), S2C::Error(d)) = (weak.upgrade(), msg) else { return };
                if d.event == "balatro:invite" && me.current.borrow().is_some() {
                    me.finish(outcome_for(d.code));
                }
            }),
        );
        let weak = this.me.clone();
        let invited = this.hub.on(
            "balatro:invited",
            Rc::new(move |msg| {
                if let (Some(me), S2C::Invited(d)) = (weak.upgrade(), msg) {
                    me.receive(d);
                }
            }),
        );
        this.offs.borrow_mut().extend([error, invited]);
        this
    }

    pub fn state(&self) -> InviterState {
        self.state.borrow().clone()
    }

    /// Hears every change until the returned function is called.
    pub fn subscribe(&self, f: Rc<dyn Fn(&InviterState)>) -> Cancel {
        let id = self.ids.replace(self.ids.get() + 1);
        self.listeners.borrow_mut().push((id, f));
        let me = self.me.clone();
        Box::new(move || {
            if let Some(me) = me.upgrade() {
                me.listeners.borrow_mut().retain(|l| l.0 != id);
            }
        })
    }

    fn set(&self, change: impl FnOnce(&mut InviterState)) {
        let state = {
            let mut state = self.state.borrow_mut();
            change(&mut state);
            state.clone()
        };
        let listeners: Vec<Listener> = self.listeners.borrow().iter().map(|l| l.1.clone()).collect();
        for f in listeners {
            f(&state);
        }
    }

    pub fn invite(&self, code: &str, to_user_id: &str, done: Box<dyn FnOnce(InviteOutcome)>) {
        if self.stopped.get() {
            return done(InviteOutcome::Failed);
        }
        if self.hub.status() != HubStatus::Connected {
            return done(InviteOutcome::Offline);
        }
        self.set(|s| {
            if s.code.as_deref() != Some(code) {
                s.sent.clear();
            }
            s.code = Some(code.to_owned());
            put(&mut s.sent, to_user_id, InviteOutcome::Sending);
        });
        self.jobs.borrow_mut().push_back(Job {
            code: code.to_owned(),
            to_user_id: to_user_id.to_owned(),
            resolve: done,
        });
        self.pump();
    }

    fn pump(&self) {
        if self.current.borrow().is_some() || self.stopped.get() {
            return;
        }
        let Some(job) = self.jobs.borrow_mut().pop_front() else { return };
        self.hub.emit(C2S::Invite(Invite { code: job.code.clone(), to_user_id: job.to_user_id.clone() }));
        let me = self.me.clone();
        let settle = self.sched.after(
            INVITE_SETTLE_MS,
            Box::new(move || {
                if let Some(me) = me.upgrade() {
                    me.finish(InviteOutcome::Sent);
                }
            }),
        );
        self.current.replace(Some((job, settle)));
    }

    fn finish(&self, outcome: InviteOutcome) {
        let Some((job, settle)) = self.current.take() else { return };
        settle();
        if self.state.borrow().code.as_deref() == Some(job.code.as_str()) {
            self.set(|s| put(&mut s.sent, &job.to_user_id, outcome));
        }
        (job.resolve)(outcome);
        self.pump();
    }

    fn receive(&self, d: &HubInvited) {
        let now = self.sched.now();
        self.set(|s| {
            s.inbox.retain(|i| i.code != d.code && now - i.at < INBOX_TTL_MS);
            s.inbox.insert(
                0,
                ReceivedInvite {
                    code: d.code.clone(),
                    from_user_id: d.from_user_id.clone(),
                    from_name: d.from_name.clone(),
                    at: now,
                },
            );
            s.inbox.truncate(INBOX_MAX);
        });
    }

    /// Forgets an invite (accepted or dismissed).
    pub fn dismiss(&self, code: &str) {
        self.set(|s| s.inbox.retain(|i| i.code != code));
    }

    pub fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        for off in self.offs.take() {
            off();
        }
        let mut pending: Vec<Job> = Vec::new();
        if let Some((job, settle)) = self.current.take() {
            settle();
            pending.push(job);
        }
        pending.extend(self.jobs.take());
        for job in pending {
            (job.resolve)(InviteOutcome::Failed);
        }
        self.listeners.borrow_mut().clear();
    }
}

/* ─── The page-wide registry (the toolbar lives outside the runtime) ─────── */

type Registry = Rc<dyn Fn()>;

thread_local! {
    static ACTIVE: RefCell<Option<Rc<Inviter>>> = const { RefCell::new(None) };
    static REGISTRY: RefCell<Vec<(u32, Registry)>> = const { RefCell::new(Vec::new()) };
    static REGISTRY_IDS: Cell<u32> = const { Cell::new(0) };
}

pub fn set_active_inviter(inviter: Option<Rc<Inviter>>) {
    ACTIVE.with(|a| *a.borrow_mut() = inviter);
    let listeners: Vec<Registry> = REGISTRY.with(|r| r.borrow().iter().map(|l| l.1.clone()).collect());
    for f in listeners {
        f();
    }
}

pub fn active_inviter() -> Option<Rc<Inviter>> {
    ACTIVE.with(|a| a.borrow().clone())
}

pub fn subscribe_active_inviter(f: Rc<dyn Fn()>) -> Cancel {
    let id = REGISTRY_IDS.with(|i| i.replace(i.get() + 1));
    REGISTRY.with(|r| r.borrow_mut().push((id, f)));
    Box::new(move || REGISTRY.with(|r| r.borrow_mut().retain(|l| l.0 != id)))
}

/// Invites a friend into `code` through the running session (or `Offline` without one).
pub fn invite_friend(code: &str, to_user_id: &str, done: Box<dyn FnOnce(InviteOutcome)>) {
    match active_inviter() {
        Some(active) => active.invite(code, to_user_id, done),
        None => done(InviteOutcome::Offline),
    }
}
