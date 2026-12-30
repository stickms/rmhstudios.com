//! What the page needs of multiplayer's session and mailbox. [`open`] is where `crate::mp` is joined on: until then
//! there is none, and the game says nothing of it beyond its own menu.

use std::rc::Rc;

use super::runtime::MpHost;
use crate::engine::entry::{Handover, HubState, Invited, MpIntent};

/// What the page hears of the session, read off the mailbox.
pub enum Seen {
    /// Lua's `mp_open`, again.
    Open(MpIntent),
    /// Lua's `mp_log`; `loud` for warnings and errors.
    Log { loud: bool, line: String },
    /// `net_status` as it goes to Lua.
    Hub(HubState),
    /// `lobby_view` as it goes to Lua.
    Lobby { code: String, is_host: bool },
    /// `ui_join_clipboard`
    JoinClipboard,
    /// `ui_copy_code`
    CopyCode,
    /// `ui_leave`
    Leave,
    /// `ui_invite`: the invite dialog.
    Invite,
    /// The invites sent to friends for a lobby, whenever one changes.
    Invited { code: String, sent: Vec<(String, Invited)> },
}

/// How the multiplayer pack fares, for Lua (`mp_pack`).
pub enum PackStatus {
    Loading(f64),
    Ready,
    Error(String),
}

/// The mailbox and the session on it. One thread: none of these may wait, and `Seen` may be said from any of them.
pub trait Link {
    fn pack(&self, status: PackStatus);
    /// `lobby_error {code}` to Lua.
    fn lobby_error(&self, code: &str);
    /// `startMultiplayer`, once. `done` says whether a session runs.
    fn start(&self, intent: MpIntent, invite: Option<String>, done: Box<dyn FnOnce(bool)>);
    /// Joins a lobby by code. False when there is no session to.
    fn join(&self, code: &str) -> bool;
    fn set_hidden(&self, hidden: bool);
    /// A hub invite of a friend into the lobby `code`.
    fn invite(&self, code: &str, user_id: &str);
    /// Stops the session and the mailbox.
    fn stop(&self);
}

/// Makes the mailbox (`crate::mp::bridge`, over `host.fs`, `host.on_move` and `host.on_delete`, or polling when
/// `!host.tracking`) from what the stub hands over, and hears it.
pub fn open(host: Rc<MpHost>, handover: Handover, seen: Rc<dyn Fn(Seen)>) -> Option<Rc<dyn Link>> {
    let _ = (host, handover, seen);
    None
}
