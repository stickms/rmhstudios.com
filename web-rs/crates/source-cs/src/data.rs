//! `data/weapon-data.ts`: the default weapons as the simulation reads them, from the item document that the
//! `csgo-ui` channel publishes. Nothing of the game's text is in the repository: the document arrives at run time,
//! and a world is made with the table built from it.

use crate::combat::build_recoil_table;
use crate::constants::*;
use crate::tables::TABLES;
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Map, Value};
use source_formats::keyvalues::{js_number, js_parse_float};
use source_sim::game::weapon::{SLOT_MELEE, SLOT_PDA, SLOT_PDA2, SLOT_PRIMARY, SLOT_SECONDARY};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Pistol,
    Smg,
    Rifle,
    Sniper,
    Shotgun,
    MachineGun,
    Knife,
    Grenade,
    C4,
    Taser,
    Equipment,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Pistol => "pistol",
            Category::Smg => "smg",
            Category::Rifle => "rifle",
            Category::Sniper => "sniper",
            Category::Shotgun => "shotgun",
            Category::MachineGun => "machinegun",
            Category::Knife => "knife",
            Category::Grenade => "grenade",
            Category::C4 => "c4",
            Category::Taser => "taser",
            Category::Equipment => "equipment",
        }
    }

    pub fn slot(self) -> i32 {
        match self {
            Category::Pistol => SLOT_SECONDARY,
            Category::Knife | Category::Taser => SLOT_MELEE,
            Category::Grenade => SLOT_PDA,
            Category::C4 => SLOT_PDA2,
            _ => SLOT_PRIMARY,
        }
    }
}

/// The kinds the pouch carries, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub enum GrenadeKind {
    #[default]
    He,
    Flashbang,
    Smoke,
    Molotov,
    Incendiary,
    Decoy,
}

pub const GRENADE_KINDS: [GrenadeKind; 6] = [
    GrenadeKind::He,
    GrenadeKind::Flashbang,
    GrenadeKind::Smoke,
    GrenadeKind::Molotov,
    GrenadeKind::Incendiary,
    GrenadeKind::Decoy,
];

impl GrenadeKind {
    pub fn index(self) -> usize {
        self as usize
    }

    /// The item's short name.
    pub fn name(self) -> &'static str {
        &TABLES.grenade_kinds[self.index()]
    }

    pub fn from_name(name: &str) -> Option<GrenadeKind> {
        GRENADE_KINDS.into_iter().find(|k| k.name() == name)
    }
}

/// Thousandths of a radian.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inaccuracy {
    pub stand: f64,
    pub crouch: f64,
    pub moving: f64,
    pub jump: f64,
    pub land: f64,
    pub ladder: f64,
    pub fire: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RecoilParams {
    pub angle: f64,
    pub angle_variance: f64,
    pub magnitude: f64,
    pub magnitude_variance: f64,
}

/// A spray pattern: an angle and a magnitude per shot.
pub type RecoilTable = [f32; RECOIL_TABLE_SIZE * 2];

#[derive(Clone, Debug)]
pub struct WeaponInfo {
    /// `weapon_ak47`.
    pub name: String,
    /// `ak47`: the buy command and the kill feed.
    pub short: String,
    pub defindex: i32,
    pub category: Category,
    /// The slot it sits in.
    pub slot: i32,
    pub price: f64,
    pub kill_award: f64,
    /// 0 for both teams, else the one that may buy it.
    pub team: i32,
    pub damage: f64,
    pub range: f64,
    pub range_modifier: f64,
    pub bullets: i32,
    /// 1 pistols and SMGs, 2 rifles, 2.5 the AWP.
    pub penetration: f64,
    pub armor_ratio: f64,
    pub cycle_time: f64,
    pub cycle_time_alt: f64,
    pub full_auto: bool,
    pub clip_size: i32,
    pub reserve_max: i32,
    pub max_speed: f64,
    pub max_speed_alt: f64,
    pub spread: f64,
    pub spread_alt: f64,
    pub inaccuracy: Inaccuracy,
    pub inaccuracy_alt: Inaccuracy,
    pub recovery_stand: f64,
    pub recovery_crouch: f64,
    pub recoil: RecoilParams,
    pub recoil_seed: f64,
    pub recoil_alt: RecoilParams,
    pub zoom_levels: i32,
    pub zoom_fov: [f64; 2],
    pub zoom_time: [f64; 3],
    pub flinch_large: f64,
    pub flinch_small: f64,
    pub tracer_frequency: f64,
    pub reload_time: f64,
    /// Shell by shell.
    pub reloads_singly: bool,
    pub deploy_time: f64,
    pub has_silencer: bool,
    pub view_model: String,
    pub world_model: String,
    /// The shot's sound entry.
    pub shot_sound: String,
    pub grenade: Option<GrenadeKind>,
    /// The patterns, unscoped and scoped.
    pub recoil_tables: [Box<RecoilTable>; 2],
}

