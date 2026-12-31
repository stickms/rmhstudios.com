//! The way into multiplayer: the invite in an address or on the clipboard, the stub that waits for Lua's `mp_open`
//! (`BalatroPage.tsx`), and what the page shows of a session.

use kit::json::{self, Raw};
use serde::Deserialize;

use crate::net::limits::balatro::is_code;

/// Where Lua's batches land (`BRIDGE_PATHS.OUT`).
pub const MP_OUT: &str = "/rmh/net/out";

/// Why multiplayer was opened: Lua's `mp_open` intents, plus `Sp` (mount only, no session).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpIntent {
    Menu,
    Join,
    Rejoin,
    Invite,
    Sp,
}

impl MpIntent {
    /// An intent nobody knows opens the menu.
    pub fn of(word: &str) -> Self {
        match word {
            "join" => Self::Join,
            "rejoin" => Self::Rejoin,
            "invite" => Self::Invite,
            _ => Self::Menu,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubState {
    Connected,
    Connecting,
    Offline,
}

/// What became of an invite to a friend (`InviteOutcome`, or under way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invited {
    Sending,
    Sent,
    NotFriends,
    NotFound,
    RateLimited,
    AuthRequired,
    Offline,
    Failed,
}

/// What the toolbar shows of multiplayer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpViewState {
    /// A session runs: the multiplayer buttons show.
    pub active: bool,
    pub hub: Option<HubState>,
    /// The current lobby's code, while in one.
    pub code: Option<String>,
    pub is_host: bool,
    pub invite_open: bool,
    /// The friends invited to the lobby `code`, by user id.
    pub invited: Vec<(String, Invited)>,
}

/// What the stub hands to the mailbox: the last Lua seq it took and the batches read after it.
#[derive(Debug, Default, PartialEq)]
pub struct Handover {
    pub last_lua_seq: f64,
    pub backlog: Vec<String>,
}

/// Until multiplayer runs, one look at each of Lua's batches for `mp_open`.
#[derive(Default)]
pub struct Stub {
    handover: Handover,
    opened: bool,
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    s: Option<Raw>,
    #[serde(default)]
    t: Option<Raw>,
    #[serde(default)]
    d: Option<Raw>,
}

#[derive(Deserialize)]
struct Open {
    #[serde(default)]
    intent: Option<Raw>,
}

fn of<T: serde::de::DeserializeOwned>(raw: Option<&Raw>) -> Option<T> {
    raw.and_then(|raw| json::read(&raw.0))
}

impl Stub {
    /// One batch. The intent, the first time one says `mp_open`.
    pub fn read(&mut self, text: &str) -> Option<MpIntent> {
        if self.opened {
            self.handover.backlog.push(text.to_owned());
            return None;
        }
        let mut lines = text.split('\n');
        while let Some(line) = lines.next() {
            // The mailbox validates; the stub only looks for its cue.
            let Some(line) = json::read::<Line>(line) else { continue };
            let Some(s) = of::<f64>(line.s.as_ref()) else { continue };
            self.handover.last_lua_seq = s;
            if of::<String>(line.t.as_ref()).as_deref() != Some("mp_open") {
                continue;
            }
            self.opened = true;
            self.handover.backlog.push(lines.collect::<Vec<_>>().join("\n"));
            let intent = of::<Open>(line.d.as_ref()).and_then(|d| of::<String>(d.intent.as_ref()));
            return Some(intent.map_or(MpIntent::Menu, |word| MpIntent::of(&word)));
        }
        None
    }

    pub fn handover(&mut self) -> Handover {
        Handover { last_lua_seq: self.handover.last_lua_seq, backlog: std::mem::take(&mut self.handover.backlog) }
    }
}

/// A lobby code from an address or a paste as something joinable (`sanitizeLobbyCode`):
/// `^[A-Za-z0-9][A-Za-z0-9_-]{2,31}$`.
pub fn sanitize_lobby_code(raw: &str) -> Option<&str> {
    let code = raw.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let good = (3..=32).contains(&code.len())
        && code.starts_with(|c: char| c.is_ascii_alphanumeric())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    good.then_some(code)
}

/// `decodeURIComponent`; None where it would throw.
pub fn percent_decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let mut hex = || char::from(bytes.next()?).to_digit(16);
            out.push((hex()? * 16 + hex()?) as u8);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// A lobby code from clipboard text: the code itself, or an invite link carrying it.
pub fn code_from_clipboard(text: &str) -> Option<String> {
    let text = text.trim();
    let linked = text.match_indices("lobby=").find_map(|(at, word)| {
        if !text[..at].ends_with(['?', '&']) {
            return None;
        }
        let value = &text[at + word.len()..];
        let end = value.find(|c: char| c == '&' || c == '#' || c.is_whitespace()).unwrap_or(value.len());
        Some(&value[..end]).filter(|v| !v.is_empty())
    });
    let raw = match linked {
        Some(value) => percent_decode(value)?,
        None => text.to_owned(),
    };
    let code = raw.trim().to_uppercase();
    is_code(&code).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stub_keeps_what_follows_its_cue() {
        let mut stub = Stub::default();
        assert_eq!(stub.read("{\"ack\":1}\nnonsense\n{\"s\":1,\"t\":\"x\"}\n"), None);
        let batch = "{\"s\":2,\"t\":\"mp_open\",\"d\":{\"intent\":\"join\"}}\n{\"s\":3}\n";
        assert_eq!(stub.read(batch), Some(MpIntent::Join));
        assert_eq!(stub.read("later"), None);
        let handover = stub.handover();
        assert_eq!(handover, Handover { last_lua_seq: 2.0, backlog: vec!["{\"s\":3}\n".into(), "later".into()] });
        assert_eq!(Stub::default().read("{\"s\":1,\"t\":\"mp_open\"}"), Some(MpIntent::Menu));
        assert_eq!(Stub::default().read("{\"s\":\"1\",\"t\":\"mp_open\"}"), None);
    }

    #[test]
    fn codes_are_read_as_the_site_reads_them() {
        assert_eq!(sanitize_lobby_code(" AB12CD\n"), Some("AB12CD"));
        for bad in ["ab", "-abc", "a b", "é12", &"a".repeat(33)] {
            assert_eq!(sanitize_lobby_code(bad), None, "{bad}");
        }
        assert_eq!(code_from_clipboard(" abcdef "), Some("ABCDEF".into()));
        assert_eq!(code_from_clipboard("https://x.test/balatro?lobby=abc234&x=1"), Some("ABC234".into()));
        assert_eq!(code_from_clipboard("join ?lobby=%41BC234 now"), Some("ABC234".into()));
        for bad in ["ABCDE1", "ABCDE", "?lobby=%", "?lobby=&x", ""] {
            assert_eq!(code_from_clipboard(bad), None, "{bad}");
        }
    }
}
