//! `sim/conditions.ts`: CTFPlayerShared's condition list, a bitset with a remaining time and a provider each.

use crate::types::NO_ENTITY;

/// ETFCond, the SDK's numbering.
pub mod tf_cond {
    pub const AIMING: usize = 0;
    pub const ZOOMED: usize = 1;
    pub const DISGUISING: usize = 2;
    pub const DISGUISED: usize = 3;
    pub const STEALTHED: usize = 4;
    pub const INVULNERABLE: usize = 5;
    pub const TELEPORTED: usize = 6;
    pub const TAUNTING: usize = 7;
    pub const INVULNERABLE_WEARINGOFF: usize = 8;
    pub const STEALTHED_BLINK: usize = 9;
    pub const SELECTED_TO_TELEPORT: usize = 10;
    pub const CRITBOOSTED: usize = 11;
    pub const TMPDAMAGEBONUS: usize = 12;
    pub const FEIGN_DEATH: usize = 13;
    pub const PHASE: usize = 14;
    pub const STUNNED: usize = 15;
    pub const OFFENSEBUFF: usize = 16;
    pub const SHIELD_CHARGE: usize = 17;
    pub const DEMO_BUFF: usize = 18;
    pub const ENERGY_BUFF: usize = 19;
    pub const RADIUSHEAL: usize = 20;
    pub const HEALTH_BUFF: usize = 21;
    pub const BURNING: usize = 22;
    pub const HEALTH_OVERHEALED: usize = 23;
    pub const URINE: usize = 24;
    pub const BLEEDING: usize = 25;
    pub const DEFENSEBUFF: usize = 26;
    pub const MAD_MILK: usize = 27;
    pub const MEGAHEAL: usize = 28;
    pub const REGENONDAMAGEBUFF: usize = 29;
    pub const MARKEDFORDEATH: usize = 30;
    pub const NOHEALINGDAMAGEBUFF: usize = 31;
    pub const SPEED_BOOST: usize = 32;
    pub const CRITBOOSTED_PUMPKIN: usize = 33;
    pub const CRITBOOSTED_USER_BUFF: usize = 34;
    pub const CRITBOOSTED_DEMO_CHARGE: usize = 35;
    pub const SODAPOPPER_HYPE: usize = 36;
    pub const CRITBOOSTED_FIRST_BLOOD: usize = 37;
    pub const CRITBOOSTED_BONUS_TIME: usize = 38;
    pub const CRITBOOSTED_CTF_CAPTURE: usize = 39;
    pub const CRITBOOSTED_ON_KILL: usize = 40;
    pub const CANNOT_SWITCH_FROM_MELEE: usize = 41;
    pub const DEFENSEBUFF_NO_CRIT_BLOCK: usize = 42;
    pub const REPROGRAMMED: usize = 43;
    pub const CRITBOOSTED_RAGE_BUFF: usize = 44;
    pub const DEFENSEBUFF_HIGH: usize = 45;
    pub const SNIPERCHARGE_RAGE_BUFF: usize = 46;
    pub const DISGUISE_WEARINGOFF: usize = 47;
    pub const MARKEDFORDEATH_SILENT: usize = 48;
    pub const DISGUISED_AS_DISPENSER: usize = 49;
    pub const INVULNERABLE_HIDE_UNLESS_DAMAGED: usize = 51;
    pub const INVULNERABLE_USER_BUFF: usize = 52;
    pub const RADIUSHEAL_ON_DAMAGE: usize = 55;
    pub const CRITBOOSTED_CARD_EFFECT: usize = 56;
    pub const INVULNERABLE_CARD_EFFECT: usize = 57;
    pub const MEDIGUN_UBER_BULLET_RESIST: usize = 58;
    pub const MEDIGUN_UBER_BLAST_RESIST: usize = 59;
    pub const MEDIGUN_UBER_FIRE_RESIST: usize = 60;
    pub const MEDIGUN_SMALL_BULLET_RESIST: usize = 61;
    pub const MEDIGUN_SMALL_BLAST_RESIST: usize = 62;
    pub const MEDIGUN_SMALL_FIRE_RESIST: usize = 63;
    pub const MEDIGUN_DEBUFF: usize = 65;
    pub const BULLET_IMMUNE: usize = 67;
    pub const BLAST_IMMUNE: usize = 68;
    pub const FIRE_IMMUNE: usize = 69;
    pub const PREVENT_DEATH: usize = 70;
    pub const MINICRITBOOSTED_ON_KILL: usize = 78;
    pub const OBSCURED_SMOKE: usize = 79;
    pub const PARACHUTE_ACTIVE: usize = 80;
    pub const BLASTJUMPING: usize = 81;
    pub const MELEE_ONLY: usize = 85;
    pub const AFTERBURN_IMMUNE: usize = 102;
    pub const CRITBOOSTED_RUNE_TEMP: usize = 105;
    pub const KNOCKED_INTO_AIR: usize = 115;
    pub const HEALING_DEBUFF: usize = 118;
    pub const PARACHUTE_DEPLOYED: usize = 122;
    pub const GAS: usize = 123;
    pub const BURNING_PYRO: usize = 124;
    pub const ROCKETPACK: usize = 125;
    pub const LOST_FOOTING: usize = 126;
    pub const AIR_CURRENT: usize = 127;
    pub const IMMUNE_TO_PUSHBACK: usize = 130;
    pub const LAST: usize = 131;
}