/// Bought without a weapon of its own: the vest, the helmet, the kit.
#[derive(Clone, Debug, PartialEq)]
pub struct GearInfo {
    pub price: f64,
    pub team: i32,
}

#[derive(Debug, Default)]
pub struct WeaponTable {
    /// In the document's order.
    pub weapons: Vec<Arc<WeaponInfo>>,
    by_name: HashMap<String, usize>,
    by_defindex: HashMap<i32, usize>,
    pub gear: HashMap<String, GearInfo>,
}

impl WeaponTable {
    /// By name, `weapon_ak47` or `ak47`.
    pub fn get(&self, name: &str) -> Option<&Arc<WeaponInfo>> {
        let n = name.to_lowercase();
        let at = self.by_name.get(&n).or_else(|| self.by_name.get(&format!("weapon_{n}")))?;
        self.weapons.get(*at)
    }

    pub fn by_defindex(&self, defindex: i32) -> Option<&Arc<WeaponInfo>> {
        self.weapons.get(*self.by_defindex.get(&defindex)?)
    }

    /// Builds the table from a published document; items it cannot read are skipped.
    pub fn from_json(text: &str) -> Result<WeaponTable, String> {
        const NOT_ONE: &str = "CS:GO weapon data: not an items document";
        let doc: Document = serde_json::from_str(text).map_err(|e| format!("{NOT_ONE}: {e}"))?;
        let mut table = WeaponTable::default();
        for (raw, entry) in doc.items.0 {
            let Value::Object(entry) = entry else { continue };
            let Some(defindex) = entry.get("defindex").and_then(Value::as_f64) else { continue };
            let name = raw.to_lowercase();
            if matches!(name.as_str(), "item_kevlar" | "item_assaultsuit" | "item_defuser") {
                let mut team = team_of(&entry);
                if team == 0 && name == "item_defuser" {
                    team = CS_TEAM_CT;
                }
                table.gear.insert(name, GearInfo { price: attr_number(&entry, None, "in game price", 0.0), team });
                continue;
            }
            if !name.starts_with("weapon_") {
                continue;
            }
            let script = doc.scripts.get(&name).and_then(Value::as_object);
            let info = Arc::new(parse_weapon(&name, defindex, &entry, script));
            let at = table.by_name.get(&name).copied().unwrap_or(table.weapons.len());
            table.by_defindex.insert(info.defindex, at);
            if at == table.weapons.len() {
                table.by_name.insert(name, at);
                table.weapons.push(info);
            } else {
                table.weapons[at] = info;
            }
        }
        Ok(table)
    }
}

/// The published document. Its items keep their order: of two with one defindex the later counts.
#[derive(Deserialize)]
struct Document {
    items: Ordered,
    #[serde(default)]
    scripts: Map<String, Value>,
}

struct Ordered(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Items;
        impl<'de> Visitor<'de> for Items {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("the items")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut out = Vec::new();
                while let Some(item) = map.next_entry()? {
                    out.push(item);
                }
                Ok(Ordered(out))
            }
        }
        d.deserialize_map(Items)
    }
}

