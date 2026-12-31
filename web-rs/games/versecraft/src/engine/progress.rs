//! `progress.ts`: the catalog of chapters, routes and endings, and how far a reader is.

use serde::{Deserialize, Serialize};

use super::data::{CHAPTERS, PROGRESS};
use super::scoring::round;
use super::types::State;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub completed_chapters: Vec<String>,
    pub unlocked_endings: Vec<String>,
    pub completed_routes: Vec<String>,
    pub total_poems_written: f64,
    pub total_playtime: f64,
}

pub fn percentage(progress: &Progress) -> f64 {
    let chapters = progress.completed_chapters.len() as f64 / PROGRESS.chapters.len() as f64;
    let endings = progress.unlocked_endings.len() as f64 / PROGRESS.endings.len() as f64;
    let routes = progress.completed_routes.len() as f64 / PROGRESS.routes.len() as f64;
    round((chapters * 0.5 + endings * 0.35 + routes * 0.15) * 100.0)
}

pub fn act_number(chapter: &str) -> f64 {
    PROGRESS.chapters.iter().find(|c| c.id.0 == chapter).map_or(0.0, |c| c.act)
}

/// The next chapter in the catalog that has been written.
pub fn next_chapter(current: &str) -> Option<&'static str> {
    let at = PROGRESS.chapters.iter().position(|c| c.id.0 == current)?;
    PROGRESS.chapters.0[at + 1..].iter().map(|c| c.id.0).find(|id| CHAPTERS.iter().any(|c| c.id.0 == *id))
}

/// How far this state is.
pub fn local(state: &State) -> Progress {
    Progress {
        completed_chapters: state.completed_chapters.clone(),
        unlocked_endings: Vec::new(),
        completed_routes: state.affinity.iter().filter(|(_, a)| a.route_completed).map(|(id, _)| id.clone()).collect(),
        total_poems_written: state.total_poems_written,
        total_playtime: state.playtime,
    }
}

/// The device's progress with the account's, the longer of each (the progress screen).
pub fn merged(local: Progress, account: Option<&Progress>) -> Progress {
    let Some(account) = account else { return local };
    let longer = |theirs: &[String], ours: Vec<String>| {
        if theirs.len() > ours.len() { theirs.to_vec() } else { ours }
    };
    Progress {
        completed_chapters: longer(&account.completed_chapters, local.completed_chapters),
        unlocked_endings: account.unlocked_endings.clone(),
        completed_routes: longer(&account.completed_routes, local.completed_routes),
        total_poems_written: account.total_poems_written.max(local.total_poems_written),
        total_playtime: account.total_playtime.max(local.total_playtime),
    }
}
