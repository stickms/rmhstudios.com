//! D&D 5e (2024 / SRD 5.2) derived statistics (`dnd5e/rules.ts`, `dnd5e/skills.ts`).

use serde::Serialize;

use super::data;
use super::types::*;

/// `(id, name, ability)`.
pub const DND5E_SKILLS: [(&str, &str, Ability); 18] = [
    ("acrobatics", "Acrobatics", Ability::Dex),
    ("animal-handling", "Animal Handling", Ability::Wis),
    ("arcana", "Arcana", Ability::Int),
    ("athletics", "Athletics", Ability::Str),
    ("deception", "Deception", Ability::Cha),
    ("history", "History", Ability::Int),
    ("insight", "Insight", Ability::Wis),
    ("intimidation", "Intimidation", Ability::Cha),
    ("investigation", "Investigation", Ability::Int),
    ("medicine", "Medicine", Ability::Wis),
    ("nature", "Nature", Ability::Int),
    ("perception", "Perception", Ability::Wis),
    ("performance", "Performance", Ability::Cha),
    ("persuasion", "Persuasion", Ability::Cha),
    ("religion", "Religion", Ability::Int),
    ("sleight-of-hand", "Sleight of Hand", Ability::Dex),
    ("stealth", "Stealth", Ability::Dex),
    ("survival", "Survival", Ability::Wis),
];

pub const STANDARD_ARRAY: [i32; 6] = [15, 14, 13, 12, 10, 8];
pub const POINT_BUY_BUDGET: i32 = 27;

/// XP thresholds for levels 1–20.
pub const XP_FOR_LEVEL: [i32; 20] = [
    0, 300, 900, 2700, 6500, 14000, 23000, 34000, 48000, 64000, 85000, 100000, 120000, 140000, 165000, 195000, 225000,
    265000, 305000, 355000,
];

pub fn point_buy_cost(scores: &Scores) -> Option<i32> {
    let mut total = 0;
    for a in ABILITIES {
        let score = scores[a];
        total += match score {
            8..=13 => score - 8,
            14 => 7,
            15 => 9,
            _ => return None,
        };
    }
    Some(total)
}

pub fn ability_mod(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

pub fn signed(n: i32) -> String {
    if n >= 0 { format!("+{n}") } else { n.to_string() }
}

pub fn total_level(c: &Dnd5eCharacter) -> i32 {
    c.classes.iter().map(|k| k.level).sum::<i32>().max(1)
}

pub fn proficiency_bonus(level: i32) -> i32 {
    2 + (level.max(1) - 1) / 4
}

pub fn class_of(id: &str) -> Option<&'static Dnd5eClass> {
    data::dnd5e().classes.0.iter().find(|k| &*k.id == id)
}

pub fn species_of(id: &str) -> Option<&'static Dnd5eSpecies> {
    data::dnd5e().species.0.iter().find(|k| &*k.id == id)
}

pub fn background_of(id: &str) -> Option<&'static Dnd5eBackground> {
    data::dnd5e().backgrounds.0.iter().find(|k| &*k.id == id)
}

pub fn spell_by_id(id: &str) -> Option<&'static Dnd5eSpell> {
    data::dnd5e().spells.0.iter().find(|k| &*k.id == id)
}

pub fn armor_by_id(id: Option<&str>) -> Option<&'static Dnd5eArmor> {
    let id = id?;
    data::dnd5e().armor.0.iter().find(|k| &*k.id == id)
}

pub fn weapon_by_id(id: Option<&str>) -> Option<&'static Dnd5eWeapon> {
    let id = id?;
    data::dnd5e().weapons.0.iter().find(|k| &*k.id == id)
}

pub fn feat_by_id(id: Option<&str>) -> Option<&'static Dnd5eFeat> {
    let id = id?;
    data::dnd5e().feats.0.iter().find(|f| &*f.id == id)
}

/// Every feat the character has, with the slot it came from.
pub fn all_feats(c: &Dnd5eCharacter) -> Vec<(&'static Dnd5eFeat, String)> {
    let mut out = Vec::new();
    for id in &c.origin_feats {
        if let Some(f) = feat_by_id(Some(id)) {
            out.push((f, "Origin".to_owned()));
        }
    }
    for choice in &c.asi {
        if choice.kind != "feat" {
            continue;
        }
        if let Some(f) = feat_by_id(choice.feat_id.as_deref()) {
            out.push((f, choice.slot.clone()));
        }
    }
    for (key, value) in c.choices.iter() {
        if !key.ends_with(":fighting-style") {
            continue;
        }
        if let Some(f) = feat_by_id(Some(value)) {
            out.push((f, "Fighting Style".to_owned()));
        }
    }
    out
}

