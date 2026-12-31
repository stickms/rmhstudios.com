//! Casual matchmaking, party queueing and invites on a session runtime (`queue/attach.ts`): `ui_queue`,
//! `ui_party_queue` and `ui_queue_counts`; the casual lobby once matched; "Return to lobby" for the party last queued
//! with; no Practice while searching; the invite toast.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::{J2L, L2J, QueueOp};
use super::super::invites::{Inviter, set_active_inviter};
use super::super::lobby::context::{HostIntent, RoleKind, RoleRef};
use super::super::lobby::lobby_host::{self, LEAVE_DRAIN_MS, LobbyHost, SetupInput};
use super::super::lobby::runtime::MpRuntime;
use super::super::seams::Cancel;
use super::super::setup::host_driver::SetupInputKind;
use super::super::types::{LobbyKind, LobbyState, PlayerRole, SetupView};
use super::super::value::{Record, Value};
use super::casual::*;
use super::party::{PartyMemory, party_queue_block, remember_party};
use super::queue_client::{QueueClient, QueueClientDeps, QueueMatched};
use crate::net::events::{C2S, QueueRole, S2C};

/// The old role's delayed hub `leave` must reach the hub before the new role's first event.
pub const ROLE_SWITCH_MS: f64 = LEAVE_DRAIN_MS + 200.0;

/// "Return to lobby": a member's join can reach the hub before the old host has re-claimed the code. It joins again, at
/// most this often, `RETURN_RETRY_MS` times the attempt apart, before the error reaches Lua.
pub const RETURN_RETRY_MAX: u32 = 5;
pub const RETURN_RETRY_MS: f64 = 500.0;

struct HostSeat(Rc<LobbyHost>);

impl CasualLobbyHost for HostSeat {
    fn lobby(&self) -> Option<LobbyState> {
        super::super::lobby::context::Role::lobby(&*self.0)
    }
    fn set_on_setup_input(&self, f: Option<OnSetupInput>) {
        self.0.set_on_setup_input(f.map(|f| {
            let g: Rc<dyn Fn(SetupInput)> = Rc::new(move |i: SetupInput| {
                let kind = match i.kind {
                    lobby_host::SetupInputKind::Vote => SetupInputKind::Vote,
                    lobby_host::SetupInputKind::Draft => SetupInputKind::Draft,
                };
                f(&i.from, kind, &i.step_id, &i.value);
            });
            g
        }));
    }
    fn publish_setup(&self, view: Option<SetupView>) {
        self.0.publish_setup(view);
    }
    fn set_option(&self, key: &str, value: Value) {
        self.intent(HostIntent::SetOption { key: key.to_owned(), value });
    }
    fn set_deck(&self, deck: &str, stake: u32) {
        self.intent(HostIntent::SetDeck { deck: deck.to_owned(), stake, mp_stake: None, challenge: None });
    }
    fn start_match(&self) {
        self.intent(HostIntent::Start);
    }
}

impl HostSeat {
    fn intent(&self, i: HostIntent) {
        super::super::lobby::context::Role::host_intent(&*self.0, i);
    }
}

/// The party code a "Return to lobby" member is joining, and how often it retried.
struct Returning {
    code: String,
    attempts: Cell<u32>,
}

struct Inner {
    me: Weak<Inner>,
    runtime: Rc<MpRuntime>,
    queue: RefCell<Option<Rc<QueueClient>>>,
    inviter: Rc<Inviter>,
    casual: RefCell<Option<Rc<CasualHost>>>,
    cancel_ready: RefCell<Option<Cancel>>,
    cancel_switch: RefCell<Option<Cancel>>,
    cancel_retry: RefCell<Option<Cancel>>,
    returning: RefCell<Option<Rc<Returning>>>,
    /// When the last role left here has surely had its hub `leave` delivered.
    quiet_at: Cell<f64>,
    detached: Cell<bool>,
    party: RefCell<Option<PartyMemory>>,
    offs: RefCell<Vec<Cancel>>,
}

fn cancel(slot: &RefCell<Option<Cancel>>) {
    let c = slot.borrow_mut().take();
    if let Some(c) = c {
        c();
    }
}

impl Inner {
    fn queue(&self) -> Option<Rc<QueueClient>> {
        self.queue.borrow().clone()
    }

    fn is_queued(&self) -> bool {
        self.queue().is_some_and(|q| q.is_queued())
    }

    fn now(&self) -> f64 {
        self.runtime.deps.sched.now()
    }

