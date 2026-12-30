//! Turns an advisor recommendation into the matching rules entry and, where it makes sense, an action that adds it to
//! the character (`recommend.ts`). The action's `apply` is [`apply`].

use serde::{Deserialize, Serialize};

use super::data;
use super::dnd5e as d5;
use super::formats::match_by_name;
use super::formats::util::Entry;
use super::pf2e as p2;
use super::types::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recommendation {
    pub kind: String,
    pub name: String,
    pub why: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RecDetails {
    pub title: String,
    /// One line of key facts (level, school, damage, price …).
    pub meta: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RecAction {
    /// `add-spell`, `add-item`, `add-feat` or `add-note`.
    pub label: &'static str,
    /// Already on the sheet: the UI shows "Added" instead of the button.
    pub done: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResolvedRec {
    pub rec: Recommendation,
    pub details: Option<RecDetails>,
    pub action: Option<RecAction>,
}

/// What pressing the action does.
enum Act {
    Note(&'static str),
    Spell5e(&'static str),
    Feat5e(&'static Dnd5eFeat),
    Item { id: &'static str, name: &'static str, weight: Option<f64>, bulk: Option<f64> },
    CustomItem,
    SpellPf { id: &'static str, focus: bool },
    FeatPf(&'static str),
}

fn lower_is(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn act(label: &'static str, done: bool, act: Act) -> Option<(RecAction, Act)> {
    Some((RecAction { label, done }, act))
}

fn note(rec: &Recommendation, kind: &'static str, c: &Character) -> Option<(RecAction, Act)> {
    act("add-note", c.custom.iter().any(|e| lower_is(&e.name, &rec.name)), Act::Note(kind))
}

fn custom_item(rec: &Recommendation, c: &Character) -> Option<(RecAction, Act)> {
    act("add-item", c.inventory.iter().any(|i| lower_is(&i.name, &rec.name)), Act::CustomItem)
}

fn details(title: &str, meta: String, text: String) -> Option<RecDetails> {
    Some(RecDetails { title: title.to_owned(), meta, text })
}

type Found = (Option<RecDetails>, Option<(RecAction, Act)>);

fn joined(parts: &[&str], by: &str) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(by)
}

fn texts(list: &[kit::data::Text], by: &str) -> String {
    list.iter().map(|t| t.0).collect::<Vec<_>>().join(by)
}

fn abilities(list: &[Ability]) -> String {
    list.iter().map(|a| a.word()).collect::<Vec<_>>().join("/").to_uppercase()
}

fn early(features: &[LevelFeature]) -> String {
    levels(features.iter().filter(|f| f.level <= 3))
}

fn levels<'a>(features: impl Iterator<Item = &'a LevelFeature>) -> String {
    features.map(|f| format!("{} ({}): {}", f.name, f.level, f.text)).collect::<Vec<_>>().join("\n")
}

fn weight(w: f64) -> String {
    super::formats::util::number(w)
}

fn resolve_5e(rec: &Recommendation, sheet: &Character, c: &Dnd5eCharacter) -> Found {
    let d = data::dnd5e();
    let kind = rec.kind.as_str();
    let name = rec.name.as_str();
    let is = |kinds: &[&str]| kind == "other" || kinds.contains(&kind);
    if is(&["spell"]) {
        if let Some(s) = match_by_name(&d.spells, name) {
            let level = if s.level == 0 { "Cantrip".to_owned() } else { format!("Level {}", s.level) };
            let meta = format!(
                "{level} {} · {} · {} · {}{}{} · {}",
                s.school,
                s.casting_time,
                s.range,
                s.duration,
                if s.concentration { " · Concentration" } else { "" },
                if s.ritual { " · Ritual" } else { "" },
                texts(&s.classes, ", ")
            );
            let higher = s.higher.filter(|h| !h.is_empty()).map(|h| format!("\n\n{h}")).unwrap_or_default();
            let has = c.spells.prepared.iter().any(|x| x == &*s.id);
            return (
                details(&s.name, meta, format!("{}{higher}", s.text)),
                act("add-spell", has, Act::Spell5e(s.id.0)),
            );
        }
        if kind == "spell" {
            return (None, note(rec, "Spell", sheet));
        }
    }
    if is(&["feat"]) {
        if let Some(f) = match_by_name(&d.feats, name) {
            let has = d5::all_feats(c).iter().any(|x| x.0.id == f.id);
            let needs = f.prerequisite.filter(|p| !p.is_empty()).map(|p| format!(" · {p}")).unwrap_or_default();
            return (
                details(&f.name, format!("{} feat{needs}", f.category), f.text.to_string()),
                act("add-feat", has, Act::Feat5e(f)),
            );
        }
        if kind == "feat" {
            return (None, note(rec, "Feat", sheet));
        }
    }
    if is(&["item", "weapon", "armor"]) {
        let w = match_by_name(&d.weapons, name);
        let a = if w.is_none() { match_by_name(&d.armor, name) } else { None };
        let g = if w.is_none() && a.is_none() { match_by_name(&d.gear, name) } else { None };
        let found = if let Some(w) = w {
            let range = w.range.filter(|r| !r.is_empty()).map(|r| format!("Range {r}")).unwrap_or_default();
            let versatile = w.versatile.filter(|r| !r.is_empty()).map(|r| format!("Versatile {r}")).unwrap_or_default();
            let meta = format!(
                "{} {} weapon · {} {} · mastery {} · {}",
                w.category, w.kind, w.damage, w.damage_type, w.mastery, w.cost
            );
            let text = joined(&[&texts(&w.properties, ", "), &range, &versatile], " · ");
            Some((details(&w.name, meta, text), w.id.0, w.name.0, w.weight))
        } else if let Some(a) = a {
            let dex = match a.dex_cap {
                None => " + Dex".to_owned(),
                Some(0) => String::new(),
                Some(cap) => format!(" + Dex (max {cap})"),
            };
            let meta = format!("{} · AC {}{dex} · {}", a.category, a.ac, a.cost);
            let strength = a.strength.filter(|s| *s != 0).map(|s| format!("Strength {s}. ")).unwrap_or_default();
            let stealth = if a.stealth_disadvantage { "Disadvantage on Stealth. " } else { "" };
            let text = format!("{strength}{stealth}{} lb.", weight(a.weight));
            Some((details(&a.name, meta, text), a.id.0, a.name.0, a.weight))
        } else {
            g.map(|g| {
                let meta = format!("{} · {} lb", g.cost, weight(g.weight));
                (details(&g.name, meta, g.text.map_or("", |t| t.0).to_owned()), g.id.0, g.name.0, g.weight)
            })
        };
        if let Some((details, id, name, weight)) = found {
            let done = c.base.inventory.iter().any(|i| i.ref_id.as_deref() == Some(id));
            return (details, act("add-item", done, Act::Item { id, name, weight: Some(weight), bulk: None }));
        }
        if kind != "other" {
            return (None, custom_item(rec, sheet));
        }
    }
    if is(&["class"])
        && let Some(k) = match_by_name(&d.classes, name)
    {
        let saves = abilities(&k.saves);
        let meta = format!("d{} · primary {} · saves {saves}", k.hit_die, abilities(&k.primary_ability));
        return (details(&k.name, meta, early(&k.features)), None);
    }
    if is(&["subclass"]) {
        for k in &d.classes {
            if let Some(sub) = match_by_name(&k.subclasses, name) {
                let text = format!("{}\n\n{}", sub.summary, levels(sub.features.iter()));
                return (details(&sub.name, format!("{} subclass", k.name), text), None);
            }
        }
    }
    if is(&["species", "ancestry"])
        && let Some(sp) = match_by_name(&d.species, name)
    {
        let dark = sp.darkvision.filter(|v| *v != 0).map(|v| format!(" · darkvision {v} ft")).unwrap_or_default();
        let meta = format!("{} · speed {} ft{dark}", texts(&sp.sizes, " or "), sp.speed);
        let text = sp.traits.iter().map(|t| format!("{}: {}", t.name, t.text)).collect::<Vec<_>>().join("\n");
        return (details(&sp.name, meta, text), None);
    }
    if is(&["background"])
        && let Some(bg) = match_by_name(&d.backgrounds, name)
    {
        let meta = format!("{} · {}", abilities(&bg.abilities), texts(&bg.skills, ", "));
        let feat = d5::feat_by_id(Some(&bg.feat_id)).map_or(bg.feat_id.0, |f| f.name.0);
        let text = format!("Origin feat: {feat}. Tool: {}. {}", bg.tool, bg.equipment);
        return (details(&bg.name, meta, text), None);
    }
    (None, None)
}

fn resolve_pf(rec: &Recommendation, sheet: &Character, c: &Pf2eCharacter) -> Found {
    let d = data::pf2e();
    let kind = rec.kind.as_str();
    let name = rec.name.as_str();
    let is = |kinds: &[&str]| kind == "other" || kinds.contains(&kind);
    if is(&["spell"]) {
        if let Some(s) = match_by_name(&d.spells, name) {
            let focus = s.focus == Some(true);
            let rank = if s.rank == 0 { "Cantrip".to_owned() } else { format!("Rank {}", s.rank) };
            let meta = format!(
                "{}{rank} · {} · {} · {}",
                if focus { "Focus " } else { "" },
                s.actions,
                texts(&s.traditions, ", "),
                texts(&s.traits, ", ")
            );
            let part = |label: &str, v: Option<kit::data::Text>| {
                v.filter(|t| !t.is_empty()).map(|t| format!("{label} {t}")).unwrap_or_default()
            };
            let facts = [
                part("Range", s.range),
                part("Area", s.area),
                part("Targets", s.targets),
                part("Defense", s.defense),
                part("Duration", s.duration),
            ];
            let facts = joined(&facts.each_ref().map(String::as_str), " · ");
            let text = joined(&[&facts, &s.text, s.heightened.map_or("", |t| t.0)], "\n\n");
            let list = if focus { &c.spells.focus_spells } else { &c.spells.known };
            let done = list.iter().any(|x| x == &*s.id);
            return (details(&s.name, meta, text), act("add-spell", done, Act::SpellPf { id: s.id.0, focus }));
        }
        if kind == "spell" {
            return (None, note(rec, "Spell", sheet));
        }
    }
    if is(&["feat", "archetype"]) {
        if let Some(f) = match_by_name(&d.feats, name) {
            let actions = f.actions.filter(|a| !a.is_empty()).map(|a| format!(" · [{a}]")).unwrap_or_default();
            let traits = if f.traits.is_empty() { String::new() } else { format!(" · {}", texts(&f.traits, ", ")) };
            let needs = f
                .prerequisites
                .filter(|p| !p.is_empty())
                .map(|p| format!("Prerequisites: {p}\n\n"))
                .unwrap_or_default();
            let done = p2::has_feat(c, &f.id);
            return (
                details(&f.name, format!("{} feat {}{actions}{traits}", f.kind, f.level), format!("{needs}{}", f.text)),
                act("add-feat", done, Act::FeatPf(f.id.0)),
            );
        }
        if kind != "other" {
            return (None, note(rec, if kind == "archetype" { "Archetype" } else { "Feat" }, sheet));
        }
    }
    if is(&["item", "weapon", "armor"]) {
        let w = match_by_name(&d.weapons, name);
        let a = if w.is_none() { match_by_name(&d.armor, name) } else { None };
        let g = if w.is_none() && a.is_none() { match_by_name(&d.gear, name) } else { None };
        let bulk = |b: f64| {
            if b == 0.0 {
                "—".to_owned()
            } else if b < 1.0 {
                "L".to_owned()
            } else {
                weight(b)
            }
        };
        let found = if let Some(w) = w {
            let meta =
                format!("{} {} · {} {} · {} · {}", w.category, w.kind, w.damage, w.damage_type, w.group, w.price);
            let range = w.range.filter(|r| *r != 0).map(|r| format!(" · range {r} ft")).unwrap_or_default();
            let text = format!("{} · hands {}{range} · bulk {}", texts(&w.traits, ", "), w.hands, bulk(w.bulk));
            Some((details(&w.name, meta, text), w.id.0, w.name.0, w.bulk))
        } else if let Some(a) = a {
            let cap = a.dex_cap.map(|c| format!(" · Dex cap {c}")).unwrap_or_default();
            let meta = format!("{} · +{} AC{cap} · {}", a.category, a.ac_bonus, a.price);
            let strength = a.strength.map(|s| format!("Str +{s} · ")).unwrap_or_default();
            let text = format!(
                "{strength}check {} · speed {} · {} · bulk {}",
                a.check_penalty,
                a.speed_penalty,
                texts(&a.traits, ", "),
                bulk(a.bulk)
            );
            Some((details(&a.name, meta, text), a.id.0, a.name.0, a.bulk))
        } else {
            g.map(|g| {
                let meta = format!("{} · bulk {}", g.price, bulk(g.bulk));
                (details(&g.name, meta, g.text.map_or("", |t| t.0).to_owned()), g.id.0, g.name.0, g.bulk)
            })
        };
        if let Some((details, id, name, bulk)) = found {
            let done = c.base.inventory.iter().any(|i| i.ref_id.as_deref() == Some(id));
            return (details, act("add-item", done, Act::Item { id, name, weight: None, bulk: Some(bulk) }));
        }
        if kind != "other" {
            return (None, custom_item(rec, sheet));
        }
    }
    if is(&["class"])
        && let Some(k) = match_by_name(&d.classes, name)
    {
        let meta = format!("{} + Con HP per level · key {}", k.hp, abilities(&k.key_ability));
        return (details(&k.name, meta, early(&k.features)), None);
    }
    if is(&["ancestry", "species"])
        && let Some(a) = match_by_name(&d.ancestries, name)
    {
        let senses = a.senses.filter(|s| !s.is_empty()).map(|s| format!(" · {s}")).unwrap_or_default();
        let meta = format!("{} HP · {} · {} ft{senses}", a.hp, a.size, a.speed);
        let text = a.features.iter().map(|f| format!("{}: {}", f.name, f.text)).collect::<Vec<_>>().join("\n");
        return (details(&a.name, meta, text), None);
    }
    if is(&["heritage"]) {
        let all: Vec<(&Pf2eHeritage, &str)> = d
            .ancestries
            .iter()
            .flat_map(|a| a.heritages.iter().map(|h| (h, a.name.0)))
            .chain(d.versatile_heritages.iter().map(|h| (h, "Versatile")))
            .collect();
        struct Of<'a>(&'a Pf2eHeritage, &'a str);
        impl Entry for Of<'_> {
            fn id(&self) -> &str {
                &self.0.id
            }
            fn name(&self) -> &str {
                &self.0.name
            }
        }
        let all: Vec<Of> = all.into_iter().map(|(h, of)| Of(h, of)).collect();
        if let Some(h) = match_by_name(&all, name) {
            return (details(&h.0.name, format!("{} heritage", h.1), h.0.text.to_string()), None);
        }
    }
    if is(&["subclass"]) {
        for k in &d.classes {
            if let Some(sub) = match_by_name(&k.subclasses, name) {
                let label = k.subclass_label.map_or("option", |t| t.0);
                return (details(&sub.name, format!("{} {label}", k.name), sub.text.to_string()), None);
            }
        }
    }
    if is(&["background"])
        && let Some(bg) = match_by_name(&d.backgrounds, name)
    {
        let meta = format!("{} · {}", texts(&bg.skills, ", "), bg.lore);
        return (details(&bg.name, meta, bg.text.to_string()), None);
    }
    (None, None)
}

fn found(rec: &Recommendation, c: &Character) -> Found {
    match c {
        Character::Dnd5e(own) => resolve_5e(rec, c, own),
        Character::Pf2e(own) => resolve_pf(rec, c, own),
    }
}

pub fn resolve_recommendation(rec: &Recommendation, c: &Character) -> ResolvedRec {
    let (details, action) = found(rec, c);
    ResolvedRec { rec: rec.clone(), details, action: action.map(|a| a.0) }
}

fn add_note(x: &mut Character, rec: &Recommendation, kind: &str, env: &mut dyn Env) {
    if x.custom.iter().any(|e| lower_is(&e.name, &rec.name)) {
        return;
    }
    let id = env.new_id();
    x.base_mut().custom.push(CustomEntry {
        id,
        name: rec.name.clone(),
        text: rec.why.clone(),
        kind: Some(kind.to_owned()),
        extra: Vec::new(),
    });
}

/// `action.apply(c)`: the character with the recommendation added; the same one where there is nothing to do.
pub fn apply(rec: &Recommendation, c: &Character, env: &mut dyn Env) -> Character {
    let mut x = c.clone();
    let Some((_, action)) = found(rec, c).1 else { return x };
    match (action, &mut x) {
        (Act::Note(kind), _) => add_note(&mut x, rec, kind, env),
        (Act::CustomItem, _) => {
            if !x.inventory.iter().any(|i| lower_is(&i.name, &rec.name)) {
                let id = env.new_id();
                x.base_mut().inventory.push(InventoryItem {
                    id,
                    name: rec.name.clone(),
                    quantity: 1.0,
                    notes: Some(rec.why.clone()),
                    ..Default::default()
                });
            }
        }
        (Act::Item { id: ref_id, name, weight, bulk }, _) => {
            if !x.inventory.iter().any(|i| i.ref_id.as_deref() == Some(ref_id)) {
                let id = env.new_id();
                x.base_mut().inventory.push(InventoryItem {
                    id,
                    name: name.to_owned(),
                    quantity: 1.0,
                    ref_id: Some(ref_id.to_owned()),
                    weight,
                    bulk,
                    ..Default::default()
                });
            }
        }
        (Act::Spell5e(id), Character::Dnd5e(x)) => {
            if !x.spells.prepared.iter().any(|s| s == id) {
                x.spells.prepared.push(id.to_owned());
                if !x.spells.known.iter().any(|s| s == id) {
                    x.spells.known.push(id.to_owned());
                }
            }
        }
        (Act::Feat5e(f), Character::Dnd5e(own)) => {
            if &*f.category == "fighting-style" {
                let open = own
                    .classes
                    .iter()
                    .map(|k| format!("{}:fighting-style", k.class_id))
                    .find(|key| !own.choices.contains(key));
                if let Some(key) = open {
                    own.own.choices.insert(key, f.id.to_string());
                    return x;
                }
            }
            let free = d5::asi_slots(own).into_iter().find(|slot| !own.asi.iter().any(|a| &a.slot == slot));
            match free {
                Some(slot) if &*f.category != "origin" => own.own.asi.push(Dnd5eAsiChoice {
                    slot,
                    kind: "feat".to_owned(),
                    feat_id: Some(f.id.to_string()),
                    feat_abilities: Some(Vec::new()),
                    ..Default::default()
                }),
                _ => add_note(&mut x, rec, "Feat", env),
            }
        }
        (Act::SpellPf { id, focus }, Character::Pf2e(x)) => {
            let list = if focus { &mut x.own.spells.focus_spells } else { &mut x.own.spells.known };
            if !list.iter().any(|s| s == id) {
                list.push(id.to_owned());
            }
        }
        (Act::FeatPf(id), Character::Pf2e(own)) => {
            let set = |s: &Option<String>| s.as_deref().is_some_and(|s| !s.is_empty());
            let slot = p2::feat_slots(own, own.level).into_iter().find(|s| {
                !own.feats.iter().any(|y| y.slot == s.slot && (set(&y.feat_id) || set(&y.custom_name)))
                    && p2::eligible_feats(own, s).iter().any(|e| &*e.id == id)
            });
            match slot {
                Some(slot) => {
                    own.own.feats.retain(|y| y.slot != slot.slot);
                    own.own.feats.push(Pf2eFeatChoice {
                        slot: slot.slot,
                        feat_id: Some(id.to_owned()),
                        ..Default::default()
                    });
                }
                None => add_note(&mut x, rec, "Feat", env),
            }
        }
        _ => {}
    }
    x
}