pub fn has_feat(c: &Dnd5eCharacter, id: &str) -> bool {
    all_feats(c).iter().any(|(f, _)| &*f.id == id)
}

/// Final ability scores: base + background + ASIs + feat increases, capped (20, or 30 for Epic Boons).
pub fn ability_scores(c: &Dnd5eCharacter) -> Scores {
    let mut out = c.base_abilities.clone();
    for &a in &c.background_increases {
        out[a] += 1;
    }
    let mut capped = |a: Ability, cap: i32| {
        if out[a] < cap {
            out[a] += 1;
        }
    };
    for choice in &c.asi {
        if choice.kind == "asi" {
            for &a in choice.abilities.iter().flatten() {
                capped(a, 20);
            }
        } else {
            let f = feat_by_id(choice.feat_id.as_deref());
            let cap = if f.is_some_and(|f| &*f.category == "epic-boon") { 30 } else { 20 };
            for &a in choice.feat_abilities.iter().flatten() {
                capped(a, cap);
            }
        }
    }
    out
}

pub fn class_level(c: &Dnd5eCharacter, class_id: &str) -> i32 {
    c.classes.iter().find(|k| k.class_id == class_id).map_or(0, |k| k.level)
}

fn add<T: PartialEq>(set: &mut Vec<T>, one: T) {
    if !set.contains(&one) {
        set.push(one);
    }
}

pub fn save_proficiencies(c: &Dnd5eCharacter) -> Vec<Ability> {
    let k = c.classes.first().and_then(|first| class_of(&first.class_id));
    let mut saves = Vec::new();
    for &a in k.iter().flat_map(|k| k.saves.0) {
        add(&mut saves, a);
    }
    for choice in &c.asi {
        if choice.kind == "feat" && choice.feat_id.as_deref() == Some("resilient") {
            for &a in choice.feat_abilities.iter().flatten() {
                add(&mut saves, a);
            }
        }
    }
    if class_level(c, "monk") >= 14 {
        for a in ABILITIES {
            add(&mut saves, a);
        }
    }
    saves
}

#[derive(Clone, Debug, Serialize)]
pub struct SkillLine {
    pub id: &'static str,
    pub name: &'static str,
    pub ability: Ability,
    pub proficient: bool,
    pub expertise: bool,
    pub bonus: i32,
}

pub fn skill_lines(c: &Dnd5eCharacter) -> Vec<SkillLine> {
    let scores = ability_scores(c);
    let pb = proficiency_bonus(total_level(c));
    let jack = class_level(c, "bard") >= 2;
    DND5E_SKILLS
        .iter()
        .map(|&(id, name, ability)| {
            let proficient = c.skills.iter().any(|s| s == id);
            let expertise = proficient && c.expertise.iter().any(|s| s == id);
            let prof = if expertise {
                pb * 2
            } else if proficient {
                pb
            } else if jack {
                pb / 2
            } else {
                0
            };
            SkillLine { id, name, ability, proficient, expertise, bonus: ability_mod(scores[ability]) + prof }
        })
        .collect()
}

/// Average HP per level for a hit die (2024: die/2 + 1).
pub fn hit_die_average(die: i32) -> i32 {
    die / 2 + 1
}

