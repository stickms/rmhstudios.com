//! One value of one panel, set from wherever an author looks at it. A panel in a block follows the block, or has its
//! own value when the author wants that. Any other has the value in its file, in the key that is read on the platform
//! and in the layout that is looked at.

use crate::blocks::actions::{Change, Desk, block_of, edit};
use crate::blocks::apply::key_to_write;
use crate::blocks::{Member, is_sharable};
use crate::js::Named;
use crate::kv::{self, Doc};
use crate::props::Props;
use crate::scene::Panel;
use crate::view::BlockScope;

/// None when the panel's file is not here.
pub fn set(desk: Desk, panel: &Panel, key: &str, value: &str, scope: BlockScope) -> Option<Change> {
    let text = (desk.read)(&panel.file)?;
    if is_sharable(key) {
        let blocks = desk.blocks();
        let found = block_of(&blocks, &Member::new(&panel.file, &panel.key_path));
        // What the panel has its own value for is the panel's alone.
        if let Some((block, member)) = found.filter(|(_, member)| !member.is_pinned(key)) {
            return edit(desk, &block.id, member, key, value, scope);
        }
    }
    let doc = Doc::read(&*text);
    let props = doc.at(&panel.key_path).map(|node| Props::of(node, desk.reading));
    let own = props.map_or_else(|| key.to_owned(), |props| key_to_write(&props, key, desk.reading.minmode));
    let path: Vec<_> = panel.key_path.iter().chain([&own]).collect();
    let mut files = Named::default();
    files.set(&*panel.file, kv::set(&text, &path, value, Some(desk.reading.env)));
    let together = ["inspect:", &panel.id, ":", key].concat();
    Some(Change { label: ["Edit ", &panel.file].concat(), files, key: Some(together), focus: None })
}
