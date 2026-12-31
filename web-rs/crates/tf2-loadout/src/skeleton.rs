//! How boots, gloves, sleeves and capes are worn: their mesh hangs on the player's own bones and not on one of them, so
//! that each boot follows its own foot. The sync marks such a cosmetic (`boneMerge`) and gives it a copy of the class's
//! bones; here each of those becomes the player's bone of the same name.

/// A bone of a skeleton, by its name in the file, which no other bone of it has. `parent` is its place
/// in the same list, None when it is under no bone.
#[derive(Clone, Copy, Debug)]
pub struct Joint<'a> {
    pub name: &'a str,
    pub parent: Option<usize>,
}

/// What becomes of a cosmetic's bones.
#[derive(Clone, Debug, PartialEq)]
pub struct Merge {
    /// For each, the player's bone that takes its place, or None for one the player lacks (a spring, cloth, a prop).
    /// The ways to the bones at rest stay the cosmetic's own for all of them.
    pub joints: Vec<Option<usize>>,
    /// Those the player lacks that hung under one it has: each goes under that bone of the player, with the place it
    /// had under its own. Whatever hangs under it goes with it. They are taken off with the cosmetic.
    pub moved: Vec<(usize, usize)>,
}

/// None when there is nothing to hang on, or nothing to hang.
///
/// A bone the player lacks is not swapped for the one it hung from: its corners would then be moved by the way to
/// another bone, and thrown far from where the model has them.
pub fn merge(own: &[Joint], player: &[Joint]) -> Option<Merge> {
    // One that has no bone above it: where a loose bone goes that is under none itself.
    let top = player.iter().position(|joint| joint.parent.is_none()).or((!player.is_empty()).then_some(0))?;
    if own.is_empty() {
        return None;
    }
    let find = |name: &str| player.iter().position(|joint| joint.name == name);
    let joints: Vec<Option<usize>> = own.iter().map(|joint| find(joint.name)).collect();
    let moved = own.iter().enumerate().filter(|(at, _)| joints[*at].is_none()).filter_map(|(at, joint)| {
        let under = match joint.parent {
            Some(parent) => joints.get(parent).copied().flatten()?,
            None => top,
        };
        Some((at, under))
    });
    let moved = moved.collect();
    Some(Merge { joints, moved })
}
