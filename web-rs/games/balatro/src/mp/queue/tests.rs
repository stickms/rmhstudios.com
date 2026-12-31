//! Port of the queue client, casual host and party parts of `queue/__tests__/units.test.ts`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::super::bridge_protocol::QueueViewState;
use super::super::lobby::lobby_reducer::{PlayerSeed, add_player, create_lobby, set_ready};
use super::super::seams::{Cancel, HubAccount, HubLike, HubStatus, OnS2c, OnStatus, Scheduler};
use super::super::setup::host_driver::SetupInputKind;
use super::super::types::*;
use super::super::value::Value;
use super::casual::*;
use super::party::*;
use super::queue_client::*;
use crate::net::events::{C2S, HubError, HubErrorCode, QueueRole, QueueState, QueueStatus, S2C};
use crate::p2p::fake_channel::{FakeNet, FakeSched};

/// A listener, its event and its function.
type Heard = (u32, &'static str, OnS2c);

#[derive(Default)]
struct Hub {
    offline: Cell<bool>,
    emitted: RefCell<Vec<C2S>>,
    on: Rc<RefCell<Vec<Heard>>>,
    status_on: Rc<RefCell<Vec<OnStatus>>>,
    next: Cell<u32>,
}

impl HubLike for Hub {
    fn status(&self) -> HubStatus {
        if self.offline.get() { HubStatus::Offline } else { HubStatus::Connected }
    }
    fn emit(&self, msg: C2S) {
        self.emitted.borrow_mut().push(msg);
    }
    fn on(&self, event: &'static str, f: OnS2c) -> Cancel {
        let id = self.next.replace(self.next.get() + 1);
        self.on.borrow_mut().push((id, event, f));
        let on = self.on.clone();
        Box::new(move || on.borrow_mut().retain(|e| e.0 != id))
    }
    fn on_status(&self, f: OnStatus) -> Cancel {
        self.status_on.borrow_mut().push(f);
        let on = self.status_on.clone();
        Box::new(move || on.borrow_mut().clear())
    }
    fn account(&self, done: Box<dyn FnOnce(Option<HubAccount>)>) {
        done(None);
    }
    fn destroy(&self) {}
}

impl Hub {
    fn fire(&self, m: S2C) {
        let all: Vec<OnS2c> = self.on.borrow().iter().filter(|e| e.1 == m.name()).map(|e| e.2.clone()).collect();
        for f in all {
            f(&m);
        }
    }

    fn set_offline(&self) {
        self.offline.set(true);
        let all = self.status_on.borrow().clone();
        for f in all {
            f(HubStatus::Offline, false, None);
        }
    }

    fn names(&self) -> Vec<&'static str> {
        self.emitted.borrow().iter().map(C2S::name).collect()
    }
}

type Log<T> = Rc<RefCell<Vec<T>>>;
type Client = (Rc<Hub>, Rc<QueueClient>, Log<QueueView>, Log<QueueMatched>, Log<String>);

fn client() -> Client {
    let hub = Rc::new(Hub::default());
    let (views, matched, errors) = (Log::default(), Log::default(), Log::<String>::default());
    let (v, m, e) = (Rc::clone(&views), Rc::clone(&matched), errors.clone());
    let q = QueueClient::new(QueueClientDeps {
        hub: hub.clone(),
        content_hash: format!("{}-v1", "a".repeat(24)),
        on_view: Box::new(move |x: &QueueView| v.borrow_mut().push(*x)),
        on_matched: Box::new(move |x| m.borrow_mut().push(x)),
        on_error: Box::new(move |x| e.borrow_mut().push(x.to_owned())),
    });
    (hub, q, views, matched, errors)
}

fn status(state: QueueState, role: Option<QueueRole>, code: Option<&str>) -> S2C {
    S2C::QueueStatus(QueueStatus {
        state,
        queue_mode: QueueMode::PvpRoyale,
        code: code.map(str::to_owned),
        role,
        waiting: Some(3),
    })
}

#[test]
fn searches_and_matches() {
    let (hub, q, views, matched, _) = client();
    assert!(q.find(QueueMode::PvpRoyale) && q.is_queued());
    hub.fire(status(QueueState::Searching, None, None));
    hub.fire(status(QueueState::Searching, None, None));
    assert_eq!(views.borrow().iter().map(|v| v.waiting).collect::<Vec<_>>(), [None, Some(3)]);
    hub.fire(status(QueueState::Matched, Some(QueueRole::Member), None));
    hub.fire(status(QueueState::Matched, Some(QueueRole::Member), Some("ABCDEF")));
    let codes: Vec<_> = matched.borrow().iter().map(|m| m.code.clone()).collect();
    assert_eq!(codes, [None, Some("ABCDEF".to_owned())]);
    assert!(!q.is_queued());
    q.reset();
    assert_eq!(q.view().state, QueueViewState::Idle);
}

