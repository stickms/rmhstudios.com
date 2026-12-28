//! The parts of a page that run in the browser. Each is drawn on the server like everything else, and taken over by the
//! same code in the browser. An island's props travel in the page, so they are small and never secret.
//!
//! An island must draw the same thing on both sides the first time: anything only the browser knows (storage, the
//! window's size, a request's answer) goes into a signal afterwards.

mod inbox;

pub use inbox::InboxBadge;