pub fn max_hp(c: &Dnd5eCharacter) -> i32 {
    let con = ability_mod(ability_scores(c).con);
    let mut hp = 0;
    for (index, k) in c.classes.iter().enumerate() {
        let die = class_of(&k.class_id).map_or(8, |k| k.hit_die);
        for lvl in 1..=k.level {
            let first = index == 0 && lvl == 1;
            let roll_index = if index == 0 { lvl - 2 } else { lvl - 1 };
            let roll = if first {
                die
            } else {
                usize::try_from(roll_index)
                    .ok()
                    .and_then(|i| k.hp_rolls.get(i).copied().flatten())
                    .unwrap_or_else(|| hit_die_average(die))
            };
            hp += (roll + con).max(1);
        }
    }
    let level = total_level(c);
    if c.species_id == "dwarf" {
        hp += level;
    }
    if has_feat(c, "tough") {
        hp += level * 2;
    }
    if let Some(sorc) = c.classes.iter().find(|k| k.class_id == "sorcerer")
        && sorc.subclass_id.as_deref() == Some("draconic-sorcery")
        && sorc.level >= 3
    {
        hp += sorc.level;
    }
    hp.max(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct HitDice {
    pub die: i32,
    pub count: i32,
}

pub fn hit_dice(c: &Dnd5eCharacter) -> Vec<HitDice> {
    let mut pool: Vec<HitDice> = Vec::new();
    for k in &c.classes {
        let die = class_of(&k.class_id).map_or(8, |k| k.hit_die);
        match pool.iter_mut().find(|p| p.die == die) {
            Some(p) => p.count += k.level,
            None => pool.push(HitDice { die, count: k.level }),
        }
    }
    pool.sort_by_key(|p| -p.die);
    pool
}

#[derive(Clone, Debug, Serialize)]
pub struct ArmorClassBreakdown {
    pub value: i32,
    pub formula: String,
}

pub fn armor_class(c: &Dnd5eCharacter) -> ArmorClassBreakdown {
    let s = ability_scores(c);
    let dex = ability_mod(s.dex);
    let armor = armor_by_id(c.armor_id.as_deref());
    let shield = if c.shield {
        data::dnd5e().armor.0.iter().find(|a| &*a.category == "shield").map_or(2, |a| a.ac)
    } else {
        0
    };
    let mut candidates = Vec::new();
    if let Some(armor) = armor.filter(|a| &*a.category != "shield") {
        let d = armor.dex_cap.map_or(dex, |cap| dex.min(cap));
        let defense = i32::from(has_feat(c, "defense"));
        let mut formula = format!("{} {}", armor.name, armor.ac);
        if d != 0 {
            formula += &format!(" {} Dex", signed(d));
        }
        if defense != 0 {
            formula += " +1 Defense";
        }
        candidates.push(ArmorClassBreakdown { value: armor.ac + d + defense, formula });
    } else {
        candidates.push(ArmorClassBreakdown { value: 10 + dex, formula: format!("10 {} Dex", signed(dex)) });
        if class_level(c, "barbarian") >= 1 {
            let con = ability_mod(s.con);
            candidates.push(ArmorClassBreakdown {
                value: 10 + dex + con,
                formula: format!("Unarmored Defense 10 {} Dex {} Con", signed(dex), signed(con)),
            });
        }
        if class_level(c, "monk") >= 1 && !c.shield {
            let wis = ability_mod(s.wis);
            candidates.push(ArmorClassBreakdown {
                value: 10 + dex + wis,
                formula: format!("Unarmored Defense 10 {} Dex {} Wis", signed(dex), signed(wis)),
            });
        }
        let sorc = c.classes.iter().find(|k| k.class_id == "sorcerer");
        if sorc.is_some_and(|k| k.subclass_id.as_deref() == Some("draconic-sorcery") && k.level >= 3) {
            let cha = ability_mod(s.cha);
            candidates.push(ArmorClassBreakdown {
                value: 10 + dex + cha,
                formula: format!("Draconic Resilience 10 {} Dex {} Cha", signed(dex), signed(cha)),
            });
        }
    }
    let mut best = candidates.remove(0);
    for b in candidates {
        if b.value > best.value {
            best = b;
        }
    }
    if shield != 0 {
        best = ArmorClassBreakdown { value: best.value + shield, formula: format!("{} +{shield} Shield", best.formula) };
    }
    best
}

pub fn speed(c: &Dnd5eCharacter) -> i32 {
    let mut feet = species_of(&c.species_id).map_or(30, |s| s.speed);
    let armor = armor_by_id(c.armor_id.as_deref());
    if let Some(needs) = armor.and_then(|a| a.strength)
        && needs != 0
        && ability_scores(c).str < needs
    {
        feet -= 10;
    }
    let monk = class_level(c, "monk");
    if monk >= 2 && armor.is_none() && !c.shield {
        feet += match monk {
            18.. => 30,
            14.. => 25,
            10.. => 20,
            6.. => 15,
            _ => 10,
        };
    }
    if class_level(c, "barbarian") >= 5 && armor.is_none_or(|a| &*a.category != "heavy") {
        feet += 10;
    }
    if has_feat(c, "speedy") {
        feet += 10;
    }
    feet
}

pub fn initiative(c: &Dnd5eCharacter) -> i32 {
    let dex = ability_mod(ability_scores(c).dex);
    dex + if has_feat(c, "alert") { proficiency_bonus(total_level(c)) } else { 0 }
}

// ── Spellcasting ────────────────────────────────────────────────────────────────────────────────────────────────────

const SLOTS: [&[i32]; 20] = [
    &[2],
    &[3],
    &[4, 2],
    &[4, 3],
    &[4, 3, 2],
    &[4, 3, 3],
    &[4, 3, 3, 1],
    &[4, 3, 3, 2],
    &[4, 3, 3, 3, 1],
    &[4, 3, 3, 3, 2],
    &[4, 3, 3, 3, 2, 1],
    &[4, 3, 3, 3, 2, 1],
    &[4, 3, 3, 3, 2, 1, 1],
    &[4, 3, 3, 3, 2, 1, 1],
    &[4, 3, 3, 3, 2, 1, 1, 1],
    &[4, 3, 3, 3, 2, 1, 1, 1],
    &[4, 3, 3, 3, 2, 1, 1, 1, 1],
    &[4, 3, 3, 3, 3, 1, 1, 1, 1],
    &[4, 3, 3, 3, 3, 2, 1, 1, 1],
    &[4, 3, 3, 3, 3, 2, 2, 1, 1],
];

/// Warlock Pact Magic: (slots, slot level) by warlock level.
const PACT: [(i32, i32); 20] = [
    (1, 1),
    (2, 1),
    (2, 2),
    (2, 2),
    (2, 3),
    (2, 3),
    (2, 4),
    (2, 4),
    (2, 5),
    (2, 5),
    (3, 5),
    (3, 5),
    (3, 5),
    (3, 5),
    (3, 5),
    (3, 5),
    (4, 5),
    (4, 5),
    (4, 5),
    (4, 5),
];

#[derive(Clone, Debug)]
pub struct CasterEntry {
    pub class_id: String,
    pub name: String,
    pub level: i32,
    pub casting: &'static Dnd5eSpellcasting,
    pub ability: Ability,
    pub save_dc: i32,
    pub attack: i32,
    pub cantrips: i32,
    pub prepared: i32,
}

fn casting_for(class_id: &str, subclass_id: Option<&str>) -> Option<&'static Dnd5eSpellcasting> {
    let k = class_of(class_id)?;
    if let Some(casting) = &k.spellcasting {
        return Some(casting);
    }
    k.subclasses.0.iter().find(|s| Some(&*s.id) == subclass_id)?.spellcasting.as_ref()
}

fn at(list: &[i32], index: i32) -> i32 {
    usize::try_from(index).ok().and_then(|i| list.get(i).copied()).unwrap_or(0)
}

pub fn casters(c: &Dnd5eCharacter) -> Vec<CasterEntry> {
    let scores = ability_scores(c);
    let pb = proficiency_bonus(total_level(c));
    let mut out = Vec::new();
    for k in &c.classes {
        let Some(casting) = casting_for(&k.class_id, k.subclass_id.as_deref()) else { continue };
        let modifier = ability_mod(scores[casting.ability]);
        let idx = (k.level - 1).min(19);
        out.push(CasterEntry {
            class_id: k.class_id.clone(),
            name: class_of(&k.class_id).map_or_else(|| k.class_id.clone(), |k| k.name.to_string()),
            level: k.level,
            casting,
            ability: casting.ability,
            save_dc: 8 + pb + modifier,
            attack: pb + modifier,
            cantrips: at(&casting.cantrips, idx),
            prepared: at(&casting.prepared, idx),
        });
    }
    out
}

/// Shared spell slots (not Pact Magic), index = spell level - 1.
pub fn spell_slots(c: &Dnd5eCharacter) -> Vec<i32> {
    let (mut caster, mut half) = (0, 0);
    for k in &c.classes {
        let Some(casting) = casting_for(&k.class_id, k.subclass_id.as_deref()) else { continue };
        match &*casting.progression {
            "full" => caster += k.level,
            "half" => half += k.level,
            "third" => caster += k.level / 3,
            _ => {}
        }
    }
    caster += (half + 1) / 2;
    if caster <= 0 {
        return Vec::new();
    }
    SLOTS[caster.min(20) as usize - 1].to_vec()
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct PactSlots {
    pub slots: i32,
    pub level: i32,
}

pub fn pact_slots(c: &Dnd5eCharacter) -> Option<PactSlots> {
    let w = class_level(c, "warlock");
    if w == 0 {
        return None;
    }
    let (slots, level) = usize::try_from(w.min(20) - 1).ok().and_then(|i| PACT.get(i).copied()).unwrap_or((1, 1));
    Some(PactSlots { slots, level })
}

pub fn max_spell_level(c: &Dnd5eCharacter) -> i32 {
    (spell_slots(c).len() as i32).max(pact_slots(c).map_or(0, |p| p.level))
}

/// Spell ids always prepared by subclass features at the current level.
pub fn always_prepared_spells(c: &Dnd5eCharacter) -> Vec<String> {
    let mut out = Vec::new();
    for k in &c.classes {
        let sub = class_of(&k.class_id)
            .and_then(|klass| klass.subclasses.0.iter().find(|s| Some(&*s.id) == k.subclass_id.as_deref()));
        for row in sub.iter().flat_map(|s| s.always_prepared.0) {
            if row.level <= k.level {
                for s in row.spells.0 {
                    add(&mut out, s.to_string());
                }
            }
        }
    }
    out
}

// ── Attacks ─────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttackLine {
    pub name: String,
    pub to_hit: i32,
    pub damage: String,
    pub notes: String,
}

fn weapon_proficient(c: &Dnd5eCharacter, w: &Dnd5eWeapon) -> bool {
    c.classes.iter().enumerate().any(|(i, k)| {
        let Some(klass) = class_of(&k.class_id) else { return false };
        let list = if i == 0 { klass.weapon_proficiencies } else { klass.multiclass.proficiencies_gained };
        list.0.iter().any(|p| {
            let p = p.to_lowercase();
            p.contains(&*w.category) || p.contains(&w.name.to_lowercase())
        })
    })
}

fn joined(parts: &[&str], by: &str) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(by)
}

