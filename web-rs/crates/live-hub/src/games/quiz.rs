//! `lib/rmhstudy/quiz.ts`, with the part of `lib/study/practice-test.ts` it uses (multiple choice, asked front to back)
//! and `lib/rmhstudy/quiz-cards.server.ts`: who may show a deck to a room, and which of its cards.

use std::collections::HashSet;

use serde_json::{Value, json};
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::{self, At};
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

use super::shared::pick;

const QUESTION_MS: u64 = 20_000;
pub const REVEAL_MS: u64 = 5_000;
const BLANK: &str = "[…]";

pub struct Card {
    front: String,
    back: String,
    cloze: Option<i32>,
    note: String,
}

struct Question {
    prompt: String,
    options: Vec<String>,
    answer: usize,
}

pub struct Quiz {
    title: String,
    questions: Vec<Question>,
    index: usize,
    /// `question`, `reveal` or `ended`.
    pub phase: &'static str,
    pub deadline: u64,
    eligible: Vec<String>,
    answers: Vec<(String, usize)>,
    /// In the order of their first answers: user, name, score.
    scores: Vec<(String, String, u32)>,
    last_reveal: Value,
}

/// `normalizeAnswer`.
fn normalize(text: &str) -> String {
    let kept: String = text
        .to_lowercase()
        .nfkd()
        .filter(|c| {
            !matches!(c.general_category_group(), GeneralCategoryGroup::Mark | GeneralCategoryGroup::Punctuation)
        })
        .collect();
    kept.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `maskClozeText`: a text that does not parse is shown as it is.
fn mask(text: &str, active: i32) -> String {
    let (mut out, mut rest, mut found) = (String::new(), text, HashSet::new());
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("{{c") {
            let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            if digits > 0
                && let Some(body) = after[digits..].strip_prefix("::")
            {
                let Some(close) = body.find("}}") else { return text.to_owned() };
                let inner = &body[..close];
                let index: i32 = after[..digits].parse().unwrap_or(0);
                let (answer, hint) = inner.split_once("::").unwrap_or((inner, ""));
                let (answer, hint) = (js::trim(answer), js::trim(hint));
                if has_cloze(inner) || !(1..=999).contains(&index) || answer.is_empty() {
                    return text.to_owned();
                }
                found.insert(index);
                if index != active {
                    out.push_str(answer);
                } else if hint.is_empty() {
                    out.push_str(BLANK);
                } else {
                    out.push_str(&format!("[{hint}]"));
                }
                rest = &body[close + 2..];
                continue;
            }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if found.is_empty() || found.len() > CLOZE_MOST { text.to_owned() } else { out }
}

const CLOZE_MOST: usize = 20;

fn has_cloze(text: &str) -> bool {
    text.match_indices("{{c").any(|(at, _)| {
        let after = &text[at + 3..];
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        rest.len() < after.len() && rest.starts_with("::")
    })
}

fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, pick(i + 1));
    }
}

/// `buildQuizQuestions`: empty when the deck has not four different answers.
fn questions(cards: &[Card], count: usize) -> Vec<Question> {
    let mut seen = HashSet::new();
    let answers: Vec<(&str, String, usize)> = cards
        .iter()
        .filter_map(|c| {
            let norm = normalize(&c.back);
            seen.insert(norm.clone()).then(|| (c.back.as_str(), norm, c.back.chars().count()))
        })
        .collect();
    if answers.len() < 4 {
        return Vec::new();
    }
    let mut order: Vec<&Card> = cards.iter().collect();
    shuffle(&mut order);
    let mut notes = HashSet::new();
    order.retain(|c| notes.insert(c.note.as_str()));
    order
        .into_iter()
        .take(count.min(15))
        .filter_map(|card| {
            let (norm, length) = (normalize(&card.back), card.back.chars().count());
            // The nine closest in length, ties broken by chance; three of them.
            let mut near: Vec<(f64, &str)> = answers
                .iter()
                .filter(|a| a.1 != norm)
                .map(|a| (a.2.abs_diff(length) as f64 + super::shared::random(), a.0))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(9);
            shuffle(&mut near);
            if near.len() < 3 {
                return None;
            }
            let mut options: Vec<String> = near.iter().take(3).map(|n| n.1.to_owned()).collect();
            options.push(card.back.clone());
            shuffle(&mut options);
            let answer = options.iter().position(|o| *o == card.back)?;
            let prompt = card.cloze.map_or_else(|| card.front.clone(), |at| mask(&card.front, at));
            Some(Question { prompt, options, answer })
        })
        .collect()
}

