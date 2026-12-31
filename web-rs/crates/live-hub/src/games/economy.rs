//! `server/socket-server/economy.ts`: XP and quests for finishing something in a hub app.

use std::sync::Arc;

use crate::hub::Hub;

/// `awardAppProgress`: `quest` is its type and by how much.
pub fn award(_hub: &Arc<Hub>, _user_id: &str, _xp: i64, _quest: Option<(&'static str, i64)>) {}
