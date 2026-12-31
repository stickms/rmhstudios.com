//! The shapes of the rules data, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

/// A fixed set of words, each with the text the sheet's JSON has for it.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($one:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum $name { $(#[serde(rename = $word)] $one),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$one),+];
            pub fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }
            pub fn from_word(word: &str) -> Option<Self> {
                match word { $($word => Some(Self::$one),)+ _ => None }
            }
        }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(match self { $(Self::$one => concat!(stringify!($name), "::", stringify!($one))),+ })
            }
        }
    };
}
pub(crate) use words;

words!(Ability { Str = "str", Dex = "dex", Con = "con", Int = "int", Wis = "wis", Cha = "cha" });

/// A named block of rules text (a trait, a class feature, a feat benefit).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesText {
    pub name: Text,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelFeature {
    pub level: i32,
    pub name: Text,
    pub text: Text,
}

// ── D&D 5e ──────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eSpellcasting {
    pub ability: Ability,
    /// `full`, `half`, `third` or `pact`.
    pub progression: Text,
    pub cantrips: List<i32>,
    pub prepared: List<i32>,
    pub list: Text,
    pub ritual_casting: Option<bool>,
    pub spellbook: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dnd5eResource {
    pub name: Text,
    /// By class level; a number is written out.
    pub values: List<Text>,
    pub recharge: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlwaysPrepared {
    pub level: i32,
    pub spells: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eSubclass {
    pub id: Text,
    pub name: Text,
    pub summary: Text,
    pub features: List<LevelFeature>,
    pub spellcasting: Option<Dnd5eSpellcasting>,
    #[serde(default)]
    pub always_prepared: List<AlwaysPrepared>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillChoices {
    pub count: i32,
    pub from: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Multiclass {
    pub abilities: List<Ability>,
    pub any: Option<bool>,
    pub proficiencies_gained: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eClass {
    pub id: Text,
    pub name: Text,
    pub hit_die: i32,
    pub primary_ability: List<Ability>,
    pub saves: List<Ability>,
    pub skill_choices: SkillChoices,
    pub armor_training: List<Text>,
    pub weapon_proficiencies: List<Text>,
    #[serde(default)]
    pub tool_proficiencies: List<Text>,
    pub multiclass: Multiclass,
    pub starting_equipment: Text,
    pub subclass_level: i32,
    pub asi_levels: List<i32>,
    #[serde(default)]
    pub weapon_mastery: List<i32>,
    pub features: List<LevelFeature>,
    #[serde(default)]
    pub resources: List<Dnd5eResource>,
    pub spellcasting: Option<Dnd5eSpellcasting>,
    pub subclasses: List<Dnd5eSubclass>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: Text,
    pub name: Text,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesOptions {
    pub label: Text,
    pub choices: List<Choice>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillChoice {
    pub count: i32,
    #[serde(default)]
    pub from: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eSpecies {
    pub id: Text,
    pub name: Text,
    pub sizes: List<Text>,
    pub speed: i32,
    pub darkvision: Option<i32>,
    pub traits: List<RulesText>,
    pub options: Option<SpeciesOptions>,
    pub extra_origin_feat: Option<bool>,
    pub skill_choice: Option<SkillChoice>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eBackground {
    pub id: Text,
    pub name: Text,
    pub abilities: List<Ability>,
    pub feat_id: Text,
    pub skills: List<Text>,
    pub tool: Text,
    pub equipment: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eFeat {
    pub id: Text,
    pub name: Text,
    /// `origin`, `general`, `fighting-style` or `epic-boon`.
    pub category: Text,
    pub prerequisite: Option<Text>,
    pub min_level: Option<i32>,
    /// `tables.ts` writes the record as pairs.
    #[serde(default)]
    pub prereq_abilities: List<(Ability, i32)>,
    pub prereq_any: Option<bool>,
    #[serde(default)]
    pub ability_increase: List<Ability>,
    pub repeatable: Option<bool>,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eSpell {
    pub id: Text,
    pub name: Text,
    pub level: i32,
    pub school: Text,
    pub casting_time: Text,
    pub range: Text,
    pub components: Text,
    pub duration: Text,
    pub concentration: bool,
    pub ritual: bool,
    pub classes: List<Text>,
    pub text: Text,
    pub higher: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eWeapon {
    pub id: Text,
    pub name: Text,
    pub category: Text,
    pub kind: Text,
    pub damage: Text,
    pub damage_type: Text,
    pub properties: List<Text>,
    pub versatile: Option<Text>,
    pub range: Option<Text>,
    pub mastery: Text,
    pub weight: f64,
    pub cost: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dnd5eArmor {
    pub id: Text,
    pub name: Text,
    pub category: Text,
    pub ac: i32,
    pub dex_cap: Option<i32>,
    pub strength: Option<i32>,
    pub stealth_disadvantage: bool,
    pub weight: f64,
    pub cost: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dnd5eGear {
    pub id: Text,
    pub name: Text,
    pub weight: f64,
    pub cost: Text,
    pub text: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dnd5eData {
    pub classes: List<Dnd5eClass>,
    pub species: List<Dnd5eSpecies>,
    pub backgrounds: List<Dnd5eBackground>,
    pub feats: List<Dnd5eFeat>,
    pub spells: List<Dnd5eSpell>,
    pub weapons: List<Dnd5eWeapon>,
    pub armor: List<Dnd5eArmor>,
    pub gear: List<Dnd5eGear>,
}

// ── Pathfinder 2e ───────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eHeritage {
    pub id: Text,
    pub name: Text,
    pub text: Text,
    pub versatile: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eAncestry {
    pub id: Text,
    pub name: Text,
    pub hp: i32,
    pub size: Text,
    pub speed: i32,
    /// An ability, or `free`.
    pub boosts: List<Text>,
    pub flaws: List<Ability>,
    pub languages: List<Text>,
    pub traits: List<Text>,
    pub senses: Option<Text>,
    pub features: List<RulesText>,
    pub heritages: List<Pf2eHeritage>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pf2eBackground {
    pub id: Text,
    pub name: Text,
    /// The abilities of the first boost; the second is always free.
    pub boosts: List<Ability>,
    pub skills: List<Text>,
    pub lore: Text,
    pub feat_id: Text,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eProgression {
    pub level: i32,
    pub stat: Text,
    pub rank: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eSubclass {
    pub id: Text,
    pub name: Text,
    pub text: Text,
    pub skill: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eSpellcasting {
    /// A tradition, or `choice`.
    pub tradition: Text,
    /// `prepared` or `spontaneous`.
    #[serde(rename = "type")]
    pub kind: Text,
    /// An ability, or `key`.
    pub ability: Text,
    pub slots: List<List<i32>>,
    pub cantrips: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pf2eClass {
    pub id: Text,
    pub name: Text,
    pub hp: i32,
    pub key_ability: List<Ability>,
    pub trained_skills: List<Text>,
    pub additional_skills: i32,
    pub progression: List<Pf2eProgression>,
    pub subclass_label: Option<Text>,
    #[serde(default)]
    pub subclasses: List<Pf2eSubclass>,
    pub spellcasting: Option<Pf2eSpellcasting>,
    pub class_feat_levels: List<i32>,
    pub skill_feat_levels: List<i32>,
    pub skill_increase_levels: List<i32>,
    pub features: List<LevelFeature>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eFeat {
    pub id: Text,
    pub name: Text,
    pub level: i32,
    #[serde(rename = "type")]
    pub kind: Text,
    pub owner: Option<Text>,
    pub traits: List<Text>,
    pub actions: Option<Text>,
    pub prerequisites: Option<Text>,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eSpell {
    pub id: Text,
    pub name: Text,
    pub rank: i32,
    pub traditions: List<Text>,
    pub actions: Text,
    pub traits: List<Text>,
    pub range: Option<Text>,
    pub area: Option<Text>,
    pub targets: Option<Text>,
    pub defense: Option<Text>,
    pub duration: Option<Text>,
    pub text: Text,
    pub heightened: Option<Text>,
    pub focus: Option<bool>,
    pub owner: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pf2eWeapon {
    pub id: Text,
    pub name: Text,
    pub category: Text,
    pub kind: Text,
    pub damage: Text,
    pub damage_type: Text,
    pub group: Text,
    pub traits: List<Text>,
    pub hands: Text,
    pub range: Option<i32>,
    pub reload: Option<Text>,
    pub bulk: f64,
    pub price: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pf2eArmor {
    pub id: Text,
    pub name: Text,
    pub category: Text,
    pub ac_bonus: i32,
    pub dex_cap: Option<i32>,
    pub check_penalty: i32,
    pub speed_penalty: i32,
    pub strength: Option<i32>,
    pub group: Option<Text>,
    pub traits: List<Text>,
    pub hardness: Option<i32>,
    pub hp_max: Option<i32>,
    pub bulk: f64,
    pub price: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pf2eGear {
    pub id: Text,
    pub name: Text,
    pub bulk: f64,
    pub price: Text,
    pub text: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pf2eData {
    pub ancestries: List<Pf2eAncestry>,
    pub versatile_heritages: List<Pf2eHeritage>,
    pub backgrounds: List<Pf2eBackground>,
    pub classes: List<Pf2eClass>,
    pub feats: List<Pf2eFeat>,
    pub spells: List<Pf2eSpell>,
    pub weapons: List<Pf2eWeapon>,
    pub armor: List<Pf2eArmor>,
    pub gear: List<Pf2eGear>,
}
