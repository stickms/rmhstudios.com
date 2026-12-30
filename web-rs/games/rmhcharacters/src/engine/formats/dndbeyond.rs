//! D&D Beyond character JSON, import only (`formats/dndbeyond.ts`).

use super::super::data;
use super::super::dnd5e::{self as d5, DND5E_SKILLS};
use super::super::factory::{cut, new_dnd5e, normalize_character};
use super::super::types::*;
use super::super::value::Value;
use super::util::{as_num, as_str, match_value, number, slug, strip_html};

fn unwrap(json: &Value) -> Option<&Value> {
    if !json.is_obj() {
        return None;
    }
    let data = json.get("data");
    let inner = if data.is_obj() { data } else { json };
    (matches!(inner.get("stats"), Value::Arr(_)) && matches!(inner.get("classes"), Value::Arr(_))).then_some(inner)
}

pub fn is_dnd_beyond(json: &Value) -> bool {
    unwrap(json).is_some()
}

/// `Object.values`.
fn values(v: &Value) -> Vec<&Value> {
    match v {
        Value::Obj(all) => all.iter().map(|x| &x.1).collect(),
        Value::Arr(all) => all.iter().collect(),
        _ => Vec::new(),
    }
}

fn custom(c: &mut CharacterBase, env: &mut dyn Env, name: String, text: String, kind: &str) {
    let id = env.new_id();
    c.custom.push(CustomEntry { id, name, text, kind: Some(kind.to_owned()), extra: Vec::new() });
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a Value>, by: &str) -> String {
    parts.into_iter().map(as_str).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(by)
}

