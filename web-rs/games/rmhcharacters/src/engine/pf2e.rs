//! Pathfinder 2e (Remaster) derived statistics (`pf2e/rules.ts`).

use serde::Serialize;

use super::data;
use super::types::*;

pub const RANK_NAMES: [&str; 5] = ["Untrained", "Trained", "Expert", "Master", "Legendary"];
pub const RANK_LETTER: [&str; 5] = ["U", "T", "E", "M", "L"];

/// `SKILL_ABILITY`; a lore is Intelligence.
pub fn skill_ability(skill: &str) -> Ability {
    match skill {
        "acrobatics" | "stealth" | "thievery" => Ability::Dex,
        "athletics" => Ability::Str,
        "deception" | "diplomacy" | "intimidation" | "performance" => Ability::Cha,
        "medicine" | "nature" | "religion" | "survival" => Ability::Wis,
        _ => Ability::Int,
    }
}

pub const BOOST_LEVELS: [i32; 5] = [1, 5, 10, 15, 20];
pub const ANCESTRY_FEAT_LEVELS: [i32; 5] = [1, 5, 9, 13, 17];
pub const GENERAL_FEAT_LEVELS: [i32; 5] = [3, 7, 11, 15, 19];

pub use super::dnd5e::signed;

pub fn ancestry_of(c: &Pf2eCharacter) -> Option<&'static Pf2eAncestry> {
    data::pf2e().ancestries.0.iter().find(|x| *x.id == *c.ancestry_id)
}
pub fn class_of(c: &Pf2eCharacter) -> Option<&'static Pf2eClass> {
    data::pf2e().classes.0.iter().find(|x| *x.id == *c.class_id)
}
pub fn background_of(c: &Pf2eCharacter) -> Option<&'static Pf2eBackground> {
    data::pf2e().backgrounds.0.iter().find(|x| *x.id == *c.background_id)
}
pub fn heritage_of(c: &Pf2eCharacter) -> Option<&'static Pf2eHeritage> {
    ancestry_of(c)
        .and_then(|a| a.heritages.0.iter().find(|h| *h.id == *c.heritage_id))
        .or_else(|| data::pf2e().versatile_heritages.0.iter().find(|h| *h.id == *c.heritage_id))
}
pub fn armor_by_id(id: Option<&str>) -> Option<&'static Pf2eArmor> {
    let id = id?;
    data::pf2e().armor.0.iter().find(|x| &*x.id == id)
}
pub fn weapon_by_id(id: Option<&str>) -> Option<&'static Pf2eWeapon> {
    let id = id?;
    data::pf2e().weapons.0.iter().find(|x| &*x.id == id)
}
pub fn spell_by_id(id: &str) -> Option<&'static Pf2eSpell> {
    data::pf2e().spells.0.iter().find(|x| &*x.id == id)
}
pub fn feat_by_id(id: Option<&str>) -> Option<&'static Pf2eFeat> {
    let id = id?;
    data::pf2e().feats.0.iter().find(|x| &*x.id == id)
}

fn creation(c: &Pf2eCharacter) -> impl Iterator<Item = Ability> + '_ {
    let first = c.boosts.levels.get("1").map_or(&[][..], Vec::as_slice);
    c.boosts.ancestry.iter().chain(&c.boosts.background).copied().chain(c.boosts.class.0).chain(first.iter().copied())
}

fn flaws(c: &Pf2eCharacter) -> &[Ability] {
    if c.boosts.ancestry_alt_free { &[] } else { &c.boosts.ancestry_flaws }
}

fn level_boosts(c: &Pf2eCharacter, lvl: i32) -> &[Ability] {
    c.boosts.levels.get(&lvl.to_string()).map_or(&[], Vec::as_slice)
}

