//! `sim/items/registry.ts`, `resolve.ts` and `loadout.ts`: from a defindex to what a class is given for it.
//! Stock items come from the extracted table; any other item from the catalog a host installs
//! (`World::catalog`, the loadout builder's). Nobody's command sets a loadout yet (`checkGameLoadout` needs the
//! builder's validation, which is not here), so only a host does.

use super::attributes::{Attribute, AttributeSet};
use super::public::{PublicItem, decode_items};
use crate::constants::*;
use crate::game::data::{self, CLASS_DATA, STOCK_ITEMS, STOCK_WEAPONS};
use crate::game::v::js;
use crate::game::weapon::*;
use crate::game::weapons::weapon_script;
use std::collections::BTreeMap;

/// The builder's class order, which its class masks count in.
const TF_CLASSES: [&str; 9] = ["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"];

/// The loadout slot keys the game reads, in GiveDefaultItems order, with the public form's codes.
pub const GAME_WEAPON_KEYS: [(&str, char); 6] =
    [("primary", 'P'), ("secondary", 'S'), ("melee", 'M'), ("pda", 'D'), ("pda2", 'E'), ("building", 'B')];

/// A schema entry in the catalog's shape.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct CatalogItem {
    pub id: i32,
    pub s: String,
    pub c: u32,
    #[serde(default)]
    pub o: BTreeMap<String, String>,
    #[serde(default)]
    pub ic: Option<String>,
    /// `[class, value, op]`; a text value is only reported, never applied.
    #[serde(default)]
    pub at: Vec<(String, serde_json::Value, i32)>,
}

pub type Catalog = BTreeMap<i32, CatalogItem>;

/// By slot key what a player chose for a class.
pub type Loadout = BTreeMap<String, PublicItem>;

/// Unlock scripts whose own class is written ([`crate::game::weapons::kind_of`]).
fn own_class_written(script: &str) -> bool {
    crate::game::weapons::own_kind(script).is_some()
}

fn stock_as_catalog_item(defindex: i32) -> Option<CatalogItem> {
    let s = STOCK_ITEMS.get(&defindex)?;
    let mut c = 0;
    let mut o = BTreeMap::new();
    for (i, cls) in TF_CLASSES.iter().enumerate() {
        let Some(slot) = s.used_by_classes.get(*cls).filter(|s| !s.is_empty()) else { continue };
        c |= 1 << i;
        if *slot != s.item_slot && ["primary", "secondary", "melee", "building", "pda", "pda2"].contains(&slot.as_str())
        {
            o.insert((*cls).to_string(), slot.clone());
        }
    }
    let skipped = |class: &str| {
        class.starts_with("min_viewmodel")
            || class.starts_with("weapon_stattrak")
            || class.starts_with("kill_eater")
            || class.starts_with("inspect_")
    };
    let at = s
        .attributes
        .iter()
        .filter_map(|a| {
            let class = a.class.as_deref().filter(|c| !c.is_empty() && !skipped(c))?;
            let value = match &a.value {
                data::AttributeValue::Num(n) => serde_json::json!(n),
                data::AttributeValue::Str(t) => serde_json::json!(t),
            };
            Some((class.to_string(), value, 1))
        })
        .collect();
    Some(CatalogItem { id: s.defindex, s: s.item_slot.clone(), c, o, ic: Some(s.item_class.clone()), at })
}

pub fn catalog_item(catalog: &Catalog, defindex: i32) -> Option<CatalogItem> {
    catalog.get(&defindex).cloned().or_else(|| stock_as_catalog_item(defindex))
}

fn class_name(class: i32) -> Option<&'static str> {
    (class > 0 && class < TF_CLASS_COUNT).then(|| CLASS_NAMES[class as usize])
}

