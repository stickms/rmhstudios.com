//! The frame the Steam-like pages share: the masthead and its rooms, the Store's and the Community's sub-navs and the
//! foot (`SteamShell.tsx`, `StoreNav.tsx`, `CommunityNav.tsx`). `/games` draws the same rooms and foot.
//!
//! A page built on it:
//! - draws `steam::frame(Frame { path, title, sub, pending, class }, body)`;
//! - names its sheet `Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/<own>.css")))`
//!   (or `steam.css` alone), with `route: "/_site/tools/"`;
//! - asks [`SHELL_ASK`] in `member_asks` and reads the count with [`pending`], for the badge on Community and Trade
//!   Offers. A page whose own answers already hold the count passes it straight in.
//!
//! For controls of its own it has `.mq-text-btn`, `.mq-note` and `.mq-sr`; `.mq-page [hidden]` hides.

mod frame;
pub mod guide;
pub mod history;
mod library;
pub mod title;
pub mod updates;

pub use frame::{Frame, Sub, foot, frame, rooms};
pub use library::shelved;

use serde::Deserialize;

use super::Answers;

/// GET /api/games/shell: what the frame says about the reader. For `member_asks`.
pub const SHELL_ASK: &str = "/api/games/shell";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shell {
    pending_trades: u32,
}

/// The trade offers waiting, from the answer to [`SHELL_ASK`] at `index`. None at all without one: a visitor, or a
/// count that could not be read, which is no reason not to draw the page.
pub fn pending(answers: &Answers, index: usize) -> u32 {
    answers.found::<Shell>(index).map_or(0, |shell| shell.pending_trades)
}