pub fn import_dnd_beyond(json: &Value, env: &mut dyn Env) -> Option<Dnd5eCharacter> {
    let x = unwrap(json)?;
    let d = data::dnd5e();
    let mut c = new_dnd5e(env);
    c.base.name = cut(&as_str(x.get("name")), 120);
    c.ability_method = "manual".to_owned();

    let stat = |list: &str, id: usize| {
        let row = x.get(list).arr().iter().find(|s| s.is_obj() && s.get("id").num() == Some(id as f64));
        row.and_then(|r| r.get("value").num())
    };
    let modifiers: Vec<&Value> =
        values(x.get("modifiers")).into_iter().flat_map(Value::arr).filter(|m| m.is_obj()).collect();

    for (i, a) in ABILITIES.into_iter().enumerate() {
        let over = stat("overrideStats", i + 1);
        let base = stat("stats", i + 1).unwrap_or(10.0);
        let bonus = stat("bonusStats", i + 1).unwrap_or(0.0);
        let sub = format!("{}-score", a.name().to_lowercase());
        let from_mods = modifiers
            .iter()
            .filter(|m| m.get("type").str() == Some("bonus") && m.get("subType").str() == Some(&sub))
            .fold(0.0, |n, m| n + as_num(m.get("value"), 0.0));
        c.base_abilities[a] = over.unwrap_or(base + bonus + from_mods).clamp(1.0, 30.0) as i32;
    }

    for m in &modifiers {
        let sub = as_str(m.get("subType"));
        if !DND5E_SKILLS.iter().any(|s| s.0 == sub) {
            continue;
        }
        let kind = m.get("type").str();
        if matches!(kind, Some("proficiency" | "expertise")) && !c.skills.contains(&sub) {
            c.skills.push(sub.clone());
        }
        if kind == Some("expertise") && !c.expertise.contains(&sub) {
            c.expertise.push(sub);
        }
    }
    for m in &modifiers {
        if m.get("type").str() == Some("language") {
            let name = as_str(m.get("friendlySubtypeName"));
            if !name.is_empty() && !c.base.languages.contains(&name) {
                c.base.languages.push(name);
            }
        }
    }

    let race = x.get("race");
    let species =
        match_value(&d.species, race.get("baseRaceName")).or_else(|| match_value(&d.species, race.get("fullName")));
    let full = as_str(race.get("fullName"));
    if let Some(species) = species {
        c.species_id = species.id.to_string();
        let said = slug(&full);
        let opt = species.options.as_ref().and_then(|o| o.choices.0.iter().find(|o| said.contains(&slug(&o.name))));
        if let Some(opt) = opt {
            c.species_option = Some(opt.id.to_string());
        }
    } else if !full.is_empty() {
        custom(&mut c.base, env, full, "Species from D&D Beyond.".to_owned(), "Species");
    }

    let def = x.get("background").get("definition");
    if def.is_obj() {
        match match_value(&d.backgrounds, def.get("name")) {
            Some(bg) => c.background_id = bg.id.to_string(),
            None => {
                let text = strip_html(&as_str(def.get("description")));
                custom(&mut c.base, env, as_str(def.get("name")), text, "Background");
            }
        }
    }

    let mut classes: Vec<&Value> = x.get("classes").arr().iter().filter(|k| k.is_obj()).collect();
    classes.sort_by_key(|k| k.get("isStartingClass").bool() != Some(true));
    for k in classes {
        let def = k.get("definition");
        let sub_def = k.get("subclassDefinition");
        let Some(klass) = match_value(&d.classes, def.get("name")) else {
            let name = format!("{} {}", as_str(def.get("name")), number(as_num(k.get("level"), 1.0)));
            custom(&mut c.base, env, name, "Class from D&D Beyond.".to_owned(), "Class");
            continue;
        };
        let sub = match_value(&klass.subclasses, sub_def.get("name"));
        c.classes.push(Dnd5eClassLevel {
            class_id: klass.id.to_string(),
            level: as_num(k.get("level"), 1.0).clamp(1.0, 20.0) as i32,
            subclass_id: sub.map(|s| s.id.to_string()),
            custom_subclass: (sub.is_none() && sub_def.is_obj()).then(|| as_str(sub_def.get("name"))),
            ..Default::default()
        });
    }

    for f in x.get("feats").arr() {
        let def = f.get("definition");
        if !def.is_obj() {
            continue;
        }
        match match_value(&d.feats, def.get("name")) {
            Some(feat) if &*feat.category == "origin" => c.origin_feats.push(feat.id.to_string()),
            Some(feat) if &*feat.category == "fighting-style" => {
                c.choices.insert("imported:fighting-style", feat.id.to_string());
            }
            Some(feat) => c.asi.push(Dnd5eAsiChoice {
                slot: format!("imported:{}", feat.id),
                kind: "feat".to_owned(),
                feat_id: Some(feat.id.to_string()),
                ..Default::default()
            }),
            None => {
                let text = cut(&strip_html(&as_str(def.get("description"))), 4000);
                custom(&mut c.base, env, as_str(def.get("name")), text, "Feat");
            }
        }
    }

    let mut spells: Vec<(&Value, bool)> = Vec::new();
    for group in x.get("classSpells").arr().iter().filter(|g| g.is_obj()) {
        for s in group.get("spells").arr() {
            let def = s.get("definition");
            if def.is_obj() {
                let prepared =
                    s.get("prepared").bool() == Some(true) || s.get("alwaysPrepared").bool() == Some(true);
                spells.push((def.get("name"), prepared));
            }
        }
    }
    for list in values(x.get("spells")) {
        for s in list.arr() {
            let def = s.get("definition");
            if def.is_obj() {
                spells.push((def.get("name"), true));
            }
        }
    }
    for (name, prepared) in spells {
        let Some(spell) = match_value(&d.spells, name) else { continue };
        let id = spell.id.to_string();
        if !c.spells.known.contains(&id) {
            c.spells.known.push(id.clone());
        }
        if (prepared || spell.level == 0) && !c.spells.prepared.contains(&id) {
            c.spells.prepared.push(id);
        }
    }

    for it in x.get("inventory").arr() {
        let def = it.get("definition");
        if !def.is_obj() {
            continue;
        }
        let name = def.get("name");
        let found = match_value(&d.weapons, name)
            .map(|x| x.id)
            .or_else(|| match_value(&d.armor, name).map(|x| x.id))
            .or_else(|| match_value(&d.gear, name).map(|x| x.id));
        let equipped = it.get("equipped").bool() == Some(true);
        let id = env.new_id();
        c.base.inventory.push(InventoryItem {
            id,
            name: as_str(name),
            quantity: as_num(it.get("quantity"), 1.0).max(1.0),
            weight: Some(as_num(def.get("weight"), 0.0)),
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

    let cur = x.get("currencies");
    let coin = |k: &str| as_num(cur.get(k), 0.0);
    c.base.currency =
        Currency { pp: coin("pp"), gp: coin("gp"), ep: coin("ep"), sp: coin("sp"), cp: coin("cp"), extra: Vec::new() };
    let notes = x.get("notes");
    let traits = x.get("traits");
    c.base.backstory = strip_html(&as_str(notes.get("backstory")));
    c.base.notes =
        joined(["allies", "organizations", "otherNotes", "otherHoldings"].map(|k| notes.get(k)), "\n\n");
    c.base.personality = joined(["personalityTraits", "ideals", "bonds", "flaws"].map(|k| traits.get(k)), "\n\n");
    c.base.appearance = as_str(traits.get("appearance"));
    if c.base.appearance.is_empty() {
        c.base.appearance = joined(["hair", "eyes", "skin", "height", "weight"].map(|k| x.get(k)), ", ");
    }
    c.xp = as_num(x.get("currentXp"), 0.0);
    c.base.hp = Hp { current: 0.0, temp: as_num(x.get("temporaryHitPoints"), 0.0), extra: Vec::new() };
    c.heroic_inspiration = x.get("inspiration").bool() == Some(true);
    let death = x.get("deathSaves");
    c.death_saves = DeathSaves {
        successes: as_num(death.get("successCount"), 0.0) as i32,
        failures: as_num(death.get("failCount"), 0.0) as i32,
        extra: Vec::new(),
    };
    Some(match normalize_character(&Character::Dnd5e(c.clone()).to_value(), env) {
        Some(Character::Dnd5e(out)) => out,
        _ => c,
    })
}
