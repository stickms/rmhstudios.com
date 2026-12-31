//! The town on this device (`engine/save/idb.ts`): the same database, keys and bytes, so that either page opens what
//! the other wrote. The copy in a member's account is React's.

use kit::cx::Found;
use kit::{Cx, Kept, Store};
use serde::{Deserialize, Serialize};

use super::{Msg, Town};
use crate::engine::save::{decode_world, encode_world};

pub const DB: Store = Store { database: "hearthworks", store: "worlds" };
pub const KEY: &str = "main";
/// Whose it is and when it was written, beside the world so that the world's bytes are untouched.
pub const META_KEY: &str = "main::meta";
/// Where a save that could not be read is put before another is written in its place.
pub const UNREAD_KEY: &str = "main::unread";

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Meta {
    owner: Option<String>,
    at: f64,
}

impl Town {
    pub(super) fn load(&mut self, found: Option<Found>, cx: &mut Cx<Msg>) {
        self.loaded = true;
        cx.focus(".hwm-item--primary");
        let Some(found) = found else { return };
        let mut found = found.into_iter();
        let Some(Some(Kept::Bytes(bytes))) = found.next() else { return };
        let meta: Meta = match found.next().flatten() {
            Some(Kept::Json(text)) => kit::json::read(&text).unwrap_or_default(),
            _ => Meta::default(),
        };
        // Another member's town on a shared browser is not offered.
        if let (Some(owner), Some(member)) = (&meta.owner, &self.member)
            && !owner.is_empty()
            && owner != member
        {
            return;
        }
        match decode_world(&bytes) {
            Ok(world) => {
                self.store.replace_world(world);
                self.has_save = true;
            }
            Err(_) => self.unread = Some(bytes),
        }
    }

    fn entries(&self, clock: f64) -> Option<Vec<(&'static str, Kept)>> {
        if !self.loaded {
            return None;
        }
        let bytes = encode_world(&self.store.world)?;
        let meta = kit::json::write(&Meta { owner: self.member.clone(), at: clock })?;
        let mut entries = vec![(KEY, Kept::Bytes(bytes)), (META_KEY, Kept::Json(meta))];
        if let Some(unread) = &self.unread {
            entries.push((UNREAD_KEY, Kept::Bytes(unread.clone())));
        }
        Some(entries)
    }

    pub(super) fn save(&mut self, cx: &mut Cx<Msg>) {
        if let Some(entries) = self.entries(cx.clock) {
            cx.db_write(DB, entries);
            self.unread = None;
        }
    }

    /// Leaves only once the town is written: a page that is going may not finish.
    pub(super) fn save_and_go(&mut self, cx: &mut Cx<Msg>) {
        match self.entries(cx.clock) {
            Some(entries) => cx.db_write_then(DB, entries, |_| Msg::Kept),
            None => cx.go("/games"),
        }
    }
}
