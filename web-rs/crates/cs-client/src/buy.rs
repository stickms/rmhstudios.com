//! `client/buy-catalog.ts`: what a team can buy, by group, with prices. The host checks every `buy` again.

use source_cs::constants::{CS_TEAM_CT, CS_TEAM_T};
use source_cs::data::{Category, WeaponTable};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Group {
    Pistols,
    Heavy,
    Smgs,
    Rifles,
    Gear,
    Grenades,
}

impl Group {
    /// By their number keys.
    pub const ALL: [Self; 6] = [Self::Pistols, Self::Heavy, Self::Smgs, Self::Rifles, Self::Gear, Self::Grenades];

    fn of(category: Category) -> Option<Self> {
        Some(match category {
            Category::Pistol => Self::Pistols,
            Category::Shotgun | Category::MachineGun => Self::Heavy,
            Category::Smg => Self::Smgs,
            Category::Rifle | Category::Sniper => Self::Rifles,
            Category::Grenade => Self::Grenades,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// What `buy` takes, and the item's short name.
    pub command: String,
    pub price: f64,
    pub affordable: bool,
}

/// The gear by its `buy` name, its item, the price without data and the only team that has it.
const GEAR: [(&str, &str, f64, i32); 3] = [
    ("vest", "item_kevlar", 650.0, 0),
    ("vesthelm", "item_assaultsuit", 1000.0, 0),
    ("defuser", "item_defuser", 400.0, CS_TEAM_CT),
];

/// One group for a team with so much money, the cheapest first.
pub fn entries(table: &WeaponTable, team: i32, money: f64, group: Group) -> Vec<Entry> {
    if team != CS_TEAM_T && team != CS_TEAM_CT {
        return Vec::new();
    }
    let entry = |command: &str, price: f64| Entry { command: command.to_owned(), price, affordable: price <= money };
    if group == Group::Gear {
        let ours = GEAR.iter().filter(|(.., only)| *only == 0 || *only == team);
        return ours
            .map(|(command, item, price, _)| entry(command, table.gear.get(*item).map_or(*price, |g| g.price)))
            .collect();
    }
    let ours = table
        .weapons
        .iter()
        .filter(|w| Group::of(w.category) == Some(group) && w.price > 0.0 && (w.team == 0 || w.team == team));
    let mut all: Vec<Entry> = ours.map(|w| entry(&w.short, w.price)).collect();
    all.sort_by(|a, b| a.price.total_cmp(&b.price).then_with(|| a.command.cmp(&b.command)));
    all
}
