//! The character model. Names are the TypeScript's (`engine/types.ts`) in Rust's case. A character is read from and
//! written to the same JSON; whatever it holds that is not named here is kept in `extra` and written again.
//!
//! Everything derived (modifiers, AC, slots) is computed by `engine::dnd5e` and `engine::pf2e` and never stored.

use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::tables::words;
pub use super::tables::*;
use super::value::{Obj, Value};

macro_rules! serde_word {
    ($name:ty) => {
        impl Json for $name {
            fn read(value: &Value) -> Option<Self> {
                Self::from_word(value.str()?)
            }
            fn write(&self) -> Option<Value> {
                Some(self.word().into())
            }
        }
    };
}

// ── Reading and writing ─────────────────────────────────────────────────────────────────────────────────────────────

/// A field's way to and from JSON.
pub trait Json: Sized {
    /// None for a value of another shape.
    fn read(value: &Value) -> Option<Self>;
    /// None for a field that is left out.
    fn write(&self) -> Option<Value>;
}

impl Json for String {
    fn read(value: &Value) -> Option<Self> {
        value.str().map(str::to_owned)
    }
    fn write(&self) -> Option<Value> {
        Some(Value::Str(self.clone()))
    }
}
impl Json for f64 {
    fn read(value: &Value) -> Option<Self> {
        value.num()
    }
    fn write(&self) -> Option<Value> {
        Some(Value::Num(*self))
    }
}
impl Json for i32 {
    fn read(value: &Value) -> Option<Self> {
        value.num().map(|n| n as i32)
    }
    fn write(&self) -> Option<Value> {
        Some(Value::from(*self))
    }
}
impl Json for bool {
    fn read(value: &Value) -> Option<Self> {
        value.bool()
    }
    fn write(&self) -> Option<Value> {
        Some(Value::Bool(*self))
    }
}
impl Json for Value {
    fn read(value: &Value) -> Option<Self> {
        Some(value.clone())
    }
    fn write(&self) -> Option<Value> {
        Some(self.clone())
    }
}
/// Left out when there is none; `null` inside a list.
impl<T: Json> Json for Option<T> {
    fn read(value: &Value) -> Option<Self> {
        Some(T::read(value))
    }
    fn write(&self) -> Option<Value> {
        self.as_ref().and_then(Json::write)
    }
}
impl<T: Json> Json for Vec<T> {
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::Arr(all) => Some(all.iter().filter_map(T::read).collect()),
            _ => None,
        }
    }
    fn write(&self) -> Option<Value> {
        Some(Value::Arr(self.iter().map(|one| one.write().unwrap_or_default()).collect()))
    }
}
serde_word!(Ability);

/// A field that is written as `null` when it has nothing (`boosts.class`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nullable<T>(pub Option<T>);

impl<T> Default for Nullable<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Json> Json for Nullable<T> {
    fn read(value: &Value) -> Option<Self> {
        Some(Nullable(T::read(value)))
    }
    fn write(&self) -> Option<Value> {
        Some(self.0.write().unwrap_or_default())
    }
}

/// A `Record<string, V>`, its names in script's order: whole numbers first and by size, the rest as they were added.
#[derive(Clone, Debug, PartialEq)]
pub struct Dict<V>(pub Vec<(String, V)>);

impl<V> Default for Dict<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

fn index_of(key: &str) -> Option<u32> {
    key.parse::<u32>().ok().filter(|n| n.to_string() == key)
}

impl<V> Dict<V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, key: &str) -> Option<&V> {
        self.0.iter().find(|(had, _)| had == key).map(|(_, v)| v)
    }
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    pub fn insert(&mut self, key: impl Into<String>, value: V) {
        let key = key.into();
        if let Some(had) = self.0.iter_mut().find(|(had, _)| *had == key) {
            had.1 = value;
            return;
        }
        let at = match index_of(&key) {
            Some(n) => self.0.iter().position(|(had, _)| index_of(had).is_none_or(|had| had > n)),
            None => None,
        };
        self.0.insert(at.unwrap_or(self.0.len()), (key, value));
    }
    pub fn remove(&mut self, key: &str) -> Option<V> {
        let at = self.0.iter().position(|(had, _)| had == key)?;
        Some(self.0.remove(at).1)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.0.iter().map(|(_, v)| v)
    }
}

