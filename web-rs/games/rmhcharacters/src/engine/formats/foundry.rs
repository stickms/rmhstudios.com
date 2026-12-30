//! Foundry VTT actor JSON for the `dnd5e` and `pf2e` game systems (`formats/foundry.ts`).

use super::super::data;
use super::super::dnd5e::{self as d5, DND5E_SKILLS};
use super::super::factory::{cut, new_dnd5e, new_pf2e, normalize_character};
use super::super::pf2e as p2;
use super::super::types::*;
use super::super::value::{Obj, Value, obj};
use super::pathbuilder::{renormalized, spread};
use super::util::{as_num, as_str, foundry_id, match_by_name, match_value, strip_html, to_html};

/// `(skill, Foundry's key)`.
const DND_SKILL_KEY: [(&str, &str); 18] = [
    ("acrobatics", "acr"),
    ("animal-handling", "ani"),
    ("arcana", "arc"),
    ("athletics", "ath"),
    ("deception", "dec"),
    ("history", "his"),
    ("insight", "ins"),
    ("intimidation", "itm"),
    ("investigation", "inv"),
    ("medicine", "med"),
    ("nature", "nat"),
    ("perception", "prc"),
    ("performance", "prf"),
    ("persuasion", "per"),
    ("religion", "rel"),
    ("sleight-of-hand", "slt"),
    ("stealth", "ste"),
    ("survival", "sur"),
];

fn school(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "abjuration" => "abj",
        "conjuration" => "con",
        "divination" => "div",
        "enchantment" => "enc",
        "evocation" => "evo",
        "illusion" => "ill",
        "necromancy" => "nec",
        "transmutation" => "trs",
        _ => return name.to_owned(),
    }
    .to_owned()
}

/// An object from another one and more names (`{ ...desc(x), a, b }`).
fn with(first: Value, more: Value) -> Value {
    let (Value::Obj(mut a), Value::Obj(b)) = (first, more) else { return Value::Null };
    a.extend(b);
    Value::Obj(a)
}

fn item(env: &mut dyn Env, kind: &str, name: &str, system: Value) -> Value {
    obj! {
        "_id": foundry_id(env),
        "name": name,
        "type": kind,
        "img": "",
        "system": system,
        "flags": Value::Obj(Vec::new()),
    }
}
fn desc(text: &str) -> Value {
    obj! { "description": obj! { "value": to_html(text) } }
}
fn value<T: Into<Value>>(v: T) -> Value {
    obj! { "value": v.into() }
}
fn dot(features: &[LevelFeature], level: i32) -> String {
    features
        .iter()
        .filter(|f| f.level <= level)
        .map(|f| format!("{} ({}). {}", f.name, f.level, f.text))
        .collect::<Vec<_>>()
        .join("\n\n")
}
fn traits_text(list: &[RulesText]) -> String {
    list.iter().map(|t| format!("{}. {}", t.name, t.text)).collect::<Vec<_>>().join("\n\n")
}
fn lower(list: &[kit::data::Text]) -> Vec<String> {
    list.iter().map(|t| t.to_lowercase()).collect()
}