type Object = Map<String, Value>;

/// A number, or text that begins with one.
fn number_of(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => js_parse_float(s),
        _ => return None,
    };
    n.is_finite().then_some(n)
}

/// An attribute of the item, else its old weapon script's key, else `fallback`.
fn attr_number(entry: &Object, script: Option<&Object>, name: &str, fallback: f64) -> f64 {
    let raw = entry.get("attributes").and_then(|a| a.get(name));
    // Some attributes are blocks with a value.
    let raw = raw.and_then(|v| if v.is_object() { v.get("value") } else { Some(v) });
    raw.and_then(number_of)
        .or_else(|| {
            let key = match name {
                "primary clip size" => "clip_size".into(),
                "in game price" => "weaponprice".into(),
                "armor ratio" => "weaponarmorratio".into(),
                _ => name.replace(' ', ""),
            };
            script?.get(&key).and_then(number_of)
        })
        .unwrap_or(fallback)
}

fn text<'a>(entry: &'a Object, key: &str) -> &'a str {
    entry.get(key).and_then(Value::as_str).unwrap_or("")
}

fn visual<'a>(entry: &'a Object, key: &str) -> &'a str {
    entry.get("visuals").and_then(|v| v.get(key)).and_then(Value::as_str).unwrap_or("")
}

fn category_of(entry: &Object, name: &str) -> Category {
    match visual(entry, "weapon_type").to_lowercase().as_str() {
        "pistol" => return Category::Pistol,
        "submachinegun" => return Category::Smg,
        "rifle" => return Category::Rifle,
        "sniperrifle" => return Category::Sniper,
        "shotgun" => return Category::Shotgun,
        "machinegun" => return Category::MachineGun,
        "knife" => return Category::Knife,
        "grenade" => return Category::Grenade,
        "c4" => return Category::C4,
        "taser" => return Category::Taser,
        _ => {}
    }
    match (name, text(entry, "item_gear_slot").to_lowercase().as_str()) {
        ("weapon_c4", _) => Category::C4,
        ("weapon_taser", _) => Category::Taser,
        (_, "secondary") => Category::Pistol,
        (_, "smg") => Category::Smg,
        (_, "rifle") => Category::Rifle,
        (_, "heavy") => Category::Shotgun,
        (_, "melee") => Category::Knife,
        (_, "grenade") => Category::Grenade,
        (_, "c4") => Category::C4,
        _ if name.starts_with("weapon_") => Category::Rifle,
        _ => Category::Equipment,
    }
}

fn team_of(entry: &Object) -> i32 {
    let used = |class: &str| match entry.get("used_by_classes").and_then(|u| u.get(class)) {
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n > 0.0),
        Some(Value::String(s)) => js_number(s) > 0.0,
        Some(Value::Bool(b)) => *b,
        _ => false,
    };
    match (used("terrorists"), used("counter-terrorists")) {
        (true, false) => CS_TEAM_T,
        (false, true) => CS_TEAM_CT,
        _ => 0,
    }
}

