//! Every change the screens make to the open character, as the React handlers make it.

use kit::Cx;
use serde::{Deserialize, Serialize};

use super::{App, Msg, with_env};
use crate::engine::dnd5e as d5;
use crate::engine::factory;
use crate::engine::pf2e as p2;
use crate::engine::rest;
use crate::engine::types::*;

#[derive(Clone, Serialize, Deserialize)]
pub enum Edit {
    Name(String),
    /// `playerName`, `appearance`, `personality`, `backstory` or `notes`.
    Text(String, String),
    RemoveLanguage(String),
    AddLanguage,
    AddCustom,
    CustomName(String, String),
    CustomKind(String, String),
    CustomText(String, String),
    CustomRemove(String),
    ItemName(String, String),
    ItemQuantity(String, String),
    ItemEquipped(String, bool),
    ItemRemove(String),
    ItemAdd,
    Coin(String, String),
    ToggleCatalog(String),
    Condition(String),
    /// The hit point tracker: `-1` takes damage, `1` heals, the amount from its box.
    Hp(i32),
    FullHp,
    TempHp(i32),

    // D&D 5e.
    Species(String),
    Size(String),
    SpeciesOption(String),
    ExtraOrigin(String),
    Background5(String),
    BackgroundFocus,
    BackgroundSpread,
    PlusTwo(String),
    PlusOne(String),
    ClassLevel(String, i32),
    AddClass(String),
    RemoveClass(String),
    Subclass5(String, String),
    CustomSubclass(String, String),
    AbilityMethod(String),
    RollAll,
    BaseAbility(Ability, String),
    Asi(String, String),
    AsiAbility(String, usize, String),
    FeatAbility(String, String),
    Choice(String, String),
    Skill(String),
    Expertise(String),
    Mastery(String),
    RemoveTool(String),
    AddTool,
    Prepared(String),
    SlotUsed(usize, i32),
    PactUsed(i32),
    Resource(String, i32),
    HitDiceUsed(i32),
    DeathSuccesses(i32),
    DeathFailures(i32),
    Inspiration,
    Exhaustion(i32),
    LongRest,

    // Pathfinder 2e.
    Ancestry(String),
    Heritage(String),
    FreeBoost(usize, String),
    AlternateBoosts,
    BackgroundPf(String),
    BackgroundBoost(String),
    BackgroundFree(String),
    Level(i32),
    Class(String),
    KeyAbility(String),
    SubclassPf(String),
    Tradition(String),
    LevelBoost(i32, Ability),
    Trained(String),
    RemoveLore(String),
    AddLore,
    SkillIncrease(i32, String),
    Feat(String, String),
    FeatName(String, String),
    Known(String),
    FocusSpell(String),
    RankUsed(usize, i32),
    HeroPoints(i32),
    FocusPoints(i32),
    Dying(i32),
    Wounded(i32),
    Shield,
    Rest,
    Refocus,
}

fn cut(text: &str, max: usize) -> String {
    factory::cut(text, max)
}

fn whole(text: &str) -> f64 {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.0).floor().max(0.0)
}

fn toggle(list: &mut Vec<String>, one: &str) {
    match list.iter().position(|x| x == one) {
        Some(_) => list.retain(|x| x != one),
        None => list.push(one.to_owned()),
    }
}

fn add_unique(list: &mut Vec<String>, one: &str) {
    if !list.iter().any(|x| x == one) {
        list.push(one.to_owned());
    }
}

/// `[...new Set(list)]`.
fn unique(list: &mut Vec<String>) {
    let mut seen: Vec<String> = Vec::new();
    list.retain(|x| {
        let new = !seen.contains(x);
        if new {
            seen.push(x.clone());
        }
        new
    });
}