    fn send(&self, msg: J2L) {
        self.runtime.deps.bridge.send(&msg);
    }

    fn error(&self, code: &str) {
        self.send(J2L::LobbyError { code: code.chars().take(32).collect() });
    }

    fn reset_queue(&self) {
        if let Some(q) = self.queue() {
            q.reset();
        }
    }

    fn stop_returning(&self) {
        cancel(&self.cancel_retry);
        self.returning.borrow_mut().take();
    }

    fn stop_casual(&self) {
        let casual = self.casual.borrow_mut().take();
        if let Some(casual) = casual {
            casual.stop();
        }
        cancel(&self.cancel_ready);
    }

    /// Leaves whatever role runs (a party lobby) now; the next role waits for `quiet_at`.
    fn leave_role(&self) {
        let Some(old) = self.runtime.role() else { return };
        let host = old.kind() == RoleKind::Host;
        old.leave();
        old.stop();
        if host {
            self.quiet_at.set(self.quiet_at.get().max(self.now() + ROLE_SWITCH_MS));
        }
    }

    /// Leaves the old role, then runs `next` once the hub has seen the leave.
    fn switch_role(&self, next: impl FnOnce(Rc<Inner>) + 'static) {
        cancel(&self.cancel_switch);
        self.stop_casual();
        self.leave_role();
        let wait = self.quiet_at.get() - self.now();
        if wait <= 0.0 {
            if let Some(me) = self.me.upgrade() {
                next(me);
            }
            return;
        }
        let weak = self.me.clone();
        let timer = self.runtime.deps.sched.after(
            wait,
            Box::new(move || {
                let Some(me) = weak.upgrade() else { return };
                me.cancel_switch.borrow_mut().take();
                if !me.detached.get() {
                    next(me);
                }
            }),
        );
        self.cancel_switch.replace(Some(timer));
    }

    /// Remembers the party lobby on screen; its host also keeps the hub token for the reclaim.
    fn remember(&self, lobby: &LobbyState) {
        let token = self.runtime.host().and_then(|h| h.host_token());
        let keep = self.party.borrow().as_ref().filter(|p| p.code == lobby.code).and_then(|p| p.token.clone());
        let memory = remember_party(lobby, self.now(), token.or(keep));
        self.party.replace(Some(memory));
    }

    fn on_matched(&self, m: QueueMatched) {
        let lobby = self.runtime.role().and_then(|r| r.lobby());
        if let Some(lobby) = lobby.filter(|l| l.kind == LobbyKind::Party)
            && self.runtime.me().is_some()
        {
            self.remember(&lobby);
        }
        if m.role == QueueRole::Host {
            let (queue_mode, waiting) = (m.queue_mode, m.waiting);
            self.switch_role(move |me| {
                let Some(host) = me.runtime.create_lobby(queue_mode, LobbyKind::Casual, None) else { return };
                me.reset_queue();
                me.run_casual(host, waiting);
            });
            return;
        }
        let Some(code) = m.code else {
            // The host is still opening the room. A party lobby is over now (the hub closed it).
            self.stop_casual();
            self.leave_role();
            return;
        };
        self.switch_role(move |me| {
            if me.runtime.join_code(&code, PlayerRole::Player, None).is_none() {
                return;
            }
            me.reset_queue();
            let runtime = me.runtime.clone();
            let ready = auto_ready(
                me.runtime.deps.sched.clone(),
                Box::new(move || match runtime.role() {
                    Some(r @ RoleRef::Member(_)) if r.code().as_deref() == Some(&code) => {
                        r.ready(true);
                        true
                    }
                    _ => false,
                }),
            );
            me.cancel_ready.replace(Some(ready));
        });
    }

    fn run_casual(self: &Rc<Self>, host: Rc<LobbyHost>, waiting: i64) {
        let random = self.runtime.deps.random_int.clone();
        let log = self.runtime.deps.log.clone();
        let weak = Rc::downgrade(self);
        let casual = CasualHost::new(
            Rc::new(HostSeat(host)),
            CasualHostDeps {
                sched: self.runtime.deps.sched.clone(),
                random_int: Rc::new(move || random() as u32),
                log: Box::new(move |msg| log(msg, false)),
                on_end: Box::new(move |why| {
                    let Some(me) = weak.upgrade() else { return };
                    if why == CasualEnd::NoPlayers {
                        me.error("no-players");
                    }
                    me.casual.borrow_mut().take();
                }),
            },
            waiting,
        );
        self.casual.replace(Some(Rc::new(casual)));
    }