/// Attribute modifiers. Each boost is +1; after creation a boost to +4 or more is partial, and two make +1.
pub fn attribute_mods(c: &Pf2eCharacter) -> Scores {
    let mut modifier = Scores::default();
    let mut partial = [false; 6];
    for &a in flaws(c) {
        modifier[a] -= 1;
    }
    for a in creation(c) {
        modifier[a] += 1;
    }
    for lvl in [5, 10, 15, 20] {
        if lvl > c.level {
            break;
        }
        for &a in level_boosts(c, lvl) {
            if modifier[a] < 4 {
                modifier[a] += 1;
            } else if partial[a as usize] {
                modifier[a] += 1;
                partial[a as usize] = false;
            } else {
                partial[a as usize] = true;
            }
        }
    }
    modifier
}

/// Partial boosts pending (shown as "+4 ½").
pub fn partial_boosts(c: &Pf2eCharacter) -> Vec<Ability> {
    let mut out = Vec::new();
    for a in ABILITIES {
        let mut m = 0;
        m -= flaws(c).iter().filter(|x| **x == a).count() as i32;
        m += creation(c).filter(|x| *x == a).count() as i32;
        let mut half = false;
        for lvl in [5, 10, 15, 20] {
            if lvl > c.level {
                break;
            }
            if !level_boosts(c, lvl).contains(&a) {
                continue;
            }
            if m < 4 {
                m += 1;
            } else if half {
                m += 1;
                half = false;
            } else {
                half = true;
            }
        }
        if half {
            out.push(a);
        }
    }
    out
}

pub fn prof_bonus(rank: i32, level: i32) -> i32 {
    if rank == 0 { 0 } else { rank * 2 + level }
}

/// `stat` is the TypeScript's `Pf2eStat`: `perception`, `fortitude`, `classDC`, `spell`, `martial`, ...
pub fn stat_rank(c: &Pf2eCharacter, stat: &str) -> i32 {
    let mut rank = 0;
    for p in class_of(c).iter().flat_map(|k| k.progression.0) {
        if &*p.stat == stat && p.level <= c.level && p.rank > rank {
            rank = p.rank;
        }
    }
    rank
}

/// Skill rank: trained at 1st, plus each skill increase taken up to this level (capped by level).
pub fn skill_rank(c: &Pf2eCharacter, skill: &str) -> i32 {
    let mut rank = i32::from(c.trained_skills.iter().any(|s| s == skill));
    let mut levels: Vec<(i32, &String)> =
        c.skill_increases.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect();
    levels.sort_by_key(|x| x.0);
    for (lvl, chosen) in levels {
        if lvl > c.level || chosen != skill {
            continue;
        }
        let cap = if lvl >= 15 {
            4
        } else if lvl >= 7 {
            3
        } else {
            2
        };
        if rank < cap {
            rank += 1;
        }
    }
    rank.min(4)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillLine {
    pub id: String,
    pub name: String,
    pub ability: Ability,
    pub rank: i32,
    pub bonus: i32,
    pub armor_penalty: i32,
}

fn armor_of(c: &Pf2eCharacter) -> Option<&'static Pf2eArmor> {
    armor_by_id(c.armor_id.as_deref())
}

pub fn skill_lines(c: &Pf2eCharacter) -> Vec<SkillLine> {
    let mods = attribute_mods(c);
    let armor = armor_of(c);
    let met = armor.and_then(|a| a.strength).is_some_and(|s| mods.str >= s);
    let penalty = armor.filter(|_| !met).map_or(0, |a| a.check_penalty);
    let mut lines: Vec<SkillLine> = PF2E_SKILLS
        .iter()
        .map(|&id| {
            let ability = skill_ability(id);
            let rank = skill_rank(c, id);
            let armor_penalty =
                if matches!(ability, Ability::Str | Ability::Dex) && id != "thievery" { penalty } else { 0 };
            let mut name = id.to_owned();
            name[..1].make_ascii_uppercase();
            SkillLine {
                id: id.to_owned(),
                name,
                ability,
                rank,
                armor_penalty,
                bonus: mods[ability] + prof_bonus(rank, c.level) + armor_penalty,
            }
        })
        .collect();
    for lore in &c.lores {
        let rank = skill_rank(c, lore).max(1);
        lines.push(SkillLine {
            id: lore.clone(),
            name: lore.clone(),
            ability: Ability::Int,
            rank,
            armor_penalty: 0,
            bonus: mods.int + prof_bonus(rank, c.level),
        });
    }
    lines
}