fn parse_weapon(name: &str, defindex: f64, entry: &Object, script: Option<&Object>) -> WeaponInfo {
    let n = |attr: &str, fallback: f64| attr_number(entry, script, attr, fallback);
    let category = category_of(entry, name);
    let short = name.strip_prefix("weapon_").or_else(|| name.strip_prefix("item_")).unwrap_or(name).to_string();
    let inaccuracy_of = |suffix: &str, base: Inaccuracy| Inaccuracy {
        stand: n(&format!("inaccuracy stand{suffix}"), base.stand),
        crouch: n(&format!("inaccuracy crouch{suffix}"), base.crouch),
        moving: n(&format!("inaccuracy move{suffix}"), base.moving),
        jump: n(&format!("inaccuracy jump{suffix}"), base.jump),
        land: n(&format!("inaccuracy land{suffix}"), base.land),
        ladder: n(&format!("inaccuracy ladder{suffix}"), base.ladder),
        fire: n(&format!("inaccuracy fire{suffix}"), base.fire),
    };
    let recoil_of = |suffix: &str, base: RecoilParams| RecoilParams {
        angle: n(&format!("recoil angle{suffix}"), base.angle),
        angle_variance: n(&format!("recoil angle variance{suffix}"), base.angle_variance),
        magnitude: n(&format!("recoil magnitude{suffix}"), base.magnitude),
        magnitude_variance: n(&format!("recoil magnitude variance{suffix}"), base.magnitude_variance),
    };
    let inaccuracy = inaccuracy_of("", Inaccuracy::default());
    let max_speed = n("max player speed", 250.0);
    let cycle_time = n("cycletime", if category == Category::Knife { 0.4 } else { 0.1 });
    let recoil = recoil_of("", RecoilParams::default());
    let recoil_alt = recoil_of(" alt", recoil);
    let recoil_seed = n("recoil seed", defindex).trunc();
    let zoom_levels = n("zoom levels", 0.0).trunc() as i32;
    let table = |p: &RecoilParams| Box::new(build_recoil_table(recoil_seed, p));
    let recoil_tables = [table(&recoil), table(if zoom_levels > 0 { &recoil_alt } else { &recoil })];
    let no_clip = matches!(category, Category::Knife | Category::C4 | Category::Grenade);
    let reloads_singly = TABLES.singly_reloading.contains(&short);
    let reload =
        if reloads_singly { SHELL_RELOAD_TIME } else { TABLES.reload_times.get(&short).copied().unwrap_or(2.5) };
    WeaponInfo {
        name: name.to_string(),
        defindex: defindex as i32,
        category,
        slot: category.slot(),
        price: n("in game price", 0.0),
        kill_award: n("kill award", DEFAULT_KILL_AWARD),
        team: team_of(entry),
        damage: n("damage", 0.0),
        range: n("range", 8192.0),
        range_modifier: n("range modifier", 1.0),
        bullets: (n("bullets", 1.0).trunc() as i32).max(1),
        penetration: n("penetration", 1.0),
        armor_ratio: n("armor ratio", 1.0),
        cycle_time,
        cycle_time_alt: n("cycletime alt", cycle_time),
        full_auto: n("is full auto", 0.0) > 0.0,
        clip_size: n("primary clip size", if no_clip { -1.0 } else { 30.0 }).trunc() as i32,
        reserve_max: n("primary reserve ammo max", 0.0).trunc() as i32,
        max_speed,
        max_speed_alt: n("max player speed alt", max_speed),
        spread: n("spread", 0.0),
        spread_alt: n("spread alt", n("spread", 0.0)),
        inaccuracy,
        inaccuracy_alt: inaccuracy_of(" alt", inaccuracy),
        recovery_stand: n("recovery time stand", 0.4),
        recovery_crouch: n("recovery time crouch", 0.3),
        recoil,
        recoil_seed,
        recoil_alt,
        zoom_levels,
        zoom_fov: [n("zoom fov 1", 90.0), n("zoom fov 2", 90.0)],
        zoom_time: [n("zoom time 0", 0.1), n("zoom time 1", 0.1), n("zoom time 2", 0.1)],
        flinch_large: n("flinch velocity modifier large", 1.0),
        flinch_small: n("flinch velocity modifier small", 1.0),
        tracer_frequency: n("tracer frequency", 0.0).trunc(),
        reload_time: n("reload time", reload),
        reloads_singly,
        deploy_time: n("deploy time", DEFAULT_DEPLOY_TIME),
        has_silencer: n("has silencer", 0.0) > 0.0,
        view_model: text(entry, "model_player").to_string(),
        world_model: text(entry, "model_world").to_string(),
        shot_sound: visual(entry, "sound_single_shot").to_string(),
        grenade: (category == Category::Grenade).then(|| GrenadeKind::from_name(&short).unwrap_or_default()),
        short,
        recoil_tables,
    }
}