impl<V: Json> Json for Dict<V> {
    fn read(value: &Value) -> Option<Self> {
        let Value::Obj(all) = value else { return None };
        let mut out = Dict::new();
        for (name, value) in all {
            if let Some(value) = V::read(value) {
                out.insert(name.clone(), value);
            }
        }
        Some(out)
    }
    fn write(&self) -> Option<Value> {
        Some(Value::Obj(self.0.iter().filter_map(|(k, v)| Some((k.clone(), v.write()?))).collect()))
    }
}

/// `Serialize` and `Deserialize` through [`Json`], for what is read from and written to text whole.
macro_rules! serde_by_json {
    ($name:ty) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                Json::write(self).unwrap_or_default().serialize(to)
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                <$name as Json>::read(&Value::deserialize(from)?)
                    .ok_or_else(|| serde::de::Error::custom("not of this shape"))
            }
        }
    };
}

/// A struct with the JSON name of each field, and `extra` for the names it does not know.
macro_rules! record {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $field:ident : $kind:ty = $json:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            $($(#[$about])* pub $field: $kind,)+
            /// What the JSON had that is not named here.
            pub extra: Obj,
        }
        impl $name {
            const KEYS: &'static [&'static str] = &[$($json),+];
            fn read_fields(value: &Value) -> Self {
                Self {
                    $($field: <$kind as Json>::read(value.get($json)).unwrap_or_default(),)+
                    extra: Vec::new(),
                }
            }
            fn write_fields(&self, out: &mut Obj) {
                $(if let Some(value) = Json::write(&self.$field) {
                    out.push(($json.to_owned(), value));
                })+
            }
        }
        impl Json for $name {
            fn read(value: &Value) -> Option<Self> {
                if !value.is_obj() {
                    return None;
                }
                let mut out = Self::read_fields(value);
                out.extra = unknown(value, &[Self::KEYS]);
                Some(out)
            }
            fn write(&self) -> Option<Value> {
                let mut out = Vec::new();
                self.write_fields(&mut out);
                out.extend(self.extra.iter().cloned());
                Some(Value::Obj(out))
            }
        }
        serde_by_json!($name);
    };
}

fn unknown(value: &Value, known: &[&[&str]]) -> Obj {
    let is_known = |name: &str| known.iter().any(|keys| keys.contains(&name));
    value.entries().iter().filter(|(name, _)| !is_known(name)).cloned().collect()
}

// ── The shared parts of a character ─────────────────────────────────────────────────────────────────────────────────

words!(GameSystem { Dnd5e = "dnd5e", Pf2e = "pf2e" });
serde_word!(GameSystem);

pub const ABILITIES: [Ability; 6] =
    [Ability::Str, Ability::Dex, Ability::Con, Ability::Int, Ability::Wis, Ability::Cha];

impl Ability {
    /// `ABILITY_NAMES`.
    pub fn name(self) -> &'static str {
        ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"][self as usize]
    }
}

record!(
    /// Ability scores or modifiers: `scores[Ability::Str]`.
    Scores {
        str: i32 = "str",
        dex: i32 = "dex",
        con: i32 = "con",
        int: i32 = "int",
        wis: i32 = "wis",
        cha: i32 = "cha",
    }
);