pub fn apply(app: &mut App, edit: Edit, cx: &mut Cx<Msg>) {
    let Some(c) = app.character() else { return };
    let mut next = c.clone();
    // The fields a form sends.
    let draft = |key: &str| app.draft(key).trim().to_owned();
    let mut sent: Option<&str> = None;
    match edit {
        Edit::AddLanguage => {
            sent = Some("language");
            let v = cut(&draft("language"), 60);
            if !v.is_empty() {
                add_unique(&mut next.base_mut().languages, &v);
            }
        }
        Edit::AddTool => {
            sent = Some("tool");
            let v = cut(&draft("tool"), 80);
            if let (Character::Dnd5e(x), false) = (&mut next, v.is_empty()) {
                add_unique(&mut x.tools, &v);
            }
        }
        Edit::AddLore => {
            let mut v = cut(&draft("lore"), 60);
            if v.is_empty() {
                return;
            }
            sent = Some("lore");
            if !v.to_lowercase().ends_with("lore") {
                v.push_str(" Lore");
            }
            if let Character::Pf2e(x) = &mut next {
                add_unique(&mut x.lores, &v);
            }
        }
        Edit::ItemAdd => {
            let name = draft("item");
            if name.is_empty() {
                return;
            }
            sent = Some("item");
            let id = with_env!(cx, env => env.new_id());
            next.base_mut().inventory.push(InventoryItem {
                id,
                name: cut(&name, 200),
                quantity: 1.0,
                ..Default::default()
            });
        }
        Edit::AddCustom => {
            let id = with_env!(cx, env => env.new_id());
            next.base_mut().custom.push(CustomEntry { id, kind: Some("Feature".into()), ..Default::default() });
        }
        Edit::Hp(sign) => {
            let n = whole(app.draft("amount"));
            if n == 0.0 {
                return;
            }
            sent = Some("amount");
            hit(&mut next, sign, n);
        }
        Edit::RollAll => {
            if let Character::Dnd5e(x) = &mut next {
                for a in ABILITIES {
                    let mut dice = [0; 4];
                    for die in &mut dice {
                        *die = 1 + (cx.random() * 6.0).floor() as i32;
                    }
                    dice.sort_unstable();
                    x.base_abilities[a] = dice[1] + dice[2] + dice[3];
                }
            }
        }
        edit => {
            let id = with_env!(cx, env => env.new_id());
            match &mut next {
                Character::Dnd5e(x) => five(x, edit, id),
                Character::Pf2e(x) => pf(x, edit, id),
            }
        }
    }
    if let Some(key) = sent {
        app.drafts.remove(key);
    }
    if app.character() == Some(&next) {
        return;
    }
    let turn = app.roster.put(next, cx.clock);
    app.schedule(turn, cx);
}

fn hit(c: &mut Character, sign: i32, n: f64) {
    match c {
        Character::Dnd5e(x) => {
            if sign == 1 {
                let max = f64::from(d5::max_hp(x));
                x.base.hp.current = max.min(x.base.hp.current + n);
                x.death_saves = DeathSaves::default();
            } else {
                let from_temp = x.base.hp.temp.min(n);
                x.base.hp.temp -= from_temp;
                x.base.hp.current = (x.base.hp.current - (n - from_temp)).max(0.0);
            }
        }
        Character::Pf2e(x) => {
            if sign == 1 {
                let max = f64::from(p2::max_hp(x));
                x.base.hp.current = max.min(x.base.hp.current + n);
            } else {
                let from_temp = x.base.hp.temp.min(n);
                let current = (x.base.hp.current - (n - from_temp)).max(0.0);
                // Dropping to 0 HP: dying 1 + wounded.
                if current == 0.0 && x.base.hp.current > 0.0 {
                    x.dying = (1 + x.wounded).min(4);
                }
                x.base.hp.temp -= from_temp;
                x.base.hp.current = current;
            }
        }
    }
}

