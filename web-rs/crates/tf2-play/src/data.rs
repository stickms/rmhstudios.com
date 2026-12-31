//! The look of players and weapons, from the game's tables (`render/entities/loadout-models.ts`, `weaponLook`, and
//! `client/game-profile.ts`). An unlock looks like the stock weapon of its
//! slot, whose place it takes, and moves like its own kind.

use source_render::entities::game::{GameData, WeaponLook};
use source_sim::game::data::{
    CLASS_DATA, ClassData, STOCK_WEAPONS, StockWeapon, UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS, weapon_script_for,
};
use source_sim::game::items::schema::{Catalog, weapon_for_item};
use std::collections::HashMap;
use std::sync::Arc;

/// `VM_ACTIVITY_NAMES` of sim/weapons/constants.ts: a view-model activity goes over the wire as its place here.
const VM_ACTIVITY_NAMES: [&str; 33] = [
    "ACT_VM_IDLE",
    "ACT_VM_DRAW",
    "ACT_VM_HOLSTER",
    "ACT_VM_PRIMARYATTACK",
    "ACT_VM_SECONDARYATTACK",
    "ACT_VM_RELOAD",
    "ACT_RELOAD_START",
    "ACT_RELOAD_FINISH",
    "ACT_VM_DRYFIRE",
    "ACT_VM_PULLBACK",
    "ACT_VM_HITCENTER",
    "ACT_VM_SWINGHARD",
    "ACT_BACKSTAB_VM_UP",
    "ACT_BACKSTAB_VM_DOWN",
    "ACT_BACKSTAB_VM_IDLE",
    "ACT_MP_ATTACK_STAND_PREFIRE",
    "ACT_MP_ATTACK_STAND_POSTFIRE",
    "ACT_VM_IDLE_LOWERED",
    "ACT_VM_HITLEFT",
    "ACT_VM_HITRIGHT",
    "ACT_VM_SWINGHARD_BROKEN",
    "ACT_ITEM2_VM_CHARGE",
    "ACT_ITEM2_VM_IDLE_2",
    "ACT_ITEM2_VM_CHARGE_IDLE_3",
    "ACT_ITEM2_VM_DRYFIRE",
    "ACT_ITEM1_VM_PRIMARYATTACK",
    "ACT_ITEM1_VM_SECONDARYATTACK",
    "ACT_ITEM1_VM_IDLE",
    "ACT_VM_PRIMARYATTACK_3",
    "ACT_VM_RELOAD_2",
    "ACT_VM_SWINGHARD_2",
    "ACT_ITEM3_VM_PRIMARYATTACK",
    "ACT_VM_IDLE_2",
];
/// Of [`GameData::class_weapon`].
const SLOTS: [&str; 3] = ["primary", "secondary", "melee"];

#[derive(Default)]
pub struct Tables {
    /// Of what is not stock.
    pub catalog: Arc<Catalog>,
}

/// The arms' movements for a kind of weapon (`VM_ACTIVITY_TABLES`), as a stock weapon of that kind has them.
fn activities(stock: &StockWeapon) -> HashMap<String, String> {
    stock.vm_activities.iter().map(|(from, to)| (from.clone(), to.clone())).collect()
}

fn class(cls: i32) -> Option<&'static ClassData> {
    CLASS_DATA.get(&cls)
}
fn named(path: &str) -> Option<String> {
    (!path.is_empty()).then(|| path.to_owned())
}

/// Every body and the arms, so that nobody pops in.
pub fn models() -> impl Iterator<Item = &'static str> {
    CLASS_DATA.values().flat_map(|c| [c.model.as_str(), c.hands_model.as_str()]).filter(|path| !path.is_empty())
}

impl Tables {
    fn unlock(&self, defindex: i32, cls: i32) -> Option<WeaponLook> {
        let (stats, _) = weapon_for_item(&self.catalog, defindex, cls)?;
        let script = WEAPON_SCRIPTS.get(&stats.classname).or_else(|| UNLOCK_WEAPON_SCRIPTS.get(&stats.classname))?;
        let base = script.base.as_ref().unwrap_or(&script.script_name);
        let role = &script.weapon_type;
        let place = usize::try_from(stats.slot).ok().and_then(|slot| self.class_weapon(cls, slot));
        let stock = place.and_then(|defindex| STOCK_WEAPONS.get(&defindex));
        let kind = stock.filter(|w| w.role == *role).or_else(|| STOCK_WEAPONS.values().find(|w| w.role == *role));
        Some(WeaponLook {
            defindex,
            role: role.clone(),
            is_minigun: base == "tf_weapon_minigun",
            is_sniper_rifle: base == "tf_weapon_sniperrifle",
            world_model: stock.and_then(|w| w.world_model.clone()),
            view_model: stock.and_then(|w| w.view_model.clone()),
            vm_activities: kind.map(activities).unwrap_or_default(),
            muzzle_flash: script.muzzle_flash_particle.clone(),
            attach_to_hands: true,
        })
    }
}

impl GameData for Tables {
    fn class_model(&self, cls: i32) -> Option<String> {
        named(&class(cls)?.model)
    }
    fn hands_model(&self, cls: i32) -> Option<String> {
        named(&class(cls)?.hands_model)
    }
    fn weapon_look(&self, defindex: i32, cls: i32) -> Option<WeaponLook> {
        let Some(stock) = STOCK_WEAPONS.get(&defindex) else { return self.unlock(defindex, cls) };
        let script = class(cls).and_then(|class| weapon_script_for(defindex, &class.name));
        Some(WeaponLook {
            defindex,
            role: stock.role.clone(),
            is_minigun: stock.name == "TF_WEAPON_MINIGUN",
            is_sniper_rifle: stock.name == "TF_WEAPON_SNIPERRIFLE",
            world_model: stock.world_model.clone(),
            view_model: stock.view_model.clone(),
            vm_activities: activities(stock),
            muzzle_flash: script.and_then(|script| script.muzzle_flash_particle.clone()),
            attach_to_hands: stock.attach_to_hands,
        })
    }
    fn class_weapon(&self, cls: i32, slot: usize) -> Option<i32> {
        class(cls)?.default_loadout.get(*SLOTS.get(slot)?).copied()
    }
    fn vm_activity_name(&self, id: i32) -> Option<String> {
        VM_ACTIVITY_NAMES.get(usize::try_from(id).ok()?).map(|&name| name.to_owned())
    }
}