#[test]
fn a_refusal_or_offline_ends_the_search() {
    let (hub, q, _, _, errors) = client();
    let refusal = |event: &str, code| S2C::Error(HubError { event: event.to_owned(), code, held_code: None });
    q.find(QueueMode::PvpNemesis);
    hub.fire(refusal("balatro:queue:join", HubErrorCode::SeatHeld));
    assert_eq!(q.view().state, QueueViewState::Cancelled);
    hub.fire(refusal("balatro:p2p:join", HubErrorCode::Full));
    q.find(QueueMode::PvpNemesis);
    hub.set_offline();
    assert_eq!(q.view().state, QueueViewState::Cancelled);
    assert!(!q.find(QueueMode::PvpNemesis));
    assert_eq!(*errors.borrow(), ["seat-held", "offline", "offline"]);
}

#[test]
fn party_queue_cancel_and_stop() {
    let (hub, q, ..) = client();
    q.find_party("PARTY2", QueueMode::PvpTeams);
    q.cancel();
    assert_eq!(q.view().state, QueueViewState::Cancelled);
    q.find(QueueMode::PvpTeams);
    q.stop();
    assert_eq!(
        hub.names(),
        ["balatro:party:queue", "balatro:queue:leave", "balatro:queue:join", "balatro:queue:leave"]
    );
    assert!(hub.on.borrow().is_empty() && hub.status_on.borrow().is_empty());
}

fn seed(id: &str, joined_at: f64) -> PlayerSeed {
    PlayerSeed {
        id: id.into(),
        name: id.into(),
        avatar_url: None,
        avatar_joker: "j_joker".into(),
        blind_col: 1,
        role: PlayerRole::Player,
        joined_at,
        conn: None,
    }
}

fn lobby(queue_mode: QueueMode, kind: LobbyKind) -> LobbyState {
    create_lobby("ABCDEF", kind, queue_mode, seed("h", 1.0))
}

#[derive(Default)]
struct Host {
    state: RefCell<Option<LobbyState>>,
    input: RefCell<Option<OnSetupInput>>,
    intents: RefCell<Vec<String>>,
}

impl CasualLobbyHost for Host {
    fn lobby(&self) -> Option<LobbyState> {
        self.state.borrow().clone()
    }
    fn set_on_setup_input(&self, f: Option<OnSetupInput>) {
        *self.input.borrow_mut() = f;
    }
    fn publish_setup(&self, view: Option<SetupView>) {
        if let Some(s) = self.state.borrow_mut().as_mut() {
            s.setup = view;
        }
    }
    fn set_option(&self, key: &str, value: Value) {
        self.intents.borrow_mut().push(format!("{key}={}", value.to_json()));
    }
    fn set_deck(&self, _: &str, _: u32) {
        self.intents.borrow_mut().push("set_deck".into());
    }
    fn start_match(&self) {
        self.intents.borrow_mut().push("start".into());
        let mut state = self.state.borrow_mut();
        if let Some(s) = state.as_mut() {
            s.started = Some(super::super::replay::tests::started("run1"));
        }
    }
}

struct Casual {
    net: Rc<FakeNet>,
    host: Rc<Host>,
    casual: CasualHost,
    ends: Log<CasualEnd>,
}

fn casual(s: LobbyState, expected: i64) -> Casual {
    let net = FakeNet::new();
    let host = Rc::new(Host::default());
    *host.state.borrow_mut() = Some(s);
    let ends = Log::default();
    let into = Rc::clone(&ends);
    let n = Cell::new(1u32);
    let deps = CasualHostDeps {
        sched: Rc::new(FakeSched(net.clone())),
        random_int: Rc::new(move || {
            n.set(n.get().wrapping_mul(48_271));
            n.get()
        }),
        log: Box::new(|_| {}),
        on_end: Box::new(move |w| into.borrow_mut().push(w)),
    };
    let casual = CasualHost::new(host.clone(), deps, expected);
    Casual { net, host, casual, ends }
}

impl Casual {
    fn advance(&self, ms: f64) {
        let now = self.net.now();
        self.net.advance(now + ms);
    }
}

