//! `gen/outline.ts`: the skeleton of an arc, and the detailed one that needs no server.

use super::fallback::beat_for;
use super::world::*;
use crate::engine::json::{Ordered, number};

pub fn skeleton(world: &World) -> ArcOutline {
    let plan = &world.route_plan;
    let mut acts = Vec::new();
    let mut act = 1.0;
    while act <= plan.act_count {
        let beats: Vec<&Beat> = plan.beats.iter().filter(|b| b.act == act).collect();
        let goal = beats.iter().map(|b| b.title.as_str()).collect::<Vec<_>>().join(" → ");
        acts.push(ActPlan {
            act,
            goal: if goal.is_empty() { ["act ", &number(act)].concat() } else { goal },
            endpoint: beats.last().map_or("a turning point", |b| &b.emotional_goal).to_owned(),
            focus_arc: beats
                .first()
                .and_then(|b| b.focus.first())
                .or_else(|| world.characters.first().map(|c| &c.id))
                .map_or("the cast", String::as_str)
                .to_owned(),
            ..Default::default()
        });
        act += 1.0;
    }
    let mut chapters = Vec::new();
    let mut index = 0.0;
    while index < plan.total_chapters {
        let beat = beat_for(world, index);
        chapters.push(ChapterBeat {
            index,
            act: beat.act,
            dramatic_question: ["Will this chapter land \"", &beat.emotional_goal, "\"?"].concat(),
            intent: beat.emotional_goal,
            ..Default::default()
        });
        index += 1.0;
    }
    ArcOutline { acts, chapters, source: "fallback".to_owned(), rest: Ordered::default() }
}

/// With what is planted and paid off, from the beats and the cast.
pub fn detailed(world: &World) -> ArcOutline {
    let mut outline = skeleton(world);
    let last = ["what remains".to_owned()];
    let motifs: &[String] = if world.motifs.is_empty() { &last } else { &world.motifs };
    for beat in &mut outline.chapters {
        let story = beat_for(world, beat.index);
        let focus_id = story.focus.first().or_else(|| world.characters.first().map(|c| &c.id));
        let focus = world.character(focus_id.map_or("the cast", String::as_str));
        let motif = &motifs[beat.index as usize % motifs.len()];
        if beat.act <= 3.0 {
            let name = focus.map_or("the focus character", |f| &f.name);
            beat.plant = vec![["A small detail about ", name, " tied to ", motif, "."].concat()];
        }
        if beat.act >= 3.0
            && let Some(focus) = focus
        {
            let secret = focus.secret.strip_prefix("Secretly ").unwrap_or(&focus.secret);
            let secret = secret.strip_suffix('.').unwrap_or(secret);
            beat.payoff = vec![["Pay off ", &focus.name, "'s ", secret, "."].concat()];
        }
        let name = focus.map_or("the cast", |f| &f.name);
        beat.dramatic_question = ["What does ", name, " risk to reach \"", &story.emotional_goal, "\"?"].concat();
        beat.intent = [&story.emotional_goal, " — centered on ", name, ", returning to ", motif, "."].concat();
    }
    outline
}

/// The beat of a chapter, the first or the last where there is none. None for an outline without chapters.
pub fn beat_for_chapter(outline: &ArcOutline, index: f64) -> Option<&ChapterBeat> {
    let last = outline.chapters.len().checked_sub(1)?;
    outline.chapters.get((index.max(0.0) as usize).min(last))
}
