//! The shapes of `data/rules.json`, which `build.rs` reads too. A field of the table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Flag(bool),
    Num(f64),
    Word(Text),
}

impl std::fmt::Debug for Scalar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Flag(v) => write!(f, "Scalar::Flag({v:?})"),
            Self::Num(v) => write!(f, "Scalar::Num({v:?})"),
            Self::Word(v) => write!(f, "Scalar::Word({v:?})"),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerFlags {
    pub enemy_location_disabled: Option<bool>,
    pub timer_display_threshold: Option<f64>,
    /// `default`, `majorleague` or `sandbox`.
    pub comeback: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerTimer {
    pub pvp_base: Option<f64>,
    pub pvp_hand_increment: Option<f64>,
    pub mode: Option<Text>,
    pub mult: Option<f64>,
    pub pressure_plus_hand: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerDef {
    pub name: Text,
    pub multiplayer_content: Option<bool>,
    #[serde(default)]
    pub banned: List<Text>,
    #[serde(default)]
    pub banned_silent: List<Text>,
    #[serde(default)]
    pub reworked: List<Text>,
    #[serde(default)]
    pub included: List<Text>,
    #[serde(default)]
    pub spectral_banned_enhancements: List<Text>,
    #[serde(default)]
    pub stickers: List<Text>,
    #[serde(default)]
    pub game_modifiers: List<(Text, Scalar)>,
    #[serde(default)]
    pub starting_params: List<(Text, f64)>,
    #[serde(default)]
    pub hook: bool,
    #[serde(default)]
    pub force_options: List<(Text, Scalar)>,
    pub flags: Option<LayerFlags>,
    pub timer: Option<LayerTimer>,
    #[serde(default)]
    pub advanced: bool,
    pub group: Option<Text>,
    #[serde(default)]
    pub overrides: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RulesetDef {
    pub key: Text,
    pub short: Text,
    pub layers: List<Text>,
    pub multiplayer_content: Option<bool>,
    #[serde(default)]
    pub default_modifiers: List<Text>,
    #[serde(default)]
    pub force_options: List<(Text, Scalar)>,
    pub extra: bool,
    #[serde(default)]
    pub packs: List<Text>,
    #[serde(default)]
    pub banned: List<Text>,
    #[serde(default)]
    pub banned_silent: List<Text>,
    #[serde(default)]
    pub reworked: List<Text>,
    #[serde(default)]
    pub included: List<Text>,
    #[serde(default)]
    pub spectral_banned_enhancements: List<Text>,
    #[serde(default)]
    pub stickers: List<Text>,
    #[serde(default)]
    pub game_modifiers: List<(Text, Scalar)>,
    #[serde(default)]
    pub starting_params: List<(Text, f64)>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    pub layers: List<LayerDef>,
    pub rulesets: List<RulesetDef>,
    pub attrition_bans: List<Text>,
    pub trap_cards: List<Text>,
    pub trap_packs: List<Text>,
    pub sandbox_active_jokers: List<Text>,
    pub sandbox_idols: List<Text>,
    pub extra_credit_jokers: List<Text>,
    pub private_rulesets: List<Text>,
    pub casual_vote_rulesets: List<Text>,
    pub practice_rulesets: List<Text>,
    pub trap_vote_rulesets: List<Text>,
    pub vanilla_decks: List<Text>,
    pub mp_decks: List<Text>,
}