impl std::ops::Index<Ability> for Scores {
    type Output = i32;
    fn index(&self, a: Ability) -> &i32 {
        match a {
            Ability::Str => &self.str,
            Ability::Dex => &self.dex,
            Ability::Con => &self.con,
            Ability::Int => &self.int,
            Ability::Wis => &self.wis,
            Ability::Cha => &self.cha,
        }
    }
}
impl std::ops::IndexMut<Ability> for Scores {
    fn index_mut(&mut self, a: Ability) -> &mut i32 {
        match a {
            Ability::Str => &mut self.str,
            Ability::Dex => &mut self.dex,
            Ability::Con => &mut self.con,
            Ability::Int => &mut self.int,
            Ability::Wis => &mut self.wis,
            Ability::Cha => &mut self.cha,
        }
    }
}

record!(InventoryItem {
    id: String = "id",
    name: String = "name",
    quantity: f64 = "quantity",
    /// 5e: pounds.
    weight: Option<f64> = "weight",
    /// PF2e: bulk, `0.1` for light (L).
    bulk: Option<f64> = "bulk",
    equipped: bool = "equipped",
    ref_id: Option<String> = "refId",
    notes: Option<String> = "notes",
});

record!(Currency { pp: f64 = "pp", gp: f64 = "gp", ep: f64 = "ep", sp: f64 = "sp", cp: f64 = "cp" });

record!(Hp { current: f64 = "current", temp: f64 = "temp" });

record!(CustomEntry { id: String = "id", name: String = "name", text: String = "text", kind: Option<String> = "kind" });

record!(CharacterBase {
    id: String = "id",
    schema_version: i32 = "schemaVersion",
    name: String = "name",
    player_name: String = "playerName",
    portrait: Option<String> = "portrait",
    appearance: String = "appearance",
    personality: String = "personality",
    backstory: String = "backstory",
    notes: String = "notes",
    languages: Vec<String> = "languages",
    inventory: Vec<InventoryItem> = "inventory",
    currency: Currency = "currency",
    hp: Hp = "hp",
    conditions: Vec<String> = "conditions",
    custom: Vec<CustomEntry> = "custom",
    created_at: f64 = "createdAt",
    updated_at: f64 = "updatedAt",
});

// ── D&D 5e ──────────────────────────────────────────────────────────────────────────────────────────────────────────

record!(Dnd5eClassLevel {
    class_id: String = "classId",
    subclass_id: Option<String> = "subclassId",
    custom_subclass: Option<String> = "customSubclass",
    level: i32 = "level",
    /// One entry per level after the character's first; `null` is the fixed average.
    hp_rolls: Vec<Option<i32>> = "hpRolls",
});

record!(Dnd5eAsiChoice {
    /// `classId:classLevel`, the class level that granted the slot.
    slot: String = "slot",
    /// `asi` or `feat`.
    kind: String = "kind",
    abilities: Option<Vec<Ability>> = "abilities",
    feat_id: Option<String> = "featId",
    feat_abilities: Option<Vec<Ability>> = "featAbilities",
});

record!(Dnd5eSpells {
    known: Vec<String> = "known",
    prepared: Vec<String> = "prepared",
    /// Slots expended, index = spell level - 1.
    slots_used: Vec<i32> = "slotsUsed",
    pact_slots_used: i32 = "pactSlotsUsed",
});

record!(DeathSaves { successes: i32 = "successes", failures: i32 = "failures" });

record!(Dnd5eFields {
    /// `standard`, `pointbuy`, `roll` or `manual`.
    ability_method: String = "abilityMethod",
    base_abilities: Scores = "baseAbilities",
    species_id: String = "speciesId",
    species_option: Option<String> = "speciesOption",
    size: Option<String> = "size",
    background_id: String = "backgroundId",
    background_increases: Vec<Ability> = "backgroundIncreases",
    origin_feats: Vec<String> = "originFeats",
    classes: Vec<Dnd5eClassLevel> = "classes",
    asi: Vec<Dnd5eAsiChoice> = "asi",
    skills: Vec<String> = "skills",
    expertise: Vec<String> = "expertise",
    tools: Vec<String> = "tools",
    weapon_masteries: Vec<String> = "weaponMasteries",
    choices: Dict<String> = "choices",
    spells: Dnd5eSpells = "spells",
    armor_id: Option<String> = "armorId",
    shield: bool = "shield",
    hit_dice_used: i32 = "hitDiceUsed",
    /// Which sizes the spent Hit Dice were (`{ "10": 2 }`).
    hit_dice_spent: Option<Dict<i32>> = "hitDiceSpent",
    resources_used: Dict<i32> = "resourcesUsed",
    death_saves: DeathSaves = "deathSaves",
    heroic_inspiration: bool = "heroicInspiration",
    exhaustion: i32 = "exhaustion",
    xp: f64 = "xp",
});