pub fn attacks(c: &Dnd5eCharacter) -> Vec<AttackLine> {
    let scores = ability_scores(c);
    let str = ability_mod(scores.str);
    let dex = ability_mod(scores.dex);
    let pb = proficiency_bonus(total_level(c));
    let mut lines = Vec::new();
    let monk = class_level(c, "monk");
    let archery = has_feat(c, "archery");
    for item in &c.base.inventory {
        if !item.equipped {
            continue;
        }
        let Some(w) = weapon_by_id(item.ref_id.as_deref()) else { continue };
        let finesse = w.properties.0.iter().any(|p| p.to_lowercase().starts_with("finesse"));
        let ranged = &*w.kind == "ranged";
        let mut modifier = if ranged { dex } else if finesse { str.max(dex) } else { str };
        if monk != 0 && &*w.category == "simple" && !ranged {
            modifier = modifier.max(dex);
        }
        let prof = if weapon_proficient(c, w) { pb } else { 0 };
        let bonus = if ranged && archery { 2 } else { 0 };
        let mastery = if c.weapon_masteries.iter().any(|m| m == &*w.id) {
            format!("Mastery: {}", w.mastery)
        } else {
            String::new()
        };
        let mut damage = w.damage.to_string();
        if modifier != 0 {
            damage += &format!(" {}", signed(modifier));
        }
        damage += &format!(" {}", w.damage_type);
        if let Some(v) = w.versatile.filter(|v| !v.is_empty()) {
            damage += &format!(" ({v} two-handed)");
        }
        let properties = w.properties.0.iter().map(|p| p.0).collect::<Vec<_>>().join(", ");
        let range = w.range.filter(|r| !r.is_empty()).map(|r| format!("Range {r}")).unwrap_or_default();
        lines.push(AttackLine {
            name: if item.name.is_empty() { w.name.to_string() } else { item.name.clone() },
            to_hit: modifier + prof + bonus,
            damage,
            notes: joined(&[&properties, &range, &mastery], " · "),
        });
    }
    let die = match monk {
        0 => "",
        17.. => "1d12",
        11.. => "1d10",
        5.. => "1d8",
        _ => "1d6",
    };
    let unarmed = if monk != 0 { str.max(dex) } else { str };
    lines.push(AttackLine {
        name: "Unarmed Strike".to_owned(),
        to_hit: unarmed + pb,
        damage: if die.is_empty() {
            format!("{} Bludgeoning", (1 + str).max(0))
        } else {
            format!("{die} {} Bludgeoning", signed(unarmed))
        },
        notes: format!("Or Grapple / Shove (DC {})", 8 + pb + str),
    });
    lines
}

