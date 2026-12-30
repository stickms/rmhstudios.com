//! RMHTube: watching together. `engine` has the rules with no page in them: the room as the hub tells it, the sync
//! maths and the drift planner, and what a pasted link is. The React version (`lib/rmhtube/`, `components/rmhtube/`)
//! has the same rules, and answers where this one does not (docs/web-rs.md).

pub mod engine;
