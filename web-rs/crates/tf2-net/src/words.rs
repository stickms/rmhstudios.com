//! The few words that both ends must spell alike.

macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $one:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($(#[$about])* $one),+ }
        impl $name {
            pub fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }
            pub fn read(value: &serde_json::Value) -> Option<Self> {
                match value.as_str()? { $($word => Some(Self::$one),)+ _ => None }
            }
        }
    };
}
pub(crate) use words;

/// The modes a room may have: TF2's, then CS:GO's.
pub const ROOM_MODES: [&str; 8] = ["ctf", "cp", "cp_ad", "koth", "pl", "arena", "de", "dm"];
pub const ROOM_GAMES: [&str; 2] = ["tf2", "csgo"];

pub const MAX_PLAYERS: usize = 24;
pub const MIN_PLAYERS: i32 = 2;
/// Bots included: the host uploads a stream of snapshots for each person.
pub const PEER_MAX_PLAYERS: usize = 12;
pub const ROOM_NAME_MAX: usize = 40;
/// An account's name.
pub const NAME_MAX: usize = 64;
pub const USER_ID_MAX: usize = 128;
/// What TF2's `say` takes.
pub const CHAT_MAX: usize = 127;
/// Somebody who dropped out keeps the seat this long.
pub const SEAT_GRACE_MS: f64 = 30_000.0;
/// The hub waits this long for a host to come back before the successor takes over.
pub const MIGRATE_GRACE_MS: f64 = 2_000.0;

words!(
    /// How somebody reaches the host, as the scoreboard shows it.
    Path {
        /// The host itself.
        Host = "host",
        Direct = "direct",
        /// Through a TURN server.
        Turn = "turn",
        /// Through the games hub, when nothing else works.
        Relayed = "relayed",
    }
);

words!(
    /// Why the host ends a member's match, as it says itself.
    Goodbye {
        HostLeft = "host-left",
        Kicked = "kicked",
        ServerError = "server-error",
        MapFailed = "map-failed",
        Congested = "congested",
        /// The match goes on in another member's browser: wait to be let in there.
        Migrating = "migrating",
    }
);
