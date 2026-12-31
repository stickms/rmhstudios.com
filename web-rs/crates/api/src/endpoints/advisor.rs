//! `POST /api/rmhcharacters/advisor` (`features/rmhcharacters/api/rmhcharacters.advisor.server.ts`): a question about
//! a character, answered by the model. The sheet and the talk are the client's, and all of it goes in as data.

use std::collections::HashSet;
use std::time::Duration;

use http::Method;
use serde::Serialize;

use crate::ai::{self, Call, framed};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json as Any};
use crate::limit::Limit;
use crate::reply::Json;
use crate::valid::{self, No, object};

const ASK: Limit = Limit::new("rmhc-advisor", 20.0, 60_000).by_member();
const KINDS: [&str; 13] = [
    "spell",
    "feat",
    "item",
    "weapon",
    "armor",
    "class",
    "subclass",
    "species",
    "ancestry",
    "heritage",
    "background",
    "archetype",
    "other",
];
const MOST_ANSWER: usize = 8_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/rmhcharacters/advisor", advise).limit(ASK)]
}

/// The member's turn, as the handler writes it.
struct Question(String);

impl Question {
    fn of(body: &Any) -> Result<Question, No> {
        let f = object(body)?;
        let game = match f.must("system", valid::one_of(&["dnd5e", "pf2e"]))? {
            "dnd5e" => "D&D 5e (2024 rules)",
            _ => "Pathfinder 2e (Remaster)",
        };
        let question = f.must("question", valid::trimmed(1..=1_000))?;
        let sheet = f.must("sheet", valid::text(0..=12_000))?;
        let turn = |value: &Any| {
            let turn = object(value)?;
            let role = turn.must("role", valid::one_of(&["user", "assistant"]))?;
            let content = turn.must("content", |v| valid::text(0..=4_000)(v).map(str::to_owned))?;
            Ok::<_, No>(format!("{}: {content}", if role == "user" { "Player" } else { "Advisor" }))
        };
        let turns = f.maybe("history", |value| valid::array(0..=6, turn)(value))?.unwrap_or_default();
        let history = turns.join("\n\n");
        let history = match history.is_empty() {
            true => String::new(),
            false => format!("EARLIER IN THIS CONVERSATION:\n{history}\n"),
        };
        let user =
            [&format!("GAME: {game}"), "", "CHARACTER SHEET:", sheet, "", &history, &format!("QUESTION: {question}")]
                .join("\n");
        Ok(Question(user))
    }
}

impl Input for Question {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Question::of(given.body)?)
    }
}

#[derive(Serialize)]
struct Recommendation {
    kind: &'static str,
    name: String,
    why: String,
}

#[derive(Serialize)]
struct Answer {
    answer: String,
    recommendations: Vec<Recommendation>,
}

/// `jsonFromModelText`: from the first brace to the last.
pub(super) fn object_in(raw: &str) -> Option<Any> {
    let (first, last) = (raw.find('{')?, raw.rfind('}')?);
    (last > first).then(|| Any::parse(&raw.as_bytes()[first..=last]))?
}

/// The reply as `modelReply` takes it, or None.
fn structured(reply: &Any) -> Option<Answer> {
    let fields = object(reply).ok()?;
    let answer = match fields.get("answer") {
        None => "",
        Some(value) => value.as_str()?,
    };
    let entries = match fields.get("recommendations") {
        None => &[][..],
        Some(value) => value.as_array()?,
    };
    let mut read = Vec::new();
    for entry in entries {
        let entry = object(entry).ok()?;
        let said = |name: &str| match entry.get(name) {
            None => Some(None),
            Some(value) => value.as_str().map(Some),
        };
        read.push((said("kind")?, said("name")?, said("why")?));
    }
    let mut seen = HashSet::new();
    let mut recommendations = Vec::new();
    for (kind, name, why) in read {
        let name = js::stored(&js::one_line(name.unwrap_or_default()), 120);
        if name.is_empty() || !seen.insert(name.to_lowercase()) {
            continue;
        }
        let kind = kind.map(|kind| js::trim(&kind.to_lowercase()).to_owned()).unwrap_or_else(|| "other".to_owned());
        let kind = KINDS.iter().find(|known| **known == kind).copied().unwrap_or("other");
        recommendations.push(Recommendation { kind, name, why: js::stored(js::trim(why.unwrap_or_default()), 600) });
        if recommendations.len() == 8 {
            break;
        }
    }
    Some(Answer { answer: js::stored(js::trim(answer), MOST_ANSWER), recommendations })
}

/// A reply that is no such JSON is shown as prose: a slip in form should not cost the player the answer.
fn read_reply(raw: &str) -> Answer {
    object_in(raw)
        .as_ref()
        .and_then(structured)
        .unwrap_or_else(|| Answer { answer: js::stored(js::trim(raw), MOST_ANSWER), recommendations: Vec::new() })
}

async fn advise(ctx: Ctx, Question(user): Question) -> Result<Json<Answer>, Fail> {
    let me = ctx.me()?.id.clone();
    if ai::Provider::from_env().is_none() {
        return Err(ai::unavailable());
    }
    ai::assert_budget(&ctx.app, &me).await?;
    let system = framed::system(framed::CHARACTER_ADVISOR);
    let call = Call {
        task: "concierge",
        user: Some(&me),
        prompt: Some(("rmhcharacters-advisor", 2)),
        json: true,
        timeout: Duration::from_secs(45),
        ..Call::new(system, framed::as_data(&user), 2_400, 0.4)
    };
    let reply = read_reply(&ai::complete(&ctx.app, call).await?);
    if reply.answer.is_empty() && reply.recommendations.is_empty() {
        return Err(ai::unavailable());
    }
    Ok(Json(reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_is_read_leniently() {
        let read = read_reply(
            "```json\n{\"answer\":\" a \",\"recommendations\":[{\"kind\":\" Spell \",\"name\":\"Fire  ball\"},\
             {\"name\":\"fire ball\"},{\"why\":\"x\"}]}\n```",
        );
        assert_eq!((read.answer.as_str(), read.recommendations.len()), ("a", 1));
        assert_eq!((read.recommendations[0].kind, read.recommendations[0].name.as_str()), ("spell", "Fire ball"));
        assert_eq!(read_reply("{\"answer\":1}").answer, "{\"answer\":1}");
    }
}
