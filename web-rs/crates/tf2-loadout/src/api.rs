//! What `/api/tf2-loadout/*` sends and takes.

use kit::names;
use serde::{Deserialize, Serialize};

use crate::assistant::Action;
use crate::catalog::TfClass;
use crate::loadout::LoadoutSlots;

pub const LOADOUTS_URL: &str = "/api/tf2-loadout/loadouts";
pub const ASSISTANT_URL: &str = "/api/tf2-loadout/ai";
/// Saved loadouts of one account, all classes together.
pub const MAX_PER_USER: usize = 100;
/// Characters.
pub const MAX_TITLE: usize = 80;
pub const MAX_DESCRIPTION: usize = 2000;

names!(Visibility { Private = "PRIVATE", Unlisted = "UNLISTED", Public = "PUBLIC" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
}

/// The loadout another was copied from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub id: String,
    pub slug: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub tf_class: TfClass,
    pub visibility: Visibility,
    /// By a moderator. Only its owner is ever sent one: it is private and cannot be published again.
    pub removed: bool,
    pub slots: LoadoutSlots,
    pub author: Option<Author>,
    pub like_count: u32,
    pub fork_count: u32,
    pub created_at: String,
    pub updated_at: String,
    pub fork_of: Option<Origin>,
    pub liked: bool,
    /// Said of one loadout asked for by itself, and not in a list.
    #[serde(default)]
    pub is_owner: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutPage {
    pub items: Vec<Loadout>,
    pub next_cursor: Option<String>,
}

/// To save one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutBody {
    pub title: String,
    pub description: String,
    pub tf_class: TfClass,
    pub slots: LoadoutSlots,
    pub visibility: Visibility,
}

/// What the assistant answers. When it is `unavailable` the page answers by itself ([`crate::assistant::suggest`]).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub reply: String,
    pub actions: Vec<Action>,
    pub dropped: u32,
    pub unavailable: bool,
}
