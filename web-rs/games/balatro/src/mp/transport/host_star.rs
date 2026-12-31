//! The host's side of the star (`transport/host-star.ts`): one [`WireLink`] per admitted member, direct or on the hub
//! relay. Identity comes only from the hub's join request. This only moves envelopes.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::seams::{
    Cancel, HubLike, IceServerConfig, PeerAttempt, PeerConnectOptions, PeerConnector, Scheduler,
};
use super::super::wire::{Envelope, WireMsg};
use super::peer_admission::{hub_relay_pair, signal_in, signal_payload};
use super::wire_link::{ConnKind, WireLink, WireLinkOptions};
use crate::net::events::{Admit, AdmitReason, C2S, JoinRequest, Role as PlayerRole, S2C};
use crate::p2p::{PathKind, RelayPair, Role, decode_relay, relay_slot_of};

pub struct StarMember {
    pub peer_id: String,
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub role: PlayerRole,
    pub rejoin: bool,
    pub link: Rc<WireLink>,
    attempt: RefCell<Option<Rc<dyn PeerAttempt>>>,
    relay: RefCell<Option<Rc<RelayPair>>>,
    /// Set once the link opened at least once.
    pub opened: Cell<bool>,
}

impl StarMember {
    fn relayed(&self) -> bool {
        self.relay.borrow().is_some()
    }

    fn close_attempt(&self) {
        if let Some(a) = self.attempt.take() {
            a.close();
        }
    }
}

pub struct HostStarOptions {
    pub hub: Rc<dyn HubLike>,
    pub connector: Rc<dyn PeerConnector>,
    pub sched: Rc<dyn Scheduler>,
    pub ice: Box<dyn Fn() -> Vec<IceServerConfig>>,
    pub on_envelope: Box<dyn Fn(Rc<StarMember>, Envelope)>,
    pub on_close: Box<dyn Fn(Rc<StarMember>)>,
    pub log: Rc<dyn Fn(&str)>,
}

pub struct HostStar {
    me: Weak<HostStar>,
    opts: HostStarOptions,
    /// In the order admitted.
    members: RefCell<Vec<Rc<StarMember>>>,
    offs: RefCell<Vec<Cancel>>,
    stopped: Cell<bool>,
}

