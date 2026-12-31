//! The network schema, snapshots, commands on the wire and the reliable stream (lib/tf2-game/net). The
//! bytes are the TypeScript's, so either side can be either language (`tests/net_traces.rs`).

pub mod bitbuf;
pub mod clock;
pub mod event_codec;
mod event_wire;
pub mod lobby;
pub mod protocol;
pub mod pvs;
pub mod schema;
mod schema_tables;
pub mod snapshot;
pub mod string_table;
pub mod usercmd_codec;