// ── Features and resources ──────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct FeatureLine {
    pub name: String,
    pub text: String,
    pub level: i32,
    pub source: String,
}

fn line(name: &str, text: &str, level: i32, source: &str) -> FeatureLine {
    FeatureLine { name: name.to_owned(), text: text.to_owned(), level, source: source.to_owned() }
}

pub fn features(c: &Dnd5eCharacter) -> Vec<FeatureLine> {
    let mut out = Vec::new();
    let species = species_of(&c.species_id);
    for t in species.iter().flat_map(|s| s.traits.0) {
        out.push(line(&t.name, &t.text, 1, species.map_or("", |s| s.name.0)));
    }
    if let Some(options) = species.and_then(|s| s.options.as_ref())
        && let Some(o) = options.choices.0.iter().find(|o| Some(&*o.id) == c.species_option.as_deref())
    {
        out.push(line(&o.name, &o.text, 1, &options.label));
    }
    for k in &c.classes {
        let Some(klass) = class_of(&k.class_id) else { continue };
        for f in klass.features.0 {
            if f.level <= k.level {
                out.push(line(&f.name, &f.text, f.level, &klass.name));
            }
        }
        let sub = klass.subclasses.0.iter().find(|s| Some(&*s.id) == k.subclass_id.as_deref());
        for f in sub.iter().flat_map(|s| s.features.0) {
            if f.level <= k.level {
                out.push(line(&f.name, &f.text, f.level, sub.map_or("", |s| s.name.0)));
            }
        }
        if let Some(custom) = k.custom_subclass.as_deref().filter(|s| !s.is_empty()) {
            out.push(line(
                custom,
                "Subclass from another book; see Custom entries.",
                klass.subclass_level,
                &klass.name,
            ));
        }
    }
    for (feat, source) in all_feats(c) {
        out.push(line(&feat.name, &feat.text, 1, &format!("Feat ({source})")));
    }
    out
}

