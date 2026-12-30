//! RMHTube: watching together. `engine` has the rules with no page in them: the room as the hub tells it, the sync
//! maths and the drift planner, and what a pasted link is. `ui` is the landing page, `/rmhtube`. The room
//! (`/rmhtube/<code>`) and the party pages are React's (docs/web-rs.md); the engine is what the room will stand on.

pub mod engine;
pub mod ui;

kit::page!(ui::Stage);
