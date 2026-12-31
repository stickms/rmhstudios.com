//! `net-schema.ts`: Counter-Strike's records on the wire, in its range of the shared registry (512 to 575).

pub use crate::net_tables::SCHEMAS;
use source_sim::net::schema;

pub const NET_CS_PLAYER: u32 = 512;
pub const NET_CS_WEAPON: u32 = 513;
/// The round state beside the shared rules record.
pub const NET_CS_RULES: u32 = 514;
pub const NET_CS_C4: u32 = 515;
pub const NET_CS_GRENADE: u32 = 516;
/// A smoke cloud or a fire.
pub const NET_CS_AREA: u32 = 517;
pub const NET_CS_DROPPED: u32 = 518;

/// Puts the schemas into the registry. Registering again is fine.
pub fn register() {
    for s in SCHEMAS {
        schema::register(s).expect("Counter-Strike's ids are its own");
    }
}