#[derive(Clone, Debug, Serialize)]
pub struct ResourceLine {
    pub name: &'static str,
    pub value: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recharge: Option<&'static str>,
}

pub fn resources(c: &Dnd5eCharacter) -> Vec<ResourceLine> {
    let mut out = Vec::new();
    for k in &c.classes {
        for r in class_of(&k.class_id).iter().flat_map(|klass| klass.resources.0) {
            let Some(v) = usize::try_from((k.level - 1).min(19)).ok().and_then(|i| r.values.0.get(i)) else {
                continue;
            };
            if v.is_empty() || v.0 == "-" {
                continue;
            }
            out.push(ResourceLine {
                name: r.name.0,
                value: v.0,
                recharge: r.recharge.map(|t| t.0).filter(|t| !t.is_empty()),
            });
        }
    }
    out
}

// ── Level up ────────────────────────────────────────────────────────────────────────────────────────────────────────

pub fn meets_multiclass(c: &Dnd5eCharacter, klass: &Dnd5eClass) -> bool {
    let s = ability_scores(c);
    let ok = |k: &Dnd5eClass| {
        let mut abilities = k.multiclass.abilities.0.iter();
        if k.multiclass.any == Some(true) {
            abilities.any(|&a| s[a] >= 13)
        } else {
            abilities.all(|&a| s[a] >= 13)
        }
    };
    ok(klass) && c.classes.iter().filter_map(|k| class_of(&k.class_id)).all(ok)
}