/// The edits both systems have. True when this was one.
fn common(c: &mut CharacterBase, edit: &Edit) -> bool {
    match edit {
        Edit::Name(v) => c.name = cut(v, 120),
        Edit::Text(field, v) => match field.as_str() {
            "playerName" => c.player_name = cut(v, 120),
            "appearance" => c.appearance = cut(v, 20_000),
            "personality" => c.personality = cut(v, 20_000),
            "backstory" => c.backstory = cut(v, 20_000),
            "notes" => c.notes = cut(v, 20_000),
            _ => {}
        },
        Edit::RemoveLanguage(l) => c.languages.retain(|x| x != l),
        Edit::CustomName(id, v) => c.custom.iter_mut().filter(|e| e.id == *id).for_each(|e| e.name = cut(v, 200)),
        Edit::CustomKind(id, v) => c.custom.iter_mut().filter(|e| e.id == *id).for_each(|e| e.kind = Some(cut(v, 60))),
        Edit::CustomText(id, v) => c.custom.iter_mut().filter(|e| e.id == *id).for_each(|e| e.text = cut(v, 10_000)),
        Edit::CustomRemove(id) => c.custom.retain(|e| e.id != *id),
        Edit::ItemName(id, v) => c.inventory.iter_mut().filter(|i| i.id == *id).for_each(|i| i.name = cut(v, 200)),
        // An emptied box is not a zero yet.
        Edit::ItemQuantity(id, v) if !v.is_empty() => {
            c.inventory.iter_mut().filter(|i| i.id == *id).for_each(|i| i.quantity = whole(v));
        }
        Edit::ItemRemove(id) => c.inventory.retain(|i| i.id != *id),
        Edit::Coin(key, v) if !v.is_empty() => {
            let n = whole(v);
            match key.as_str() {
                "pp" => c.currency.pp = n,
                "gp" => c.currency.gp = n,
                "ep" => c.currency.ep = n,
                "sp" => c.currency.sp = n,
                _ => c.currency.cp = n,
            }
        }
        Edit::Condition(name) => toggle(&mut c.conditions, name),
        Edit::TempHp(n) => c.hp.temp = f64::from(*n),
        _ => return false,
    }
    true
}

/// A listed item taken or put back.
fn catalog_item(c: &mut CharacterBase, new_id: String, id: &str, name: &str, weight: Option<f64>, bulk: Option<f64>) {
    if let Some(at) = c.inventory.iter().position(|i| i.ref_id.as_deref() == Some(id)) {
        c.inventory.remove(at);
        return;
    }
    c.inventory.push(InventoryItem {
        id: new_id,
        name: name.to_owned(),
        quantity: 1.0,
        ref_id: Some(id.to_owned()),
        weight,
        bulk,
        ..Default::default()
    });
}

/// Worn armor follows the "equipped" box. `is_armor` says whether an item's reference is body armor.
fn equip(
    c: &mut CharacterBase,
    armor_id: &mut Option<String>,
    id: &str,
    armor: &str,
    equipped: bool,
    is_armor: impl Fn(&str) -> bool,
) {
    if equipped {
        *armor_id = Some(armor.to_owned());
        for i in &mut c.inventory {
            if i.id != id && i.ref_id.as_deref().is_some_and(&is_armor) {
                i.equipped = false;
            }
        }
    } else if armor_id.as_deref() == Some(armor) {
        *armor_id = None;
    }
}

