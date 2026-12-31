//! Attaches replays and spectating to a session runtime (`replay/attach.ts`): the service becomes its replay tap.

use std::rc::Rc;

use super::super::lobby::runtime::MpRuntime;
use super::super::spectate::{SpectateDirectory, SpectateFeed};
use super::super::wire::WireMsg;
use super::service::{CurrentMatch, ReplayService, ReplayServiceDeps};
use super::store::{MemoryReplayStore, ReplayStore};
use super::tap::ReplayTap;

/// IndexedDB, in memory where there is none.
fn default_store() -> Rc<dyn ReplayStore> {
    #[cfg(target_arch = "wasm32")]
    if let Some(store) = crate::host::replay_store::idb_replay_store() {
        return Rc::new(store);
    }
    Rc::new(MemoryReplayStore::default())
}

/// Keep it for as long as the session: the runtime holds the service only as its tap.
pub struct ReplayAttach {
    runtime: Rc<MpRuntime>,
    pub service: Rc<ReplayService>,
}

impl ReplayAttach {
    pub fn detach(&self) {
        let ours = Rc::as_ptr(&self.service).cast::<u8>();
        if self.runtime.replay_tap().is_some_and(|t| Rc::as_ptr(&t).cast::<u8>() == ours) {
            self.runtime.set_replay_tap(None);
        }
        self.service.stop();
    }
}

pub fn attach(runtime: &Rc<MpRuntime>, store: Option<Rc<dyn ReplayStore>>) -> ReplayAttach {
    let deps = &runtime.deps;
    // The runtime holds the tap, so the tap's way back to it is weak.
    let (me, current, own) = (Rc::downgrade(runtime), Rc::downgrade(runtime), Rc::downgrade(runtime));
    let service = ReplayService::new(ReplayServiceDeps {
        bridge: deps.bridge.clone(),
        sched: deps.sched.clone(),
        store: store.unwrap_or_else(default_store),
        me: Box::new(move || me.upgrade()?.me()),
        current: Box::new(move || {
            let runtime = current.upgrade()?;
            if let Some(c) = runtime.client() {
                return Some(CurrentMatch { started: c.match_().clone(), practice: false });
            }
            let c = runtime.practice_client()?;
            Some(CurrentMatch { started: c.match_().clone(), practice: true })
        }),
        send_own: Box::new(move |d| {
            if let Some(role) = own.upgrade().and_then(|r| r.role()) {
                role.send_peer(WireMsg::Log(d), "*");
            }
        }),
        feed: Box::new(SpectateFeed::new(deps.bridge.clone())),
        directory: Box::new(SpectateDirectory::new(deps.hub.clone(), deps.bridge.clone(), deps.sched.clone())),
    });
    let tap: Rc<dyn ReplayTap> = service.clone();
    runtime.set_replay_tap(Some(tap));
    ReplayAttach { runtime: runtime.clone(), service }
}
