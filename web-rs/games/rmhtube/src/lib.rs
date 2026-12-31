//! RMHTube: watching together. `engine` has the rules with no page in them: the room as the hub tells it, the sync
//! maths, the drift planner and the player's tick, what a pasted link is, and the watch party's rules. `ui` is the
//! landing page, `/rmhtube`, a party's page, and the watch room (`ui/room`), whose videos are played by the elements
//! React uses (`shim/room.ts`).
//!
//! The room, `/rmhtube/<code>`, is left to React for as long as `page.json` names no `under`. With `"under": "Watch
//! Room"` there, Rust serves it. Not carried over: the pop-out window that holds the video and the chat together
//! (Document Picture-in-Picture, Chrome and Edge); here the button opens the video alone.

pub mod engine;
pub mod ui;

kit::page!(ui::Stage);