impl Quiz {
    /// None for a deck that cannot be quizzed.
    pub fn new(title: String, cards: &[Card], count: usize, present: Vec<String>, at: u64) -> Option<Quiz> {
        let questions = questions(cards, count);
        (!questions.is_empty()).then(|| Quiz {
            title,
            questions,
            index: 0,
            phase: "question",
            deadline: at + QUESTION_MS,
            eligible: present,
            answers: Vec::new(),
            scores: Vec::new(),
            last_reveal: Value::Null,
        })
    }

    pub fn len(&self) -> usize {
        self.questions.len()
    }

    pub fn question(&self) -> Value {
        let q = self.questions.get(self.index.min(self.len() - 1));
        json!({
            "deckTitle": self.title, "index": self.index, "total": self.len(),
            "prompt": q.map_or("", |q| &q.prompt), "options": q.map_or(&[][..], |q| &q.options),
            "deadline": self.deadline, "durationMs": QUESTION_MS,
        })
    }

    /// Whether the answer was taken.
    pub fn answer(&mut self, user: &str, name: &str, choice: Option<&Value>, at: u64) -> bool {
        if self.phase != "question" || at >= self.deadline {
            return false;
        }
        if !self.eligible.iter().any(|id| id == user) || self.chose(user).is_some() {
            return false;
        }
        let Some(choice) = choice.and_then(Value::as_f64) else { return false };
        if choice.fract() != 0.0 || choice < 0.0 || choice >= self.questions[self.index].options.len() as f64 {
            return false;
        }
        self.answers.push((user.to_owned(), choice as usize));
        if !self.scores.iter().any(|s| s.0 == user) {
            self.scores.push((user.to_owned(), name.to_owned(), 0));
        }
        true
    }

    pub fn all_answered(&self, present: &[String]) -> bool {
        let mut waiting = self.eligible.iter().filter(|id| present.contains(id)).peekable();
        waiting.peek().is_some() && waiting.all(|id| self.chose(id).is_some())
    }

    fn chose(&self, user: &str) -> Option<usize> {
        self.answers.iter().find(|a| a.0 == user).map(|a| a.1)
    }

    fn standings(&self) -> Vec<Value> {
        let mut rows = self.scores.clone();
        rows.sort_by(|a, b| {
            b.2.cmp(&a.2).then_with(|| js::compare_ids(&a.1, &b.1)).then_with(|| js::compare_ids(&a.0, &b.0))
        });
        rows.iter()
            .map(|r| {
                let place = rows.iter().position(|o| o.2 == r.2).unwrap_or(0) + 1;
                json!({ "userId": r.0, "userName": r.1, "score": r.2, "place": place })
            })
            .collect()
    }

    pub fn reveal(&mut self) -> Value {
        if self.phase != "question" && !self.last_reveal.is_null() {
            return self.last_reveal.clone();
        }
        let answer = self.questions[self.index].answer;
        let mut counts = vec![0; self.questions[self.index].options.len()];
        let mut correct = Vec::new();
        if self.phase == "question" {
            for (user, choice) in &self.answers {
                counts[*choice] += 1;
                if *choice == answer {
                    correct.push(user.clone());
                    if let Some(entry) = self.scores.iter_mut().find(|s| s.0 == *user) {
                        entry.2 += 1;
                    }
                }
            }
            self.phase = "reveal";
        }
        let view = json!({
            "index": self.index, "total": self.len(), "answerIndex": answer, "counts": counts,
            "correctUserIds": correct, "standings": self.standings(), "last": self.index + 1 >= self.len(),
        });
        self.last_reveal = view.clone();
        view
    }

