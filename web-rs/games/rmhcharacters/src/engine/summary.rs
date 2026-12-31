//! The sheet the advisor reads (`summary.ts`, `advisor-limits.ts`) and the systems' labels (`data.ts`).

use super::data;
use super::dnd5e as d5;
use super::factory::cut;
use super::formats::markdown::{dnd5e_markdown, pf2e_markdown};
use super::pf2e as p2;
use super::types::*;

pub mod limits {
    pub const QUESTION: usize = 1_000;
    pub const SHEET: usize = 12_000;
    pub const TURNS: usize = 6;
    pub const TURN: usize = 4_000;
    pub const RECOMMENDATIONS: usize = 8;
}

pub fn system_label(system: GameSystem) -> &'static str {
    match system {
        GameSystem::Dnd5e => "D&D 5e (2024)",
        GameSystem::Pf2e => "Pathfinder 2e (Remaster)",
    }
}

fn part(yes: bool, text: impl FnOnce() -> String) -> String {
    if yes { text() } else { String::new() }
}

pub fn advisor_sheet(c: &Character) -> String {
    let mut lines: Vec<String> = Vec::new();
    let issues = match c {
        Character::Dnd5e(c) => {
            let d = data::dnd5e();
            let mut bare = c.clone();
            bare.base.portrait = None;
            lines.push(dnd5e_markdown(&bare));
            lines.extend([String::new(), "## Next level".to_owned()]);
            for k in &c.classes {
                let Some(p) = d5::preview_level_up(c, &k.class_id) else { continue };
                let name = d5::class_of(&k.class_id).map_or(k.class_id.as_str(), |k| k.name.0);
                let slots: Vec<String> = p
                    .new_slots
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| **n != 0)
                    .map(|(i, n)| format!("level {} +{n}", i + 1))
                    .collect();
                let names = p.features.iter().map(|f| f.name).collect::<Vec<_>>().join(", ");
                let parts = [
                    format!(
                        "{name} {} (character level {}): +{} HP average (d{})",
                        p.new_class_level, p.new_character_level, p.hp_average, p.hit_die
                    ),
                    part(!p.features.is_empty(), || format!("features: {names}")),
                    part(p.subclass_choice, || "choose a subclass".into()),
                    part(p.asi, || "Ability Score Improvement or a feat".into()),
                    part(p.epic_boon, || "Epic Boon feat".into()),
                    part(p.cantrips_gained != 0, || format!("+{} cantrip(s)", p.cantrips_gained)),
                    part(p.prepared_gained != 0, || format!("+{} prepared spell(s)", p.prepared_gained)),
                    part(p.new_slots.iter().any(|n| *n != 0), || format!("new slots: {}", slots.join(", "))),
                    part(p.mastery_gained != 0, || format!("+{} weapon mastery", p.mastery_gained)),
                    part(p.proficiency_bonus_up, || "proficiency bonus increases".into()),
                ];
                let said: Vec<&str> = parts.iter().filter(|p| !p.is_empty()).map(String::as_str).collect();
                lines.push(format!("- {}", said.join("; ")));
            }
            let multi: Vec<&str> = d
                .classes
                .iter()
                .filter(|k| !c.classes.iter().any(|x| x.class_id == *k.id) && d5::meets_multiclass(c, k))
                .map(|k| k.name.0)
                .collect();
            if !multi.is_empty() {
                lines.push(format!("- Multiclass options that meet the 13+ prerequisite: {}", multi.join(", ")));
            }
            d5::validate(c)
        }
        Character::Pf2e(c) => {
            let mut bare = c.clone();
            bare.base.portrait = None;
            lines.push(pf2e_markdown(&bare));
            if let Some(p) = p2::preview_level_up(c) {
                lines.extend([
                    String::new(),
                    "## Next level".to_owned(),
                    format!("- Level {}: +{} HP", p.new_level, p.hp_gain),
                ]);
                if !p.features.is_empty() {
                    let names: Vec<&str> = p.features.iter().map(|f| f.name).collect();
                    lines.push(format!("- Class features: {}", names.join(", ")));
                }
                if !p.improvements.is_empty() {
                    let said: Vec<String> = p
                        .improvements
                        .iter()
                        .map(|i| format!("{} → {}", i.stat, p2::RANK_NAMES[i.rank.clamp(0, 4) as usize]))
                        .collect();
                    lines.push(format!("- Proficiency increases: {}", said.join(", ")));
                }
                if !p.slots.is_empty() {
                    let labels: Vec<&str> = p.slots.iter().map(|s| s.label).collect();
                    lines.push(format!("- Feats: {}", labels.join(", ")));
                }
                for (yes, line) in [
                    (p.skill_increase, "- A skill increase"),
                    (p.attribute_boosts, "- Four attribute boosts"),
                    (p.new_spell_rank, "- A new spell rank"),
                ] {
                    if yes {
                        lines.push(line.to_owned());
                    }
                }
            }
            p2::validate(c)
        }
    };
    if !issues.is_empty() {
        lines.extend([String::new(), "## Unfinished or flagged".to_owned()]);
        lines.extend(issues.iter().map(|i| format!("- {i}")));
    }
    let text = lines.join("\n");
    if text.encode_utf16().count() > limits::SHEET {
        format!("{}\n…(truncated)", cut(&text, limits::SHEET - 20))
    } else {
        text
    }
}