pub fn key_ability(c: &Pf2eCharacter) -> Ability {
    c.boosts.class.0.or_else(|| class_of(c)?.key_ability.first().copied()).unwrap_or(Ability::Str)
}

pub fn has_feat(c: &Pf2eCharacter, id: &str) -> bool {
    c.feats.iter().any(|f| f.feat_id.as_deref() == Some(id))
}

pub fn max_hp(c: &Pf2eCharacter) -> i32 {
    let con = attribute_mods(c).con;
    let ancestry = ancestry_of(c).map_or(8, |a| a.hp);
    let klass = class_of(c).map_or(8, |k| k.hp);
    let mut hp = ancestry + (klass + con) * c.level;
    if has_feat(c, "toughness") {
        hp += c.level;
    }
    if has_feat(c, "mountains-stoutness") {
        hp += c.level;
    }
    hp.max(1)
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Ranked {
    pub rank: i32,
    pub bonus: i32,
}

/// `fortitude`, `reflex` or `will`.
pub fn save(c: &Pf2eCharacter, stat: &str) -> Ranked {
    let ability = match stat {
        "fortitude" => Ability::Con,
        "reflex" => Ability::Dex,
        _ => Ability::Wis,
    };
    let rank = stat_rank(c, stat);
    Ranked { rank, bonus: attribute_mods(c)[ability] + prof_bonus(rank, c.level) }
}

pub fn perception(c: &Pf2eCharacter) -> Ranked {
    let rank = stat_rank(c, "perception");
    Ranked { rank, bonus: attribute_mods(c).wis + prof_bonus(rank, c.level) }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ClassDc {
    pub rank: i32,
    pub value: i32,
}

pub fn class_dc(c: &Pf2eCharacter) -> ClassDc {
    let rank = stat_rank(c, "classDC");
    ClassDc { rank, value: 10 + attribute_mods(c)[key_ability(c)] + prof_bonus(rank, c.level) }
}

#[derive(Clone, Debug, Serialize)]
pub struct ArmorClass {
    pub value: i32,
    pub formula: String,
    pub rank: i32,
}

pub fn armor_class(c: &Pf2eCharacter) -> ArmorClass {
    let mods = attribute_mods(c);
    let armor = armor_of(c);
    let worn = armor.filter(|a| &*a.category != "shield");
    let rank = stat_rank(c, worn.map_or("unarmored", |a| &*a.category));
    let dex = armor.and_then(|a| a.dex_cap).map_or(mods.dex, |cap| mods.dex.min(cap));
    let item = worn.map_or(0, |a| a.ac_bonus);
    let shield = if c.shield_raised {
        c.base
            .inventory
            .iter()
            .filter_map(|i| armor_by_id(i.ref_id.as_deref()))
            .find(|a| &*a.category == "shield")
            .map_or(2, |a| a.ac_bonus)
    } else {
        0
    };
    let prof = prof_bonus(rank, c.level);
    let mut formula = format!("10 {} Dex {} {}", signed(dex), signed(prof), RANK_NAMES[rank.clamp(0, 4) as usize]);
    if item != 0 {
        formula += &format!(" +{item} {}", armor.map_or("", |a| a.name.0));
    }
    if shield != 0 {
        formula += &format!(" +{shield} shield");
    }
    ArmorClass { rank, value: 10 + dex + prof + item + shield, formula }
}

pub fn speed(c: &Pf2eCharacter) -> i32 {
    let mut feet = ancestry_of(c).map_or(25, |a| a.speed);
    if let Some(armor) = armor_of(c).filter(|a| a.speed_penalty != 0) {
        let met = armor.strength.is_some_and(|s| attribute_mods(c).str >= s);
        feet += if met { (armor.speed_penalty + 5).min(0) } else { armor.speed_penalty };
    }
    if has_feat(c, "fleet") {
        feet += 5;
    }
    feet.max(5)
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Bulk {
    pub carried: f64,
    pub encumbered: i32,
    pub max: i32,
}

pub fn bulk(c: &Pf2eCharacter) -> Bulk {
    let str = attribute_mods(c).str;
    let carried = c.base.inventory.iter().fold(0.0, |n, i| n + i.bulk.unwrap_or(0.0) * i.quantity);
    Bulk { carried: (carried * 10.0).floor() / 10.0, encumbered: 5 + str, max: 10 + str }
}

// ── Strikes ─────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct StrikeLine {
    pub name: String,
    pub attack: [i32; 3],
    pub damage: String,
    pub traits: String,
}

pub fn strikes(c: &Pf2eCharacter) -> Vec<StrikeLine> {
    let mods = attribute_mods(c);
    let mut weapons: Vec<(String, &'static Pf2eWeapon)> = Vec::new();
    for item in &c.base.inventory {
        if !item.equipped {
            continue;
        }
        if let Some(w) = weapon_by_id(item.ref_id.as_deref()) {
            weapons.push((if item.name.is_empty() { w.name.to_string() } else { item.name.clone() }, w));
        }
    }
    if let Some(fist) = weapon_by_id(Some("fist")) {
        weapons.push(("Fist".to_owned(), fist));
    }
    weapons
        .into_iter()
        .map(|(name, w)| {
            let traits: Vec<String> = w.traits.0.iter().map(|t| t.to_lowercase()).collect();
            let has = |t: &str| traits.iter().any(|x| x == t);
            let ranged = &*w.kind == "ranged";
            let attack_mod = if ranged {
                mods.dex
            } else if has("finesse") {
                mods.str.max(mods.dex)
            } else {
                mods.str
            };
            let first = attack_mod + prof_bonus(stat_rank(c, &w.category), c.level);
            let step = if has("agile") { 4 } else { 5 };
            let thrown = traits.iter().any(|t| t.starts_with("thrown"));
            let damage_mod = if !ranged || thrown {
                mods.str
            } else if has("propulsive") {
                if mods.str > 0 { mods.str / 2 } else { mods.str }
            } else {
                0
            };
            let mut damage = w.damage.to_string();
            if damage_mod != 0 {
                damage += &format!(" {}", signed(damage_mod));
            }
            damage += &format!(" {}", w.damage_type);
            let mut said = w.traits.0.iter().map(|t| t.0).collect::<Vec<_>>().join(", ");
            if let Some(range) = w.range.filter(|r| *r != 0) {
                if !said.is_empty() {
                    said += " · ";
                }
                said += &format!("range {range} ft");
            }
            StrikeLine { name, attack: [first, first - step, first - step * 2], damage, traits: said }
        })
        .collect()
}

// ── Spellcasting ────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spellcasting {
    pub tradition: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub ability: Ability,
    pub rank: i32,
    pub attack: i32,
    pub dc: i32,
    pub cantrips: i32,
    pub slots: Vec<i32>,
    pub max_rank: i32,
}

pub fn spellcasting(c: &Pf2eCharacter) -> Option<Spellcasting> {
    let sc = class_of(c)?.spellcasting.as_ref()?;
    let ability = Ability::from_word(&sc.ability).unwrap_or_else(|| key_ability(c));
    let rank = stat_rank(c, "spell");
    let attack = attribute_mods(c)[ability] + prof_bonus(rank, c.level);
    let tradition = if &*sc.tradition == "choice" {
        c.spells.tradition.clone().unwrap_or_else(|| "arcane".to_owned())
    } else {
        sc.tradition.to_string()
    };
    Some(Spellcasting {
        tradition,
        kind: sc.kind.0,
        ability,
        rank,
        attack,
        dc: 10 + attack,
        cantrips: sc.cantrips,
        slots: usize::try_from(c.level.min(20) - 1)
            .ok()
            .and_then(|i| sc.slots.0.get(i))
            .map_or_else(Vec::new, |s| s.0.to_vec()),
        max_rank: ((c.level + 1) / 2).min(10),
    })
}

pub fn focus_points_max(c: &Pf2eCharacter) -> i32 {
    (c.spells.focus_spells.len() as i32).min(3)
}

// ── Feat and increase schedule ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slot {
    pub slot: String,
    pub level: i32,
    /// `ancestry`, `class`, `skill`, `general` or `bonus`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub label: &'static str,
}

/// Every feat slot the character has earned by their level (`featSlots(c, d)` is `feat_slots(c, c.level)`).
pub fn feat_slots(c: &Pf2eCharacter, up_to: i32) -> Vec<Slot> {
    let klass = class_of(c);
    let slot = |slot: String, level, kind, label| Slot { slot, level, kind, label };
    let mut out = vec![slot("bonus-1".into(), 1, "bonus", "Background skill feat")];
    for lvl in 1..=up_to {
        if ANCESTRY_FEAT_LEVELS.contains(&lvl) {
            out.push(slot(format!("ancestry-{lvl}"), lvl, "ancestry", "Ancestry feat"));
        }
        if klass.is_some_and(|k| k.class_feat_levels.contains(&lvl)) {
            out.push(slot(format!("class-{lvl}"), lvl, "class", "Class feat"));
        }
        if klass.is_some_and(|k| k.skill_feat_levels.contains(&lvl)) {
            out.push(slot(format!("skill-{lvl}"), lvl, "skill", "Skill feat"));
        }
        if GENERAL_FEAT_LEVELS.contains(&lvl) {
            out.push(slot(format!("general-{lvl}"), lvl, "general", "General feat"));
        }
    }
    if c.ancestry_id == "human" && has_feat(c, "natural-ambition") {
        out.push(slot("class-bonus-1".into(), 1, "class", "Natural Ambition class feat"));
    }
    out
}

pub fn skill_increase_levels(c: &Pf2eCharacter, up_to: i32) -> Vec<i32> {
    let levels = class_of(c).map_or(&[3, 5, 7, 9, 11, 13, 15, 17, 19][..], |k| k.skill_increase_levels.0);
    levels.iter().copied().filter(|&l| l <= up_to).collect()
}

pub fn eligible_feats(c: &Pf2eCharacter, slot: &Slot) -> Vec<&'static Pf2eFeat> {
    data::pf2e()
        .feats
        .0
        .iter()
        .filter(|f| {
            if f.level > slot.level {
                return false;
            }
            if c.feats.iter().any(|x| x.slot != slot.slot && x.feat_id.as_deref() == Some(&*f.id))
                && !f.traits.0.iter().any(|t| t.eq_ignore_ascii_case("repeatable"))
            {
                return false;
            }
            let owner = f.owner.map(|o| o.0);
            match slot.kind {
                "ancestry" => {
                    &*f.kind == "ancestry" && (owner == Some(&c.ancestry_id) || owner == Some(&c.heritage_id))
                }
                "class" => {
                    (&*f.kind == "class" && owner == Some(&c.class_id)) || (&*f.kind == "archetype" && slot.level >= 2)
                }
                "skill" | "bonus" => &*f.kind == "skill",
                "general" => &*f.kind == "general" || &*f.kind == "skill",
                _ => false,
            }
        })
        .collect()
}