#[derive(Clone, Debug, Serialize)]
pub struct Feature {
    pub level: i32,
    pub name: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelUpPreview {
    pub class_id: String,
    pub new_class_level: i32,
    pub new_character_level: i32,
    pub hit_die: i32,
    pub hp_average: i32,
    pub features: Vec<Feature>,
    pub subclass_choice: bool,
    pub asi: bool,
    pub epic_boon: bool,
    pub proficiency_bonus_up: bool,
    pub new_slots: Vec<i32>,
    pub cantrips_gained: i32,
    pub prepared_gained: i32,
    pub mastery_gained: i32,
}

pub fn preview_level_up(c: &Dnd5eCharacter, class_id: &str) -> Option<LevelUpPreview> {
    let klass = class_of(class_id)?;
    let current = class_level(c, class_id);
    let next = current + 1;
    if next > 20 || total_level(c) >= 20 {
        return None;
    }
    let chosen = c.classes.iter().find(|k| k.class_id == class_id).and_then(|k| k.subclass_id.as_deref());
    let sub = klass.subclasses.0.iter().find(|s| Some(&*s.id) == chosen);
    let mut after_it = c.clone();
    if current != 0 {
        for k in after_it.own.classes.iter_mut().filter(|k| k.class_id == class_id) {
            k.level = next;
        }
    } else {
        after_it.own.classes.push(Dnd5eClassLevel { class_id: class_id.to_owned(), level: 1, ..Default::default() });
    }
    let before = spell_slots(c);
    let after = spell_slots(&after_it);
    let casting = klass.spellcasting.as_ref();
    let by = |list: &[i32], lvl: i32| if lvl > 0 { at(list, lvl - 1) } else { 0 };
    let none: &[i32] = &[];
    let cantrips = casting.map_or(none, |s| s.cantrips.0);
    let prepared = casting.map_or(none, |s| s.prepared.0);
    let con = ability_mod(ability_scores(c).con);
    let at_next = |f: &&LevelFeature| f.level == next;
    Some(LevelUpPreview {
        class_id: class_id.to_owned(),
        new_class_level: next,
        new_character_level: total_level(c) + 1,
        hit_die: klass.hit_die,
        hp_average: (hit_die_average(klass.hit_die) + con).max(1),
        features: klass
            .features
            .0
            .iter()
            .filter(at_next)
            .chain(sub.iter().flat_map(|s| s.features.0.iter().filter(at_next)))
            .map(|f| Feature { level: f.level, name: f.name.0, text: f.text.0 })
            .collect(),
        subclass_choice: next == klass.subclass_level && sub.is_none(),
        asi: klass.asi_levels.contains(&next) && next != 19,
        epic_boon: next == 19 && klass.asi_levels.contains(&19),
        proficiency_bonus_up: proficiency_bonus(total_level(c) + 1) > proficiency_bonus(total_level(c)),
        new_slots: after.iter().enumerate().map(|(i, n)| n - before.get(i).copied().unwrap_or(0)).collect(),
        cantrips_gained: by(cantrips, next) - by(cantrips, current),
        prepared_gained: by(prepared, next) - by(prepared, current),
        mastery_gained: by(&klass.weapon_mastery, next) - by(&klass.weapon_mastery, current),
    })
}

/// Feats the character may take in an ASI slot at their current level.
pub fn eligible_feats(c: &Dnd5eCharacter, category: &[&str]) -> Vec<&'static Dnd5eFeat> {
    let s = ability_scores(c);
    let level = total_level(c);
    let have = all_feats(c);
    data::dnd5e()
        .feats
        .0
        .iter()
        .filter(|f| {
            if !category.contains(&&*f.category) || f.min_level.is_some_and(|min| level < min) {
                return false;
            }
            if f.repeatable != Some(true) && have.iter().any(|(h, _)| h.id == f.id) {
                return false;
            }
            // An empty record passes "every" and fails "any", as in TypeScript; the data has no empty one.
            if !f.prereq_abilities.is_empty() {
                let mut checks = f.prereq_abilities.0.iter().map(|&(a, min)| s[a] >= min);
                if f.prereq_any == Some(true) {
                    return checks.any(|x| x);
                }
                return checks.all(|x| x);
            }
            true
        })
        .collect()
}

/// ASI slots the character's class levels have earned, in order.
pub fn asi_slots(c: &Dnd5eCharacter) -> Vec<String> {
    let mut slots = Vec::new();
    for k in &c.classes {
        for &lvl in class_of(&k.class_id).iter().flat_map(|klass| klass.asi_levels.0) {
            if lvl <= k.level {
                slots.push(format!("{}:{lvl}", k.class_id));
            }
        }
    }
    slots
}

// ── Validation ──────────────────────────────────────────────────────────────────────────────────────────────────────

