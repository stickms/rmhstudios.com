//! `gen/dedupe.ts`: a line said twice in a chapter is said once.

use super::world::GenScene;
use crate::engine::rng::is_space;

fn normalize(text: &str) -> String {
    let lower = text.to_lowercase();
    let kept: String = lower.chars().filter(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || is_space(c)).collect();
    kept.split(is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

pub fn drop_duplicate_nodes(scenes: &[GenScene]) -> Vec<GenScene> {
    let mut seen: Vec<String> = Vec::new();
    scenes
        .iter()
        .map(|scene| {
            let mut kept = scene.clone();
            kept.nodes.retain(|node| {
                if node.choices.as_ref().is_some_and(|c| !c.is_empty()) {
                    return true;
                }
                let key = normalize(&node.text);
                if key.is_empty() || key.split(' ').count() <= 2 {
                    return true;
                }
                if seen.contains(&key) {
                    return false;
                }
                seen.push(key);
                true
            });
            if kept.nodes.is_empty() {
                kept.nodes.extend(scene.nodes.first().cloned());
            }
            kept
        })
        .collect()
}
