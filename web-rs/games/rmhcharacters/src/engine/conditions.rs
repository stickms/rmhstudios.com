//! The conditions a sheet can track, per system (`conditions.ts`).

use super::types::GameSystem;

/// SRD 5.2 conditions.
pub const DND5E_CONDITIONS: [&str; 14] = [
    "Blinded",
    "Charmed",
    "Deafened",
    "Frightened",
    "Grappled",
    "Incapacitated",
    "Invisible",
    "Paralyzed",
    "Petrified",
    "Poisoned",
    "Prone",
    "Restrained",
    "Stunned",
    "Unconscious",
];

/// Player Core conditions that are commonly tracked.
pub const PF2E_CONDITIONS: [&str; 29] = [
    "Blinded",
    "Clumsy",
    "Concealed",
    "Confused",
    "Controlled",
    "Dazzled",
    "Deafened",
    "Drained",
    "Doomed",
    "Enfeebled",
    "Fascinated",
    "Fatigued",
    "Fleeing",
    "Frightened",
    "Grabbed",
    "Hidden",
    "Immobilized",
    "Off-Guard",
    "Paralyzed",
    "Persistent Damage",
    "Petrified",
    "Prone",
    "Quickened",
    "Restrained",
    "Sickened",
    "Slowed",
    "Stunned",
    "Stupefied",
    "Unconscious",
];

pub fn conditions_of(system: GameSystem) -> &'static [&'static str] {
    match system {
        GameSystem::Dnd5e => &DND5E_CONDITIONS,
        GameSystem::Pf2e => &PF2E_CONDITIONS,
    }
}
