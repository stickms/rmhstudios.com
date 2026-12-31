//! What is set. The store is `engine::settings` (`slice-it-storage`, as React writes it); here are its screen
//! ([`panel`]) and how a part reads and keeps it. Every part reads it from [`Shared`](super::Shared); one that changes
//! it calls [`Settings::save`].

pub mod panel;

use kit::{Cx, Start};

pub use crate::engine::settings::{STORAGE_KEY as KEY, Settings};

impl Settings {
    /// What this device keeps. One written by an older version is brought up and written back at once.
    pub fn read<M>(start: &Start, cx: &mut Cx<M>) -> Self {
        let (settings, migrated) = Self::load(start.read(KEY).as_deref());
        if migrated {
            settings.save(cx);
        }
        settings
    }

    pub fn save<M>(&self, cx: &mut Cx<M>) {
        cx.store(KEY, &self.stored());
    }
}
