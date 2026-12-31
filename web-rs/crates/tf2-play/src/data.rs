//! The look of players and weapons, from the game's tables (`render/entities/loadout-models.ts`, `weaponLook`, and
//! `client/game-profile.ts`). Nobody holds anything but the stock weapons here.

use source_render::entities::game::{GameData, WeaponLook};
use source_sim::game::data::{CLASS_DATA, ClassData, STOCK_WEAPONS, weapon_script_for};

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

pub struct Tables;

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

impl GameData for Tables {
    fn class_model(&self, cls: i32) -> Option<String> {
        named(&class(cls)?.model)
    }
    fn hands_model(&self, cls: i32) -> Option<String> {
        named(&class(cls)?.hands_model)
    }
    fn weapon_look(&self, defindex: i32, cls: i32) -> Option<WeaponLook> {
        let stock = STOCK_WEAPONS.get(&defindex)?;
        let script = class(cls).and_then(|class| weapon_script_for(defindex, &class.name));
        Some(WeaponLook {
            defindex,
            role: stock.role.clone(),
            is_minigun: stock.name == "TF_WEAPON_MINIGUN",
            is_sniper_rifle: stock.name == "TF_WEAPON_SNIPERRIFLE",
            world_model: stock.world_model.clone(),
            view_model: stock.view_model.clone(),
            vm_activities: stock.vm_activities.iter().map(|(from, to)| (from.clone(), to.clone())).collect(),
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