pub fn export_foundry_dnd5e(c: &Dnd5eCharacter, env: &mut dyn Env) -> Value {
    let scores = d5::ability_scores(c);
    let saves = d5::save_proficiencies(c);
    let mut items = Vec::new();
    if let Some(species) = d5::species_of(&c.species_id) {
        let system = with(
            desc(&traits_text(&species.traits)),
            obj! {
                "identifier": species.id.0,
                "movement": obj! { "walk": species.speed },
                "senses": obj! { "darkvision": species.darkvision.unwrap_or(0) },
            },
        );
        items.push(item(env, "race", &species.name, system));
    }
    if let Some(bg) = d5::background_of(&c.background_id) {
        let skills = bg.skills.0.iter().map(|s| s.0).collect::<Vec<_>>().join(", ");
        let system = with(
            desc(&format!("Skills: {skills}. Tool: {}. Equipment: {}", bg.tool, bg.equipment)),
            obj! { "identifier": bg.id.0 },
        );
        items.push(item(env, "background", &bg.name, system));
    }
    for (i, k) in c.classes.iter().enumerate() {
        let Some(klass) = d5::class_of(&k.class_id) else { continue };
        let system = with(
            obj! {
                "identifier": klass.id.0,
                "levels": k.level,
                "hitDice": format!("d{}", klass.hit_die),
                "hitDiceUsed": if i == 0 { c.hit_dice_used } else { 0 },
            },
            desc(&dot(&klass.features, k.level)),
        );
        items.push(item(env, "class", &klass.name, system));
        let sub = klass.subclasses.0.iter().find(|s| Some(&*s.id) == k.subclass_id.as_deref());
        if sub.is_some() || k.custom_subclass.as_deref().is_some_and(|s| !s.is_empty()) {
            let system = with(
                obj! { "identifier": sub.map_or("", |s| s.id.0), "classIdentifier": klass.id.0 },
                desc(sub.map_or("", |s| s.summary.0)),
            );
            let name = sub.map(|s| s.name.0.to_owned()).or_else(|| k.custom_subclass.clone()).unwrap_or_default();
            items.push(item(env, "subclass", &name, system));
        }
    }
    for (feat, _) in d5::all_feats(c) {
        let system = with(desc(&feat.text), obj! { "type": obj! { "value": "feat", "subtype": feat.category.0 } });
        items.push(item(env, "feat", &feat.name, system));
    }
    let mut prepared: Vec<String> = Vec::new();
    for id in c.spells.prepared.iter().cloned().chain(d5::always_prepared_spells(c)) {
        if !prepared.contains(&id) {
            prepared.push(id);
        }
    }
    let mut all: Vec<&String> = Vec::new();
    for id in c.spells.known.iter().chain(&prepared) {
        if !all.contains(&id) {
            all.push(id);
        }
    }
    for id in all {
        let Some(s) = d5::spell_by_id(id) else { continue };
        let text = match s.higher.filter(|h| !h.is_empty()) {
            Some(higher) => format!("{}\n\n{higher}", s.text),
            None => s.text.to_string(),
        };
        let mut properties: Vec<&str> = Vec::new();
        if s.concentration {
            properties.push("concentration");
        }
        if s.ritual {
            properties.push("ritual");
        }
        let system = with(
            desc(&text),
            obj! {
                "level": s.level,
                "school": school(&s.school),
                "preparation": obj! {
                    "mode": if s.level == 0 { "always" } else { "prepared" },
                    "prepared": prepared.contains(id),
                },
                "properties": properties,
            },
        );
        items.push(item(env, "spell", &s.name, system));
    }
    for inv in &c.base.inventory {
        let pounds = |w: f64| obj! { "value": w, "units": "lb" };
        items.push(if let Some(w) = d5::weapon_by_id(inv.ref_id.as_deref()) {
            let class = if &*w.category == "simple" { "simple" } else { "martial" };
            let hand = if &*w.kind == "melee" { 'M' } else { 'R' };
            let system = obj! {
                "quantity": inv.quantity,
                "weight": pounds(w.weight),
                "equipped": inv.equipped,
                "damage": obj! {
                    "base": obj! { "formula": w.damage.0, "types": vec![w.damage_type.to_lowercase()] },
                },
                "mastery": w.mastery.to_lowercase(),
                "type": value(format!("{class}{hand}")),
            };
            item(env, "weapon", &inv.name, system)
        } else if let Some(a) = d5::armor_by_id(inv.ref_id.as_deref()) {
            let system = obj! {
                "quantity": inv.quantity,
                "weight": pounds(a.weight),
                "equipped": inv.equipped || c.armor_id.as_deref() == Some(&*a.id),
                "armor": obj! { "value": a.ac, "dex": a.dex_cap },
                "type": value(a.category.0),
                "strength": a.strength.unwrap_or(0),
            };
            item(env, "equipment", &inv.name, system)
        } else {
            let system = with(
                obj! { "quantity": inv.quantity, "weight": pounds(inv.weight.unwrap_or(0.0)) },
                desc(inv.notes.as_deref().unwrap_or("")),
            );
            item(env, "loot", &inv.name, system)
        });
    }
    for e in &c.base.custom {
        let system = with(desc(&e.text), obj! { "type": value("feat") });
        items.push(item(env, "feat", &e.name, system));
    }
    let max = d5::max_hp(c);
    let abilities: Obj = ABILITIES
        .iter()
        .map(|&a| {
            (a.word().to_owned(), obj! { "value": scores[a], "proficient": i32::from(saves.contains(&a)) })
        })
        .collect();
    let skills: Obj = DND5E_SKILLS
        .iter()
        .map(|&(id, _, ability)| {
            let key = DND_SKILL_KEY.iter().find(|k| k.0 == id).map_or("", |k| k.1);
            let value = if c.expertise.iter().any(|s| s == id) {
                2
            } else {
                i32::from(c.skills.iter().any(|s| s == id))
            };
            (key.to_owned(), obj! { "value": value, "ability": ability.word() })
        })
        .collect();
    let slots = d5::spell_slots(c);
    let spells: Obj = (0..9)
        .map(|i| {
            let left = slots.get(i).copied().unwrap_or(0) - c.spells.slots_used.get(i).copied().unwrap_or(0);
            (format!("spell{}", i + 1), value(left.max(0)))
        })
        .collect();
    let current = c.base.hp.current;
    let system = obj! {
        "abilities": Value::Obj(abilities),
        "attributes": obj! {
            "hp": obj! {
                "value": if current != 0.0 { current } else { max.into() },
                "max": max,
                "temp": c.base.hp.temp,
            },
            "ac": obj! { "calc": "default" },
            "death": obj! { "success": c.death_saves.successes, "failure": c.death_saves.failures },
            "exhaustion": c.exhaustion,
            "inspiration": c.heroic_inspiration,
            "movement": obj! { "walk": d5::speed(c), "units": "ft" },
        },
        "details": obj! {
            "biography": obj! { "value": to_html(&c.base.backstory), "public": "" },
            "appearance": c.base.appearance.clone(),
            "trait": c.base.personality.clone(),
            "xp": value(c.xp),
        },
        "skills": Value::Obj(skills),
        "traits": obj! {
            "languages": obj! { "value": Value::Arr(Vec::new()), "custom": c.base.languages.join("; ") },
            "size": if c.size.as_deref() == Some("Small") { "sm" } else { "med" },
        },
        "currency": Json::write(&c.base.currency).unwrap_or_default(),
        "spells": Value::Obj(spells),
    };
    let name = if c.base.name.is_empty() { "Unnamed" } else { &c.base.name };
    obj! {
        "name": name,
        "type": "character",
        "img": c.base.portrait.as_deref().unwrap_or("icons/svg/mystery-man.svg"),
        "system": system,
        "items": Value::Arr(items),
        "flags": obj! { "rmhcharacters": obj! { "character": Character::Dnd5e(c.clone()).to_value() } },
    }
}

