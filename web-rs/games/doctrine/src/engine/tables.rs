//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Map, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Rank {
    pub name: Text,
    pub min_xp: i64,
    pub badge: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tier {
    pub name: Text,
    pub color: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Sahur {
    pub xp_multiplier: i64,
    pub greeting: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Divisive {
    pub boost: i64,
    pub suppress: i64,
    pub min_reactions: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub ranks: List<Rank>,
    pub tiers: Map<Tier>,
    pub phase: Text,
    pub sahur: Sahur,
    pub divisive: Divisive,
    /// `(action, label key)` of the XP ledger.
    pub labels: List<(Text, Text)>,
    /// `(code, the language's own name)`.
    pub locales: List<(Text, Text)>,
}

/// The inside of each lucide drawing the pages use.
pub type Icons = Map<Text>;
