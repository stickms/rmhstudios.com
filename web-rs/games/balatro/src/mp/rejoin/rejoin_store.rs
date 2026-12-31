//! Snapshots of a run in a match, keyed by runId (`rejoin/rejoin-store.ts`). The IndexedDB store is the browser's
//! (`host::mp_session`); every storage failure degrades to "no snapshot".

use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
pub struct RejoinSnapshot {
    pub run_id: String,
    /// The lobby code the match runs in.
    pub code: String,
    pub saved_at: f64,
    pub run: Vec<u8>,
    pub state: String,
}

pub trait SnapshotStore {
    fn put(&self, snap: RejoinSnapshot);
    fn get(&self, run_id: &str, done: Box<dyn FnOnce(Option<RejoinSnapshot>)>);
    fn delete(&self, run_id: &str);
}

pub const SNAPSHOT_DB: &str = "rmh-balatro-mp";
pub const SNAPSHOT_STORE: &str = "snapshots";
pub const SNAPSHOT_KEEP: usize = 3;

#[derive(Default)]
pub struct MemorySnapshotStore(RefCell<Vec<RejoinSnapshot>>);

impl MemorySnapshotStore {
    pub fn all(&self) -> Vec<RejoinSnapshot> {
        self.0.borrow().clone()
    }
}

impl SnapshotStore for MemorySnapshotStore {
    fn put(&self, snap: RejoinSnapshot) {
        let mut all = self.0.borrow_mut();
        all.retain(|s| s.run_id != snap.run_id);
        all.push(snap);
        all.sort_by(|a, b| b.saved_at.total_cmp(&a.saved_at));
        all.truncate(SNAPSHOT_KEEP);
    }

    fn get(&self, run_id: &str, done: Box<dyn FnOnce(Option<RejoinSnapshot>)>) {
        let found = self.0.borrow().iter().find(|s| s.run_id == run_id).cloned();
        done(found);
    }

    fn delete(&self, run_id: &str) {
        self.0.borrow_mut().retain(|s| s.run_id != run_id);
    }
}
