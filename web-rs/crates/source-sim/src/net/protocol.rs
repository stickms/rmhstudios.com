//! `net/protocol.ts`: the reliable stream. One packet per client per tick that has something to say:
//! string definitions, events, the server's hello, who is here and the scores.

use super::bitbuf::{BitReader, BitWriter, to_uint32};
use super::event_codec::{WireEvent, read_event};
use super::string_table::ClientStringTable;
use crate::game::v::js;

pub const RELIABLE_TAG: u32 = 0x52;
const MSG_STRING: u32 = 1;
const MSG_EVENT: u32 = 2;
const MSG_HELLO: u32 = 3;
const MSG_PLAYER: u32 = 4;
const MSG_SCORES: u32 = 5;

/// What the scoreboard lists for the local player, in this order.
pub const SCORE_STATS: [&str; 13] = [
    "destruction",
    "captures",
    "defenses",
    "dominations",
    "revenge",
    "healing",
    "invulns",
    "teleports",
    "headshots",
    "backstabs",
    "bonus",
    "support",
    "damage",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hello {
    /// The client's player entity id (−1 before it has one).
    pub local_entity: f64,
    pub map: String,
    pub mode: String,
    pub max_players: f64,
    /// The match seed.
    pub seed: f64,
    pub name: String,
    /// Ticks between snapshots.
    pub snapshot_interval: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerInfo {
    pub entity: f64,
    /// False when the player left.
    pub present: bool,
    pub name: String,
    pub bot: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScoreRow {
    pub entity: f64,
    pub score: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub ping_ms: f64,
    pub dominating: f64,
    /// The receiving client's own row: its numbers in `SCORE_STATS` order.
    pub stats: Option<Vec<f64>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReliableMessage {
    String { id: f64, value: String },
    Event(WireEvent),
    Hello(Hello),
    Player(PlayerInfo),
    Scores { rows: Vec<ScoreRow>, map_ends_at: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedReliable {
    pub tick: f64,
    pub messages: Vec<ReliableMessage>,
}

/// Builds one reliable packet.
#[derive(Debug, Default)]
pub struct ReliableWriter {
    w: BitWriter,
    count: usize,
}

impl ReliableWriter {
    pub fn begin(&mut self, tick: f64) {
        self.w.reset(0);
        self.count = 0;
        self.w.write_u8(f64::from(RELIABLE_TAG));
        self.w.write_var_uint(tick);
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn head(&mut self, kind: u32) -> &mut BitWriter {
        self.count += 1;
        self.w.write_bit(true);
        self.w.write_bits(kind, 4);
        &mut self.w
    }

    pub fn string(&mut self, id: f64, value: &str) {
        let w = self.head(MSG_STRING);
        w.write_var_uint(id);
        w.write_string(value, 256);
    }

    /// A pre-encoded event (`write_event`).
    pub fn event(&mut self, bytes: &[u8], bit_length: usize) {
        self.head(MSG_EVENT).write_bits_from(bytes, bit_length);
    }

    pub fn hello(&mut self, h: &Hello) {
        let w = self.head(MSG_HELLO);
        w.write_var_uint(h.local_entity + 1.0);
        w.write_string(&h.map, 64);
        w.write_string(&h.mode, 16);
        w.write_u8(h.max_players);
        w.write_var_uint(f64::from(to_uint32(h.seed)));
        w.write_string(&h.name, 128);
        w.write_u8(h.snapshot_interval);
    }

    pub fn player(&mut self, p: &PlayerInfo) {
        let w = self.head(MSG_PLAYER);
        w.write_var_uint(p.entity);
        w.write_bit(p.present);
        if p.present {
            w.write_string(&p.name, 128);
            w.write_bit(p.bot);
        }
    }

    pub fn scores(&mut self, rows: &[ScoreRow], map_ends_at: f64) {
        let w = self.head(MSG_SCORES);
        w.write_var_uint(js::max(0.0, js::round(map_ends_at)));
        w.write_var_uint(rows.len() as f64);
        for r in rows {
            w.write_var_uint(r.entity);
            w.write_var_int(r.score);
            w.write_var_uint(r.kills);
            w.write_var_uint(r.deaths);
            w.write_var_uint(r.assists);
            w.write_var_uint(js::min(9999.0, js::max(0.0, js::round(r.ping_ms))));
            w.write_var_uint(r.dominating);
            w.write_bit(r.stats.is_some());
            if let Some(stats) = &r.stats {
                for i in 0..SCORE_STATS.len() {
                    w.write_var_uint(js::max(0.0, js::round(stats.get(i).copied().unwrap_or(0.0))));
                }
            }
        }
    }

    /// The packet; `None` when it carries no message.
    pub fn finish(&mut self) -> Option<Vec<u8>> {
        if self.count == 0 {
            return None;
        }
        self.w.write_bit(false);
        Some(self.w.to_bytes())
    }
}

/// Decodes a reliable packet, applying string definitions to `table` as it goes. `None` when malformed.
pub fn decode_reliable(bytes: &[u8], table: &mut ClientStringTable) -> Option<DecodedReliable> {
    let mut r = BitReader::new(bytes);
    if r.read_u8() != RELIABLE_TAG {
        return None;
    }
    let tick = r.read_var_uint();
    let mut messages = Vec::new();
    let mut guard = 0;
    while r.read_bit() {
        guard += 1;
        if guard > 100_000 || r.overflowed {
            return None;
        }
        match r.read_bits(4) {
            MSG_STRING => {
                let id = r.read_var_uint();
                let value = r.read_string(256);
                table.define(id, &value);
                messages.push(ReliableMessage::String { id, value });
            }
            MSG_EVENT => {
                let lookup = |id| table.get(id).map(str::to_owned);
                messages.push(ReliableMessage::Event(read_event(&mut r, &lookup)));
            }
            MSG_HELLO => messages.push(ReliableMessage::Hello(Hello {
                local_entity: r.read_var_uint() - 1.0,
                map: r.read_string(64),
                mode: r.read_string(16),
                max_players: f64::from(r.read_u8()),
                seed: r.read_var_uint(),
                name: r.read_string(128),
                snapshot_interval: f64::from(r.read_u8()),
            })),
            MSG_PLAYER => {
                let entity = r.read_var_uint();
                let present = r.read_bit();
                let name = if present { r.read_string(128) } else { String::new() };
                let bot = present && r.read_bit();
                messages.push(ReliableMessage::Player(PlayerInfo { entity, present, name, bot }));
            }
            MSG_SCORES => {
                let map_ends_at = r.read_var_uint();
                let n = r.read_var_uint();
                if n > 64.0 {
                    return None;
                }
                let mut rows = Vec::new();
                for _ in 0..n as usize {
                    rows.push(ScoreRow {
                        entity: r.read_var_uint(),
                        score: r.read_var_int(),
                        kills: r.read_var_uint(),
                        deaths: r.read_var_uint(),
                        assists: r.read_var_uint(),
                        ping_ms: r.read_var_uint(),
                        dominating: r.read_var_uint(),
                        stats: r.read_bit().then(|| (0..SCORE_STATS.len()).map(|_| r.read_var_uint()).collect()),
                    });
                }
                messages.push(ReliableMessage::Scores { rows, map_ends_at });
            }
            _ => return None,
        }
    }
    if r.overflowed {
        return None;
    }
    Some(DecodedReliable { tick, messages })
}