/// TranslateWeaponEntForClass.
pub fn translate_item_class<'a>(item_class: &'a str, cls: &str) -> &'a str {
    (match (item_class, cls) {
        ("tf_weapon_shotgun", "soldier") => "tf_weapon_shotgun_soldier",
        ("tf_weapon_shotgun", "heavy") => "tf_weapon_shotgun_hwg",
        ("tf_weapon_shotgun", "pyro") => "tf_weapon_shotgun_pyro",
        ("tf_weapon_shotgun", "engineer") => "tf_weapon_shotgun_primary",
        ("tf_weapon_pistol", "scout") => "tf_weapon_pistol_scout",
        ("tf_weapon_pistol", "engineer") => "tf_weapon_pistol",
        ("tf_weapon_shovel" | "tf_weapon_bottle", "soldier") => "tf_weapon_shovel",
        ("tf_weapon_shovel" | "tf_weapon_bottle", "demoman") => "tf_weapon_bottle",
        ("saxxy", "scout") => "tf_weapon_bat",
        ("saxxy", "sniper") => "tf_weapon_club",
        ("saxxy", "soldier") => "tf_weapon_shovel",
        ("saxxy", "demoman") => "tf_weapon_bottle",
        ("saxxy", "medic") => "tf_weapon_bonesaw",
        ("saxxy", "heavy" | "pyro") => "tf_weapon_fireaxe",
        ("saxxy", "spy") => "tf_weapon_knife",
        ("saxxy", "engineer") => "tf_weapon_wrench",
        ("tf_weapon_revolver", "spy" | "engineer") => "tf_weapon_revolver",
        ("tf_weapon_parachute", "soldier") => "tf_weapon_parachute_secondary",
        ("tf_weapon_parachute", "demoman") => "tf_weapon_parachute_primary",
        _ => return item_class,
    }) as _
}

fn stock_item_for(class: i32, slot: &str) -> Option<i32> {
    CLASS_DATA.get(&class)?.default_loadout.get(slot).copied()
}

#[derive(Debug, PartialEq)]
enum PlayKind {
    Weapon,
    Wearable,
    Fallback,
    Cosmetic,
}

struct ItemPlay {
    kind: PlayKind,
    item_class: String,
    script: String,
    stock: Option<i32>,
    attributes: AttributeSet,
    slot: String,
}

fn attribute_set(item: &CatalogItem, item_class: &str) -> AttributeSet {
    let all = item
        .at
        .iter()
        .filter_map(|(class, value, op)| Some(Attribute { class: class.clone(), value: value.as_f64()?, op: *op }))
        .collect();
    AttributeSet { all, item_class: item_class.to_string(), defindex: item.id }
}

fn resolve_item(catalog: &Catalog, defindex: i32, class: i32) -> Option<ItemPlay> {
    let cls = class_name(class)?;
    let item = catalog_item(catalog, defindex)?;
    let bit = TF_CLASSES.iter().position(|c| *c == cls)?;
    if item.c & (1 << bit) == 0 {
        return None;
    }
    let slot = item.o.get(cls).unwrap_or(&item.s).clone();
    let item_class =
        item.ic.clone().or_else(|| STOCK_WEAPONS.get(&defindex).map(|s| s.item_class.clone())).unwrap_or_default();
    let attributes = attribute_set(&item, &item_class);
    let mut play =
        ItemPlay { kind: PlayKind::Cosmetic, item_class, script: String::new(), stock: None, attributes, slot };
    if !["primary", "secondary", "melee", "building", "pda", "pda2"].contains(&play.slot.as_str()) {
        return Some(play);
    }
    if play.item_class.starts_with("tf_wearable") {
        play.kind = PlayKind::Wearable;
        return Some(play);
    }
    let script = translate_item_class(&play.item_class, cls).to_string();
    let base_exists = data::WEAPON_SCRIPTS.contains_key(&script)
        || data::UNLOCK_WEAPON_SCRIPTS
            .get(&script)
            .is_some_and(|u| u.base.as_deref().is_some_and(|b| data::WEAPON_SCRIPTS.contains_key(b)));
    let own = data::UNLOCK_WEAPON_SCRIPTS.get(&script).is_some_and(|u| u.own_class);
    let implemented = matches!(script.as_str(), "tf_weapon_builder" | "tf_weapon_sapper")
        || (base_exists && weapon_script(&script).is_some() && (!own || own_class_written(&script)));
    if implemented {
        play.kind = PlayKind::Weapon;
        play.script = script;
    } else {
        play.kind = PlayKind::Fallback;
        play.stock = stock_item_for(class, &play.slot);
    }
    Some(play)
}

