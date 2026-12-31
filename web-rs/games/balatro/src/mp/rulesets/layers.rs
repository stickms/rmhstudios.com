//! `rulesets/layers.ts`.

use super::{LayerDef, RULES};
use kit::data::Text;

pub fn get_layer(name: &str) -> Option<&'static LayerDef> {
    RULES.layers.0.iter().find(|l| l.name.0 == name)
}

pub fn layer_names() -> impl Iterator<Item = &'static str> {
    RULES.layers.0.iter().map(|l| l.name.0)
}

/// Layers a private lobby's host may toggle, in the order they are kept in.
pub fn advanced_layers() -> impl Iterator<Item = &'static str> {
    RULES.layers.0.iter().filter(|l| l.advanced).map(|l| l.name.0)
}

pub fn attrition_bans() -> &'static [Text] {
    RULES.attrition_bans.0
}

pub fn trap_cards() -> &'static [Text] {
    RULES.trap_cards.0
}

pub fn trap_packs() -> &'static [Text] {
    RULES.trap_packs.0
}
