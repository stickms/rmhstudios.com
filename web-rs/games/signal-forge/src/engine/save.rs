//! What is kept of a player: the run they are in and how far they have come. It is one JSON value on their account,
//! `{ v: 2, run, meta }`, in the TypeScript game's shape. A run from before that game (`floor`, `playerHp`) or one that
//! names what no table has cannot be gone on with. It is retired: the menu says how far it came.

use kit::json::{self, Loose, Raw};
use serde::{Deserialize, Deserializer, Serialize};

use super::balance::max_ascension;
use super::data;
use super::state::{Phase, Run};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    /// The highest Ascension that may be begun.
    #[serde(deserialize_with = "whole")]
    pub ascension_unlocked: i32,
    #[serde(deserialize_with = "whole")]
    pub wins: i32,
    #[serde(deserialize_with = "whole")]
    pub runs: i32,
    #[serde(deserialize_with = "yes")]
    pub tutorial_done: bool,
}

fn loose<'de, D: Deserializer<'de>>(from: D) -> Result<Option<i32>, D::Error> {
    Ok(Loose::deserialize(from)?.number.map(|n| n.floor() as i32))
}

/// Nonsense and what is below none is none.
fn whole<'de, D: Deserializer<'de>>(from: D) -> Result<i32, D::Error> {
    Ok(loose(from)?.unwrap_or(0).max(0))
}

fn yes<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(Loose::deserialize(from)?.flag == Some(true))
}

impl Meta {
    pub fn read(raw: &str) -> Self {
        let mut meta: Self = json::read(raw).unwrap_or_default();
        meta.ascension_unlocked = meta.ascension_unlocked.min(max_ascension());
        meta
    }

    /// The further of the two in everything.
    pub fn and(self, other: Self) -> Self {
        Self {
            ascension_unlocked: self.ascension_unlocked.max(other.ascension_unlocked),
            wins: self.wins.max(other.wins),
            runs: self.runs.max(other.runs),
            tutorial_done: self.tutorial_done || other.tutorial_done,
        }
    }

    /// After a run: a win opens the next Ascension.
    pub fn after(self, run: &Run) -> Self {
        let won = run.phase == Phase::Victory;
        let next = self.ascension_unlocked.max(run.ascension + 1).min(max_ascension());
        Self {
            runs: self.runs + 1,
            wins: self.wins + i32::from(won),
            ascension_unlocked: if won { next } else { self.ascension_unlocked },
            ..self
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Saved {
    Nothing,
    Run(Box<Run>),
    /// How far a run came that cannot be gone on with.
    Retired {
        floor: i32,
        score: i32,
    },
}

fn playable(run: &Run) -> bool {
    let cards = |mut pile: std::slice::Iter<super::state::Inst>| pile.all(|inst| data::has_card(&inst.id));
    run.v == 2
        && (1..=3).contains(&run.act)
        && cards(run.deck.iter())
        && run.relics.iter().all(|id| data::has_relic(id))
        && run.event.as_ref().is_none_or(|event| data::has_event(&event.id))
        && run.shop.as_ref().is_none_or(|shop| {
            shop.cards.iter().all(|ware| data::has_card(&ware.id))
                && shop.relics.iter().all(|ware| data::has_relic(&ware.id))
        })
        && run.reward.as_ref().is_none_or(|reward| {
            reward.cards.iter().all(|id| data::has_card(id))
                && reward.relic.iter().chain(reward.relics.iter().flatten()).all(|id| data::has_relic(id))
        })
        && run.combat.as_ref().is_none_or(|c| {
            [&c.hand, &c.draw, &c.discard, &c.exhausted].into_iter().all(|pile| cards(pile.iter()))
                && c.enemies.iter().all(|foe| {
                    data::has_enemy(&foe.id) && foe.intent < data::enemy(&foe.id).moves.len() && foe.max_hp > 0
                })
        })
        // A phase needs what it shows.
        && match run.phase {
            Phase::Combat => run.combat.is_some(),
            Phase::Reward | Phase::BossReward => run.reward.is_some(),
            Phase::Shop => run.shop.is_some(),
            Phase::Event => run.event.is_some(),
            Phase::Pick => run.pick.is_some(),
            _ => true,
        }
}

/// What may be there, each part still as it came.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Held {
    #[serde(deserialize_with = "loose")]
    v: Option<i32>,
    run: Option<Raw>,
    meta: Option<Raw>,
    // Of the game before.
    #[serde(deserialize_with = "loose")]
    floor: Option<i32>,
    #[serde(deserialize_with = "loose")]
    player_hp: Option<i32>,
    #[serde(deserialize_with = "loose")]
    score: Option<i32>,
}

/// How far a run came that is not read further.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Reached {
    #[serde(deserialize_with = "loose")]
    row: Option<i32>,
    #[serde(deserialize_with = "loose")]
    score: Option<i32>,
}

/// Sorts whatever the account holds.
pub fn read(text: &str) -> (Saved, Meta) {
    let held: Held = json::read(text).unwrap_or_default();
    let retired =
        |floor: i32, score: Option<i32>| Saved::Retired { floor: floor.max(1), score: score.unwrap_or(0).max(0) };
    if held.v == Some(2) {
        let meta = held.meta.map_or_else(Meta::default, |meta| Meta::read(&meta.0));
        let Some(run) = held.run else { return (Saved::Nothing, meta) };
        return match json::read::<Run>(&run.0) {
            Some(run) if playable(&run) => (Saved::Run(Box::new(run)), meta),
            _ => {
                let reached: Reached = json::read(&run.0).unwrap_or_default();
                (retired(reached.row.unwrap_or(0) + 1, reached.score), meta)
            }
        };
    }
    if held.floor.or(held.player_hp).is_some() {
        return (retired(held.floor.unwrap_or(1), held.score), Meta::default());
    }
    (Saved::Nothing, Meta::default())
}

/// What is written to the account.
#[derive(Serialize)]
pub struct Blob<'a> {
    v: u8,
    run: Option<&'a Run>,
    meta: Meta,
}

