//! `lib/rmhmusic/score/ties.ts`: which tied heads connect to which.

use serde::Serialize;

use super::schema::{NoteHead, ScoreDoc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TieEnd {
    pub measure: usize,
    pub event: usize,
    pub head: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TiePair {
    pub from: TieEnd,
    pub to: TieEnd,
}

fn same_pitch(a: &NoteHead, b: &NoteHead) -> bool {
    a.pitch == b.pitch
}

pub fn tie_pairs(doc: &ScoreDoc) -> Vec<TiePair> {
    let mut pairs = Vec::new();
    for (m, measure) in doc.measures.iter().enumerate() {
        for (i, e) in measure.events.iter().enumerate() {
            if !e.is_note() {
                continue;
            }
            let next = match measure.events.get(i + 1) {
                Some(next) => Some((m, i + 1, next)),
                None => doc.measures.get(m + 1).and_then(|x| x.events.first()).map(|first| (m + 1, 0, first)),
            };
            let Some((measure, event, target)) = next.filter(|(_, _, e)| e.is_note()) else { continue };
            for (head, h) in e.heads.iter().enumerate() {
                if !h.tied() {
                    continue;
                }
                if let Some(to) = target.heads.iter().position(|n| same_pitch(n, h)) {
                    pairs.push(TiePair {
                        from: TieEnd { measure: m, event: i, head },
                        to: TieEnd { measure, event, head: to },
                    });
                }
            }
        }
    }
    pairs
}