impl HostStar {
    pub fn new(opts: HostStarOptions) -> Rc<Self> {
        let this = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            opts,
            members: RefCell::default(),
            offs: RefCell::default(),
            stopped: Cell::new(false),
        });
        let weak = this.me.clone();
        let signal = this.opts.hub.on(
            "balatro:p2p:signal",
            Rc::new(move |msg| {
                let (Some(me), S2C::Signal(s)) = (weak.upgrade(), msg) else { return };
                let Some(m) = me.member(&s.from).filter(|m| !m.relayed()) else { return };
                let attempt = m.attempt.borrow().clone();
                if let Some(a) = attempt {
                    a.handle(signal_in(s));
                }
            }),
        );
        let weak = this.me.clone();
        let relay = this.opts.hub.on(
            "balatro:p2p:relay",
            Rc::new(move |msg| {
                let (Some(me), S2C::Relay(bytes)) = (weak.upgrade(), msg) else { return };
                let Some(f) = decode_relay(bytes) else { return };
                let Some(m) = me.by_slot(f.slot) else { return };
                if !m.relayed() {
                    me.to_relay(&m);
                }
                let pair = m.relay.borrow().clone();
                if let Some(pair) = pair {
                    pair.deliver(f.reliable, f.payload);
                }
            }),
        );
        this.offs.borrow_mut().extend([signal, relay]);
        this
    }

    pub fn members(&self) -> Vec<Rc<StarMember>> {
        self.members.borrow().clone()
    }

    pub fn member(&self, peer_id: &str) -> Option<Rc<StarMember>> {
        self.members.borrow().iter().find(|m| m.peer_id == peer_id).cloned()
    }

    fn current(&self, m: &Rc<StarMember>) -> bool {
        self.member(&m.peer_id).is_some_and(|there| Rc::ptr_eq(&there, m))
    }

    fn by_slot(&self, slot: u8) -> Option<Rc<StarMember>> {
        self.members.borrow().iter().find(|m| relay_slot_of(&m.peer_id) == Some(slot)).cloned()
    }

    /// Admits a join request: tells the hub, then opens the direct path (the host offers).
    pub fn admit(&self, req: &JoinRequest, name: String) -> Rc<StarMember> {
        self.drop_member(&req.peer_id, "replaced");
        let star = self.me.clone();
        let m = Rc::new_cyclic(|member: &Weak<StarMember>| {
            let (envelope, open, close, dropped) =
                ((star.clone(), member.clone()), (star.clone(), member.clone()), (star.clone(), member.clone()), {
                    (star.clone(), member.clone())
                });
            StarMember {
                peer_id: req.peer_id.clone(),
                user_id: req.user_id.clone(),
                name,
                avatar_url: req.avatar_url.clone(),
                role: req.role,
                rejoin: req.rejoin,
                attempt: RefCell::default(),
                relay: RefCell::default(),
                opened: Cell::new(false),
                link: WireLink::new(WireLinkOptions {
                    sched: self.opts.sched.clone(),
                    on_envelope: Box::new(move |env| {
                        if let (Some(me), Some(m)) = (envelope.0.upgrade(), envelope.1.upgrade()) {
                            (me.opts.on_envelope)(m, env);
                        }
                    }),
                    on_open: Box::new(move || {
                        if let (Some(_), Some(m)) = (open.0.upgrade(), open.1.upgrade()) {
                            m.opened.set(true);
                        }
                    }),
                    on_close: Box::new(move |reason| {
                        let (Some(me), Some(m)) = (close.0.upgrade(), close.1.upgrade()) else { return };
                        (me.opts.log)(&format!("member {} link closed ({})", m.user_id, reason.as_str()));
                        if me.current(&m) {
                            (me.opts.on_close)(m);
                        }
                    }),
                    on_drop: Box::new(move |why, detail| {
                        if let (Some(me), Some(m)) = (dropped.0.upgrade(), dropped.1.upgrade()) {
                            (me.opts.log)(&format!("drop from {}: {why} {detail}", m.user_id));
                        }
                    }),
                    timeout_ms: None,
                }),
            }
        });
        self.members.borrow_mut().push(m.clone());
        self.opts.hub.emit(C2S::Admit(Admit { peer_id: m.peer_id.clone(), accept: true, reason: None }));
        let (hub, peer) = (self.opts.hub.clone(), m.peer_id.clone());
        let channels = (self.me.clone(), Rc::downgrade(&m));
        let failed = (self.me.clone(), Rc::downgrade(&m));
        let attempt = self.opts.connector.connect(PeerConnectOptions {
            role: Role::Host,
            ice: (self.opts.ice)(),
            signal: Rc::new(move |s| {
                if let Some(p) = signal_payload(&s, Some(&peer)) {
                    hub.emit(C2S::Signal(p));
                }
            }),
            on_channels: Rc::new(move |pair, kind| {
                let (Some(me), Some(m)) = (channels.0.upgrade(), channels.1.upgrade()) else { return };
                if m.relayed() || !me.current(&m) {
                    return;
                }
                let kind = if kind == PathKind::Turn { ConnKind::Turn } else { ConnKind::Direct };
                m.link.attach(pair, kind);
            }),
            on_failed: Rc::new(move |_| {
                // No direct path: the member falls back too, and its first relayed frame moves this link to the
                // relay. Not before: the hub relays only for a member that asked.
                let (Some(me), Some(m)) = (failed.0.upgrade(), failed.1.upgrade()) else { return };
                if !me.current(&m) || m.relayed() {
                    return;
                }
                m.close_attempt();
                (me.opts.log)(&format!("member {}: no direct path; waiting for its relay", m.user_id));
            }),
        });
        m.attempt.replace(Some(attempt));
        m
    }

    /// Refuses a join request.
    pub fn refuse(&self, peer_id: &str, reason: AdmitReason) {
        self.opts.hub.emit(C2S::Admit(Admit { peer_id: peer_id.to_owned(), accept: false, reason: Some(reason) }));
    }

    fn to_relay(&self, m: &Rc<StarMember>) {
        let Some(slot) = relay_slot_of(&m.peer_id) else { return };
        m.close_attempt();
        let pair = Rc::new(hub_relay_pair(&self.opts.hub, slot));
        m.relay.replace(Some(pair.clone()));
        m.link.attach(pair.channels(), ConnKind::Relay);
        pair.unreliable.open();
        pair.reliable.open();
        (self.opts.log)(&format!("member {} on the hub relay", m.user_id));
    }

    pub fn conn_kind(&self, m: &StarMember) -> ConnKind {
        m.link.kind().unwrap_or(ConnKind::Direct)
    }

    pub fn send(&self, peer_id: &str, msg: WireMsg, f: Option<&str>, to: Option<&str>) -> bool {
        self.member(peer_id).is_some_and(|m| m.link.send(msg, f, to))
    }

    /// Every member (players and spectators) except `except_peer`.
    pub fn broadcast(&self, msg: &WireMsg, f: Option<&str>, except_peer: Option<&str>) {
        for m in self.members() {
            if Some(m.peer_id.as_str()) != except_peer {
                m.link.send(msg.clone(), f, None);
            }
        }
    }

    pub fn by_user(&self, user_id: &str) -> Option<Rc<StarMember>> {
        self.members.borrow().iter().rev().find(|m| m.user_id == user_id).cloned()
    }

    /// Forgets a member and closes its connection.
    pub fn drop_member(&self, peer_id: &str, why: &str) {
        let m = {
            let mut members = self.members.borrow_mut();
            let Some(i) = members.iter().position(|m| m.peer_id == peer_id) else { return };
            members.remove(i)
        };
        m.link.close();
        m.close_attempt();
        let relay = m.relay.borrow().clone();
        if let Some(relay) = relay {
            relay.close();
        }
        (self.opts.log)(&format!("member {} dropped ({why})", m.user_id));
    }

    pub fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        for m in self.members() {
            self.drop_member(&m.peer_id, "stopped");
        }
        for off in self.offs.take() {
            off();
        }
    }
}
