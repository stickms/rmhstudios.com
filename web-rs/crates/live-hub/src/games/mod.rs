//! The games and rooms of `server/socket-server`, one module for each handler. A connection comes here when its page
//! asked for one of them by name (`?hub=<name>`, `server/socket-server/live-hub.ts`).

pub mod controller;
pub mod economy;
pub mod globeset;
pub mod kowloon;
pub mod lights_out;
pub mod matchmaking;
pub mod neon_driftway;
pub mod party;
mod quiz;
pub mod rmhstudy;
pub mod rmhtype;
mod rmhtype_db;
mod rmhtype_run;
mod shared;
pub mod studio_jam;
pub mod velum;
pub mod vibe_room;

use std::sync::Arc;

use serde_json::Value;

use crate::hub::{Hub, Who};
use crate::limit::Rule;

/// `sanitizeUserName`.
pub(crate) fn user_name(raw: Option<&str>) -> String {
    let kept: String = site_api::js::trim(raw.unwrap_or_default())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
        .take(32)
        .collect();
    if kept.is_empty() { "Player".to_owned() } else { kept }
}

/// `sanitizeLobbyId`: nothing for what is no text.
pub(crate) fn lobby_id(raw: Option<&Value>) -> String {
    let Some(raw) = raw.and_then(Value::as_str) else { return String::new() };
    let kept: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    if kept.is_empty() { "default".to_owned() } else { kept }
}

/// A number below `most`, by chance.
pub(crate) fn below(most: u32) -> u32 {
    let mut bytes = [0; 4];
    // Only a room's code or a deal: nothing is kept shut by it.
    let _ = getrandom::fill(&mut bytes);
    u32::from_le_bytes(bytes) % most
}

/// `generateRoomCode`.
pub(crate) fn room_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    (0..6).map(|_| char::from(ALPHABET[below(32) as usize])).collect()
}

/// Each handler's memory, inside [`crate::hub::World`]: never locked over a wait.
#[derive(Default)]
pub struct States {
    pub controller: controller::State,
    pub globeset: globeset::State,
    pub kowloon: kowloon::State,
    pub lights_out: lights_out::State,
    pub matchmaking: matchmaking::State,
    pub neon_driftway: neon_driftway::State,
    pub party: party::State,
    pub rmhstudy: rmhstudy::State,
    pub rmhtype: rmhtype::State,
    pub studio_jam: studio_jam::State,
    pub velum: velum::State,
    pub vibe_room: vibe_room::State,
}

pub const RULES: &[&[Rule]] = &[
    controller::RULES,
    globeset::RULES,
    kowloon::RULES,
    lights_out::RULES,
    matchmaking::RULES,
    neon_driftway::RULES,
    party::RULES,
    rmhstudy::RULES,
    rmhtype::RULES,
    studio_jam::RULES,
    velum::RULES,
    vibe_room::RULES,
];

pub async fn event(hub: &Arc<Hub>, who: Who, family: &str, event: &str, data: Value) {
    if controller::FAMILIES.contains(&family) {
        return controller::event(hub, who, event, data).await;
    }
    if globeset::FAMILIES.contains(&family) {
        return globeset::event(hub, who, event, data).await;
    }
    if kowloon::FAMILIES.contains(&family) {
        return kowloon::event(hub, who, event, data).await;
    }
    if lights_out::FAMILIES.contains(&family) {
        return lights_out::event(hub, who, event, data).await;
    }
    if matchmaking::FAMILIES.contains(&family) {
        return matchmaking::event(hub, who, event, data).await;
    }
    if neon_driftway::FAMILIES.contains(&family) {
        return neon_driftway::event(hub, who, event, data).await;
    }
    if party::FAMILIES.contains(&family) {
        return party::event(hub, who, event, data).await;
    }
    if rmhstudy::FAMILIES.contains(&family) {
        return rmhstudy::event(hub, who, event, data).await;
    }
    if rmhtype::FAMILIES.contains(&family) {
        return rmhtype::event(hub, who, event, data).await;
    }
    if studio_jam::FAMILIES.contains(&family) {
        return studio_jam::event(hub, who, event, data).await;
    }
    if velum::FAMILIES.contains(&family) {
        return velum::event(hub, who, event, data).await;
    }
    if vibe_room::FAMILIES.contains(&family) {
        return vibe_room::event(hub, who, event, data).await;
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    controller::disconnect(hub, who);
    globeset::disconnect(hub, who);
    kowloon::disconnect(hub, who);
    lights_out::disconnect(hub, who);
    matchmaking::disconnect(hub, who);
    neon_driftway::disconnect(hub, who);
    party::disconnect(hub, who);
    rmhstudy::disconnect(hub, who);
    rmhtype::disconnect(hub, who);
    studio_jam::disconnect(hub, who);
    velum::disconnect(hub, who);
    vibe_room::disconnect(hub, who);
}