// ── Pathfinder 2e ───────────────────────────────────────────────────────────────────────────────────────────────────

pub const PF2E_SKILLS: [&str; 16] = [
    "acrobatics",
    "arcana",
    "athletics",
    "crafting",
    "deception",
    "diplomacy",
    "intimidation",
    "medicine",
    "nature",
    "occultism",
    "performance",
    "religion",
    "society",
    "stealth",
    "survival",
    "thievery",
];

record!(Pf2eFeatChoice {
    /// `ancestry-1`, `class-2`, `skill-2`, `general-3`, `bonus-1`.
    slot: String = "slot",
    feat_id: Option<String> = "featId",
    custom_name: Option<String> = "customName",
});

record!(Pf2eBoosts {
    ancestry: Vec<Ability> = "ancestry",
    ancestry_flaws: Vec<Ability> = "ancestryFlaws",
    ancestry_alt_free: bool = "ancestryAltFree",
    background: Vec<Ability> = "background",
    class: Nullable<Ability> = "class",
    /// Four free boosts at levels 1, 5, 10, 15, 20, keyed by level.
    levels: Dict<Vec<Ability>> = "levels",
});

record!(Pf2eSpells {
    tradition: Option<String> = "tradition",
    known: Vec<String> = "known",
    prepared: Dict<Vec<String>> = "prepared",
    slots_used: Dict<i32> = "slotsUsed",
    focus_spells: Vec<String> = "focusSpells",
});

record!(Pf2eFields {
    level: i32 = "level",
    xp: f64 = "xp",
    ancestry_id: String = "ancestryId",
    heritage_id: String = "heritageId",
    background_id: String = "backgroundId",
    class_id: String = "classId",
    subclass_id: Option<String> = "subclassId",
    choices: Dict<String> = "choices",
    boosts: Pf2eBoosts = "boosts",
    trained_skills: Vec<String> = "trainedSkills",
    skill_increases: Dict<String> = "skillIncreases",
    lores: Vec<String> = "lores",
    feats: Vec<Pf2eFeatChoice> = "feats",
    spells: Pf2eSpells = "spells",
    focus_points: i32 = "focusPoints",
    hero_points: i32 = "heroPoints",
    armor_id: Option<String> = "armorId",
    shield_raised: bool = "shieldRaised",
    dying: i32 = "dying",
    wounded: i32 = "wounded",
});

// ── Characters ──────────────────────────────────────────────────────────────────────────────────────────────────────

/// A system's character: its own fields (by `Deref`, so `c.species_id`) and the shared ones (`c.base.name`, or
/// `c.base()`; `Character` also derefs to them).
macro_rules! sheet {
    ($name:ident, $fields:ident, $system:literal) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            pub base: CharacterBase,
            pub own: $fields,
        }
        impl Deref for $name {
            type Target = $fields;
            fn deref(&self) -> &$fields {
                &self.own
            }
        }
        impl DerefMut for $name {
            fn deref_mut(&mut self) -> &mut $fields {
                &mut self.own
            }
        }
        impl Json for $name {
            fn read(value: &Value) -> Option<Self> {
                if !value.is_obj() {
                    return None;
                }
                let mut base = CharacterBase::read_fields(value);
                base.extra = unknown(value, &[CharacterBase::KEYS, $fields::KEYS, &["system"]]);
                Some(Self { base, own: $fields::read_fields(value) })
            }
            fn write(&self) -> Option<Value> {
                let mut out = vec![("system".to_owned(), Value::from($system))];
                self.base.write_fields(&mut out);
                self.own.write_fields(&mut out);
                out.extend(self.base.extra.iter().cloned());
                Some(Value::Obj(out))
            }
        }
        serde_by_json!($name);
    };
}
sheet!(Dnd5eCharacter, Dnd5eFields, "dnd5e");
sheet!(Pf2eCharacter, Pf2eFields, "pf2e");

