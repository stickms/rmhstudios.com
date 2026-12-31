//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Map, Ref, Text};
use kit::names;
use serde::Deserialize;

names!(Wave { Pulse = "pulse", Sine = "sine", Saw = "saw", Noise = "noise", Any = "any" });
/// The four a phrase is made of.
pub const WAVES: [Wave; 4] = [Wave::Pulse, Wave::Sine, Wave::Saw, Wave::Noise];

names!(Rarity {
    Starter = "starter",
    Common = "common",
    Uncommon = "uncommon",
    Rare = "rare",
    Glitch = "glitch",
    Boss = "boss",
    Event = "event",
});
names!(Tier { Normal = "normal", Elite = "elite", Boss = "boss", Minion = "minion" });
names!(Intent {
    Attack = "attack",
    Defend = "defend",
    Buff = "buff",
    Debuff = "debuff",
    Disrupt = "disrupt",
    Summon = "summon",
    Charge = "charge",
});
names!(Trigger {
    CombatStart = "combatStart",
    TurnStart = "turnStart",
    FirstTurn = "firstTurn",
    Burst = "burst",
    Perfect = "perfect",
    PhraseHit = "phraseHit",
    OffPhrase = "offPhrase",
    Exhaust = "exhaust",
    Kill = "kill",
    TurnEnd = "turnEnd",
    CombatWin = "combatWin",
    GlitchAdded = "glitchAdded",
    Vent = "vent",
    Pickup = "pickup",
});
names!(Expects { Next = "next", PlayPhrase = "play-phrase", Vent = "vent", End = "end" });
names!(Picking { Remove = "remove", Temper = "temper", Transform = "transform", Duplicate = "duplicate" });

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Card {
    pub id: Text,
    pub name: Text,
    pub rarity: Option<Rarity>,
    pub wave: Option<Wave>,
    pub cost: i32,
    pub dmg: i32,
    pub hits: Option<i32>,
    pub aoe: bool,
    pub block: i32,
    pub draw: i32,
    pub energy: i32,
    pub heat: i32,
    pub bleed: i32,
    pub weak: i32,
    pub vuln: i32,
    pub jam: bool,
    pub strength: i32,
    pub cool: i32,
    #[serde(rename = "static")]
    pub noise: i32,
    pub heal: i32,
    pub self_dmg: i32,
    pub glitch: i32,
    pub purge: i32,
    pub dmg_per_heat: i32,
    pub block_per_heat: i32,
    pub spend_heat: bool,
    pub dmg_per_static: i32,
    pub dmg_per_played: i32,
    pub block_as_dmg: bool,
    pub skip_slot: bool,
    pub double_bleed: bool,
    pub block_from_hurt: bool,
    pub burst_bonus: i32,
    pub exhaust: bool,
    pub retain: bool,
    pub ethereal: bool,
    pub innate: bool,
    pub unplayable: bool,
    pub up_cost: Option<i32>,
}

