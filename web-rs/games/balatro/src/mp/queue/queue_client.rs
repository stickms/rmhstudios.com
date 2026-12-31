//! The casual queue as one player sees it (`queue-client.ts`): the view Lua draws, and the intents as hub events.

use std::cell::RefCell;
use std::rc::Rc;

use super::super::bridge_protocol::QueueViewState;
use super::super::seams::{Cancel, HubLike, HubStatus};
use super::super::types::{QueueMode, name_of};
use crate::net::events::{C2S, PartyQueue, QueueJoin, QueueRole, QueueState, QueueStatus, S2C};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QueueView {
    pub state: QueueViewState,
    pub queue_mode: QueueMode,
    pub waiting: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QueueMatched {
    pub queue_mode: QueueMode,
    pub role: QueueRole,
    /// The casual room's code (members, once the host made it).
    pub code: Option<String>,
    /// Players matched together, the host included.
    pub waiting: i64,
}

pub struct QueueClientDeps {
    pub hub: Rc<dyn HubLike>,
    pub content_hash: String,
    pub on_view: Box<dyn Fn(&QueueView)>,
    pub on_matched: Box<dyn Fn(QueueMatched)>,
    /// A refusal (`seat-held`, `not-host`, `full`, `offline`, ...) for Lua's `lobby_error`.
    pub on_error: Box<dyn Fn(&str)>,
}

struct State {
    view: QueueView,
    stopped: bool,
    offs: Vec<Cancel>,
}

pub struct QueueClient {
    deps: QueueClientDeps,
    s: RefCell<State>,
}

impl QueueClient {
    pub fn new(deps: QueueClientDeps) -> Rc<Self> {
        let view = QueueView { state: QueueViewState::Idle, queue_mode: QueueMode::PvpNemesis, waiting: None };
        let client = Rc::new(Self { deps, s: RefCell::new(State { view, stopped: false, offs: Vec::new() }) });
        let hub = client.deps.hub.clone();
        let weak = Rc::downgrade(&client);
        let status = hub.on(
            "balatro:queue:status",
            Rc::new({
                let weak = weak.clone();
                move |m: &S2C| {
                    if let (Some(c), S2C::QueueStatus(d)) = (weak.upgrade(), m) {
                        c.on_status(d);
                    }
                }
            }),
        );
        let errors = hub.on(
            "balatro:p2p:error",
            Rc::new({
                let weak = weak.clone();
                move |m: &S2C| {
                    let (Some(c), S2C::Error(d)) = (weak.upgrade(), m) else { return };
                    let ours = ["balatro:queue:join", "balatro:queue:leave", "balatro:party:queue"];
                    if !ours.contains(&d.event.as_str()) {
                        return;
                    }
                    c.end_search();
                    (c.deps.on_error)(&name_of(&d.code));
                }
            }),
        );
        let hub_status = hub.on_status(Rc::new(move |status, _, _| {
            // The hub drops a ticket with its socket: the search is over.
            let Some(c) = weak.upgrade() else { return };
            if status != HubStatus::Connected && c.is_queued() {
                c.end_search();
                (c.deps.on_error)("offline");
            }
        }));
        client.s.borrow_mut().offs = vec![status, errors, hub_status];
        client
    }

    pub fn view(&self) -> QueueView {
        self.s.borrow().view
    }

    /// Searching (PR-05: Practice refuses to start meanwhile).
    pub fn is_queued(&self) -> bool {
        self.s.borrow().view.state == QueueViewState::Searching
    }

    pub fn find(&self, queue_mode: QueueMode) -> bool {
        if !self.ready() {
            return false;
        }
        let content_hash = self.deps.content_hash.clone();
        self.deps.hub.emit(C2S::QueueJoin(QueueJoin { queue_mode, content_hash, party_code: None }));
        self.searching(queue_mode);
        true
    }

    /// The party host queues its party (`code` is its party room).
    pub fn find_party(&self, code: &str, queue_mode: QueueMode) -> bool {
        if !self.ready() {
            return false;
        }
        self.deps.hub.emit(C2S::PartyQueue(PartyQueue { code: code.to_owned(), queue_mode }));
        self.searching(queue_mode);
        true
    }

    pub fn cancel(&self) {
        if self.s.borrow().stopped {
            return;
        }
        self.deps.hub.emit(C2S::QueueLeave);
        self.end_search();
    }

    /// Back to idle (the match lobby took over, or the player left it).
    pub fn reset(&self) {
        let v = self.view();
        if v.state != QueueViewState::Idle {
            self.set_view(QueueView { state: QueueViewState::Idle, queue_mode: v.queue_mode, waiting: None });
        }
    }

    pub fn stop(&self) {
        if self.s.borrow().stopped {
            return;
        }
        if self.is_queued() {
            self.deps.hub.emit(C2S::QueueLeave);
        }
        let offs = {
            let mut s = self.s.borrow_mut();
            s.stopped = true;
            std::mem::take(&mut s.offs)
        };
        for off in offs {
            off();
        }
    }

    fn ready(&self) -> bool {
        if self.s.borrow().stopped {
            return false;
        }
        if self.deps.hub.status() != HubStatus::Connected {
            (self.deps.on_error)("offline");
            return false;
        }
        true
    }

    fn searching(&self, queue_mode: QueueMode) {
        self.set_view(QueueView { state: QueueViewState::Searching, queue_mode, waiting: None });
    }

    fn end_search(&self) {
        let v = self.view();
        if v.state == QueueViewState::Searching {
            self.set_view(QueueView { state: QueueViewState::Cancelled, queue_mode: v.queue_mode, waiting: None });
        }
    }

    fn on_status(&self, d: &QueueStatus) {
        if self.s.borrow().stopped {
            return;
        }
        let queue_mode = d.queue_mode;
        match d.state {
            // A party member learns of the search from the hub alone (its host queued).
            QueueState::Searching => {
                self.set_view(QueueView { state: QueueViewState::Searching, queue_mode, waiting: d.waiting });
            }
            QueueState::Cancelled => {
                self.set_view(QueueView { state: QueueViewState::Cancelled, queue_mode, waiting: None });
            }
            QueueState::Matched => {
                let waiting = d.waiting.unwrap_or(2);
                self.set_view(QueueView { state: QueueViewState::Matched, queue_mode, waiting: Some(waiting) });
                (self.deps.on_matched)(QueueMatched {
                    queue_mode,
                    role: d.role.unwrap_or(QueueRole::Member),
                    code: d.code.clone().filter(|c| !c.is_empty()),
                    waiting,
                });
            }
        }
    }

    fn set_view(&self, v: QueueView) {
        let same = std::mem::replace(&mut self.s.borrow_mut().view, v) == v;
        if !same {
            (self.deps.on_view)(&v);
        }
    }
}