#[derive(Clone, Debug, PartialEq)]
pub enum Character {
    Dnd5e(Dnd5eCharacter),
    Pf2e(Pf2eCharacter),
}

impl Character {
    pub fn system(&self) -> GameSystem {
        match self {
            Self::Dnd5e(_) => GameSystem::Dnd5e,
            Self::Pf2e(_) => GameSystem::Pf2e,
        }
    }
    pub fn base(&self) -> &CharacterBase {
        match self {
            Self::Dnd5e(c) => &c.base,
            Self::Pf2e(c) => &c.base,
        }
    }
    pub fn base_mut(&mut self) -> &mut CharacterBase {
        match self {
            Self::Dnd5e(c) => &mut c.base,
            Self::Pf2e(c) => &mut c.base,
        }
    }
    pub fn as_dnd5e(&self) -> Option<&Dnd5eCharacter> {
        match self {
            Self::Dnd5e(c) => Some(c),
            Self::Pf2e(_) => None,
        }
    }
    pub fn as_pf2e(&self) -> Option<&Pf2eCharacter> {
        match self {
            Self::Pf2e(c) => Some(c),
            Self::Dnd5e(_) => None,
        }
    }
    pub fn to_value(&self) -> Value {
        Json::write(self).unwrap_or_default()
    }
}
impl Deref for Character {
    type Target = CharacterBase;
    fn deref(&self) -> &CharacterBase {
        self.base()
    }
}
impl DerefMut for Character {
    fn deref_mut(&mut self) -> &mut CharacterBase {
        self.base_mut()
    }
}
impl Json for Character {
    fn read(value: &Value) -> Option<Self> {
        match value.get("system").str()? {
            "dnd5e" => Dnd5eCharacter::read(value).map(Self::Dnd5e),
            "pf2e" => Pf2eCharacter::read(value).map(Self::Pf2e),
            _ => None,
        }
    }
    fn write(&self) -> Option<Value> {
        match self {
            Self::Dnd5e(c) => c.write(),
            Self::Pf2e(c) => c.write(),
        }
    }
}
serde_by_json!(Character);
impl From<Dnd5eCharacter> for Character {
    fn from(c: Dnd5eCharacter) -> Self {
        Self::Dnd5e(c)
    }
}
impl From<Pf2eCharacter> for Character {
    fn from(c: Pf2eCharacter) -> Self {
        Self::Pf2e(c)
    }
}

// ── What the rules need from the browser ────────────────────────────────────────────────────────────────────────────

/// The clock and the dice the engine is handed: it has no browser of its own.
pub trait Env {
    /// `Date.now()`.
    fn now(&self) -> f64;
    /// A uniform 32-bit word (`crypto.getRandomValues`).
    fn word(&mut self) -> u32;
    /// `crypto.randomUUID()`.
    fn new_id(&mut self) -> String {
        let mut bytes = [0u8; 16];
        for four in bytes.chunks_mut(4) {
            four.copy_from_slice(&self.word().to_be_bytes());
        }
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let mut out = String::with_capacity(36);
        for (i, byte) in bytes.iter().enumerate() {
            if [4, 6, 8, 10].contains(&i) {
                out.push('-');
            }
            let hex = b"0123456789abcdef";
            out.push(hex[usize::from(byte >> 4)] as char);
            out.push(hex[usize::from(byte & 15)] as char);
        }
        out
    }
}