fn five(c: &mut Dnd5eCharacter, edit: Edit, new_id: String) {
    if common(&mut c.base, &edit) {
        return;
    }
    let d = crate::engine::data::dnd5e();
    let background = d5::background_of(&c.background_id);
    match edit {
        Edit::ItemEquipped(id, on) => {
            let Some(item) = c.base.inventory.iter_mut().find(|i| i.id == id) else { return };
            item.equipped = on;
            let Some(armor) = d5::armor_by_id(item.ref_id.as_deref()) else { return };
            if &*armor.category == "shield" {
                c.shield = on;
                return;
            }
            let body = |r: &str| d5::armor_by_id(Some(r)).is_some_and(|a| &*a.category != "shield");
            equip(&mut c.base, &mut c.own.armor_id, &id, &armor.id, on, body);
        }
        Edit::ToggleCatalog(id) => {
            let found = d
                .weapons
                .iter()
                .find(|w| *w.id == *id)
                .map(|w| (&*w.name, w.weight))
                .or_else(|| d.armor.iter().find(|a| *a.id == *id).map(|a| (&*a.name, a.weight)))
                .or_else(|| d.gear.iter().find(|g| *g.id == *id).map(|g| (&*g.name, g.weight)));
            if let Some((name, weight)) = found {
                catalog_item(&mut c.base, new_id, &id, name, Some(weight), None);
            }
        }
        Edit::FullHp => c.base.hp.current = f64::from(d5::max_hp(c)),
        Edit::Species(id) => {
            c.size =
                Some(d5::species_of(&id).and_then(|s| s.sizes.first()).map_or("Medium".to_owned(), |s| s.to_string()));
            c.species_id = id;
            c.species_option = Some(String::new());
        }
        Edit::Size(v) => c.size = Some(v),
        Edit::SpeciesOption(v) => c.species_option = Some(v),
        Edit::ExtraOrigin(v) => {
            c.origin_feats.retain(|f| background.is_some_and(|b| **f == *b.feat_id));
            if !v.is_empty() {
                c.origin_feats.push(v);
            }
        }
        Edit::Background5(id) => {
            let next = d5::background_of(&id);
            c.skills.retain(|s| !background.is_some_and(|b| b.skills.iter().any(|x| **x == **s)));
            c.origin_feats.retain(|f| !background.is_some_and(|b| *b.feat_id == **f));
            c.background_increases = next.map_or(Vec::new(), |n| vec![n.abilities[0], n.abilities[0], n.abilities[1]]);
            if let Some(n) = next {
                c.skills.extend(n.skills.iter().map(|s| s.to_string()));
                unique(&mut c.skills);
                c.origin_feats.retain(|f| **f != *n.feat_id);
                c.origin_feats.insert(0, n.feat_id.to_string());
                c.tools.retain(|t| !background.is_some_and(|b| *b.tool == **t));
                c.tools.push(n.tool.to_string());
                unique(&mut c.tools);
            }
            c.background_id = id;
        }
        Edit::BackgroundFocus => {
            if let Some(b) = background {
                c.background_increases = vec![b.abilities[0], b.abilities[0], b.abilities[1]];
            }
        }
        Edit::BackgroundSpread => {
            if let Some(b) = background {
                c.background_increases = b.abilities.to_vec();
            }
        }
        Edit::PlusTwo(v) => {
            let (Some(b), Some(a)) = (background, Ability::from_word(&v)) else { return };
            let (_, plus1) = focus_of(&c.background_increases);
            let other = plus1.filter(|&p| p != a).or_else(|| b.abilities.iter().copied().find(|&x| x != a));
            if let Some(other) = other {
                c.background_increases = vec![a, a, other];
            }
        }
        Edit::PlusOne(v) => {
            let (Some(b), Some(a)) = (background, Ability::from_word(&v)) else { return };
            let (plus2, _) = focus_of(&c.background_increases);
            let two = plus2.filter(|&p| p != a).or_else(|| b.abilities.iter().copied().find(|&x| x != a));
            if let Some(two) = two {
                c.background_increases = vec![two, two, a];
            }
        }
        Edit::ClassLevel(id, level) => {
            let first = c.classes.first().is_some_and(|k| k.class_id == id);
            for k in c.classes.iter_mut().filter(|k| k.class_id == id) {
                k.level = level;
                k.hp_rolls.truncate((level - i32::from(first)).max(0) as usize);
            }
        }
        Edit::AddClass(id) => {
            if id.is_empty() || c.classes.iter().any(|k| k.class_id == id) {
                return;
            }
            let had = if c.classes.is_empty() { 0 } else { d5::max_hp(c) };
            c.classes.push(Dnd5eClassLevel { class_id: id, level: 1, ..Default::default() });
            // A new character starts at full HP; a multiclass level adds what it grants.
            let gained = d5::max_hp(c) - had;
            c.base.hp.current = c.base.hp.current.max(0.0) + f64::from(gained);
        }
        Edit::RemoveClass(id) => {
            c.classes.retain(|k| k.class_id != id);
            let prefix = format!("{id}:");
            c.asi.retain(|a| !a.slot.starts_with(&prefix));
        }
        Edit::Subclass5(id, v) => {
            for k in c.own.classes.iter_mut().filter(|k| k.class_id == id) {
                let custom = k.custom_subclass.take().filter(|s| !s.is_empty());
                k.subclass_id = None;
                if v == "__custom" {
                    k.custom_subclass = Some(custom.unwrap_or_else(|| "Custom subclass".into()));
                } else if !v.is_empty() {
                    k.subclass_id = Some(v.clone());
                }
            }
        }
        Edit::CustomSubclass(id, v) => {
            c.classes.iter_mut().filter(|k| k.class_id == id).for_each(|k| k.custom_subclass = Some(cut(&v, 120)));
        }
        Edit::AbilityMethod(m) => {
            let base: Option<[i32; 6]> = match m.as_str() {
                "standard" => Some([15, 14, 13, 12, 10, 8]),
                "pointbuy" => Some([8; 6]),
                _ => None,
            };
            if let Some(base) = base {
                for (a, v) in ABILITIES.into_iter().zip(base) {
                    c.base_abilities[a] = v;
                }
            }
            c.ability_method = m;
        }
        Edit::BaseAbility(a, v) => {
            if v.is_empty() {
                return;
            }
            let n = v.trim().parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(1.0);
            match c.ability_method.as_str() {
                "standard" => {
                    let n = n as i32;
                    let old = c.base_abilities[a];
                    let swap = ABILITIES.into_iter().find(|&b| b != a && c.base_abilities[b] == n);
                    c.base_abilities[a] = n;
                    if let Some(b) = swap {
                        c.base_abilities[b] = old;
                    }
                }
                "pointbuy" => c.base_abilities[a] = (n as i32).clamp(8, 15),
                _ => c.base_abilities[a] = (n.floor() as i32).clamp(1, 30),
            }
        }
        Edit::Asi(slot, v) => {
            if v.is_empty() {
                c.asi.retain(|a| a.slot != slot);
                return;
            }
            let mut choice = take_asi(c, &slot);
            if v == "__asi" {
                choice.kind = "asi".into();
                choice.abilities = Some(Vec::new());
                choice.feat_id = None;
            } else {
                choice.kind = "feat".into();
                choice.feat_id = Some(v);
                choice.abilities = None;
                choice.feat_abilities = Some(Vec::new());
            }
            c.asi.push(choice);
        }
        Edit::AsiAbility(slot, i, v) => {
            let mut choice = take_asi(c, &slot);
            let mut list: Vec<Option<Ability>> =
                choice.abilities.take().unwrap_or_default().into_iter().map(Some).collect();
            if list.len() <= i {
                list.resize(i + 1, None);
            }
            list[i] = Ability::from_word(&v);
            choice.abilities = Some(list.into_iter().flatten().collect());
            c.asi.push(choice);
        }
        Edit::FeatAbility(slot, v) => {
            let mut choice = take_asi(c, &slot);
            choice.feat_abilities = Some(Ability::from_word(&v).into_iter().collect());
            c.asi.push(choice);
        }
        Edit::Choice(key, v) => c.choices.insert(key, v),
        Edit::Skill(id) => {
            if c.skills.contains(&id) {
                c.expertise.retain(|s| *s != id);
            }
            toggle(&mut c.skills, &id);
        }
        Edit::Expertise(id) => toggle(&mut c.expertise, &id),
        Edit::Mastery(id) => toggle(&mut c.weapon_masteries, &id),
        Edit::RemoveTool(t) => c.tools.retain(|x| *x != t),
        Edit::Prepared(id) => {
            let on = c.spells.prepared.contains(&id);
            toggle(&mut c.spells.prepared, &id);
            if !on {
                add_unique(&mut c.spells.known, &id);
            }
        }
        Edit::SlotUsed(level, n) => {
            if c.spells.slots_used.len() <= level {
                c.spells.slots_used.resize(level + 1, 0);
            }
            c.spells.slots_used[level] = n;
        }
        Edit::PactUsed(n) => c.spells.pact_slots_used = n,
        Edit::Resource(name, n) => {
            if let Some(r) = rest::trackable_resources(c).into_iter().find(|r| r.name == name) {
                *c = rest::set_uses_left(c, &r, n);
            }
        }
        Edit::HitDiceUsed(n) => c.hit_dice_used = n,
        Edit::DeathSuccesses(n) => c.death_saves.successes = n,
        Edit::DeathFailures(n) => c.death_saves.failures = n,
        Edit::Inspiration => c.heroic_inspiration = !c.heroic_inspiration,
        Edit::Exhaustion(n) => c.exhaustion = n,
        Edit::LongRest => *c = rest::apply_long_rest(c),
        _ => {}
    }
}

