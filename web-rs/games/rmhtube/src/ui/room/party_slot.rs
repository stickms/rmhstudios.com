//! Where the room asks for the watch-party games (`components/rmhtube/party/PartyLauncher.tsx`): the button in the
//! header, the panel it opens, and what lies over the video. They are written apart, under `ui/party*`; until they
//! are, these are empty, and `page.json` leaves the room to React.

use kit::{Html, html};

/// `<PartyLauncher />`, in the header's row of buttons.
pub fn launcher() -> Html {
    html! {}
}

/// `<PartyOverlaySlot />`, over the video.
pub fn overlay() -> Html {
    html! {}
}