pub fn export_foundry_pf2e(c: &Pf2eCharacter, env: &mut dyn Env) -> Value {
    let mut items = Vec::new();
    let ancestry = p2::ancestry_of(c);
    if let Some(a) = ancestry {
        let size: String = a.size.to_lowercase().chars().take(3).collect();
        let system = with(
            obj! { "slug": a.id.0, "hp": a.hp, "speed": a.speed, "size": size },
            desc(&traits_text(&a.features)),
        );
        items.push(item(env, "ancestry", &a.name, system));
    }
    if let Some(h) = p2::heritage_of(c) {
        let of = ancestry.map_or(Value::Null, |a| obj! { "name": a.name.0, "slug": a.id.0 });
        let system = with(obj! { "slug": h.id.0, "ancestry": of }, desc(&h.text));
        items.push(item(env, "heritage", &h.name, system));
    }
    if let Some(bg) = p2::background_of(c) {
        let skills: Vec<&str> = bg.skills.0.iter().map(|s| s.0).collect();
        let system = with(
            with(obj! { "slug": bg.id.0 }, desc(&bg.text)),
            obj! { "trainedSkills": obj! { "value": skills, "lore": vec![bg.lore.0] } },
        );
        items.push(item(env, "background", &bg.name, system));
    }
    let klass = p2::class_of(c);
    if let Some(k) = klass {
        let keys: Vec<&str> = k.key_ability.0.iter().map(|a| a.word()).collect();
        let system = with(
            obj! {
                "slug": k.id.0,
                "hp": k.hp,
                "keyAbility": obj! { "value": keys, "selected": c.boosts.class.0.map(Ability::word) },
            },
            desc(&dot(&k.features, c.level)),
        );
        items.push(item(env, "class", &k.name, system));
    }
    for f in &c.feats {
        let feat = p2::feat_by_id(f.feat_id.as_deref());
        let Some(name) = feat.map(|x| x.name.0.to_owned()).or_else(|| f.custom_name.clone()) else { continue };
        if name.is_empty() {
            continue;
        }
        let actions = feat.and_then(|x| x.actions).map(|a| a.0);
        let action_type = match actions {
            Some("reaction") => "reaction",
            Some("free") => "free",
            Some(a) if !a.is_empty() => "action",
            _ => "passive",
        };
        let count = actions.filter(|a| a.len() == 1).and_then(|a| a.parse::<i32>().ok());
        let system = with(
            obj! {
                "slug": feat.map_or("", |x| x.id.0),
                "level": value(feat.map_or(1, |x| x.level)),
                "category": feat.map_or("bonus", |x| x.kind.0),
                "location": f.slot.clone(),
                "traits": value(feat.map_or_else(Vec::new, |x| lower(&x.traits))),
                "actionType": value(action_type),
                "actions": obj! { "value": count },
            },
            desc(feat.map_or("", |x| x.text.0)),
        );
        items.push(item(env, "feat", &name, system));
    }
    let sc = p2::spellcasting(c);
    let entry = foundry_id(env);
    if let Some(sc) = &sc {
        items.push(obj! {
            "_id": entry.clone(),
            "name": format!("{} Spells", klass.map_or("", |k| k.name.0)),
            "type": "spellcastingEntry",
            "img": "",
            "system": obj! {
                "tradition": value(sc.tradition.clone()),
                "prepared": value(sc.kind),
                "ability": value(sc.ability.word()),
                "proficiency": value(sc.rank),
            },
            "flags": Value::Obj(Vec::new()),
        });
    }
    let mut all: Vec<&String> = Vec::new();
    for id in c.spells.known.iter().chain(&c.spells.focus_spells) {
        if !all.contains(&id) {
            all.push(id);
        }
    }
    for id in all {
        let Some(s) = p2::spell_by_id(id) else { continue };
        let mut traits = lower(&s.traits);
        if s.rank == 0 {
            traits.push("cantrip".to_owned());
        }
        let traditions: Vec<&str> = s.traditions.0.iter().map(|t| t.0).collect();
        let area = s.area.filter(|a| !a.is_empty()).map_or(Value::Null, |a| value(a.0));
        let text = match s.heightened.filter(|h| !h.is_empty()) {
            Some(higher) => format!("{}\n\n{higher}", s.text),
            None => s.text.to_string(),
        };
        let system = with(
            obj! {
                "slug": s.id.0,
                "level": value(s.rank.max(1)),
                "traits": obj! { "value": traits, "traditions": traditions },
                "time": value(s.actions.0),
                "range": value(s.range.map_or("", |t| t.0)),
                "area": area,
                "duration": value(s.duration.map_or("", |t| t.0)),
                "location": value(sc.as_ref().map(|_| entry.clone())),
            },
            desc(&text),
        );
        items.push(item(env, "spell", &s.name, system));
    }
    for inv in &c.base.inventory {
        items.push(if let Some(w) = p2::weapon_by_id(inv.ref_id.as_deref()) {
            let kind = match &*w.damage_type {
                "B" => "bludgeoning",
                "P" => "piercing",
                _ => "slashing",
            };
            let hands: String = w.hands.trim_start().chars().take_while(char::is_ascii_digit).collect();
            let held = hands.parse::<i32>().ok().filter(|n| *n != 0).unwrap_or(1);
            let system = obj! {
                "slug": w.id.0,
                "quantity": inv.quantity,
                "category": w.category.0,
                "group": w.group.0,
                "damage": obj! {
                    "dice": 1,
                    "die": w.damage.trim_start_matches(|c: char| c.is_ascii_digit()),
                    "damageType": kind,
                },
                "traits": value(lower(&w.traits)),
                "bulk": value(w.bulk),
                "equipped": obj! {
                    "carryType": if inv.equipped { "held" } else { "worn" },
                    "handsHeld": if inv.equipped { held } else { 0 },
                },
            };
            item(env, "weapon", &inv.name, system)
        } else if let Some(a) = p2::armor_by_id(inv.ref_id.as_deref()) {
            let system = obj! {
                "slug": a.id.0,
                "quantity": inv.quantity,
                "category": a.category.0,
                "acBonus": a.ac_bonus,
                "dexCap": a.dex_cap,
                "checkPenalty": a.check_penalty,
                "speedPenalty": a.speed_penalty,
                "strength": a.strength,
                "bulk": value(a.bulk),
                "equipped": obj! {
                    "carryType": "worn",
                    "inSlot": inv.equipped || c.armor_id.as_deref() == Some(&*a.id),
                },
            };
            item(env, if &*a.category == "shield" { "shield" } else { "armor" }, &inv.name, system)
        } else {
            let system = with(
                obj! { "quantity": inv.quantity, "bulk": value(inv.bulk.unwrap_or(0.0)) },
                desc(inv.notes.as_deref().unwrap_or("")),
            );
            item(env, "equipment", &inv.name, system)
        });
    }
    let cur = &c.base.currency;
    for (coin, name, n) in [
        ("pp", "Platinum Pieces", cur.pp),
        ("gp", "Gold Pieces", cur.gp),
        ("sp", "Silver Pieces", cur.sp),
        ("cp", "Copper Pieces", cur.cp),
    ] {
        if n != 0.0 {
            let system = obj! {
                "quantity": n,
                "category": "coin",
                "price": value(Value::Obj(vec![(coin.to_owned(), 1.into())])),
            };
            items.push(item(env, "treasure", name, system));
        }
    }
    for e in &c.base.custom {
        let system = with(obj! { "category": "bonus" }, desc(&e.text));
        items.push(item(env, "feat", &e.name, system));
    }
    let boosts: Obj = c
        .boosts
        .levels
        .iter()
        .map(|(k, v)| (k.to_owned(), v.iter().map(|a| a.word()).collect::<Vec<_>>().into()))
        .collect();
    let flaws: Vec<&str> = c.boosts.ancestry_flaws.iter().map(|a| a.word()).collect();
    let skills: Obj = PF2E_SKILLS
        .iter()
        .map(|s| ((*s).to_owned(), obj! { "rank": p2::skill_rank(c, s) }))
        .collect();
    let languages: Vec<String> = c.base.languages.iter().map(|l| l.to_lowercase()).collect();
    let current = c.base.hp.current;
    let system = obj! {
        "details": obj! {
            "level": value(c.level),
            "xp": obj! { "value": c.xp, "max": 1000 },
            "biography": obj! {
                "appearance": to_html(&c.base.appearance),
                "backstory": to_html(&c.base.backstory),
                "edicts": Value::Arr(Vec::new()),
                "anathema": Value::Arr(Vec::new()),
            },
            "languages": value(languages),
            "keyability": value(c.boosts.class.0.map(Ability::word)),
        },
        "build": obj! {
            "attributes": obj! {
                "boosts": Value::Obj(boosts),
                "flaws": obj! { "ancestry": flaws },
                "allowedBoosts": Value::Obj(Vec::new()),
            },
        },
        "attributes": obj! {
            "hp": obj! {
                "value": if current != 0.0 { current } else { p2::max_hp(c).into() },
                "temp": c.base.hp.temp,
            },
        },
        "resources": obj! {
            "heroPoints": obj! { "value": c.hero_points, "max": 3 },
            "focus": obj! { "value": c.focus_points, "max": p2::focus_points_max(c) },
        },
        "skills": Value::Obj(skills),
    };
    let name = if c.base.name.is_empty() { "Unnamed" } else { &c.base.name };
    obj! {
        "name": name,
        "type": "character",
        "img": c.base.portrait.as_deref().unwrap_or("systems/pf2e/icons/default-icons/character.svg"),
        "system": system,
        "items": Value::Arr(items),
        "flags": obj! { "rmhcharacters": obj! { "character": Character::Pf2e(c.clone()).to_value() } },
    }
}