/// The `+2` and `+1` of a background's increases.
pub fn focus_of(all: &[Ability]) -> (Option<Ability>, Option<Ability>) {
    let plus2 = all.iter().enumerate().find(|(i, a)| all.iter().position(|x| x == *a) != Some(*i)).map(|(_, a)| *a);
    let plus1 = all.iter().copied().find(|&a| Some(a) != plus2);
    (plus2, plus1)
}

fn take_asi(c: &mut Dnd5eCharacter, slot: &str) -> Dnd5eAsiChoice {
    match c.asi.iter().position(|a| a.slot == slot) {
        Some(at) => c.asi.remove(at),
        None => Dnd5eAsiChoice {
            slot: slot.to_owned(),
            kind: "asi".into(),
            abilities: Some(Vec::new()),
            ..Default::default()
        },
    }
}

/// The free boosts chosen for the ancestry, and the fixed ones.
pub fn ancestry_boosts(c: &Pf2eCharacter) -> (Vec<Ability>, Vec<Ability>) {
    let fixed: Vec<Ability> = if c.boosts.ancestry_alt_free {
        Vec::new()
    } else {
        p2::ancestry_of(c).map_or(Vec::new(), |a| a.boosts.iter().filter_map(|b| Ability::from_word(b)).collect())
    };
    let free = c
        .boosts
        .ancestry
        .iter()
        .copied()
        .filter(|a| !fixed.contains(a) || c.boosts.ancestry.iter().filter(|y| *y == a).count() > 1)
        .collect();
    (fixed, free)
}

