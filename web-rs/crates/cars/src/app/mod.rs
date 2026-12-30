//! The two apps, drawn by the same code on the server and in the browser. The server draws them from what it asked for
//! and leaves that beside them; the browser draws them again from it, with their state in signals. The views hold no
//! handlers: an element says what it does in `data-act` (a press) or `data-field` (typing), and `browser/` hears it.

// The server draws the state and never changes it: what only the browser reads is not dead.
#![cfg_attr(not(feature = "hydrate"), allow(dead_code))]

pub mod calc;
pub mod drive;
pub mod fmt;
pub mod ride;
pub mod state;
pub mod trip;
pub mod types;
pub mod ui;