// ── Import ──────────────────────────────────────────────────────────────────────────────────────────────────────────

pub fn is_foundry_actor(json: &Value) -> bool {
    json.get("system").is_obj() && matches!(json.get("items"), Value::Arr(_)) && json.get("name").str().is_some()
}

fn from_flag(json: &Value, env: &mut dyn Env) -> Option<Character> {
    let ours = json.get("flags").get("rmhcharacters");
    if !ours.is_obj() {
        return None;
    }
    normalize_character(ours.get("character"), env)
}

fn items_of<'a>(json: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    json.get("items").arr().iter().filter(move |i| i.is_obj() && i.get("type").str() == Some(kind))
}

fn sys(o: &Value) -> &Value {
    let system = o.get("system");
    if system.is_obj() { system } else { o.get("data") }
}

fn desc_of(o: &Value) -> String {
    strip_html(&as_str(sys(o).get("description").get("value")))
}

/// Which system a Foundry actor belongs to.
pub fn foundry_system_of(json: &Value) -> GameSystem {
    let types = |t: &str| json.get("items").arr().iter().any(|i| i.get("type").str() == Some(t));
    if types("ancestry") || types("heritage") || types("spellcastingEntry") {
        return GameSystem::Pf2e;
    }
    let s = sys(json);
    if s.get("build").is_obj() || s.get("details").get("level").is_obj() { GameSystem::Pf2e } else { GameSystem::Dnd5e }
}

