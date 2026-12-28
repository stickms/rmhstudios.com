//! The parts of a page that run in the browser. Each is drawn on the server like everything else, and taken over by the
//! same code in the browser. An island's props travel in the page, so they are small and never secret.
//!
//! An island must draw the same thing on both sides the first time: anything only the browser knows (storage, the
//! window's size, a request's answer) goes into a signal afterwards.

mod account;
pub mod dialog;
#[cfg(feature = "hydrate")]
pub mod dialogs;
mod inbox;
pub mod menu;
mod search_field;
pub mod sign_out;
mod stem_more;
#[cfg(feature = "hydrate")]
pub mod toast;
#[cfg(feature = "hydrate")]
pub mod tooltip;

pub use account::ShellAccount;
pub use inbox::InboxBadge;
pub use search_field::SearchField;
pub use stem_more::StemMore;
