//! Art a ruleset needs beyond the multiplayer pack (`mp/optional-packs.ts`); the fetch and the mount are injected.

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::types::{OptionalPack, name_of};

pub trait OptionalPackStore {
    /// The pack is mounted in this game.
    fn has(&self, kind: OptionalPack) -> bool;
    /// Fetches and mounts it once (concurrent calls share one load); false on failure.
    fn ensure(&self, kind: OptionalPack, done: Box<dyn FnOnce(bool)>);
    /// The kinds mounted now, sorted.
    fn held(&self) -> Vec<OptionalPack> {
        OPTIONAL_PACKS.iter().copied().filter(|k| self.has(*k)).collect()
    }
}

pub const OPTIONAL_PACKS: [OptionalPack; 1] = [OptionalPack::Release];

/// Fetched and mounted by [`PackSource::load`]: the number of files, or why not.
pub type Loaded = Box<dyn FnOnce(Result<usize, String>)>;

pub trait PackSource {
    /// True when the pack's marker exists.
    fn mounted(&self, kind: OptionalPack) -> bool;
    /// Fetches the pack's files (cache, then network), writes them into the game and the marker.
    fn load(&self, kind: OptionalPack, done: Loaded);
}

type Waiting = (OptionalPack, Vec<Box<dyn FnOnce(bool)>>);

pub struct OptionalPacks {
    me: Weak<OptionalPacks>,
    source: Rc<dyn PackSource>,
    log: Rc<dyn Fn(&str, bool)>,
    loaded: RefCell<Vec<OptionalPack>>,
    loading: RefCell<Vec<Waiting>>,
}

impl OptionalPacks {
    pub fn new(source: Rc<dyn PackSource>, log: Rc<dyn Fn(&str, bool)>) -> Rc<Self> {
        Rc::new_cyclic(|me| Self {
            me: me.clone(),
            source,
            log,
            loaded: RefCell::default(),
            loading: RefCell::default(),
        })
    }

    fn finished(&self, kind: OptionalPack, result: Result<usize, String>) {
        let name = name_of(&kind);
        let ok = result.is_ok();
        match result {
            Ok(files) => {
                self.loaded.borrow_mut().push(kind);
                (self.log)(&format!("[mp] {name} pack mounted ({files} files)"), false);
            }
            Err(e) => (self.log)(&format!("[mp] {name} pack failed: {e}"), true),
        }
        let waiting = {
            let mut loading = self.loading.borrow_mut();
            loading.iter().position(|w| w.0 == kind).map(|i| loading.remove(i).1)
        };
        for done in waiting.into_iter().flatten() {
            done(ok);
        }
    }
}

impl OptionalPackStore for OptionalPacks {
    fn has(&self, kind: OptionalPack) -> bool {
        self.loaded.borrow().contains(&kind) || self.source.mounted(kind)
    }

    fn ensure(&self, kind: OptionalPack, done: Box<dyn FnOnce(bool)>) {
        if self.has(kind) {
            return done(true);
        }
        {
            let mut loading = self.loading.borrow_mut();
            if let Some(w) = loading.iter_mut().find(|w| w.0 == kind) {
                w.1.push(done);
                return;
            }
            loading.push((kind, vec![done]));
        }
        let me = self.me.clone();
        self.source.load(
            kind,
            Box::new(move |result| {
                if let Some(me) = me.upgrade() {
                    me.finished(kind, result);
                }
            }),
        );
    }
}