fn pf(c: &mut Pf2eCharacter, edit: Edit, new_id: String) {
    if common(&mut c.base, &edit) {
        return;
    }
    let d = crate::engine::data::pf2e();
    match edit {
        Edit::ItemEquipped(id, on) => {
            let Some(item) = c.base.inventory.iter_mut().find(|i| i.id == id) else { return };
            item.equipped = on;
            let Some(armor) = p2::armor_by_id(item.ref_id.as_deref()) else { return };
            if &*armor.category == "shield" {
                return;
            }
            let body = |r: &str| p2::armor_by_id(Some(r)).is_some_and(|a| &*a.category != "shield");
            equip(&mut c.base, &mut c.own.armor_id, &id, &armor.id, on, body);
        }
        Edit::ToggleCatalog(id) => {
            let found = d
                .weapons
                .iter()
                .find(|w| *w.id == *id)
                .map(|w| (&*w.name, w.bulk))
                .or_else(|| d.armor.iter().find(|a| *a.id == *id).map(|a| (&*a.name, a.bulk)))
                .or_else(|| d.gear.iter().find(|g| *g.id == *id).map(|g| (&*g.name, g.bulk)));
            if let Some((name, bulk)) = found {
                catalog_item(&mut c.base, new_id, &id, name, None, Some(bulk));
            }
        }
        Edit::FullHp => c.base.hp.current = f64::from(p2::max_hp(c)),
        Edit::Ancestry(id) => {
            let a = d.ancestries.iter().find(|a| *a.id == *id);
            c.ancestry_id = id;
            c.heritage_id = String::new();
            c.boosts.ancestry =
                a.map_or(Vec::new(), |a| a.boosts.iter().filter_map(|b| Ability::from_word(b)).collect());
            c.boosts.ancestry_flaws = a.map_or(Vec::new(), |a| a.flaws.to_vec());
            c.boosts.ancestry_alt_free = false;
            c.feats.retain(|f| !f.slot.starts_with("ancestry-"));
            if let Some(a) = a {
                c.base.languages = a.languages.iter().map(|l| l.to_string()).collect();
                unique(&mut c.base.languages);
            }
        }
        Edit::Heritage(id) => c.heritage_id = id,
        Edit::FreeBoost(i, v) => {
            let (fixed, mut free) = ancestry_boosts(c);
            match Ability::from_word(&v) {
                Some(a) if i < free.len() => free[i] = a,
                Some(a) => free.push(a),
                None if i < free.len() => {
                    free.remove(i);
                }
                None => {}
            }
            c.boosts.ancestry = fixed.into_iter().chain(free).collect();
        }
        Edit::AlternateBoosts => {
            c.boosts.ancestry_alt_free = !c.boosts.ancestry_alt_free;
            c.boosts.ancestry = Vec::new();
        }
        Edit::BackgroundPf(id) => {
            let old = p2::background_of(c);
            let next = d.backgrounds.iter().find(|b| *b.id == *id);
            c.trained_skills.retain(|s| !old.is_some_and(|b| b.skills.iter().any(|x| **x == **s)));
            c.boosts.background = next.and_then(|n| n.boosts.first().copied()).into_iter().collect();
            c.feats.retain(|f| f.slot != "bonus-1");
            if let Some(n) = next {
                c.trained_skills.extend(n.skills.iter().map(|s| s.to_string()));
                unique(&mut c.trained_skills);
                c.lores.retain(|l| !old.is_some_and(|b| *b.lore == **l));
                c.lores.push(n.lore.to_string());
                unique(&mut c.lores);
                c.feats.push(Pf2eFeatChoice {
                    slot: "bonus-1".into(),
                    feat_id: Some(n.feat_id.to_string()),
                    ..Default::default()
                });
            }
            c.background_id = id;
        }
        Edit::BackgroundBoost(v) => {
            if let Some(a) = Ability::from_word(&v) {
                let rest: Vec<Ability> = c.boosts.background.iter().skip(1).copied().filter(|&y| y != a).collect();
                c.boosts.background = std::iter::once(a).chain(rest).collect();
            }
        }
        Edit::BackgroundFree(v) => {
            if let Some(&first) = c.boosts.background.first() {
                c.boosts.background = std::iter::once(first).chain(Ability::from_word(&v)).collect();
            }
        }
        Edit::Level(n) => c.level = n,
        Edit::Class(id) => {
            let old = p2::class_of(c);
            let next = d.classes.iter().find(|k| *k.id == *id);
            c.trained_skills.retain(|s| !old.is_some_and(|k| k.trained_skills.iter().any(|x| **x == **s)));
            c.subclass_id = None;
            c.class_id = id;
            c.boosts.class = Nullable(match next {
                Some(k) if k.key_ability.len() == 1 => k.key_ability.first().copied(),
                Some(k) => c.boosts.class.0.filter(|a| k.key_ability.contains(a)),
                None => None,
            });
            if let Some(k) = next {
                c.trained_skills
                    .extend(k.trained_skills.iter().filter(|s| PF2E_SKILLS.contains(&&***s)).map(|s| s.to_string()));
                unique(&mut c.trained_skills);
            }
            c.feats.retain(|f| !f.slot.starts_with("class-"));
            // Start at full HP when the class is first chosen.
            if c.base.hp.current <= 0.0 {
                c.base.hp.current = f64::from(p2::max_hp(c));
            }
        }
        Edit::KeyAbility(v) => c.boosts.class = Nullable(Ability::from_word(&v)),
        Edit::SubclassPf(v) => {
            let skill_of = |id: Option<&str>| {
                p2::class_of(c)
                    .and_then(|k| k.subclasses.iter().find(|s| Some(&*s.id) == id))
                    .and_then(|s| s.skill.as_ref())
                    .map(ToString::to_string)
            };
            let (old, new) = (skill_of(c.subclass_id.as_deref()), skill_of(Some(&v)));
            if let Some(old) = old {
                c.trained_skills.retain(|s| *s != old);
            }
            if let Some(new) = new {
                add_unique(&mut c.trained_skills, &new);
            }
            c.subclass_id = Some(v).filter(|v| !v.is_empty());
        }
        Edit::Tradition(v) => c.spells.tradition = Some(v).filter(|v| !v.is_empty()),
        Edit::Choice(key, v) => c.choices.insert(key, cut(&v, 120)),
        Edit::LevelBoost(level, a) => {
            let key = level.to_string();
            let mut list = c.boosts.levels.get(&key).cloned().unwrap_or_default();
            if list.contains(&a) {
                list.retain(|&y| y != a);
            } else if list.len() < 4 {
                list.push(a);
            }
            c.boosts.levels.insert(key, list);
        }
        Edit::Trained(s) => toggle(&mut c.trained_skills, &s),
        Edit::RemoveLore(l) => c.lores.retain(|x| *x != l),
        Edit::SkillIncrease(level, v) => c.skill_increases.insert(level.to_string(), v),
        Edit::Feat(slot, v) => {
            let name = c.feats.iter().find(|f| f.slot == slot).and_then(|f| f.custom_name.clone()).unwrap_or_default();
            c.feats.retain(|f| f.slot != slot);
            if v == "__custom" {
                c.feats.push(Pf2eFeatChoice { slot, custom_name: Some(name), ..Default::default() });
            } else if !v.is_empty() {
                c.feats.push(Pf2eFeatChoice { slot, feat_id: Some(v), ..Default::default() });
            }
        }
        Edit::FeatName(slot, v) => {
            c.feats.retain(|f| f.slot != slot);
            c.feats.push(Pf2eFeatChoice { slot, custom_name: Some(cut(&v, 120)), ..Default::default() });
        }
        Edit::Known(id) => toggle(&mut c.spells.known, &id),
        Edit::FocusSpell(id) => toggle(&mut c.spells.focus_spells, &id),
        Edit::RankUsed(rank, n) => c.spells.slots_used.insert(rank.to_string(), n),
        Edit::HeroPoints(n) => c.hero_points = n,
        Edit::FocusPoints(n) => c.focus_points = n,
        Edit::Dying(n) => c.dying = n,
        Edit::Wounded(n) => c.wounded = n,
        Edit::Shield => c.shield_raised = !c.shield_raised,
        Edit::Rest => {
            let max = f64::from(p2::max_hp(c));
            let con = p2::attribute_mods(c)[Ability::Con].max(1);
            c.base.hp.current = max.min(c.base.hp.current + f64::from(con * c.level));
            c.base.hp.temp = 0.0;
            c.spells.slots_used = Dict::new();
            c.focus_points = p2::focus_points_max(c);
            c.wounded = 0;
        }
        Edit::Refocus => c.focus_points = p2::focus_points_max(c).min(c.focus_points + 1),
        _ => {}
    }
}
