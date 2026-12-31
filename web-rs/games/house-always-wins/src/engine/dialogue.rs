//! `dialogues.ts`: which beat a speaker says. The words are the TypeScript's own (`data/dialogues.json`).

use serde::{Deserialize, Serialize};

use super::data::DIALOGUES;
use super::save::Run;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub text: String,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub speaker: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dialogue {
    pub id: String,
    pub lines: Vec<Line>,
}

/// The beat called `name`, with its numbers put in.
pub fn beat(name: &str, numbers: &[(&str, f64)]) -> Dialogue {
    let fill = |text: &str| {
        let mut out = text.to_owned();
        for (mark, value) in numbers {
            let mark = ["@", mark, "@"].concat();
            if out.contains(&mark) {
                out = out.replace(&mark, &kit::js::short(*value));
            }
        }
        out
    };
    let Some(talk) = DIALOGUES.get(name) else { return Dialogue { id: name.to_owned(), lines: Vec::new() } };
    Dialogue {
        id: talk.id.0.to_owned(),
        lines: talk
            .lines
            .0
            .iter()
            .map(|line| Line {
                speaker: line.speaker.0.to_owned(),
                text: fill(&line.text),
                choices: line.choices.map(|choices| {
                    choices.0.iter().map(|c| Choice { text: fill(&c.text), action: c.action.0.to_owned() }).collect()
                }),
            })
            .collect(),
    }
}

/// `getNpcDialogue`.
pub fn npc(id: &str, run: &Run) -> Dialogue {
    match id {
        "dealer" => dealer(run),
        "janitor" => beat(if run.flag("key:key1") { "janitorDone" } else { "janitorHint" }, &[]),
        "witch" => beat(
            if !run.abilities.dash {
                "witchBefore"
            } else if !run.flag("key:key2") {
                "witchPuzzle"
            } else {
                "witchDone"
            },
            &[],
        ),
        "guard" => beat(
            if !run.abilities.wall_grip {
                "guardBefore"
            } else if !run.flag("key:key3") {
                "guardAfter"
            } else {
                "guardDone"
            },
            &[],
        ),
        _ => {
            let name = if run.debt == 0.0 {
                "houseFree"
            } else if run.chips >= run.debt && run.debt > 0.0 {
                "houseCanPay"
            } else {
                "houseShortOf"
            };
            beat(name, &[("debt", run.debt), ("chips", run.chips)])
        }
    }
}

fn dealer(run: &Run) -> Dialogue {
    if !run.flag("talkedDealer") {
        return beat("dealerIntro", &[]);
    }
    if run.keys >= 3.0 {
        return beat("dealerReady", &[]);
    }
    let pays = run.chips > 0.0 && run.debt > 0.0;
    let name = match (run.debt > 50.0, pays) {
        (false, false) => "dealerKeys",
        (false, true) => "dealerKeysPay",
        (true, false) => "dealerDebt",
        (true, true) => "dealerDebtPay",
    };
    beat(name, &[("keys", run.keys), ("debt", run.debt), ("pay", run.chips.min(run.debt))])
}

/// `dealerHintLine`.
pub fn hint(run: &Run) -> Dialogue {
    let a = run.abilities;
    let name = if a.double_jump && !a.dash {
        "hintCoin"
    } else if a.dash && !a.wall_grip {
        "hintDash"
    } else if a.wall_grip {
        "hintAll"
    } else {
        "hintFirst"
    };
    beat(name, &[])
}
