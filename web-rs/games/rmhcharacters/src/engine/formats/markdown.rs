//! A readable character sheet in Markdown (`formats/markdown.ts`).

use super::super::data;
use super::super::dnd5e::{self as d5, signed};
use super::super::pf2e as p2;
use super::super::types::*;
use super::util::number;

fn s(n: i32) -> String {
    signed(n)
}

fn or_dash(text: String) -> String {
    if text.is_empty() { "—".to_owned() } else { text }
}

fn table_head() -> [String; 2] {
    [
        format!("| {} |", ABILITIES.map(|a| a.word().to_uppercase()).join(" | ")),
        format!("|{}|", ABILITIES.map(|_| ":-:").join("|")),
    ]
}

pub fn dnd5e_markdown(c: &Dnd5eCharacter) -> String {
    let d = data::dnd5e();
    let scores = d5::ability_scores(c);
    let level = d5::total_level(c);
    let pb = d5::proficiency_bonus(level);
    let species = d5::species_of(&c.species_id);
    let bg = d5::background_of(&c.background_id);
    let classes = c
        .classes
        .iter()
        .map(|k| {
            let klass = d5::class_of(&k.class_id);
            let sub = klass
                .and_then(|klass| klass.subclasses.0.iter().find(|x| Some(&*x.id) == k.subclass_id.as_deref()))
                .map(|x| x.name.0.to_owned())
                .or_else(|| k.custom_subclass.clone())
                .filter(|s| !s.is_empty());
            let name = klass.map_or(k.class_id.as_str(), |k| k.name.0);
            let sub = sub.map(|s| format!(" ({s})")).unwrap_or_default();
            format!("{name} {}{sub}", k.level)
        })
        .collect::<Vec<_>>()
        .join(" / ");
    let saves = d5::save_proficiencies(c);
    let ac = d5::armor_class(c);
    let skills = d5::skill_lines(c);
    let player = if c.base.player_name.is_empty() {
        String::new()
    } else {
        format!(" · Player: {}", c.base.player_name)
    };
    let name = if c.base.name.is_empty() { "Unnamed" } else { &c.base.name };
    let [head, rule] = table_head();
    let mut lines: Vec<String> = vec![
        format!("# {name}"),
        String::new(),
        format!(
            "*Level {level} {} {classes}* · Background: {}{player}",
            species.map_or("", |x| x.name.0),
            bg.map_or("—", |x| x.name.0)
        ),
        String::new(),
        format!(
            "**AC** {} ({}) · **HP** {} · **Speed** {} ft · **Initiative** {} · **Proficiency** {}",
            ac.value,
            ac.formula,
            d5::max_hp(c),
            d5::speed(c),
            s(d5::initiative(c)),
            s(pb)
        ),
        String::new(),
        head,
        rule,
        format!(
            "| {} |",
            ABILITIES.map(|a| format!("{} ({})", scores[a], s(d5::ability_mod(scores[a])))).join(" | ")
        ),
        String::new(),
        format!(
            "**Saving throws:** {}",
            ABILITIES
                .map(|a| {
                    let has = saves.contains(&a);
                    let bonus = d5::ability_mod(scores[a]) + if has { pb } else { 0 };
                    format!("{} {}{}", a.name(), s(bonus), if has { "*" } else { "" })
                })
                .join(", ")
        ),
        String::new(),
        format!(
            "**Skills:** {}",
            or_dash(
                skills
                    .iter()
                    .filter(|k| k.proficient)
                    .map(|k| format!("{} {}{}", k.name, s(k.bonus), if k.expertise { " (expertise)" } else { "" }))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        ),
        format!("**Passive Perception:** {}", 10 + skills.iter().find(|k| k.id == "perception").map_or(0, |k| k.bonus)),
        format!(
            "**Languages:** {}{}",
            or_dash(c.base.languages.join(", ")),
            if c.tools.is_empty() { String::new() } else { format!(" · **Tools:** {}", c.tools.join(", ")) }
        ),
        String::new(),
        "## Attacks".to_owned(),
    ];
    lines.extend(d5::attacks(c).iter().map(|a| {
        let notes = if a.notes.is_empty() { String::new() } else { format!(" — {}", a.notes) };
        format!("- **{}** {} to hit, {}{notes}", a.name, s(a.to_hit), a.damage)
    }));
    let res = d5::resources(c);
    if !res.is_empty() {
        lines.extend([String::new(), "## Resources".to_owned()]);
        lines.extend(res.iter().map(|r| {
            let recharge = r.recharge.map(|t| format!(" ({t})")).unwrap_or_default();
            format!("- {}: {}{recharge}", r.name, r.value)
        }));
    }
    let casters = d5::casters(c);
    if !casters.is_empty() {
        lines.extend([String::new(), "## Spellcasting".to_owned()]);
        for k in &casters {
            lines.push(format!(
                "- {}: {}, save DC {}, attack {}, {} cantrips, {} prepared",
                k.name,
                k.ability.name(),
                k.save_dc,
                s(k.attack),
                k.cantrips,
                k.prepared
            ));
        }
        let slots = d5::spell_slots(c);
        if !slots.is_empty() {
            let said: Vec<String> = slots.iter().enumerate().map(|(i, n)| format!("level {} ×{n}", i + 1)).collect();
            lines.push(format!("- Slots: {}", said.join(", ")));
        }
        if let Some(pact) = d5::pact_slots(c) {
            lines.push(format!("- Pact Magic: {} slot(s) of level {}", pact.slots, pact.level));
        }
        let mut ids: Vec<String> = Vec::new();
        for id in c.spells.prepared.iter().cloned().chain(d5::always_prepared_spells(c)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut spells: Vec<&Dnd5eSpell> = ids.iter().filter_map(|id| d.spells.0.iter().find(|x| *x.id == **id)).collect();
        // The names of the data are plain English: `localeCompare` without the case.
        spells.sort_by_cached_key(|x| (x.level, x.name.to_lowercase()));
        for lvl in 0..=9 {
            let at: Vec<&str> = spells.iter().filter(|x| x.level == lvl).map(|x| x.name.0).collect();
            if !at.is_empty() {
                let label = if lvl == 0 { "Cantrips".to_owned() } else { format!("Level {lvl}") };
                lines.push(format!("- {label}: {}", at.join(", ")));
            }
        }
    }
    lines.extend([String::new(), "## Features".to_owned()]);
    lines.extend(d5::features(c).iter().map(|f| {
        let level = if f.level > 1 { format!(" {}", f.level) } else { String::new() };
        format!("- **{}** ({}{level}): {}", f.name, f.source, f.text)
    }));
    lines.extend(custom_lines(&c.base));
    lines.push(String::new());
    lines.extend(inventory_lines(&c.base));
    lines.extend(story_lines(&c.base));
    lines.join("\n")
}

fn custom_lines(c: &CharacterBase) -> impl Iterator<Item = String> + '_ {
    c.custom.iter().map(|e| {
        let kind = e.kind.as_deref().filter(|k| !k.is_empty()).map(|k| format!(" ({k})")).unwrap_or_default();
        format!("- **{}**{kind}: {}", e.name, e.text)
    })
}

pub fn pf2e_markdown(c: &Pf2eCharacter) -> String {
    let mods = p2::attribute_mods(c);
    let klass = p2::class_of(c);
    let sub = klass.and_then(|k| k.subclasses.0.iter().find(|x| Some(&*x.id) == c.subclass_id.as_deref()));
    let ac = p2::armor_class(c);
    let per = p2::perception(c);
    let sv = |k: &str| s(p2::save(c, k).bonus);
    let player = if c.base.player_name.is_empty() {
        String::new()
    } else {
        format!(" · Player: {}", c.base.player_name)
    };
    let name = if c.base.name.is_empty() { "Unnamed" } else { &c.base.name };
    let [head, rule] = table_head();
    let mut lines: Vec<String> = vec![
        format!("# {name}"),
        String::new(),
        format!(
            "*{} {} {} {}{}* · Background: {}{player}",
            p2::heritage_of(c).map_or("", |x| x.name.0),
            p2::ancestry_of(c).map_or("", |x| x.name.0),
            klass.map_or("", |x| x.name.0),
            c.level,
            sub.map(|x| format!(" ({})", x.name)).unwrap_or_default(),
            p2::background_of(c).map_or("—", |x| x.name.0)
        ),
        String::new(),
        format!(
            "**AC** {} · **HP** {} · **Speed** {} ft · **Perception** {} ({}) · **Class DC** {}",
            ac.value,
            p2::max_hp(c),
            p2::speed(c),
            s(per.bonus),
            p2::RANK_NAMES[per.rank.clamp(0, 4) as usize],
            p2::class_dc(c).value
        ),
        format!(
            "**Fort** {} · **Ref** {} · **Will** {} · **Hero Points** {}",
            sv("fortitude"),
            sv("reflex"),
            sv("will"),
            c.hero_points
        ),
        String::new(),
        head,
        rule,
        format!("| {} |", ABILITIES.map(|a| s(mods[a])).join(" | ")),
        String::new(),
        format!(
            "**Skills:** {}",
            or_dash(
                p2::skill_lines(c)
                    .iter()
                    .filter(|k| k.rank > 0)
                    .map(|k| format!("{} {} ({})", k.name, s(k.bonus), p2::RANK_LETTER[k.rank.clamp(0, 4) as usize]))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        ),
        format!("**Languages:** {}", or_dash(c.base.languages.join(", "))),
        String::new(),
        "## Strikes".to_owned(),
    ];
    lines.extend(p2::strikes(c).iter().map(|x| {
        let traits = if x.traits.is_empty() { String::new() } else { format!(" — {}", x.traits) };
        format!("- **{}** {}, {}{traits}", x.name, x.attack.map(s).join(" / "), x.damage)
    }));
    if let Some(sc) = p2::spellcasting(c) {
        let slots: Vec<String> = sc
            .slots
            .iter()
            .enumerate()
            .filter(|(_, n)| **n != 0)
            .map(|(i, n)| format!("{}:{n}", i + 1))
            .collect();
        lines.extend([
            String::new(),
            "## Spellcasting".to_owned(),
            format!(
                "- {} {}, attack {}, DC {}; slots {}",
                sc.tradition,
                sc.kind,
                s(sc.attack),
                sc.dc,
                slots.join(", ")
            ),
        ]);
        let spells: Vec<&Pf2eSpell> = c.spells.known.iter().filter_map(|id| p2::spell_by_id(id)).collect();
        for r in 0..=10 {
            let at: Vec<&str> = spells.iter().filter(|x| x.rank == r).map(|x| x.name.0).collect();
            if !at.is_empty() {
                let label = if r == 0 { "Cantrips".to_owned() } else { format!("Rank {r}") };
                lines.push(format!("- {label}: {}", at.join(", ")));
            }
        }
    }
    if !c.spells.focus_spells.is_empty() {
        let names: Vec<&str> =
            c.spells.focus_spells.iter().map(|id| p2::spell_by_id(id).map_or(id.as_str(), |x| x.name.0)).collect();
        lines.push(format!("- Focus spells ({} FP): {}", p2::focus_points_max(c), names.join(", ")));
    }
    lines.extend([String::new(), "## Feats".to_owned()]);
    let level = |slot: &str| {
        let n = slot.split('-').nth(1).map_or(0.0, super::super::factory::js_number);
        if n.is_nan() { 0.0 } else { n }
    };
    let mut feats: Vec<&Pf2eFeatChoice> = c.feats.iter().collect();
    feats.sort_by(|a, b| level(&a.slot).total_cmp(&level(&b.slot)));
    for f in feats {
        let feat = p2::feat_by_id(f.feat_id.as_deref());
        let name = feat.map(|x| x.name.0).or(f.custom_name.as_deref()).unwrap_or("—");
        let text = feat.map(|x| format!(" — {}", x.text)).unwrap_or_default();
        lines.push(format!("- {}: **{name}**{text}", f.slot));
    }
    lines.extend([String::new(), "## Class features".to_owned()]);
    lines.extend(
        klass
            .iter()
            .flat_map(|k| k.features.0)
            .filter(|f| f.level <= c.level)
            .map(|f| format!("- **{}** ({}): {}", f.name, f.level, f.text)),
    );
    lines.extend(custom_lines(&c.base));
    let b = p2::bulk(c);
    lines.push(String::new());
    lines.extend(inventory_lines(&c.base));
    lines.push(format!("Bulk {} / {} (max {})", number(b.carried), b.encumbered, b.max));
    lines.extend(story_lines(&c.base));
    lines.join("\n")
}

fn inventory_lines(c: &CharacterBase) -> Vec<String> {
    let cur = &c.currency;
    let said: Vec<String> = [("pp", cur.pp), ("gp", cur.gp), ("ep", cur.ep), ("sp", cur.sp), ("cp", cur.cp)]
        .iter()
        .filter(|(_, v)| *v != 0.0)
        .map(|(k, v)| format!("{} {k}", number(*v)))
        .collect();
    let mut out = vec!["## Inventory".to_owned()];
    out.extend(c.inventory.iter().map(|i| {
        let many = if i.quantity > 1.0 { format!("{}× ", number(i.quantity)) } else { String::new() };
        format!("- {many}{}{}", i.name, if i.equipped { " (equipped)" } else { "" })
    }));
    out.push(if said.is_empty() { String::new() } else { format!("Coins: {}", said.join(", ")) });
    out
}

fn story_lines(c: &CharacterBase) -> Vec<String> {
    let mut out = Vec::new();
    for (title, text) in [
        ("Appearance", &c.appearance),
        ("Personality", &c.personality),
        ("Backstory", &c.backstory),
        ("Notes", &c.notes),
    ] {
        if !text.trim().is_empty() {
            out.extend([String::new(), format!("## {title}"), text.trim().to_owned()]);
        }
    }
    out
}