// ── Level up ────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
pub struct Named {
    pub name: &'static str,
    pub text: &'static str,
    pub level: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Improvement {
    pub stat: &'static str,
    pub rank: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pf2eLevelUpPreview {
    pub new_level: i32,
    pub hp_gain: i32,
    pub features: Vec<Named>,
    pub improvements: Vec<Improvement>,
    pub slots: Vec<Slot>,
    pub skill_increase: bool,
    pub attribute_boosts: bool,
    pub new_spell_rank: bool,
}

pub fn preview_level_up(c: &Pf2eCharacter) -> Option<Pf2eLevelUpPreview> {
    if c.level >= 20 {
        return None;
    }
    let next = c.level + 1;
    let klass = class_of(c);
    let con = attribute_mods(c).con;
    Some(Pf2eLevelUpPreview {
        new_level: next,
        hp_gain: klass.map_or(8, |k| k.hp) + con + i32::from(has_feat(c, "toughness")),
        features: klass
            .iter()
            .flat_map(|k| k.features.0)
            .filter(|f| f.level == next)
            .map(|f| Named { name: f.name.0, text: f.text.0, level: f.level })
            .collect(),
        improvements: klass
            .iter()
            .flat_map(|k| k.progression.0)
            .filter(|p| p.level == next)
            .map(|p| Improvement { stat: p.stat.0, rank: p.rank })
            .collect(),
        slots: feat_slots(c, next).into_iter().filter(|s| s.level == next).collect(),
        skill_increase: skill_increase_levels(c, next).contains(&next),
        attribute_boosts: BOOST_LEVELS.contains(&next),
        new_spell_rank: klass.is_some_and(|k| k.spellcasting.is_some()) && next % 2 == 1 && next <= 19,
    })
}

// ── Validation ──────────────────────────────────────────────────────────────────────────────────────────────────────

fn distinct(xs: &[Ability]) -> bool {
    ABILITIES.iter().all(|a| xs.iter().filter(|x| *x == a).count() <= 1)
}

pub fn validate(c: &Pf2eCharacter) -> Vec<String> {
    let mut issues: Vec<String> = Vec::new();
    let mut say = |s: String| issues.push(s);
    if c.base.name.trim().is_empty() {
        say("The character has no name.".into());
    }
    let ancestry = ancestry_of(c);
    if ancestry.is_none() {
        say("Choose an ancestry.".into());
    }
    if heritage_of(c).is_none() {
        say("Choose a heritage.".into());
    }
    if background_of(c).is_none() {
        say("Choose a background.".into());
    }
    let klass = class_of(c);
    if klass.is_none() {
        say("Choose a class.".into());
    }
    if !distinct(&c.boosts.ancestry) {
        say("Ancestry boosts must go to different attributes.".into());
    }
    if !distinct(&c.boosts.background) {
        say("Background boosts must go to different attributes.".into());
    }
    if let Some(ancestry) = ancestry {
        let want = if c.boosts.ancestry_alt_free { 2 } else { ancestry.boosts.len() };
        if c.boosts.ancestry.len() != want {
            say(format!("Assign {want} ancestry boost(s)."));
        }
    }
    if c.boosts.background.len() != 2 {
        say("Assign both background boosts.".into());
    }
    if c.boosts.class.0.is_none() {
        say("Choose a key attribute.".into());
    }
    for lvl in BOOST_LEVELS {
        if lvl > c.level {
            break;
        }
        let set = level_boosts(c, lvl);
        if set.len() != 4 {
            say(format!("Level {lvl}: assign 4 attribute boosts ({}/4).", set.len()));
        } else if !distinct(set) {
            say(format!("Level {lvl}: boosts must go to four different attributes."));
        }
    }
    let mods = attribute_mods(c);
    for a in ABILITIES {
        if c.level == 1 && mods[a] > 4 {
            say(format!("{} is above +4 at 1st level.", a.name()));
        }
    }
    if let Some(klass) = klass {
        let expected = klass.trained_skills.len() as i32
            + klass.additional_skills
            + mods.int.max(0)
            + background_of(c).map_or(0, |b| b.skills.len() as i32);
        let trained = c.trained_skills.len() as i32;
        if trained < expected {
            say(format!("Train {} more skill(s).", expected - trained));
        }
        if !klass.subclasses.is_empty() && c.subclass_id.as_deref().is_none_or(str::is_empty) {
            say(format!("Choose a {}.", klass.subclass_label.map_or("class option", |t| t.0)));
        }
    }
    let set = |s: &Option<String>| s.as_deref().is_some_and(|s| !s.is_empty());
    for s in feat_slots(c, c.level) {
        if !c.feats.iter().any(|f| f.slot == s.slot && (set(&f.feat_id) || set(&f.custom_name))) {
            say(format!("Level {}: choose a {}.", s.level, s.label.to_lowercase()));
        }
    }
    for lvl in skill_increase_levels(c, c.level) {
        if c.skill_increases.get(&lvl.to_string()).is_none_or(String::is_empty) {
            say(format!("Level {lvl}: choose a skill increase."));
        }
    }
    issues
}
