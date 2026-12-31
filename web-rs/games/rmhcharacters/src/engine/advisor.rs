//! The advisor conversations, one per character, kept while the page is open (`advisor-store.ts`). The caller sends what
//! [`Advisor::ask`] returns to `POST /api/rmhcharacters/advisor` and hands the answer to [`Advisor::answered`].

use serde::{Deserialize, Serialize};

use super::factory::cut;
pub use super::recommend::Recommendation;
use super::summary::{advisor_sheet, limits};
use super::types::*;

pub const ADVISOR_PATH: &str = "/api/rmhcharacters/advisor";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdvisorTurn {
    /// `user` or `assistant`.
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recommendations: Vec<Recommendation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AdvisorFailure {
    Limited,
    Unavailable,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub turns: Vec<AdvisorTurn>,
    pub busy: bool,
    pub error: Option<AdvisorFailure>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct History {
    pub role: String,
    pub content: String,
}

/// The request's body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ask {
    pub system: GameSystem,
    pub question: String,
    pub sheet: String,
    pub history: Vec<History>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AdvisorReply {
    pub answer: String,
    #[serde(default)]
    pub recommendations: Vec<Recommendation>,
}

#[derive(Clone, Debug, Default)]
pub struct Advisor {
    pub threads: Dict<Thread>,
}

impl Advisor {
    pub fn thread(&self, id: &str) -> Thread {
        self.threads.get(id).cloned().unwrap_or_default()
    }

    /// None when there is nothing to send (an empty question, or one still on its way).
    pub fn ask(&mut self, c: &Character, question: &str) -> Option<Ask> {
        let q = cut(question.trim(), limits::QUESTION);
        let mut thread = self.thread(&c.id);
        if q.is_empty() || thread.busy {
            return None;
        }
        let from = thread.turns.len().saturating_sub(limits::TURNS);
        let history = thread.turns[from..]
            .iter()
            .map(|x| {
                let content = if x.recommendations.is_empty() {
                    x.content.clone()
                } else {
                    let named: Vec<String> =
                        x.recommendations.iter().map(|r| format!("{} ({})", r.name, r.kind)).collect();
                    format!("{}\n\nRecommended: {}", x.content, named.join(", "))
                };
                History { role: x.role.clone(), content: cut(&content, limits::TURN) }
            })
            .collect();
        thread.busy = true;
        thread.error = None;
        thread.turns.push(AdvisorTurn { role: "user".into(), content: q.clone(), recommendations: Vec::new() });
        self.threads.insert(c.id.clone(), thread);
        Some(Ask { system: c.system(), question: q, sheet: advisor_sheet(c), history })
    }

    /// The answer to the last question; `status` is the response's (0 when nobody answered).
    pub fn answered(&mut self, id: &str, status: u16, reply: Option<AdvisorReply>) {
        let mut thread = self.thread(id);
        thread.busy = false;
        match reply {
            Some(reply) => thread.turns.push(AdvisorTurn {
                role: "assistant".into(),
                content: reply.answer,
                recommendations: reply.recommendations,
            }),
            None => {
                thread.error = Some(match status {
                    429 => AdvisorFailure::Limited,
                    503 => AdvisorFailure::Unavailable,
                    _ => AdvisorFailure::Failed,
                });
            }
        }
        self.threads.insert(id, thread);
    }

    pub fn clear(&mut self, id: &str) {
        let mut thread = self.thread(id);
        thread.turns.clear();
        thread.error = None;
        self.threads.insert(id, thread);
    }
}
