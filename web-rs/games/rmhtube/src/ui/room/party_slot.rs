//! Where the room draws the watch-party games (`party.rs`): the button in the header with the panel it opens, and what
//! lies over the video.

use kit::{Html, html};

use super::super::party::Party;
use crate::engine::types::Room;

/// `<PartyLauncher />`, in the header's row of buttons.
pub fn launcher(party: &Party, room: &Room) -> Html {
    html! { (party.launcher()) (party.panel(room)) }
}

/// `<PartyOverlaySlot />`, over the video.
pub fn overlay(party: &Party) -> Html {
    party.overlay()
}
