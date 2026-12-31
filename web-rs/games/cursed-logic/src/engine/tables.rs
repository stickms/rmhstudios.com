//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Map, Text};
use kit::names;
use serde::Deserialize;

names!(
    /// What the player does in a round.
    Action { Strike = "Strike", Block = "Block", Prepare = "Prepare", Probe = "Probe" }
);
names!(
    /// What a Protocol does. `Idle` is a glitch: nothing.
    Foe { Strike = "Strike", Block = "Block", Prepare = "Prepare", Idle = "Idle" }
);
pub const ACTIONS: [Action; 4] = [Action::Strike, Action::Block, Action::Prepare, Action::Probe];
pub const FOES: [Foe; 4] = [Foe::Strike, Foe::Block, Foe::Prepare, Foe::Idle];

names!(Modifier {
    Overcharge = "Overcharge",
    NoBlock = "NoBlock",
    Chaos = "Chaos",
    ChargeDrain = "ChargeDrain",
    Reveal = "Reveal",
    Static = "Static",
});
names!(Stance {
    Commit = "Commit",
    Guard = "Guard",
    Read = "Read",
    Pressure = "Pressure",
    Counter = "Counter",
    Recover = "Recover",
    Scan = "Scan",
    Harvest = "Harvest",
    Resist = "Resist",
    Reckless = "Reckless",
    Surge = "Surge",
    Bastion = "Bastion",
});
names!(ProtocolId {
    Warden = "warden",
    Mimic = "mimic",
    Berserk = "berserk",
    Liar = "liar",
    Leech = "leech",
    Oracle = "oracle",
    Nullroot = "nullroot",
    Trainer = "trainer",
});
names!(
    /// What the shop sells. The last five are a run's upgrades.
    Item {
        Patch = "patch",
        Hull = "hull",
        Capacitor = "capacitor",
        Decoder = "decoder",
        StrikePlus1 = "strikePlus1",
        BlockReflect = "blockReflect",
        ProbeReveals2 = "probeReveals2",
        PrepareHeal = "prepareHeal",
        ChargeOnHit = "chargeOnHit",
    }
);
names!(Pact { Chaos = "chaosRun", Glass = "glassCannon", Double = "doubleDown", Blackout = "blackout" });
names!(Trait {
    /// Striking into its Block reflects.
    Bulwark = "bulwark",
    /// It often copies the last action.
    Mirror = "mirror",
    /// Its Strikes are stronger at half health and below.
    Overclock = "overclock",
    /// Its tells are mostly lies.
    Forked = "forked",
    /// A Strike that lands heals it.
    Siphon = "siphon",
    /// It counters the habit of the last three rounds.
    Predict = "predict",
    /// Two phases, and mutations.
    Corrupt = "corrupt",
    Scripted = "scripted",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Player {
    pub max_integrity: i32,
    pub integrity_ceiling: i32,
    pub start_charge: i32,
    pub charge_cap: i32,
    pub charge_regen: i32,
    pub patch_between_duels: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Damage {
    pub strike: i32,
    pub protocol_strike: i32,
    pub primed_bonus: i32,
    pub chip: i32,
    pub interrupt_bonus: i32,
    pub overdraw: i32,
    pub reinforce_strike: i32,
    pub reinforce_reflect: i32,
    pub condition: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StanceNumbers {
    pub commit_strike: i32,
    pub pressure_chip: i32,
    pub counter_reflect: i32,
    pub recover_heal: i32,
    pub reckless_strike: i32,
    pub reckless_penalty: i32,
    pub surge_heal: i32,
    pub surge_threshold: i32,
    pub bastion_thorns: i32,
    pub resist_reduce: i32,
    pub scan_charge: i32,
    pub harvest_charge: i32,
    pub read_reduce: i32,
    pub read_charge: i32,
}

/// A chance, or a weight, for each thing a Protocol does.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct Odds {
    pub strike: f64,
    pub block: f64,
    pub prepare: f64,
    pub idle: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Protocol {
    pub id: ProtocolId,
    pub health: i32,
    pub weights: Odds,
    pub honesty: f64,
    pub glitch: f64,
    pub primed_strike: f64,
    pub adapt: f64,
    #[serde(rename = "trait")]
    pub nature: Trait,
    pub trait_power: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sector {
    pub index: i32,
    pub duels: i32,
    pub pool: List<ProtocolId>,
    pub health_bonus: i32,
    pub strike_bonus: i32,
    pub shop: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fragments {
    pub duel_base: i32,
    pub duel_per_sector: i32,
    pub flawless: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShopNumbers {
    pub patch_heal: i32,
    pub hull_max: i32,
    pub capacitor_charge: i32,
    pub decoder_uses: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Score {
    pub duel_per_sector: i32,
    pub per_integrity: i32,
    pub flawless_per_sector: i32,
    pub par_rounds: i32,
    pub per_round_under_par: i32,
    pub run_victory: i32,
}

/// A step of the training duel. With neither, it waits for a press of "Continue".
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: Text,
    pub stance: Option<Stance>,
    pub action: Option<Action>,
}

/// A round the trainer plays as written. With no stances, three are drawn.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scripted {
    pub intent: Foe,
    pub stances: List<Stance>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    pub player: Player,
    pub action_cost: List<(Action, i32)>,
    pub reinforce_cost: i32,
    pub damage: Damage,
    pub stances: List<Stance>,
    pub stance_offer: usize,
    pub stance_numbers: StanceNumbers,
    pub modifiers: List<Modifier>,
    pub mutation_chance: f64,
    pub boss_mutation_every: i32,
    pub protocols: List<Protocol>,
    pub sectors: List<Sector>,
    pub fragments: Fragments,
    pub shop_prices: List<(Item, i32)>,
    pub shop_shelf: usize,
    pub shop_numbers: ShopNumbers,
    pub run_upgrades: List<Item>,
    pub pacts: List<(Pact, f64)>,
    pub glass_cannon_integrity: i32,
    pub score: Score,
    pub max_rounds: i32,
    pub tutorial_steps: List<Step>,
    pub tutorial_script: List<Scripted>,
}

/// The drawings: strokes on a grid of 24, and faces of 16 by 16 cells.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub sigils: Map<List<Text>>,
    pub actions: Map<List<Text>>,
    pub modifiers: Map<List<Text>>,
    pub masks: Map<List<Text>>,
    pub inks: Map<Text>,
    /// A colour for each sector, which goes where the backdrop has `@tint@`.
    pub tints: List<Text>,
    pub backdrop: Text,
}