#[test]
fn casual_runs_setup_and_starts() {
    let mut s = lobby(QueueMode::PvpNemesis, LobbyKind::Casual);
    let c = casual(s.clone(), 2);
    c.advance(casual_timing::POLL_MS * 4.0);
    assert_eq!(c.casual.phase(), CasualPhase::Gather);
    add_player(&mut s, seed("m", 2.0));
    *c.host.state.borrow_mut() = Some(s.clone());
    c.advance(casual_timing::POLL_MS);
    assert_eq!(c.casual.phase(), CasualPhase::Gather);
    set_ready(&mut s, "m", true);
    *c.host.state.borrow_mut() = Some(s);
    c.advance(casual_timing::POLL_MS);
    assert_eq!(c.casual.phase(), CasualPhase::Setup);
    let step = c.host.lobby().unwrap().setup.unwrap().step_id;
    let input = c.host.input.borrow().clone().unwrap();
    for p in ["h", "m"] {
        input(p, SetupInputKind::Vote, &step, "ruleset_mp_vanilla");
    }
    // The roll and reveal of the vote, then every turn of the draft times out.
    for _ in 0..40 {
        c.advance(10_000.0);
    }
    assert_eq!(*c.host.intents.borrow(), [r#"ruleset="ruleset_mp_vanilla""#, "set_deck", "start"]);
    assert_eq!(*c.ends.borrow(), [CasualEnd::Started]);
    assert!(c.host.input.borrow().is_none());
}

#[test]
fn casual_gathers_gives_up_and_notices_a_lost_role() {
    let mut s = lobby(QueueMode::PvpRoyale, LobbyKind::Casual);
    add_player(&mut s, seed("m", 2.0));
    set_ready(&mut s, "m", true);
    let c = casual(s, 4);
    c.advance(casual_timing::GATHER_MS - casual_timing::POLL_MS);
    assert_eq!(c.casual.phase(), CasualPhase::Gather);
    c.advance(casual_timing::POLL_MS);
    assert_eq!(c.casual.phase(), CasualPhase::Setup);
    c.casual.stop();

    let lone = casual(lobby(QueueMode::PvpRoyale, LobbyKind::Casual), 3);
    lone.advance(casual_timing::ABANDON_MS);
    assert_eq!((lone.casual.phase(), lone.ends.borrow().clone()), (CasualPhase::Ended, vec![CasualEnd::NoPlayers]));

    let gone = casual(lobby(QueueMode::PvpNemesis, LobbyKind::Casual), 2);
    *gone.host.state.borrow_mut() = None;
    gone.advance(casual_timing::POLL_MS);
    assert_eq!(*gone.ends.borrow(), [CasualEnd::Gone]);
}

#[test]
fn auto_ready_repeats() {
    let net = FakeNet::new();
    let sched: Rc<dyn Scheduler> = Rc::new(FakeSched(net.clone()));
    let run = |stop_at: u32, cancel: bool| {
        let n = Rc::new(Cell::new(0));
        let count = n.clone();
        let stop = auto_ready(
            sched.clone(),
            Box::new(move || {
                count.set(count.get() + 1);
                count.get() < stop_at
            }),
        );
        if cancel {
            stop();
        }
        let now = net.now();
        net.advance(now + 60_000.0);
        n.get()
    };
    assert_eq!(run(99, false), casual_timing::AUTO_READY_TIMES);
    assert_eq!(run(3, false), 3);
    assert_eq!(run(99, true), 1);
}

#[test]
fn a_party_queues_only_from_its_host_with_everyone_ready() {
    let mut s = lobby(QueueMode::PvpRoyale, LobbyKind::Party);
    assert_eq!(party_queue_block(Some(&s), "h"), None);
    add_player(&mut s, seed("m", 2.0));
    assert_eq!(party_queue_block(Some(&s), "h"), Some(PartyBlock::NotReady));
    assert_eq!(party_queue_block(Some(&s), "m"), Some(PartyBlock::NotHost));
    set_ready(&mut s, "m", true);
    assert_eq!(party_queue_block(Some(&s), "h"), None);
    let mut away = s.clone();
    away.players[1].away = true;
    assert_eq!(party_queue_block(Some(&away), "h"), Some(PartyBlock::Disconnected));
    let private = LobbyState { kind: LobbyKind::Private, ..s.clone() };
    assert_eq!(party_queue_block(Some(&private), "h"), Some(PartyBlock::NotParty));
    assert_eq!(party_queue_block(None, "h"), Some(PartyBlock::NotParty));
    let memory = remember_party(&s, 5.0, None);
    assert_eq!((memory.code.as_str(), memory.members.join(",")), ("ABCDEF", "h,m".to_owned()));
    assert_eq!(memory.token, None);
}
