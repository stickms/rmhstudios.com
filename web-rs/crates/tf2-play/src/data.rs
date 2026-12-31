//! The look of players and weapons, from the game's tables (`render/entities/loadout-models.ts`, `weaponLook`, and
//! `client/game-profile.ts`). An unlock without a model of
//! its own looks like the stock weapon of its slot, and moves like its own kind.

use crate::loadout::{Goods, class_of};
use source_render::entities::game::{Cosmetic, GameData, HeldItem, WeaponLook};
use source_render::particles::UNUSUAL_PREFIX;
use source_sim::game::data::{
    CLASS_DATA, ClassData, STOCK_WEAPONS, StockWeapon, UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS, weapon_script_for,
};
use source_sim::game::items::public::{PublicItem, decode_items};
use source_sim::game::items::schema::weapon_for_item;
use std::collections::HashMap;
use std::sync::Arc;
use tf2_loadout::bodygroups;
use tf2_loadout::catalog::{Bodygroups, EffectKind, ItemSlot};
use tf2_loadout::killstreak::{killstreaker_system, sheen_color};
use tf2_loadout::models::Team;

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
    /// What is not stock.
    pub goods: Option<Arc<Goods>>,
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

fn linear(c: f64) -> f32 {
    (if c < 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }) as f32
}
/// `#rrggbb`, as the lights reckon.
fn colour(text: &str) -> Option<[f32; 3]> {
    let all = u32::from_str_radix(text.strip_prefix('#').filter(|hex| hex.len() == 6)?, 16).ok()?;
    Some([16, 8, 0].map(|at| linear(f64::from(all >> at & 255) / 255.0)))
}
fn groups(of: &Bodygroups) -> HashMap<String, u32> {
    of.iter().map(|(name, version)| (name.clone(), (*version).max(0) as u32)).collect()
}

impl Goods {
    /// A paint's colour for a team: BLU has the second of a paint with two.
    fn paint(&self, item: &PublicItem, team: i32) -> Option<[f32; 3]> {
        self.index.item(item.item).filter(|item| item.paintable)?;
        let paint = self.index.paint(item.paint?)?;
        colour(paint.rgb2.as_ref().filter(|_| Team::of(team) == Team::Blu).unwrap_or(&paint.rgb))
    }

    fn cosmetic(&self, worn: &PublicItem, cls: i32, team: i32) -> Option<Cosmetic> {
        let (class, item) = (class_of(cls), self.index.item(worn.item));
        let part = self.models.pick(item.map_or(worn.item, |item| item.model_id()), class, worn.style)?;
        let of = |id: i32| self.index.effect(id).filter(|effect| effect.category == Some(EffectKind::Cosmetic));
        let bears = item.is_some_and(|item| matches!(item.slot, ItemSlot::Head | ItemSlot::Misc));
        let effect = worn.effect.filter(|_| bears).and_then(of);
        Some(Cosmetic {
            part,
            paint: self.paint(worn, team),
            festive: worn.festive,
            bodygroups: class.map(|class| groups(&bodygroups::class_variant(class))).unwrap_or_default(),
            wearer_bodygroups: item
                .and_then(|item| bodygroups::of(item, worn.style))
                .map(|of| groups(&of))
                .unwrap_or_default(),
            effect: effect.map(|effect| (format!("{UNUSUAL_PREFIX}{}", effect.id), "head".to_owned())),
        })
    }

    /// The particle system of a weapon's unusual effect, in the variant that is its own.
    fn weapon_effect(&self, held: &PublicItem) -> Option<String> {
        let item = self.index.item(held.item)?;
        let suffix = item.particle_suffix.as_ref();
        let suffix = suffix.or_else(|| self.index.item(item.model_id())?.particle_suffix.as_ref())?;
        let effect = self.index.effect(held.effect?).filter(|e| e.category == Some(EffectKind::Weapon))?;
        Some(format!("{UNUSUAL_PREFIX}{}:{suffix}", effect.id))
    }
}

impl Tables {
    fn unlock(&self, defindex: i32, cls: i32) -> Option<WeaponLook> {
        let (stats, _) = weapon_for_item(&self.goods.as_ref()?.items, defindex, cls)?;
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
    fn held_item(&self, items: &str, defindex: i32, cls: i32, team: i32, streak: u32) -> Option<HeldItem> {
        let goods = self.goods.as_ref()?;
        let held = decode_items(items).find(|(slot, held)| *slot != 'C' && held.item == defindex && !held.worn);
        let held = held.map_or_else(|| PublicItem::from(defindex), |(_, held)| held);
        let part = if STOCK_WEAPONS.contains_key(&defindex) {
            None
        } else {
            let model = goods.index.item(defindex).map_or(defindex, |item| item.model_id());
            goods.models.pick(model, class_of(cls), held.style)
        };
        let team = Team::of(team);
        let glow = |id: i32| sheen_color(id, team);
        let system = held.streaker.and_then(|id| killstreaker_system(id, streak));
        Some(HeldItem {
            part,
            paint: None,
            festive: held.festive,
            sheen: held.sheen.and_then(glow).map(|c| c.map(linear)),
            streaker: system.and_then(|system| {
                let c = held.sheen.and_then(glow).or_else(|| glow(1))?;
                Some((system, c.map(|c| c as f32)))
            }),
            unusual: goods.weapon_effect(&held),
        })
    }
    fn cosmetics(&self, items: &str, cls: i32, team: i32) -> Vec<Cosmetic> {
        let Some(goods) = &self.goods else { return Vec::new() };
        let all: Vec<_> = decode_items(items).collect();
        let hats = all.iter().filter(|(slot, _)| *slot == 'C');
        let worn = all.iter().filter(|(slot, item)| *slot != 'C' && item.worn);
        hats.chain(worn).filter_map(|(_, item)| goods.cosmetic(item, cls, team)).collect()
    }
}