fn slot_index(slot: &str) -> i32 {
    match slot {
        "primary" => 0,
        "secondary" => 1,
        "melee" => 2,
        "pda" => 3,
        "pda2" => 4,
        "building" => 5,
        _ => -1,
    }
}

/// The stats a script gives (`statsForSpec`).
fn script_stats(classname: &str, defindex: i32) -> Option<WeaponStats> {
    let script = weapon_script(classname)?;
    let mode = &script.primary;
    let item = STOCK_WEAPONS.get(&defindex);
    let model = |own: Option<&Option<String>>, other: &Option<String>| {
        own.cloned().flatten().or_else(|| other.clone()).unwrap_or_default()
    };
    Some(WeaponStats {
        classname: script.script_name.clone(),
        defindex,
        slot: script.bucket,
        weapon_id: script.weapon_id,
        ammo_type: ammo_index(script.primary_ammo.as_deref()),
        max_clip: script.clip_size,
        ammo_per_shot: mode.ammo_per_shot,
        damage: mode.damage,
        bullets_per_shot: mode.bullets_per_shot,
        spread: mode.spread,
        range: if mode.range == 0.0 { 8192.0 } else { mode.range },
        fire_delay: mode.time_fire_delay,
        time_idle: mode.time_idle,
        reload_time: mode.time_reload,
        reload_start_time: mode.time_reload_start,
        reloads_singly: script.reloads_singly,
        damage_type: script.damage_type,
        kill_icon: script.script_name.strip_prefix("tf_weapon_").unwrap_or(&script.script_name).to_string(),
        world_model: model(item.map(|i| &i.world_model), &script.script_player_model),
        view_model: model(item.map(|i| &i.view_model), &script.script_view_model),
        deploy_time_mult: 1.0,
        speed_mod: 1.0,
    })
}

/// The stats and attributes of the weapon a class holds for an item; `None` when it is not a held weapon.
pub fn weapon_for_item(catalog: &Catalog, defindex: i32, class: i32) -> Option<(WeaponStats, AttributeSet)> {
    if let Some(stats) = stock_weapon_stats(defindex, class) {
        return Some((stats, AttributeSet::default()));
    }
    let play = resolve_item(catalog, defindex, class)?;
    if play.kind != PlayKind::Weapon {
        return None;
    }
    let attrs = play.attributes;
    let Some(script) = weapon_script(&play.script) else {
        // A building-module weapon without a script: its own class supplies the numbers.
        let stats = WeaponStats {
            classname: play.script,
            defindex,
            slot: slot_index(&play.slot),
            max_clip: -1.0,
            ammo_per_shot: 1.0,
            bullets_per_shot: 1.0,
            range: 8192.0,
            fire_delay: 0.5,
            time_idle: 1.0,
            reload_time: 1.0,
            deploy_time_mult: 1.0,
            speed_mod: 1.0,
            ..Default::default()
        };
        return Some((stats, attrs));
    };
    let mut s = script_stats(&play.script, defindex)?;
    let mode = &script.primary;
    let mut max_clip = script.clip_size;
    let over = js::round(attrs.apply("mod_max_primary_clip_override", 0.0));
    if over != 0.0 {
        max_clip = over;
    }
    if max_clip >= 0.0 {
        max_clip = js::round(attrs.apply("mult_clipsize", max_clip));
    }
    let reload = attrs.apply("mult_reload_time_hidden", attrs.apply("mult_reload_time", 1.0));
    s.max_clip = max_clip;
    s.damage = attrs.apply("mult_dmg", mode.damage);
    s.bullets_per_shot = if mode.bullets_per_shot >= 1.0 {
        js::max(1.0, attrs.apply("mult_bullets_per_shot", mode.bullets_per_shot).trunc())
    } else {
        mode.bullets_per_shot
    };
    s.spread = attrs.apply("mult_spread_scale", mode.spread);
    s.fire_delay = mode.time_fire_delay * attrs.apply("mult_postfiredelay", 1.0);
    s.reload_time = mode.time_reload * reload;
    s.reload_start_time = mode.time_reload_start * reload;
    s.reloads_singly = script.reloads_singly && attrs.apply("set_scattergun_no_reload_single", 0.0) != 1.0;
    let sword = attrs.apply("is_a_sword", 0.0) != 0.0;
    s.deploy_time_mult = attrs.apply("mult_single_wep_deploy_time", 1.0) * if sword { 1.75 } else { 1.0 };
    if data::UNLOCK_WEAPON_SCRIPTS.contains_key(&play.script) {
        s.world_model = script.script_player_model.clone().unwrap_or_default();
        s.view_model = script.script_view_model.clone().unwrap_or_default();
    }
    Some((s, attrs))
}