impl Card {
    pub fn wave(&self) -> Wave {
        self.wave.unwrap_or(Wave::Any)
    }
    pub fn rarity(&self) -> Rarity {
        self.rarity.unwrap_or(Rarity::Glitch)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Move {
    pub id: Text,
    pub name: Text,
    pub kind: Option<Intent>,
    pub dmg: i32,
    pub hits: Option<i32>,
    pub block: i32,
    pub block_all: i32,
    pub strength: i32,
    pub strength_all: i32,
    pub heal: i32,
    pub weak: i32,
    pub vuln: i32,
    pub frail: i32,
    pub glitch: i32,
    #[serde(rename = "static")]
    pub noise: i32,
    pub scramble: bool,
    pub summon: List<Text>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Passives {
    pub armor: Option<i32>,
    pub thorns: Option<i32>,
    pub regen: Option<i32>,
    pub start_block: Option<i32>,
    pub phased: Option<bool>,
    pub burst_hardened: Option<i32>,
    pub enrage: Option<i32>,
}

impl Passives {
    /// These, with what `other` says instead.
    pub fn and(self, other: Self) -> Self {
        Self {
            armor: other.armor.or(self.armor),
            thorns: other.thorns.or(self.thorns),
            regen: other.regen.or(self.regen),
            start_block: other.start_block.or(self.start_block),
            phased: other.phased.or(self.phased),
            burst_hardened: other.burst_hardened.or(self.burst_hardened),
            enrage: other.enrage.or(self.enrage),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase2 {
    pub pattern: List<usize>,
    #[serde(default)]
    pub passives: Passives,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Enemy {
    pub id: Text,
    pub name: Text,
    pub act: u8,
    pub tier: Tier,
    pub hp: [i32; 2],
    pub shape: Text,
    pub moves: List<Move>,
    pub pattern: List<usize>,
    #[serde(default)]
    pub loop_from: usize,
    #[serde(default)]
    pub passives: Passives,
    pub phase2: Option<Phase2>,
    pub lore: Text,
}

#[derive(Debug, Deserialize)]
pub struct Encounters {
    pub easy: List<List<Text>>,
    pub normal: List<List<Text>>,
    pub elite: List<List<Text>>,
    pub bosses: List<Text>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RelicEffect {
    pub block: i32,
    pub heat: i32,
    pub energy: i32,
    pub draw: i32,
    pub heal: i32,
    pub strength: i32,
    pub dmg_all: i32,
    pub gold: i32,
    pub max_hp: i32,
    pub cool: i32,
    pub weak_all: i32,
    pub vuln_all: i32,
    pub bleed_all: i32,
    #[serde(rename = "static")]
    pub noise: i32,
}

/// What a relic changes for as long as it is held, and all of them together.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Passive {
    pub max_energy: i32,
    pub hand_size: i32,
    pub burst_dmg: i32,
    pub burst_per_heat: i32,
    pub static_threshold: i32,
    pub vent_per_heat: i32,
    pub heat_cap: i32,
    pub window_scale: Option<f64>,
    pub shop_discount: f64,
    pub rest_heal: f64,
    pub reward_choices: i32,
    pub block_carry: i32,
    pub phrase_dmg: i32,
    pub first_slot_wild: bool,
    pub gold_bonus: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Relic {
    pub id: Text,
    pub name: Text,
    pub rarity: Rarity,
    pub text: Text,
    pub trigger: Option<Trigger>,
    pub effect: Option<RelicEffect>,
    pub passive: Option<Passive>,
    #[serde(default)]
    pub every: i32,
    #[serde(default)]
    pub timed_only: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Outcome {
    pub hp: i32,
    pub heal_pct: f64,
    pub max_hp: i32,
    pub gold: i32,
    pub card: Option<Text>,
    pub relic: Option<Text>,
    pub curse: Option<Text>,
    pub pick: Option<Picking>,
    pub temper_random: usize,
    pub fight: Option<List<Text>>,
    pub risk: f64,
    pub alt: Option<Ref<Outcome>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    pub id: Text,
    pub label: Text,
    pub outcome: Outcome,
    #[serde(default)]
    pub cost_gold: i32,
    #[serde(default)]
    pub cost_hp: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: Text,
    pub title: Text,
    pub body: Text,
    pub acts: List<u8>,
    pub choices: List<Choice>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ascension {
    pub level: i32,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: Text,
    pub expects: Expects,
    pub anchor: Text,
    pub title: Text,
    pub body: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texts {
    pub ascension: List<Ascension>,
    pub labels: Map<Text>,
    pub tutorial: List<Step>,
    pub achievements: Map<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cards {
    pub cards: List<Card>,
    pub starter: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemies {
    pub enemies: List<Enemy>,
    pub encounters: Map<Encounters>,
}

// The drawings.

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icon {
    pub d: Text,
    pub stroked: bool,
}

/// An act's metals.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ink {
    pub plate: Text,
    pub plate_dark: Text,
    pub trim: Text,
    pub glow: Text,
    pub core: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub icons: Map<Icon>,
    pub waves: Map<Text>,
    pub inks: Map<Ink>,
    /// A machine's body, with `@plate@` and the like where its act's metals go.
    pub shapes: Map<Text>,
    pub backdrops: Map<Text>,
}