    fn on_lua(&self, msg: &L2J) {
        let runtime = &self.runtime;
        let Some(queue) = self.queue() else { return };
        match msg {
            L2J::UiQueue { op: QueueOp::Leave, .. } => queue.cancel(),
            L2J::UiQueue { op: QueueOp::Join, queue_mode } => {
                if runtime.me().is_none() {
                    return self.error("auth-required");
                }
                if runtime.in_practice() {
                    return self.error("practice");
                }
                if runtime.role().is_some() {
                    return self.error("in-lobby");
                }
                queue.find(*queue_mode);
            }
            L2J::UiPartyQueue { queue_mode } => {
                let Some(me) = runtime.me() else { return self.error("auth-required") };
                let lobby = runtime.host().and_then(|h| super::super::lobby::context::Role::lobby(&*h));
                let block = party_queue_block(lobby.as_ref(), &me);
                let Some(lobby) = lobby.filter(|_| block.is_none()) else {
                    let why = block.map_or("not-party", |b| b.as_str());
                    return self.error(&["party-", why].concat());
                };
                self.remember(&lobby);
                queue.find_party(&lobby.code, *queue_mode);
            }
            // A lobby left on purpose ends the casual controller (and any search with it).
            L2J::UiLeave {} => {
                self.stop_returning();
                self.stop_casual();
                cancel(&self.cancel_switch);
                if queue.is_queued() {
                    queue.cancel();
                }
            }
            // Find Game's live counts, asked while the page is open.
            L2J::UiQueueCounts {} => {
                let hub = &runtime.deps.hub;
                if hub.status() == super::super::seams::HubStatus::Connected {
                    hub.emit(C2S::QueueCounts);
                }
            }
            _ => {}
        }
    }

    /// The old party host re-hosts its party code; everyone else joins it. Both leave the match lobby first.
    fn join_hook(&self, code: &str) -> bool {
        if self.returning.borrow().as_ref().is_some_and(|r| r.code != code) {
            self.stop_returning();
        }
        let Some(p) = self.party.borrow().clone() else { return false };
        let Some(me) = self.runtime.me().filter(|_| p.code == code) else { return false };
        if self.runtime.role().is_some_and(|r| r.code().as_deref() == Some(code)) {
            return true;
        }
        if let Some(q) = self.queue().filter(|q| q.is_queued()) {
            q.cancel();
        }
        let code = code.to_owned();
        match p.token.filter(|t| p.host_id == me && !t.is_empty()) {
            Some(token) => {
                let queue_mode = p.queue_mode;
                self.switch_role(move |me| {
                    if me.runtime.create_lobby(queue_mode, LobbyKind::Party, Some((code, token))).is_some() {
                        me.reset_queue();
                    }
                });
            }
            None => {
                self.stop_returning();
                self.returning.replace(Some(Rc::new(Returning { code: code.clone(), attempts: Cell::new(0) })));
                self.switch_role(move |me| {
                    if me.runtime.join_code(&code, PlayerRole::Player, None).is_some() {
                        me.reset_queue();
                    }
                });
            }
        }
        true
    }

    /// A `not-found` for the party code being returned to means "not re-hosted yet": join again, a bounded number of
    /// times.
    fn role_end_hook(&self, why: &str, code: Option<&str>) -> bool {
        let Some(r) = self.returning.borrow().clone().filter(|_| !self.detached.get()) else { return false };
        if code != Some(r.code.as_str()) || why != "not-found" || r.attempts.get() >= RETURN_RETRY_MAX {
            self.stop_returning();
            return false;
        }
        r.attempts.set(r.attempts.get() + 1);
        cancel(&self.cancel_retry);
        let weak = self.me.clone();
        let timer = self.runtime.deps.sched.after(
            RETURN_RETRY_MS * f64::from(r.attempts.get()),
            Box::new(move || {
                let Some(me) = weak.upgrade() else { return };
                me.cancel_retry.borrow_mut().take();
                let still = me.returning.borrow().as_ref().is_some_and(|now| Rc::ptr_eq(now, &r));
                if me.detached.get() || !still || me.runtime.role().is_some() {
                    return;
                }
                me.runtime.join_code(&r.code, PlayerRole::Player, None);
            }),
        );
        self.cancel_retry.replace(Some(timer));
        true
    }
}

/// Keep it for as long as the session: its hooks and handlers hold it only weakly.
pub struct QueueAttach(Rc<Inner>);