/// The attributes of what is worn in a weapon's place, from the public form of a loadout (`EquipPlan::items`).
pub fn worn_attributes(catalog: &Catalog, items: &str, class: i32) -> Vec<AttributeSet> {
    let worn = |(_, item): (char, PublicItem)| {
        let play = resolve_item(catalog, item.item, class).filter(|_| item.worn)?;
        (play.kind == PlayKind::Wearable).then_some(play.attributes)
    };
    decode_items(items).filter_map(worn).collect()
}

/// What a class is given.
pub struct EquipPlan {
    /// The weapons, in the order they are equipped.
    pub weapons: Vec<(WeaponStats, AttributeSet)>,
    /// Attribute sets of worn weapon-slot items.
    pub worn: Vec<AttributeSet>,
    /// The public form (`encodeItems`).
    pub items: String,
}

/// `planLoadout`: the chosen loadout, the class's stock item where nothing was chosen.
pub fn plan_loadout(catalog: &Catalog, class: i32, chosen: Option<&Loadout>) -> EquipPlan {
    let mut plan = EquipPlan { weapons: Vec::new(), worn: Vec::new(), items: String::new() };
    let mut items = Vec::new();
    for (key, code) in GAME_WEAPON_KEYS {
        let picked = chosen.and_then(|c| c.get(key)).copied();
        let stock = stock_item_for(class, key);
        let Some(mut shown) = picked.or(stock.map(PublicItem::from)) else { continue };
        let entry = shown.item;
        let mut play = resolve_item(catalog, entry, class);
        if play.is_none()
            && let Some(stock) = stock.filter(|&s| s != entry)
        {
            play = resolve_item(catalog, stock, class);
        }
        let Some(play) = play else { continue };
        shown.worn = false;
        match play.kind {
            PlayKind::Weapon => plan.weapons.extend(weapon_for_item(catalog, entry, class)),
            PlayKind::Wearable => {
                shown.worn = true;
                plan.worn.push(play.attributes);
            }
            PlayKind::Fallback => {
                if let Some(stock) = play.stock {
                    plan.weapons.extend(weapon_for_item(catalog, stock, class));
                    shown = stock.into();
                }
            }
            PlayKind::Cosmetic => {}
        }
        items.push(shown.encode(code));
    }
    if let Some(action) = chosen.and_then(|c| c.get("action"))
        && catalog_item(catalog, action.item).is_some()
    {
        items.push(action.encode('A'));
    }
    for key in ["cosmetic1", "cosmetic2", "cosmetic3"] {
        if let Some(e) = chosen.and_then(|c| c.get(key))
            && catalog_item(catalog, e.item).is_some()
        {
            items.push(e.encode('C'));
        }
    }
    plan.items = items.join("/");
    plan
}