pub fn validate(c: &Dnd5eCharacter) -> Vec<String> {
    let mut issues: Vec<String> = Vec::new();
    let mut say = |s: String| issues.push(s);
    if c.base.name.trim().is_empty() {
        say("The character has no name.".into());
    }
    let species = species_of(&c.species_id);
    if species.is_none() {
        say("Choose a species.".into());
    }
    if let Some(options) = species.and_then(|s| s.options.as_ref())
        && c.species_option.as_deref().is_none_or(str::is_empty)
    {
        say(format!("Choose a {}.", options.label));
    }
    let bg = background_of(&c.background_id);
    if species.is_some_and(|s| s.extra_origin_feat == Some(true)) {
        let bg_feat = bg.map(|b| b.feat_id.0);
        if !c.origin_feats.iter().any(|f| Some(f.as_str()) != bg_feat) {
            say("Choose your extra Origin feat (Versatile).".into());
        }
    }
    if bg.is_none() && !c.base.custom.iter().any(|e| e.kind.as_deref() == Some("Background")) {
        say("Choose a background.".into());
    }
    if c.classes.is_empty() {
        say("Choose a class.".into());
    }
    if c.ability_method == "pointbuy" {
        match point_buy_cost(&c.base_abilities) {
            None => say("Point buy scores must be between 8 and 15.".into()),
            Some(cost) if cost > POINT_BUY_BUDGET => {
                say(format!("Point buy spends {cost} of {POINT_BUY_BUDGET} points."));
            }
            Some(_) => {}
        }
    }
    if c.ability_method == "standard" {
        let mut sorted: Vec<i32> = ABILITIES.iter().map(|&a| c.base_abilities[a]).collect();
        sorted.sort_by(|a, b| b.cmp(a));
        if sorted != STANDARD_ARRAY {
            say("Standard array scores must be 15, 14, 13, 12, 10 and 8.".into());
        }
    }
    let imported = c.ability_method == "manual" && c.background_increases.is_empty();
    if let Some(bg) = bg
        && !imported
    {
        let inc = &c.background_increases;
        let valid = inc.len() == 3 && inc.iter().all(|a| bg.abilities.contains(a));
        let mut counts: Vec<usize> =
            ABILITIES.iter().map(|a| inc.iter().filter(|x| *x == a).count()).filter(|&n| n > 0).collect();
        counts.sort_unstable();
        if !(valid && (counts == [1, 1, 1] || counts == [1, 2])) {
            let names = bg.abilities.0.iter().map(|a| a.name()).collect::<Vec<_>>().join(", ");
            say(format!("Background increases must be +2/+1 or +1/+1/+1 among {names}."));
        }
    }
    for k in &c.classes {
        let Some(klass) = class_of(&k.class_id) else { continue };
        if k.level >= klass.subclass_level
            && k.subclass_id.as_deref().is_none_or(str::is_empty)
            && k.custom_subclass.as_deref().is_none_or(str::is_empty)
        {
            say(format!("{} {}: choose a subclass.", klass.name, k.level));
        }
    }
    for k in &c.classes {
        let Some(klass) = class_of(&k.class_id) else { continue };
        let style = klass
            .features
            .0
            .iter()
            .any(|f| f.name.to_lowercase().starts_with("fighting style") && f.level <= k.level);
        if style && c.choices.get(&format!("{}:fighting-style", k.class_id)).is_none_or(String::is_empty) {
            say(format!("{}: choose a Fighting Style.", klass.name));
        }
    }
    let masteries: i32 = c
        .classes
        .iter()
        .filter_map(|k| Some(at(&class_of(&k.class_id)?.weapon_mastery, k.level - 1)))
        .sum();
    let have = c.weapon_masteries.len() as i32;
    if have < masteries {
        say(format!("Choose {} more Weapon Mastery weapon(s).", masteries - have));
    }
    for slot in asi_slots(c) {
        if !c.asi.iter().any(|a| a.slot == slot) {
            say(format!("Unspent feat or ability improvement ({}).", slot.replacen(':', " level ", 1)));
        }
    }
    for a in &c.asi {
        if a.kind == "asi" && a.abilities.as_ref().map_or(0, Vec::len) < 2 {
            say(format!("Pick both ability increases ({}).", a.slot.replacen(':', " level ", 1)));
        }
        let f = if a.kind == "feat" { feat_by_id(a.feat_id.as_deref()) } else { None };
        if let Some(f) = f
            && !f.ability_increase.is_empty()
            && a.feat_abilities.as_ref().is_none_or(Vec::is_empty)
        {
            say(format!("{}: choose its ability increase.", f.name));
        }
    }
    let scores = ability_scores(c);
    for a in ABILITIES {
        if scores[a] > 20
            && !c.asi.iter().any(|x| feat_by_id(x.feat_id.as_deref()).is_some_and(|f| &*f.category == "epic-boon"))
        {
            say(format!("{} is above 20.", a.name()));
        }
    }
    if let Some(first) = c.classes.first().and_then(|k| class_of(&k.class_id)) {
        let picked = c.skills.iter().filter(|s| !bg.is_some_and(|b| b.skills.0.iter().any(|t| &*t.0 == *s))).count();
        let picked = picked as i32;
        if picked < first.skill_choices.count {
            say(format!("Choose {} more {} skill(s).", first.skill_choices.count - picked, first.name));
        }
    }
    let casting = casters(c);
    for cast in &casting {
        let known = c
            .spells
            .prepared
            .iter()
            .filter(|id| {
                data::dnd5e()
                    .spells
                    .0
                    .iter()
                    .any(|s| *s.id == ***id && s.level > 0 && s.classes.0.contains(&cast.casting.list))
            })
            .count() as i32;
        if known > cast.prepared && casting.len() == 1 {
            say(format!("{}: {known} spells prepared, the limit is {}.", cast.name, cast.prepared));
        }
    }
    issues
}