impl QueueAttach {
    /// Searching for a match.
    pub fn is_queued(&self) -> bool {
        self.0.is_queued()
    }

    /// The party this session last queued with ("Return to lobby").
    pub fn last_party(&self) -> Option<PartyMemory> {
        self.0.party.borrow().clone()
    }

    pub fn detach(&self) {
        let me = &self.0;
        if me.detached.replace(true) {
            return;
        }
        me.runtime.set_practice_guard(None);
        me.runtime.set_join_hook(None);
        me.runtime.set_role_end_hook(None);
        me.stop_returning();
        cancel(&me.cancel_switch);
        me.stop_casual();
        let offs = std::mem::take(&mut *me.offs.borrow_mut());
        for off in offs {
            off();
        }
        if let Some(queue) = me.queue() {
            queue.stop();
        }
        me.queue.borrow_mut().take();
        me.inviter.stop();
        set_active_inviter(None);
    }
}

pub fn attach(runtime: &Rc<MpRuntime>) -> QueueAttach {
    let deps = &runtime.deps;
    let inviter = Inviter::new(deps.hub.clone(), deps.sched.clone());
    let inner = Rc::new_cyclic(|me| Inner {
        me: me.clone(),
        runtime: runtime.clone(),
        queue: RefCell::new(None),
        inviter: inviter.clone(),
        casual: RefCell::new(None),
        cancel_ready: RefCell::new(None),
        cancel_switch: RefCell::new(None),
        cancel_retry: RefCell::new(None),
        returning: RefCell::new(None),
        quiet_at: Cell::new(0.0),
        detached: Cell::new(false),
        party: RefCell::new(None),
        offs: RefCell::new(Vec::new()),
    });
    let (view, matched, error) = (Rc::downgrade(&inner), Rc::downgrade(&inner), Rc::downgrade(&inner));
    let queue = QueueClient::new(QueueClientDeps {
        hub: deps.hub.clone(),
        content_hash: deps.content_hash.clone(),
        on_view: Box::new(move |v| {
            if let Some(me) = view.upgrade() {
                let waiting = v.waiting.map(|w| w.max(0) as u64);
                me.send(J2L::QueueView { state: v.state, queue_mode: v.queue_mode, waiting });
            }
        }),
        on_matched: Box::new(move |m| {
            if let Some(me) = matched.upgrade() {
                me.on_matched(m);
            }
        }),
        on_error: Box::new(move |code| {
            if let Some(me) = error.upgrade() {
                me.error(code);
            }
        }),
    });
    inner.queue.replace(Some(queue));
    set_active_inviter(Some(inviter));

    let mut offs: Vec<Cancel> = ["ui_queue", "ui_party_queue", "ui_leave", "ui_queue_counts"]
        .into_iter()
        .map(|t| {
            let weak = Rc::downgrade(&inner);
            deps.bridge.on(
                t,
                Rc::new(move |msg: &L2J, _| {
                    if let Some(me) = weak.upgrade() {
                        me.on_lua(msg);
                    }
                }),
            )
        })
        .collect();
    for event in ["balatro:queue:counts", "balatro:invited"] {
        let weak = Rc::downgrade(&inner);
        offs.push(deps.hub.on(
            event,
            Rc::new(move |msg: &S2C| {
                let Some(me) = weak.upgrade() else { return };
                match msg {
                    S2C::QueueCounts(d) => me.send(J2L::QueueCounts(d.clone())),
                    S2C::Invited(d) => {
                        let mut vars = Record::new();
                        vars.insert("name", Value::Str(d.from_name.chars().take(64).collect()));
                        vars.insert("code", Value::Str(d.code.clone()));
                        me.send(J2L::Toast { key: "mp_invited".to_owned(), vars: Some(vars) });
                    }
                    _ => {}
                }
            }),
        ));
    }
    inner.offs.replace(offs);

    // Never queued and practising at once.
    let weak = Rc::downgrade(&inner);
    runtime.set_practice_guard(Some(Rc::new(move || {
        weak.upgrade().filter(|me| me.is_queued()).map(|_| "practice".to_owned())
    })));
    let weak = Rc::downgrade(&inner);
    runtime.set_join_hook(Some(Rc::new(move |code| weak.upgrade().is_some_and(|me| me.join_hook(code)))));
    let weak = Rc::downgrade(&inner);
    runtime.set_role_end_hook(Some(Rc::new(move |why, code| {
        weak.upgrade().is_some_and(|me| me.role_end_hook(why, code))
    })));
    QueueAttach(inner)
}
