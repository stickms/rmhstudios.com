//! Pathbuilder 2e JSON (`formats/pathbuilder.ts`).

use super::super::data;
use super::super::factory::{new_pf2e, normalize_character};
use super::super::pf2e as p2;
use super::super::types::*;
use super::super::value::{Value, obj};
use super::util::{as_num, as_str, match_by_name, match_value};

pub fn is_pathbuilder(json: &Value) -> bool {
    let build = json.get("build");
    build.is_obj() && build.has("ancestry") && build.has("class")
}

fn upper(list: &[Ability]) -> Vec<String> {
    list.iter().map(|a| a.word().to_uppercase()).collect()
}

fn rank_num(rank: i32) -> i32 {
    if (0..=4).contains(&rank) { rank * 2 } else { 0 }
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

pub fn export_pathbuilder(c: &Pf2eCharacter) -> Value {
    let mods = p2::attribute_mods(c);
    let ancestry = p2::ancestry_of(c);
    let klass = p2::class_of(c);
    let bg = p2::background_of(c);
    let sc = p2::spellcasting(c);
    let fixed = |a: &Ability| ancestry.is_some_and(|x| x.boosts.0.iter().any(|b| b.0 == a.word()));
    let free: Vec<Ability> = c.boosts.ancestry.iter().copied().filter(|a| !fixed(a)).collect();
    let set: Vec<Ability> = c.boosts.ancestry.iter().copied().filter(|a| fixed(a)).collect();
    let flaws: &[Ability] = if c.boosts.ancestry_alt_free { &[] } else { &c.boosts.ancestry_flaws };
    let breakdown = obj! {
        "ancestryFree": upper(&free),
        "ancestryBoosts": upper(&set),
        "ancestryFlaws": upper(flaws),
        "backgroundBoosts": upper(&c.boosts.background),
        "classBoosts": upper(c.boosts.class.0.as_slice()),
        "mapLevelledBoosts": Value::Obj(
            c.boosts.levels.iter().map(|(k, v)| (k.to_owned(), upper(v).into())).collect()
        ),
    };
    let mut proficiencies: Vec<(String, Value)> = Vec::new();
    let mut put = |k: String, v: i32| match proficiencies.iter_mut().find(|p| p.0 == k) {
        Some(p) => p.1 = v.into(),
        None => proficiencies.push((k, v.into())),
    };
    for stat in [
        "classDC",
        "perception",
        "fortitude",
        "reflex",
        "will",
        "heavy",
        "medium",
        "light",
        "unarmored",
        "advanced",
        "martial",
        "simple",
        "unarmed",
    ] {
        put(stat.to_owned(), rank_num(p2::stat_rank(c, stat)));
    }
    for t in ["castingArcane", "castingDivine", "castingOccult", "castingPrimal"] {
        put(t.to_owned(), 0);
    }
    if let Some(sc) = &sc {
        put(format!("casting{}", capitalised(&sc.tradition)), rank_num(sc.rank));
    }
    for s in PF2E_SKILLS {
        put(s.to_owned(), rank_num(p2::skill_rank(c, s)));
    }
    let feats: Vec<Value> = c
        .feats
        .iter()
        .map(|f| {
            let feat = p2::feat_by_id(f.feat_id.as_deref());
            let mut parts = f.slot.split('-');
            let kind = parts.next().unwrap_or("");
            let lvl = parts.next().map_or(f64::NAN, super::super::factory::js_number);
            let label = match kind {
                "ancestry" => "Ancestry Feat",
                "class" => "Class Feat",
                "skill" => "Skill Feat",
                "general" => "General Feat",
                _ => "Awarded Feat",
            };
            let level = if lvl.is_nan() || lvl == 0.0 {
                feat.map(|x| x.level).filter(|l| *l != 0).map_or(1.0, f64::from)
            } else {
                lvl
            };
            let name = feat.map(|x| x.name.0.to_owned()).or_else(|| f.custom_name.clone()).unwrap_or_default();
            Value::Arr(vec![name.into(), Value::Null, label.into(), level.into()])
        })
        .collect();
    let mut by_rank: Vec<(i32, Vec<String>)> = Vec::new();
    for id in &c.spells.known {
        let Some(s) = p2::spell_by_id(id) else { continue };
        match by_rank.iter_mut().find(|r| r.0 == s.rank) {
            Some(r) => r.1.push(s.name.to_string()),
            None => by_rank.push((s.rank, vec![s.name.to_string()])),
        }
    }
    by_rank.sort_by_key(|r| r.0);
    let armor = p2::armor_by_id(c.armor_id.as_deref());
    let mut abilities: Vec<(String, Value)> =
        ABILITIES.iter().map(|&a| (a.word().to_owned(), (10 + 2 * mods[a]).into())).collect();
    abilities.push(("breakdown".to_owned(), breakdown));
    let attributes = obj! {
        "ancestryhp": ancestry.map_or(0, |a| a.hp),
        "classhp": klass.map_or(0, |k| k.hp),
        "bonushp": 0,
        "bonushpPerLevel": i32::from(p2::has_feat(c, "toughness")),
        "speed": ancestry.map_or(25, |a| a.speed),
        "speedBonus": 0,
    };
    let weapon = |i: &InventoryItem| p2::weapon_by_id(i.ref_id.as_deref());
    let equipment: Vec<Value> = c
        .base
        .inventory
        .iter()
        .filter(|i| weapon(i).is_none() && p2::armor_by_id(i.ref_id.as_deref()).is_none())
        .map(|i| Value::Arr(vec![i.name.clone().into(), i.quantity.into()]))
        .collect();
    let weapons: Vec<Value> = c
        .base
        .inventory
        .iter()
        .filter_map(|i| {
            let w = weapon(i)?;
            Some(obj! {
                "name": i.name.clone(),
                "qty": i.quantity,
                "prof": w.category.0,
                "die": w.damage.trim_start_matches(|c: char| c.is_ascii_digit()),
                "pot": 0,
                "str": "",
                "mat": Value::Null,
                "display": i.name.clone(),
                "runes": Value::Arr(Vec::new()),
                "damageType": w.damage_type.0,
            })
        })
        .collect();
    let worn: Vec<Value> = armor
        .map(|a| {
            obj! {
                "name": a.name.0,
                "qty": 1,
                "prof": a.category.0,
                "pot": 0,
                "res": "",
                "mat": Value::Null,
                "display": a.name.0,
                "worn": true,
                "runes": Value::Arr(Vec::new()),
            }
        })
        .into_iter()
        .collect();
    let casters: Vec<Value> = sc
        .map(|sc| {
            let mut per_day = vec![sc.cantrips];
            per_day.extend(&sc.slots);
            let spells: Vec<Value> =
                by_rank.into_iter().map(|(rank, list)| obj! { "spellLevel": rank, "list": list }).collect();
            obj! {
                "name": klass.map_or("", |k| k.name.0),
                "magicTradition": sc.tradition,
                "spellcastingType": sc.kind,
                "ability": sc.ability.word(),
                "proficiency": rank_num(sc.rank),
                "focusPoints": 0,
                "innate": false,
                "perDay": per_day,
                "spells": Value::Arr(spells),
                "prepared": Value::Arr(Vec::new()),
                "blendedSpells": Value::Arr(Vec::new()),
            }
        })
        .into_iter()
        .collect();
    let specials: Vec<String> =
        klass.iter().flat_map(|k| k.features.0).filter(|f| f.level <= c.level).map(|f| f.name.to_string()).collect();
    let lores: Vec<Value> = c
        .lores
        .iter()
        .map(|l| {
            // `/\s*Lore$/i`
            let short = match l.len().checked_sub(4).filter(|&at| l.is_char_boundary(at)) {
                Some(at) if l[at..].eq_ignore_ascii_case("lore") => l[..at].trim_end(),
                _ => l,
            };
            Value::Arr(vec![short.into(), rank_num(p2::skill_rank(c, l).max(1)).into()])
        })
        .collect();
    let deity = c.choices.get("cleric:deity").or_else(|| c.choices.get("deity")).cloned().unwrap_or_default();
    let money = obj! {
        "pp": c.base.currency.pp, "gp": c.base.currency.gp, "sp": c.base.currency.sp, "cp": c.base.currency.cp,
    };
    let build = obj! {
        "name": c.base.name.clone(),
        "class": klass.map_or("", |k| k.name.0),
        "dualClass": Value::Null,
        "level": c.level,
        "ancestry": ancestry.map_or("", |a| a.name.0),
        "heritage": p2::heritage_of(c).map_or("", |h| h.name.0),
        "background": bg.map_or("", |b| b.name.0),
        "gender": "",
        "age": "",
        "deity": deity,
        "size": 2,
        "sizeName": ancestry.map_or("Medium", |a| a.size.0),
        "keyability": c.boosts.class.0.map_or("", Ability::word),
        "languages": c.base.languages.clone(),
        "attributes": attributes,
        "abilities": Value::Obj(abilities),
        "proficiencies": Value::Obj(proficiencies),
        "feats": Value::Arr(feats),
        "specials": specials,
        "lores": Value::Arr(lores),
        "equipment": Value::Arr(equipment),
        "weapons": Value::Arr(weapons),
        "armor": Value::Arr(worn),
        "money": money,
        "spellCasters": Value::Arr(casters),
        "focusPoints": c.focus_points,
        "focus": Value::Obj(Vec::new()),
        "pets": Value::Arr(Vec::new()),
        "acTotal": obj! {
            "acProfBonus": 0,
            "acAbilityBonus": 0,
            "acItemBonus": armor.map_or(0, |a| a.ac_bonus),
            "acTotal": p2::armor_class(c).value,
            "shieldBonus": Value::Null,
        },
    };
    obj! { "success": true, "build": build }
}

fn abil(v: &Value) -> Option<Ability> {
    Ability::from_word(&as_str(v).to_lowercase())
}

fn abil_list(v: &Value) -> Vec<Ability> {
    v.arr().iter().filter_map(abil).collect()
}

pub fn import_pathbuilder(json: &Value, env: &mut dyn Env) -> Pf2eCharacter {
    let d = data::pf2e();
    let b = json.get("build");
    let mut c = new_pf2e(env);
    c.base.name = super::super::factory::cut(&as_str(b.get("name")), 120);
    c.level = as_num(b.get("level"), 1.0).clamp(1.0, 20.0) as i32;
    let ancestry = match_value(&d.ancestries, b.get("ancestry"));
    if let Some(a) = ancestry {
        c.ancestry_id = a.id.to_string();
    }
    let heritage = ancestry
        .and_then(|a| match_value(&a.heritages, b.get("heritage")))
        .or_else(|| match_value(&d.versatile_heritages, b.get("heritage")));
    if let Some(h) = heritage {
        c.heritage_id = h.id.to_string();
    }
    if let Some(bg) = match_value(&d.backgrounds, b.get("background")) {
        c.background_id = bg.id.to_string();
    }
    if let Some(klass) = match_value(&d.classes, b.get("class")) {
        c.class_id = klass.id.to_string();
    }
    c.base.languages = b.get("languages").arr().iter().map(as_str).filter(|s| !s.is_empty()).collect();
    let deity = as_str(b.get("deity"));
    if !deity.is_empty() && deity != "Not set" {
        c.choices.insert("deity", deity);
    }

    let abilities = b.get("abilities");
    let br = abilities.get("breakdown");
    if br.is_obj() {
        let mut boosts = abil_list(br.get("ancestryBoosts"));
        boosts.extend(abil_list(br.get("ancestryFree")));
        c.boosts.ancestry = boosts;
        c.boosts.ancestry_flaws = abil_list(br.get("ancestryFlaws"));
        c.boosts.ancestry_alt_free =
            ancestry.is_some_and(|a| !a.flaws.is_empty()) && c.boosts.ancestry_flaws.is_empty();
        c.boosts.background = abil_list(br.get("backgroundBoosts"));
        c.boosts.class =
            Nullable(abil_list(br.get("classBoosts")).first().copied().or_else(|| abil(b.get("keyability"))));
        for (k, v) in br.get("mapLevelledBoosts").entries() {
            let mut list = abil_list(v);
            list.truncate(4);
            c.boosts.levels.insert(k.clone(), list);
        }
    } else {
        c.boosts.class = Nullable(abil(b.get("keyability")));
        let said: Vec<String> = ABILITIES
            .iter()
            .map(|a| {
                let want = ((as_num(abilities.get(a.word()), 10.0) - 10.0) / 2.0).floor();
                let sign = if want >= 0.0 { "+" } else { "" };
                format!("{} {sign}{}", a.word().to_uppercase(), super::util::number(want))
            })
            .collect();
        let id = env.new_id();
        c.base.custom.push(CustomEntry {
            id,
            name: "Imported attribute modifiers".to_owned(),
            text: said.join(", "),
            kind: Some("Import note".to_owned()),
            extra: Vec::new(),
        });
    }

    let prof = b.get("proficiencies");
    let levels: Vec<i32> = p2::skill_increase_levels(&c, 20).into_iter().filter(|&l| l <= c.level).collect();
    for sk in PF2E_SKILLS {
        let rank = (as_num(prof.get(sk), 0.0) / 2.0 + 0.5).floor();
        if rank >= 1.0 {
            c.trained_skills.push(sk.to_owned());
        }
        spread(&mut c, &levels, sk, rank);
    }
    for lore in b.get("lores").arr() {
        let name = as_str(match lore {
            Value::Arr(a) => a.first().unwrap_or(&Value::Null),
            other => other,
        });
        if !name.is_empty() {
            let has = name.to_ascii_lowercase().ends_with("lore");
            c.lores.push(if has { name } else { format!("{name} Lore") });
        }
    }

    let mut extra = 0;
    for f in b.get("feats").arr() {
        let Value::Arr(f) = f else { continue };
        let part = |i: usize| f.get(i).cloned().unwrap_or_default();
        let name = as_str(&part(0));
        let label = as_str(&part(2)).to_lowercase();
        let level = as_num(&part(3), 1.0);
        let kind = if as_str(&part(4)).to_lowercase().contains("background") {
            "bonus"
        } else if label.contains("ancestry") {
            "ancestry"
        } else if label.contains("class") || label.contains("archetype") {
            "class"
        } else if label.contains("skill") {
            "skill"
        } else if label.contains("general") {
            "general"
        } else {
            "extra"
        };
        let level = super::util::number(level);
        let mut slot = if kind == "bonus" { "bonus-1".to_owned() } else { format!("{kind}-{level}") };
        if kind == "extra" || c.feats.iter().any(|x| x.slot == slot) {
            slot = format!("extra-{level}-{extra}");
            extra += 1;
        }
        c.feats.push(match match_by_name(&d.feats, &name) {
            Some(feat) => Pf2eFeatChoice { slot, feat_id: Some(feat.id.to_string()), ..Default::default() },
            None => Pf2eFeatChoice { slot, custom_name: Some(name), ..Default::default() },
        });
    }

    for e in b.get("equipment").arr() {
        let Value::Arr(e) = e else { continue };
        let first = e.first().cloned().unwrap_or_default();
        let found = match_value(&d.gear, &first);
        let id = env.new_id();
        c.base.inventory.push(InventoryItem {
            id,
            name: as_str(&first),
            quantity: as_num(e.get(1).unwrap_or(&Value::Null), 1.0).max(1.0),
            bulk: Some(found.map_or(0.0, |g| g.bulk)),
            ref_id: found.map(|g| g.id.to_string()),
            ..Default::default()
        });
    }
    let name_of = |v: &Value| {
        let shown = as_str(v.get("display"));
        if shown.is_empty() { as_str(v.get("name")) } else { shown }
    };
    for w in b.get("weapons").arr().iter().filter(|w| w.is_obj()) {
        let found = match_value(&d.weapons, w.get("name"));
        let id = env.new_id();
        c.base.inventory.push(InventoryItem {
            id,
            name: name_of(w),
            quantity: as_num(w.get("qty"), 1.0).max(1.0),
            equipped: true,
            bulk: Some(found.map_or(1.0, |x| x.bulk)),
            ref_id: found.map(|x| x.id.to_string()),
            ..Default::default()
        });
    }
    for a in b.get("armor").arr().iter().filter(|a| a.is_obj()) {
        let found = match_value(&d.armor, a.get("name"));
        let worn = a.get("worn").bool() == Some(true);
        let id = env.new_id();
        c.base.inventory.push(InventoryItem {
            id,
            name: name_of(a),
            quantity: 1.0,
            equipped: worn,
            bulk: Some(found.map_or(1.0, |x| x.bulk)),
            ref_id: found.map(|x| x.id.to_string()),
            ..Default::default()
        });
        if let Some(x) = found.filter(|x| worn && &*x.category != "shield") {
            c.armor_id = Some(x.id.to_string());
        }
    }
    let money = b.get("money");
    let coin = |k: &str| as_num(money.get(k), 0.0);
    c.base.currency =
        Currency { pp: coin("pp"), gp: coin("gp"), ep: 0.0, sp: coin("sp"), cp: coin("cp"), extra: Vec::new() };

    for caster in b.get("spellCasters").arr().iter().filter(|x| x.is_obj()) {
        let t = as_str(caster.get("magicTradition"));
        if ["arcane", "divine", "occult", "primal"].contains(&t.as_str()) {
            c.spells.tradition = Some(t);
        }
        for rank in caster.get("spells").arr().iter().filter(|x| x.is_obj()) {
            for name in rank.get("list").arr() {
                if let Some(s) = match_value(&d.spells, name)
                    && !c.spells.known.iter().any(|k| k == &*s.id)
                {
                    c.spells.known.push(s.id.to_string());
                }
            }
        }
    }
    let values = |v: &Value| -> Vec<Value> {
        match v {
            Value::Obj(all) => all.iter().map(|x| x.1.clone()).collect(),
            Value::Arr(all) => all.clone(),
            _ => Vec::new(),
        }
    };
    for tradition in values(b.get("focus")).into_iter().filter(Value::is_obj) {
        for by_ability in values(&tradition).into_iter().filter(Value::is_obj) {
            for key in ["focusCantrips", "focusSpells"] {
                for name in by_ability.get(key).arr() {
                    if let Some(s) = match_value(&d.spells, name) {
                        c.spells.focus_spells.push(s.id.to_string());
                    }
                }
            }
        }
    }
    c.focus_points = as_num(b.get("focusPoints"), 0.0) as i32;
    renormalized(c, env)
}

/// Spreads a rank above trained over the skill-increase schedule.
pub(super) fn spread(c: &mut Pf2eCharacter, levels: &[i32], skill: &str, rank: f64) {
    let mut r = 2;
    while f64::from(r) <= rank && r <= 40 {
        let free = levels.iter().copied().find(|&l| {
            c.skill_increases.get(&l.to_string()).is_none_or(String::is_empty)
                && (r < 3 || l >= 7)
                && (r < 4 || l >= 15)
        });
        if let Some(free) = free {
            c.skill_increases.insert(free.to_string(), skill.to_owned());
        }
        r += 1;
    }
}

pub(super) fn renormalized(c: Pf2eCharacter, env: &mut dyn Env) -> Pf2eCharacter {
    match normalize_character(&Character::Pf2e(c.clone()).to_value(), env) {
        Some(Character::Pf2e(out)) => out,
        _ => c,
    }
}