pub fn write(run: Option<&Run>, meta: Meta) -> Blob<'_> {
    Blob { v: 2, run: run.filter(|run| !run.tutorial), meta }
}

#[cfg(test)]
mod tests {
    use super::super::state::Mode;
    use serde_json::{Value, json};

    use super::*;

    fn value(run: Option<&Run>, meta: Meta) -> Value {
        serde_json::to_value(write(run, meta)).unwrap()
    }
    fn sorted(raw: &Value) -> (Saved, Meta) {
        read(&raw.to_string())
    }

    #[test]
    fn a_run_comes_back_as_it_was() {
        let run = Run::new(5, 3, Mode::Timed);
        let meta = Meta { ascension_unlocked: 4, wins: 2, runs: 9, tutorial_done: true };
        assert_eq!(sorted(&value(Some(&run), meta)), (Saved::Run(Box::new(run)), meta));
        assert_eq!(sorted(&value(Some(&super::super::tutorial::run()), meta)), (Saved::Nothing, meta));
    }

    #[test]
    fn what_cannot_be_gone_on_with_is_retired() {
        let old = json!({ "floor": 12, "playerHp": 30, "score": 900, "deckList": [] });
        assert_eq!(sorted(&old), (Saved::Retired { floor: 12, score: 900 }, Meta::default()));
        let mut gone = value(Some(&Run::new(5, 0, Mode::Steady)), Meta::default());
        gone["run"]["row"] = 4.into();
        gone["run"]["score"] = 700.into();
        gone["run"]["deck"][0]["id"] = "a_card_there_was".into();
        assert_eq!(sorted(&gone).0, Saved::Retired { floor: 5, score: 700 });
        // A phase without what it shows.
        let mut half = value(Some(&Run::new(5, 0, Mode::Steady)), Meta::default());
        half["run"]["phase"] = "shop".into();
        assert!(matches!(sorted(&half).0, Saved::Retired { .. }));
    }

    #[test]
    fn nonsense_is_nothing() {
        for raw in [json!(null), json!(7), json!([]), json!({}), json!({ "v": 3 }), json!({ "v": 2 })] {
            assert_eq!(sorted(&raw), (Saved::Nothing, Meta::default()), "{raw}");
        }
        let odd = json!({ "ascensionUnlocked": 99, "wins": -3, "runs": 2.9, "tutorialDone": 1 });
        assert_eq!(
            Meta::read(&odd.to_string()),
            Meta { ascension_unlocked: 10, wins: 0, runs: 2, tutorial_done: false }
        );
    }
}