fn custom(c: &mut CharacterBase, env: &mut dyn Env, name: String, text: String, kind: &str) {
    let id = env.new_id();
    c.custom.push(CustomEntry { id, name, text, kind: Some(kind.to_owned()), extra: Vec::new() });
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

pub fn import_foundry_dnd5e(json: &Value, env: &mut dyn Env) -> Dnd5eCharacter {
    if let Some(Character::Dnd5e(c)) = from_flag(json, env) {
        return c;
    }
    let d = data::dnd5e();
    let mut c = new_dnd5e(env);
    let s = sys(json);
    c.base.name = cut(&as_str(json.get("name")), 120);
    c.ability_method = "manual".to_owned();
    for a in ABILITIES {
        c.base_abilities[a] = as_num(s.get("abilities").get(a.word()).get("value"), 10.0).clamp(1.0, 30.0) as i32;
    }
    let hp = s.get("attributes").get("hp");
    c.base.hp = Hp { current: as_num(hp.get("value"), 0.0), temp: as_num(hp.get("temp"), 0.0), extra: Vec::new() };
    let details = s.get("details");
    c.base.backstory = strip_html(&as_str(details.get("biography").get("value")));
    c.base.appearance = as_str(details.get("appearance"));
    c.base.personality = as_str(details.get("trait"));
    c.xp = as_num(details.get("xp").get("value"), 0.0);
    for (key, val) in s.get("skills").entries() {
        let id = DND_SKILL_KEY.iter().find(|k| k.1 == key).map(|k| k.0);
        let rank = if val.is_obj() { as_num(val.get("value"), 0.0) } else { 0.0 };
        let Some(id) = id.filter(|_| rank != 0.0) else { continue };
        c.skills.push(id.to_owned());
        if rank >= 2.0 {
            c.expertise.push(id.to_owned());
        }
    }
    let cur = s.get("currency");
    let coin = |k: &str| as_num(cur.get(k), 0.0);
    c.base.currency =
        Currency { pp: coin("pp"), gp: coin("gp"), ep: coin("ep"), sp: coin("sp"), cp: coin("cp"), extra: Vec::new() };
    let langs = s.get("traits").get("languages");
    let typed = as_str(langs.get("custom"));
    c.base.languages = langs
        .get("value")
        .arr()
        .iter()
        .map(as_str)
        .chain(typed.split([';', ',']).map(str::to_owned))
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .map(|x| capital(&x))
        .collect();
    let race = items_of(json, "race").next();
    let species = race.and_then(|r| match_value(&d.species, r.get("name")));
    if let Some(species) = species {
        c.species_id = species.id.to_string();
    } else if let Some(race) = race {
        custom(&mut c.base, env, as_str(race.get("name")), desc_of(race), "Species");
    }
    let bg_item = items_of(json, "background").next();
    let bg = bg_item.and_then(|b| match_value(&d.backgrounds, b.get("name")));
    if let Some(bg) = bg {
        c.background_id = bg.id.to_string();
    } else if let Some(b) = bg_item {
        custom(&mut c.base, env, as_str(b.get("name")), desc_of(b), "Background");
    }
    let subclasses: Vec<&Value> = items_of(json, "subclass").collect();
    for ci in items_of(json, "class") {
        let klass = match_value(&d.classes, ci.get("name")).or_else(|| match_value(&d.classes, sys(ci).get("identifier")));
        let Some(klass) = klass else {
            let levels = super::util::number(as_num(sys(ci).get("levels"), 1.0));
            let name = format!("{} {levels}", as_str(ci.get("name")));
            custom(&mut c.base, env, name, desc_of(ci), "Class");
            continue;
        };
        let level = as_num(sys(ci).get("levels"), 1.0).clamp(1.0, 20.0) as i32;
        let sub_item = subclasses.iter().find(|x| {
            let of = as_str(sys(x).get("classIdentifier"));
            of == *klass.id || of == as_str(sys(ci).get("identifier"))
        });
        let sub = sub_item.and_then(|x| match_value(&klass.subclasses, x.get("name")));
        c.classes.push(Dnd5eClassLevel {
            class_id: klass.id.to_string(),
            level,
            subclass_id: sub.map(|s| s.id.to_string()),
            custom_subclass: match (sub, sub_item) {
                (None, Some(x)) => Some(as_str(x.get("name"))),
                _ => None,
            },
            ..Default::default()
        });
    }
    for fi in items_of(json, "feat") {
        match match_value(&d.feats, fi.get("name")) {
            Some(feat) => {
                if &*feat.category == "origin" && !c.origin_feats.iter().any(|f| f == &*feat.id) {
                    c.origin_feats.push(feat.id.to_string());
                }
            }
            None => {
                let name = as_str(fi.get("name"));
                let named = |list: &[LevelFeature]| list.iter().any(|f| *f.name == *name);
                let class_feature = d
                    .classes
                    .iter()
                    .any(|k| named(&k.features) || k.subclasses.iter().any(|sc| named(&sc.features)));
                let trait_of = d.species.iter().any(|sp| sp.traits.iter().any(|t| *t.name == *name));
                if !class_feature && !trait_of {
                    custom(&mut c.base, env, name, desc_of(fi), "Feature");
                }
            }
        }
    }
    for si in items_of(json, "spell") {
        let Some(spell) = match_value(&d.spells, si.get("name")) else {
            custom(&mut c.base, env, as_str(si.get("name")), desc_of(si), "Spell");
            continue;
        };
        c.spells.known.push(spell.id.to_string());
        if sys(si).get("preparation").get("prepared").bool() == Some(true) || spell.level == 0 {
            c.spells.prepared.push(spell.id.to_string());
        }
    }
    for kind in ["weapon", "equipment", "consumable", "tool", "loot", "container"] {
        for ii in items_of(json, kind) {
            let s2 = sys(ii);
            let name = ii.get("name");
            let found = match_value(&d.weapons, name)
                .map(|x| x.id)
                .or_else(|| match_value(&d.armor, name).map(|x| x.id))
                .or_else(|| match_value(&d.gear, name).map(|x| x.id));
            let weight = s2.get("weight");
            let weight = if weight.is_obj() { as_num(weight.get("value"), 0.0) } else { as_num(weight, 0.0) };
            let equipped = s2.get("equipped").bool() == Some(true);
            let id = env.new_id();
            c.base.inventory.push(InventoryItem {
                id,
                name: as_str(name),
                quantity: as_num(s2.get("quantity"), 1.0).max(1.0),
                weight: Some(weight),
                equipped,
                ref_id: found.map(|f| f.to_string()),
                ..Default::default()
            });
            if let Some(armor) = d5::armor_by_id(found.map(|f| f.0))
                && equipped
            {
                if &*armor.category == "shield" {
                    c.shield = true;
                } else {
                    c.armor_id = Some(armor.id.to_string());
                }
            }
        }
    }
    let portrait = as_str(json.get("img"));
    if portrait.starts_with("data:image/") {
        c.base.portrait = Some(portrait);
    }
    match normalize_character(&Character::Dnd5e(c.clone()).to_value(), env) {
        Some(Character::Dnd5e(out)) => out,
        _ => c,
    }
}

fn pf_attr(v: &Value) -> Option<Ability> {
    let s: String = as_str(v).to_lowercase().chars().take(3).collect();
    Ability::from_word(&s)
}

pub fn import_foundry_pf2e(json: &Value, env: &mut dyn Env) -> Pf2eCharacter {
    if let Some(Character::Pf2e(c)) = from_flag(json, env) {
        return c;
    }
    let d = data::pf2e();
    let mut c = new_pf2e(env);
    let s = sys(json);
    c.base.name = cut(&as_str(json.get("name")), 120);
    let details = s.get("details");
    let level = details.get("level");
    c.level = if level.is_obj() { as_num(level.get("value"), 1.0).clamp(1.0, 20.0) as i32 } else { 1 };
    let bio = details.get("biography");
    c.base.appearance = strip_html(&as_str(bio.get("appearance")));
    c.base.backstory = strip_html(&as_str(bio.get("backstory")));
    c.base.languages = details
        .get("languages")
        .get("value")
        .arr()
        .iter()
        .map(as_str)
        .filter(|x| !x.is_empty())
        .map(|x| capital(&x))
        .collect();
    let anc = items_of(json, "ancestry").next();
    let ancestry = anc.and_then(|a| match_value(&d.ancestries, a.get("name")));
    if let Some(a) = ancestry {
        c.ancestry_id = a.id.to_string();
        c.boosts.ancestry_flaws = a.flaws.to_vec();
    }
    let heritage = items_of(json, "heritage").next().and_then(|h| {
        ancestry
            .and_then(|a| match_value(&a.heritages, h.get("name")))
            .or_else(|| match_value(&d.versatile_heritages, h.get("name")))
    });
    if let Some(h) = heritage {
        c.heritage_id = h.id.to_string();
    }
    let bgi = items_of(json, "background").next();
    if let Some(bg) = bgi.and_then(|b| match_value(&d.backgrounds, b.get("name"))) {
        c.background_id = bg.id.to_string();
    }
    let klass = items_of(json, "class").next().and_then(|k| match_value(&d.classes, k.get("name")));
    if let Some(k) = klass {
        c.class_id = k.id.to_string();
    }
    let boosts = s.get("build").get("attributes").get("boosts");
    for lvl in ["1", "5", "10", "15", "20"] {
        let mut list: Vec<Ability> = boosts.get(lvl).arr().iter().filter_map(pf_attr).collect();
        if !list.is_empty() {
            list.truncate(4);
            c.boosts.levels.insert(lvl, list);
        }
    }
    c.boosts.class = Nullable(pf_attr(details.get("keyability").get("value")).or_else(|| {
        klass.filter(|k| k.key_ability.len() == 1).map(|k| k.key_ability[0])
    }));
    let pick = |it: Option<&Value>| -> Vec<Ability> {
        let Some(it) = it else { return Vec::new() };
        let b = sys(it).get("boosts");
        b.entries().iter().filter_map(|(_, x)| pf_attr(x.get("selected"))).collect()
    };
    c.boosts.ancestry = pick(anc);
    c.boosts.background = pick(bgi);
    for sk in PF2E_SKILLS {
        let v = s.get("skills").get(sk);
        let rank = if v.is_obj() { as_num(v.get("rank"), 0.0) } else { 0.0 };
        if rank >= 1.0 {
            c.trained_skills.push(sk.to_owned());
        }
        let levels = p2::skill_increase_levels(&c, 20);
        spread(&mut c, &levels, sk, rank);
    }
    for lore in items_of(json, "lore") {
        c.lores.push(as_str(lore.get("name")));
    }
    for fi in items_of(json, "feat") {
        let name = as_str(fi.get("name"));
        let feat = match_by_name(&d.feats, &name).filter(|_| fi.get("name").str().is_some());
        let location = as_str(sys(fi).get("location"));
        let id_like = location.len() == 16 && location.bytes().all(|b| b.is_ascii_alphanumeric());
        let slot = if !location.is_empty() && !id_like {
            location
        } else {
            feat.map_or_else(String::new, |f| {
                let kind = if &*f.kind == "archetype" { "class" } else { f.kind.0 };
                format!("{kind}-{}", f.level)
            })
        };
        if let Some(feat) = feat {
            c.feats.push(Pf2eFeatChoice { slot, feat_id: Some(feat.id.to_string()), ..Default::default() });
        } else {
            let category = as_str(sys(fi).get("category"));
            if category != "classfeature" && category != "ancestryfeature" {
                let slot = if slot.is_empty() { "custom".to_owned() } else { slot };
                c.feats.push(Pf2eFeatChoice { slot, custom_name: Some(name), ..Default::default() });
            }
        }
    }
    for si in items_of(json, "spell") {
        match match_value(&d.spells, si.get("name")) {
            Some(spell) if spell.focus == Some(true) => c.spells.focus_spells.push(spell.id.to_string()),
            Some(spell) => c.spells.known.push(spell.id.to_string()),
            None => custom(&mut c.base, env, as_str(si.get("name")), desc_of(si), "Spell"),
        }
    }
    for kind in ["weapon", "armor", "shield", "equipment", "consumable", "backpack"] {
        for ii in items_of(json, kind) {
            let name = ii.get("name");
            let found = match_value(&d.weapons, name)
                .map(|x| x.id)
                .or_else(|| match_value(&d.armor, name).map(|x| x.id))
                .or_else(|| match_value(&d.gear, name).map(|x| x.id));
            let s2 = sys(ii);
            let eq = s2.get("equipped");
            let equipped = eq.get("inSlot").bool() == Some(true) || eq.get("carryType").str() == Some("held");
            let bulk = s2.get("bulk");
            let id = env.new_id();
            c.base.inventory.push(InventoryItem {
                id,
                name: as_str(name),
                quantity: as_num(s2.get("quantity"), 1.0).max(1.0),
                bulk: Some(if bulk.is_obj() { as_num(bulk.get("value"), 0.0) } else { 0.0 }),
                equipped,
                ref_id: found.map(|f| f.to_string()),
                ..Default::default()
            });
            if let Some(found) = found
                && kind == "armor"
                && equipped
            {
                c.armor_id = Some(found.to_string());
            }
        }
    }
    for ti in items_of(json, "treasure") {
        let n = as_str(ti.get("name")).to_lowercase();
        let q = as_num(sys(ti).get("quantity"), 0.0);
        let cur = &mut c.base.currency;
        if n.starts_with("platinum") {
            cur.pp += q;
        } else if n.starts_with("gold") {
            cur.gp += q;
        } else if n.starts_with("silver") {
            cur.sp += q;
        } else if n.starts_with("copper") {
            cur.cp += q;
        }
    }
    let hero = s.get("resources").get("heroPoints");
    c.hero_points = if hero.is_obj() { as_num(hero.get("value"), 1.0) as i32 } else { 1 };
    let portrait = as_str(json.get("img"));
    if portrait.starts_with("data:image/") {
        c.base.portrait = Some(portrait);
    }
    renormalized(c, env)
}