    /// The next question opens (true), or the quiz is over.
    pub fn advance(&mut self, present: Vec<String>, at: u64) -> bool {
        if self.phase == "ended" || self.index + 1 >= self.len() {
            self.phase = "ended";
            return false;
        }
        self.index += 1;
        self.phase = "question";
        self.deadline = at + QUESTION_MS;
        self.eligible = present;
        self.answers.clear();
        self.last_reveal = Value::Null;
        true
    }

    pub fn end(&mut self) -> Value {
        self.phase = "ended";
        json!({ "deckTitle": self.title, "total": self.len(), "standings": self.standings() })
    }

    pub fn remove(&mut self, user: &str) {
        self.eligible.retain(|id| id != user);
        self.answers.retain(|a| a.0 != user);
        self.scores.retain(|s| s.0 != user);
    }

    pub fn snapshot(&self, user: &str) -> Value {
        json!({
            "phase": self.phase, "question": self.question(), "myChoice": self.chose(user),
            "canAnswer": self.eligible.iter().any(|id| id == user),
            "reveal": if self.phase == "reveal" { self.last_reveal.clone() } else { Value::Null },
            "standings": self.standings(),
        })
    }
}

/// `loadQuizCards`: the deck's title and cards, or what the host is told.
pub async fn load(
    db: &Db,
    host: &str,
    deck: &str,
    confirmed: bool,
) -> Result<Result<(String, Vec<Card>), &'static str>, Fail> {
    const MISSING: &str = "Deck not found";
    let Some(row) = db
        .one("live.quiz.deck", r#"select title, "isPublic", "userId" from "flashcard_deck" where id = $1"#, &[&deck])
        .await?
    else {
        return Ok(Err(MISSING));
    };
    let (title, public, owner): (String, bool, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    if !public {
        if owner != host {
            // `deckRole`: an accepted editor, no block either way, not banned.
            let editor = db
                .one(
                    "live.quiz.editor",
                    r#"select 1 from "deck_editor" e where e."deckId" = $1 and e."userId" = $2 and e.status = 'accepted'
                       and not exists (select 1 from "user_block" b where (b."blockerId" = $2 and b."blockedId" = $3)
                         or (b."blockerId" = $3 and b."blockedId" = $2))
                       and not exists (select 1 from "user" u where u.id = $2 and u."bannedUntil" > $4)"#,
                    &[&deck, &host, &owner, &At::now()],
                )
                .await?;
            return Ok(Err(if editor.is_some() {
                "Only the owner can quiz a room on a private deck"
            } else {
                MISSING
            }));
        }
        if !confirmed {
            return Ok(Err("Confirm that everyone in the room will see these cards"));
        }
    }
    // Text only: no picture (its own or its source's), no occlusion.
    let rows = db
        .all(
            "live.quiz.cards",
            r#"select c.front, c.back, c."clozeIndex", coalesce(c."sourceId", c.id) from "flashcard" c
               left join "flashcard" s on s.id = c."sourceId"
               where c."deckId" = $1 and not (c.kind in ('cloze', 'occlusion') and c."sourceId" is null)
               and c.kind <> 'occlusion' and coalesce(c."frontImageUrl", '') = '' and coalesce(c."backImageUrl", '') = ''
               and coalesce(s."frontImageUrl", '') = '' and coalesce(s."backImageUrl", '') = ''
               order by c.position, c."sourceId" asc nulls first, c."clozeIndex""#,
            &[&deck],
        )
        .await?;
    let cards = rows
        .iter()
        .map(|r| Ok(Card { front: r.try_get(0)?, back: r.try_get(1)?, cloze: r.try_get(2)?, note: r.try_get(3)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(Ok((title, cards)))
}