/// Until removed (PERMANENT_CONDITION).
pub const PERMANENT_CONDITION: f64 = -1.0;
pub const COND_WORDS: usize = 5;
const COND_CAPACITY: usize = COND_WORDS * 32;

pub const CRIT_BOOST_CONDS: [usize; 11] = [
    tf_cond::CRITBOOSTED,
    tf_cond::CRITBOOSTED_PUMPKIN,
    tf_cond::CRITBOOSTED_USER_BUFF,
    tf_cond::CRITBOOSTED_DEMO_CHARGE,
    tf_cond::CRITBOOSTED_FIRST_BLOOD,
    tf_cond::CRITBOOSTED_BONUS_TIME,
    tf_cond::CRITBOOSTED_CTF_CAPTURE,
    tf_cond::CRITBOOSTED_ON_KILL,
    tf_cond::CRITBOOSTED_RAGE_BUFF,
    tf_cond::CRITBOOSTED_CARD_EFFECT,
    tf_cond::CRITBOOSTED_RUNE_TEMP,
];

pub const INVULN_CONDS: [usize; 4] = [
    tf_cond::INVULNERABLE,
    tf_cond::INVULNERABLE_HIDE_UNLESS_DAMAGED,
    tf_cond::INVULNERABLE_USER_BUFF,
    tf_cond::INVULNERABLE_CARD_EFFECT,
];

/// What an add or a removal did, for the game's hooks (`onAdded`, `onRemoved`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CondChange {
    Added { cond: usize, provider: i32 },
    Removed { cond: usize, provider: i32 },
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Conditions {
    /// The networked bitset.
    pub bits: [u32; COND_WORDS],
    #[serde(with = "crate::game::checkpoint::array")]
    pub remaining: [f64; COND_CAPACITY],
    /// Entity that applied it, NO_ENTITY when none.
    #[serde(with = "crate::game::checkpoint::array")]
    pub provider: [i32; COND_CAPACITY],
}

impl Default for Conditions {
    fn default() -> Self {
        Self { bits: [0; COND_WORDS], remaining: [0.0; COND_CAPACITY], provider: [NO_ENTITY; COND_CAPACITY] }
    }
}

impl Conditions {
    pub fn has(&self, cond: usize) -> bool {
        cond < COND_CAPACITY && self.bits[cond >> 5] & (1 << (cond & 31)) != 0
    }

    /// AddCond. Adding again refreshes the duration (the longer one wins).
    pub fn add(&mut self, cond: usize, duration: f64, provider: i32) -> Option<CondChange> {
        if cond >= COND_CAPACITY {
            return None;
        }
        if self.has(cond) {
            let cur = self.remaining[cond];
            if duration == PERMANENT_CONDITION || (cur != PERMANENT_CONDITION && duration > cur) {
                self.remaining[cond] = duration;
            }
            if provider != NO_ENTITY {
                self.provider[cond] = provider;
            }
            return None;
        }
        self.bits[cond >> 5] |= 1 << (cond & 31);
        self.remaining[cond] = duration;
        self.provider[cond] = provider;
        Some(CondChange::Added { cond, provider })
    }

    pub fn remove(&mut self, cond: usize) -> Option<CondChange> {
        if !self.has(cond) {
            return None;
        }
        self.bits[cond >> 5] &= !(1 << (cond & 31));
        let provider = self.provider[cond];
        self.remaining[cond] = PERMANENT_CONDITION;
        self.provider[cond] = NO_ENTITY;
        Some(CondChange::Removed { cond, provider })
    }

    /// Remaining seconds, PERMANENT_CONDITION, or 0 when not set.
    pub fn duration(&self, cond: usize) -> f64 {
        if self.has(cond) { self.remaining[cond] } else { 0.0 }
    }

    pub fn set_duration(&mut self, cond: usize, seconds: f64) {
        if self.has(cond) {
            self.remaining[cond] = seconds;
        }
    }

    pub fn get_provider(&self, cond: usize) -> i32 {
        if self.has(cond) { self.provider[cond] } else { NO_ENTITY }
    }

    pub fn has_any(&self, conds: &[usize]) -> bool {
        conds.iter().any(|&c| self.has(c))
    }

    pub fn crit_boosted(&self) -> bool {
        self.has_any(&CRIT_BOOST_CONDS)
    }

    pub fn invulnerable(&self) -> bool {
        self.has_any(&INVULN_CONDS)
    }

    /// The set conditions, each word from its highest bit down, as the TypeScript walks them.
    fn set_conds(&self) -> impl Iterator<Item = usize> + use<> {
        let bits = self.bits;
        (0..COND_WORDS)
            .flat_map(move |w| (0..32).rev().filter(move |b| bits[w] & (1 << b) != 0).map(move |b| (w << 5) | b))
    }

    /// Counts timed conditions down by `dt` and removes those that run out.
    pub fn think(&mut self, dt: f64) -> Vec<CondChange> {
        let mut out = Vec::new();
        for cond in self.set_conds() {
            let rem = self.remaining[cond];
            if rem == PERMANENT_CONDITION {
                continue;
            }
            let next = rem - dt;
            if next <= 0.0 {
                out.extend(self.remove(cond));
            } else {
                self.remaining[cond] = next;
            }
        }
        out
    }

    /// Removes every condition (death, respawn).
    pub fn clear(&mut self) -> Vec<CondChange> {
        self.set_conds().filter_map(|c| self.remove(c)).collect()
    }
}
