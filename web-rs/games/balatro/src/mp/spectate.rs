//! Spectating (`mp/spectate.ts`): the hub's spectatable lobbies mirrored to Lua, and the spectator's side of one
//! watched match, fed to Lua's playback driver for one player's point of view.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::bridge_protocol::J2L;
use super::replay::log::PlayerLog;
use super::replay::player_feed::{LIVE_PREFIX, send_feed, send_open};
use super::replay::service::{SpectateDirectoryLike, SpectateFeedLike};
use super::seams::{BridgeLike, Cancel, HubLike, HubStatus, Scheduler};
use super::types::{Id, ReplayEvent, StartedMatch};
use crate::net::events::{C2S, S2C, SpectateLobby};

pub const SPECTATE_LIST_TIMEOUT_MS: f64 = 5_000.0;

struct Directory {
    hub: Rc<dyn HubLike>,
    bridge: Rc<dyn BridgeLike>,
    sched: Rc<dyn Scheduler>,
    pending: RefCell<Option<Cancel>>,
    off: RefCell<Option<Cancel>>,
}

impl Directory {
    fn settle(&self) {
        if let Some(cancel) = self.pending.take() {
            cancel();
        }
    }

    fn view(&self, lobbies: Vec<SpectateLobby>, error: Option<&str>) {
        self.bridge.send(&J2L::SpectateView { lobbies, error: error.map(str::to_owned) });
    }
}

pub struct SpectateDirectory(Rc<Directory>);

impl SpectateDirectory {
    pub fn new(hub: Rc<dyn HubLike>, bridge: Rc<dyn BridgeLike>, sched: Rc<dyn Scheduler>) -> Self {
        let dir = Rc::new(Directory { hub, bridge, sched, pending: RefCell::default(), off: RefCell::default() });
        let weak: Weak<Directory> = Rc::downgrade(&dir);
        let off = dir.hub.on(
            "balatro:spectate:lobbies",
            Rc::new(move |msg| {
                let (Some(dir), S2C::SpectateLobbies(d)) = (weak.upgrade(), msg) else { return };
                dir.settle();
                let list = d.lobbies.iter().filter(|l| l.players >= 0).take(50).cloned().collect();
                dir.view(list, None);
            }),
        );
        dir.off.replace(Some(off));
        Self(dir)
    }
}

impl SpectateDirectoryLike for SpectateDirectory {
    /// Asks the hub; Lua gets `spectate_view` (with an `error` when offline or unanswered).
    fn request(&self) {
        let dir = &self.0;
        if dir.hub.status() != HubStatus::Connected {
            dir.view(Vec::new(), Some("offline"));
            return;
        }
        dir.settle();
        let weak = Rc::downgrade(dir);
        let cancel = dir.sched.after(
            SPECTATE_LIST_TIMEOUT_MS,
            Box::new(move || {
                let Some(dir) = weak.upgrade() else { return };
                dir.pending.take();
                dir.view(Vec::new(), Some("timeout"));
            }),
        );
        dir.pending.replace(Some(cancel));
        dir.hub.emit(C2S::SpectateList);
    }

    fn stop(&self) {
        self.0.settle();
        if let Some(off) = self.0.off.take() {
            off();
        }
    }
}

pub struct SpectateFeed {
    bridge: Rc<dyn BridgeLike>,
    started: Option<StartedMatch>,
    pub pov: Option<Id>,
    logs: Vec<PlayerLog>,
    /// Events of the point of view already handed to Lua.
    fed: usize,
}

impl SpectateFeed {
    pub fn new(bridge: Rc<dyn BridgeLike>) -> Self {
        Self { bridge, started: None, pov: None, logs: Vec::new(), fed: 0 }
    }

    pub fn live_id(&self) -> Option<String> {
        self.started.as_ref().map(|m| [LIVE_PREFIX, &m.run_id].concat())
    }

    fn pov_log(&self) -> Option<&PlayerLog> {
        let pov = self.pov.as_ref()?;
        self.logs.iter().find(|l| &l.id == pov)
    }

    fn open(&mut self) {
        let (Some(id), Some(pov)) = (self.live_id(), self.pov.clone()) else { return };
        self.fed = 0;
        let len = self.pov_log().map_or(0, |l| l.contiguous);
        send_open(&*self.bridge, &id, &pov, len, None);
        self.flush();
    }

    fn flush(&mut self) {
        let Some(log) = self.pov_log().filter(|l| l.contiguous > self.fed) else { return };
        let (events, to) = (log.events_from(self.fed), log.contiguous);
        send_feed(&*self.bridge, &log.id, &events);
        self.fed = to;
    }
}

impl SpectateFeedLike for SpectateFeed {
    fn watched(&self) -> Option<&StartedMatch> {
        self.started.as_ref()
    }

    /// Watches a match (a repeat for the same run is ignored).
    fn start(&mut self, m: &StartedMatch) {
        if self.started.as_ref().is_some_and(|s| s.run_id == m.run_id) {
            return;
        }
        self.started = Some(m.clone());
        self.logs = m.roster.iter().map(|r| PlayerLog::new(r.id.clone())).collect();
        self.pov = m.roster.first().map(|r| r.id.clone());
        self.open();
    }

    fn add(&mut self, from: &str, run_id: &str, batch: &[ReplayEvent]) {
        if !self.started.as_ref().is_some_and(|m| m.run_id == run_id) {
            return;
        }
        let Some(log) = self.logs.iter_mut().find(|l| l.id == from) else { return };
        let r = log.add(batch);
        if self.pov.as_deref() != Some(from) {
            return;
        }
        // A rejoin marker replaced events already fed: feed again from there.
        if let Some(rewound) = r.rewound.map(|r| r as usize).filter(|&r| r < self.fed) {
            self.fed = rewound;
        }
        self.flush();
    }

    /// Watches another player, from the start of their log.
    fn set_pov(&mut self, id: &str) {
        if self.started.is_none() || self.pov.as_deref() == Some(id) || !self.logs.iter().any(|l| l.id == id) {
            return;
        }
        self.pov = Some(id.to_owned());
        self.open();
    }

    fn finished(&self) -> bool {
        self.started.is_some() && self.logs.iter().all(|l| l.ended().is_some())
    }

    fn logs(&self) -> Vec<(Id, Vec<ReplayEvent>)> {
        self.logs.iter().map(|l| (l.id.clone(), l.events())).collect()
    }

    fn stop(&mut self) {
        self.started = None;
        self.pov = None;
        self.fed = 0;
        self.logs.clear();
    }
}
