//! Hub limits and the protocol version (`net/limits.ts`).

/// The tail of the content hash, so two builds that disagree on it never meet in a lobby.
pub const MP_PROTOCOL_VERSION: u32 = 1;

pub mod balatro {
    pub const MAX_PLAYERS: usize = 16;
    pub const MAX_SPECTATORS: usize = 8;
    pub const PARTY_MAX: usize = 8;
    pub const SDP_MAX_LENGTH: usize = 16_384;
    pub const CANDIDATE_MAX_LENGTH: usize = 512;
    pub const PEER_ID_LENGTH: usize = 12;
    pub const TOKEN_LENGTH: usize = 24;
    pub const HOST_GRACE_MS: u32 = 30_000;
    pub const MIGRATE_GRACE_MS: u32 = 2_000;
    pub const SEAT_GRACE_MS: u32 = 120_000;
    pub const CATCH_UP_LIMIT_MS: u32 = 180_000;
    pub const MAX_ROOMS: usize = 1_000;
    pub const INVITES_PER_MIN: u32 = 20;

    /// The room code's alphabet has no I, O, 0 or 1.
    pub fn is_code(s: &str) -> bool {
        s.len() == 6 && s.bytes().all(|b| matches!(b, b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'2'..=b'9'))
    }

    /// `^[0-9a-f]{24}-v\d+$`
    pub fn is_content_hash(s: &str) -> bool {
        let Some((hash, version)) = s.split_once("-v") else { return false };
        hash.len() == 24
            && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && !version.is_empty()
            && version.bytes().all(|b| b.is_ascii_digit())
    }
}

pub mod relay {
    pub const MAX_PEERS_PER_ROOM: usize = 15;
    pub const BYTES_PER_SEC: u32 = 8 * 1024;
    pub const BURST_BYTES: u32 = 64 * 1024;
    pub const MAX_DEBT_BYTES: u32 = 1 << 20;
    pub const MAX_PACKET_BYTES: usize = 16 * 1024 + 64;
}
