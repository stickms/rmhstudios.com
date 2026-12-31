//! `server/socket-server/handlers/neon-driftway.ts`.

use std::sync::Arc;

use serde_json::Value;

use crate::hub::{Hub, Who};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &[];

/// What it keeps in memory.
#[derive(Default)]
pub struct State {}

pub async fn event(_hub: &Arc<Hub>, _who: Who, _event: &str, _data: Value) {}

pub fn disconnect(_hub: &Arc<Hub>, _who: &Who) {}
