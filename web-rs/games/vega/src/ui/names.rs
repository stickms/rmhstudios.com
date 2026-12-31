//! Display names and descriptions (`ui/names.ts`).

use kit::T;

use crate::engine::data::{EnemyType as E, MapId, TargetMode, TowerType as W};

pub fn tower(t: T, of: W) -> &'static str {
    match of {
        W::Synapse => t.s("tower-synapse", "Synapse"),
        W::Suppressor => t.s("tower-suppressor", "Suppressor"),
        W::Cautery => t.s("tower-cautery", "Cautery"),
        W::Centrifuge => t.s("tower-centrifuge", "Centrifuge"),
        W::Defibrillator => t.s("tower-defibrillator", "Defibrillator"),
        W::Lobotomizer => t.s("tower-lobotomizer", "Lobotomizer"),
        W::Echo => t.s("tower-echo", "Echo"),
        W::Biobank => t.s("tower-biobank", "Biobank"),
    }
}

pub fn tower_blurb(t: T, of: W) -> &'static str {
    match of {
        W::Synapse => t.s("tower-synapse-blurb", "Cheap, steady pulses at one target. Tier III fires at two."),
        W::Suppressor => t.s(
            "tower-suppressor-blurb",
            "A sedative field: slows everything inside and wears it down. Tier III makes them take more damage.",
        ),
        W::Cautery => t.s(
            "tower-cautery-blurb",
            "A short searing beam that ignores armour and leaves a burn. Burning stops regeneration.",
        ),
        W::Centrifuge => {
            t.s("tower-centrifuge-blurb", "Lobs sample canisters that splash a crowd, cloaked specimens included.")
        }
        W::Defibrillator => t.s(
            "tower-defibrillator-blurb",
            "A shock that jumps between specimens, triple against shields. Reveals the cloaked.",
        ),
        W::Lobotomizer => t.s(
            "tower-lobotomizer-blurb",
            "Long-range precision that pierces armour. Tier III finishes off the badly wounded.",
        ),
        W::Echo => t.s(
            "tower-echo-blurb",
            "Boosts the damage and rate of nearby instruments. From tier II it reveals the cloaked.",
        ),
        W::Biobank => t.s("tower-biobank-blurb", "No attack. Pays serum each time a wave is cleared."),
    }
}

pub fn enemy(t: T, of: E) -> &'static str {
    match of {
        E::Anxiety => t.s("enemy-anxiety", "Anxiety"),
        E::Guilt => t.s("enemy-guilt", "Guilt"),
        E::Fragment => t.s("enemy-fragment", "Fragment"),
        E::Depression => t.s("enemy-depression", "Depression"),
        E::Manic => t.s("enemy-manic", "Manic"),
        E::Doubt => t.s("enemy-doubt", "Doubt"),
        E::Obsession => t.s("enemy-obsession", "Obsession"),
        E::Paranoia => t.s("enemy-paranoia", "Paranoia"),
        E::Dread => t.s("enemy-dread", "Dread"),
        E::Patient => t.s("enemy-patient", "The Patient"),
        E::Surgeon => t.s("enemy-surgeon", "The Surgeon"),
        E::Specimen => t.s("enemy-specimen", "The Specimen"),
    }
}

pub fn enemy_blurb(t: T, of: E) -> &'static str {
    match of {
        E::Anxiety => t.s("enemy-anxiety-blurb", "Fast and frail. Comes in numbers."),
        E::Guilt => t.s("enemy-guilt-blurb", "Splits into two quick fragments when it dies."),
        E::Fragment => t.s("enemy-fragment-blurb", "What is left of Guilt. Small and quick."),
        E::Depression => t.s(
            "enemy-depression-blurb",
            "Slow and plated. Armour blunts every hit; the Cautery and Lobotomizer go through it.",
        ),
        E::Manic => t.s("enemy-manic-blurb", "Surges and stalls, faster than it looks."),
        E::Doubt => t.s("enemy-doubt-blurb", "Shielded. A Defibrillator breaks shields three times as fast."),
        E::Obsession => t.s("enemy-obsession-blurb", "Regenerates unless it is burning."),
        E::Paranoia => t.s(
            "enemy-paranoia-blurb",
            "Cloaked. Only a Defibrillator or an Echo II can see it; a Centrifuge splash still lands.",
        ),
        E::Dread => t.s("enemy-dread-blurb", "Heals the specimens around it. Kill it first."),
        E::Patient => t.s("enemy-patient-blurb", "A boss. Sheds Anxiety each time it loses a quarter of itself."),
        E::Surgeon => t.s("enemy-surgeon-blurb", "A boss. Every few seconds it severs the instruments around it."),
        E::Specimen => t.s("enemy-specimen-blurb", "A boss in a glass shell. Below half it breaks free and runs."),
    }
}

pub fn map(t: T, of: MapId) -> &'static str {
    match of {
        MapId::Intake => t.s("map-intake", "Intake Ward"),
        MapId::Vault => t.s("map-vault", "Specimen Vault"),
        MapId::Theatre => t.s("map-theatre", "Surgical Theatre"),
    }
}

pub fn map_blurb(t: T, of: MapId) -> &'static str {
    match of {
        MapId::Intake => {
            t.s("map-intake-blurb", "One corridor that doubles back on itself. Where every intern starts.")
        }
        MapId::Vault => t.s("map-vault-blurb", "A long spiral into the vault. More time to shoot, more to shoot at."),
        MapId::Theatre => t.s("map-theatre-blurb", "Two doors, two streams, one way out. Score x1.5."),
    }
}

pub fn mode(t: T, of: TargetMode) -> &'static str {
    match of {
        TargetMode::First => t.s("target-first", "First"),
        TargetMode::Strong => t.s("target-strong", "Strongest"),
        TargetMode::Last => t.s("target-last", "Last"),
    }
}
