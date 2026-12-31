//! `server/rmhbox/minigames/undercover-editor`.
//!
//! Who edits which story is told to that editor alone, to spectators, and to everybody at the reveal.

use std::path::Path;

use rmhbox_rules::constants::{
    UE_CHAR_WRITTEN_BONUS, UE_CORRECT_MATCH_BONUS, UE_EDIT_TIMEOUT_SECONDS, UE_FALSE_MATCH_CAUSED_BONUS,
    UE_WORD_EDITED_BONUS, UE_WRITE_TIMEOUT_SECONDS,
};
use rmhbox_rules::games::undercover_editor::{
    MAX_SENTENCE, MAX_WORD, MIN_SENTENCE, READING_AUTO_ADVANCE_SECONDS, REVIEW_TIMEOUT_SECONDS,
};
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

/// JavaScript's `\s`.
fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// `replace(/<[^>]*>/g, '')`.
fn sanitize(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else { break };
        out.push_str(&rest[..open]);
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(space).filter(|w| !w.is_empty())
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A string field of an object, at least one long.
fn id<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data.get(key)?.as_str().filter(|s| !s.is_empty())
}

/// An entry of a map that keeps the order things were put in, as a JavaScript `Map` does.
fn set<V>(map: &mut Vec<(String, V)>, key: &str, value: V) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key.to_owned(), value)),
    }
}

fn get<'a, V>(map: &'a [(String, V)], key: &str) -> Option<&'a V> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Setup,
    Write,
    Edit,
    Reading,
    Review,
    Reveal,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Setup => "SETUP",
            Phase::Write => "WRITE",
            Phase::Edit => "EDIT",
            Phase::Reading => "READING",
            Phase::Review => "REVIEW",
            Phase::Reveal => "REVEAL",
        }
    }
}

struct Sentence {
    author_id: String,
    author_name: String,
    text: String,
    original: String,
    round: i64,
    words: Vec<String>,
}

impl Sentence {
    fn view(&self) -> Value {
        json!({ "authorName": self.author_name, "text": self.text, "roundNumber": self.round })
    }
}

struct Edit {
    sentence: usize,
    word: usize,
    original: String,
    new: String,
    round: i64,
}

/// A story's id is its owner's.
struct Story {
    id: String,
    prompt: String,
    owner_name: String,
    editor: String,
    sentences: Vec<Sentence>,
    edits: Vec<Edit>,
}

impl Story {
    fn views(&self) -> Vec<Value> {
        self.sentences.iter().map(Sentence::view).collect()
    }
}

pub struct UndercoverEditor {
    prompts: Vec<String>,
    used: Vec<usize>,
    started_at: u64,
    action_log: Vec<Value>,
    breakdowns: Vec<(String, Value)>,
    transition: TimerId,
    reading_auto: Option<TimerId>,
    players: Vec<String>,
    write_round: i64,
    step: i64,
    total_steps: i64,
    phase: Phase,
    stories: Vec<Story>,
    /// Editor to the story they edit.
    editors: Vec<(String, String)>,
    write_for: Vec<(String, String)>,
    submissions: Vec<(String, String)>,
    edits_done: Vec<(String, bool)>,
    /// Guesser to their pairs of story and editor.
    guesses: Vec<(String, Vec<(String, String)>)>,
    locked: Vec<String>,
    scores: Vec<(String, i64)>,
    phase_ends_at: u64,
    reading_story: usize,
    reading_sentence: usize,
    assignment_order: Vec<String>,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("undercover-editor/prompts.json")).ok()?;
    let raw: Vec<Value> = serde_json::from_str(&text).ok()?;
    let prompts: Vec<String> = raw
        .iter()
        .filter_map(|p| {
            id(p, "genre")?;
            id(p, "mood")?;
            p.get("text")?.as_str().filter(|t| units(t) >= 10).map(str::to_owned)
        })
        .collect();
    if prompts.is_empty() {
        return None;
    }
    Some(Box::new(UndercoverEditor {
        prompts,
        used: Vec::new(),
        started_at: 0,
        action_log: Vec::new(),
        breakdowns: Vec::new(),
        transition: TimerId::default(),
        reading_auto: None,
        players: Vec::new(),
        write_round: 0,
        step: 0,
        total_steps: 0,
        phase: Phase::Setup,
        stories: Vec::new(),
        editors: Vec::new(),
        write_for: Vec::new(),
        submissions: Vec::new(),
        edits_done: Vec::new(),
        guesses: Vec::new(),
        locked: Vec::new(),
        scores: Vec::new(),
        phase_ends_at: 0,
        reading_story: 0,
        reading_sentence: 0,
        assignment_order: Vec::new(),
    }))
}

impl UndercoverEditor {
    fn story(&self, story_id: &str) -> Option<&Story> {
        self.stories.iter().find(|s| s.id == story_id)
    }

    fn connected(cx: &Cx, user_id: &str) -> bool {
        cx.env.player(user_id).is_some_and(|p| p.is_connected)
    }

    fn host_connected(cx: &Cx) -> bool {
        Self::connected(cx, &cx.env.host_id)
    }

    fn score(&self, user_id: &str) -> i64 {
        get(&self.scores, user_id).copied().unwrap_or(0)
    }

    fn log(&mut self, kind: &str, payload: Value, now: u64) {
        self.action_log.push(json!({ "type": kind, "payload": payload, "timestamp": now }));
    }

    fn schedule(&mut self, kind: &'static str, seconds: i64, cx: &mut Cx) {
        cx.cancel(self.transition);
        self.transition = cx.after(seconds.max(0) as u64 * 1000, Tag::new(kind));
    }

    fn unschedule(&mut self, cx: &mut Cx) {
        cx.cancel(self.transition);
        self.transition = TimerId::default();
        cx.clear_phase_timer();
    }

    fn error(cx: &mut Cx, user_id: &str, message: &str) {
        cx.player_action(user_id, json!({ "type": "UE_ERROR", "message": message }));
    }

    fn start_write(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.write_round += 1;
        let n = self.players.len();
        if self.write_round > n as i64 {
            return self.start_reading(cx);
        }
        self.step += 1;
        self.phase = Phase::Write;
        let timeout = cx.setting_num("writeTimeout", UE_WRITE_TIMEOUT_SECONDS);
        self.phase_ends_at = cx.now + timeout.max(0) as u64 * 1000;

        self.submissions.clear();
        let round = self.write_round as usize - 1;
        self.write_for = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), self.assignment_order[(i + round) % n].clone()))
            .collect();

        cx.round(self.step, self.total_steps);
        self.log("write_start", json!({ "writeRound": self.write_round, "step": self.step }), cx.now);
        cx.game_action(json!({
            "type": "UE_WRITE_START",
            "writeRound": self.write_round,
            "step": self.step,
            "totalSteps": self.total_steps,
            "writeDurationSeconds": timeout,
        }));
        for (player, story_id) in &self.write_for {
            let story = self.story(story_id);
            cx.player_action(
                player,
                json!({
                    "type": "UE_WRITE_ASSIGNMENT",
                    "storyId": story_id,
                    "storyOwnerName": story.map_or("Unknown", |s| &s.owner_name),
                    "prompt": story.map_or("", |s| &s.prompt),
                    "sentences": story.map(Story::views).unwrap_or_default(),
                }),
            );
        }
        cx.start_phase_timer(timeout);
        self.schedule("write", timeout, cx);
    }

    fn end_write(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Write {
            return;
        }
        self.unschedule(cx);
        for (player, story_id) in &self.write_for {
            let text = get(&self.submissions, player).map_or("...", String::as_str);
            let Some(story) = self.stories.iter_mut().find(|s| s.id == *story_id) else { continue };
            story.sentences.push(Sentence {
                author_id: player.clone(),
                author_name: cx.env.name(player).to_owned(),
                text: text.to_owned(),
                original: text.to_owned(),
                round: self.write_round,
                words: words(text).map(str::to_owned).collect(),
            });
        }
        self.broadcast_stories(cx);
        self.start_edit(cx);
    }

    fn check_write_complete(&mut self, cx: &mut Cx) {
        if self.submissions.len() >= self.players.len() {
            self.end_write(cx);
        }
    }

    fn start_edit(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.step += 1;
        self.phase = Phase::Edit;
        let timeout = cx.setting_num("editTimeout", UE_EDIT_TIMEOUT_SECONDS);
        self.phase_ends_at = cx.now + timeout.max(0) as u64 * 1000;
        cx.round(self.step, self.total_steps);
        self.edits_done = self.editors.iter().map(|(editor, _)| (editor.clone(), false)).collect();
        cx.game_action(json!({
            "type": "UE_EDIT_START",
            "writeRound": self.write_round,
            "step": self.step,
            "editDurationSeconds": timeout,
        }));
        for (editor, story_id) in self.editors.clone() {
            if !Self::connected(cx, &editor) {
                set(&mut self.edits_done, &editor, true);
                continue;
            }
            if let Some(story) = self.editable(&story_id) {
                cx.player_action(
                    &editor,
                    json!({ "type": "UE_EDIT_PROMPT", "story": story, "editDurationSeconds": timeout }),
                );
            }
        }
        cx.start_phase_timer(timeout);
        self.schedule("edit", timeout, cx);
        self.check_edit_complete(cx);
    }

    fn end_edit(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Edit {
            return;
        }
        self.unschedule(cx);
        self.broadcast_stories(cx);
        self.start_write(cx);
    }

    fn check_edit_complete(&mut self, cx: &mut Cx) {
        if self.edits_done.iter().all(|(_, done)| *done) {
            self.end_edit(cx);
        }
    }

    fn reading_list(&self) -> Vec<Value> {
        self.stories
            .iter()
            .map(|s| {
                json!({
                    "storyId": s.id, "ownerName": s.owner_name, "prompt": s.prompt,
                    "sentenceCount": s.sentences.len(),
                })
            })
            .collect()
    }

    fn start_reading(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.phase = Phase::Reading;
        self.phase_ends_at = 0;
        self.reading_story = 0;
        self.reading_sentence = 0;
        self.log("reading_start", json!({ "storyCount": self.stories.len() }), cx.now);
        cx.game_action(json!({
            "type": "UE_READING_START",
            "stories": self.reading_list(),
            "readingStoryIndex": 0,
            "readingSentenceIndex": 0,
        }));
        cx.start_infinite_phase_timer(false);
        // The host may already be gone.
        self.arm_autopilot(cx);
    }

    fn arm_autopilot(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Reading || Self::host_connected(cx) || self.reading_auto.is_some() {
            return;
        }
        self.reading_auto = Some(cx.after(READING_AUTO_ADVANCE_SECONDS as u64 * 1000, Tag::new("auto")));
    }

    fn stop_autopilot(&mut self, cx: &mut Cx) {
        if let Some(id) = self.reading_auto.take() {
            cx.cancel(id);
        }
    }

    fn reveal_next_sentence(&mut self, cx: &mut Cx) {
        let Some(sentence) = self.stories.get(self.reading_story).and_then(|s| s.sentences.get(self.reading_sentence))
        else {
            return;
        };
        let view = sentence.view();
        self.reading_sentence += 1;
        cx.game_action(json!({
            "type": "UE_READING_SENTENCE",
            "storyIndex": self.reading_story,
            "sentenceIndex": self.reading_sentence - 1,
            "sentence": view,
        }));
    }

    fn next_story(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Reading {
            return;
        }
        self.reading_story += 1;
        self.reading_sentence = 0;
        let Some(story) = self.stories.get(self.reading_story) else {
            return self.start_review(cx);
        };
        cx.game_action(json!({
            "type": "UE_READING_NEXT_STORY",
            "readingStoryIndex": self.reading_story,
            "storyId": story.id,
            "ownerName": story.owner_name,
            "prompt": story.prompt,
            "sentenceCount": story.sentences.len(),
        }));
    }

    fn start_review(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Reading {
            return;
        }
        self.stop_autopilot(cx);
        self.phase = Phase::Review;
        self.guesses.clear();
        self.locked.clear();
        self.log("review_start", json!({ "storyCount": self.stories.len() }), cx.now);
        cx.game_action(json!({
            "type": "UE_REVIEW_START",
            "stories": self.story_views(),
            "players": self.player_infos(cx),
        }));
        cx.start_phase_timer(REVIEW_TIMEOUT_SECONDS);
        self.phase_ends_at = cx.now + REVIEW_TIMEOUT_SECONDS as u64 * 1000;
        self.schedule("review", REVIEW_TIMEOUT_SECONDS, cx);
        self.check_review_complete(cx);
    }

    fn check_review_complete(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Review
            || self.players.iter().any(|p| !self.locked.contains(p) && Self::connected(cx, p))
        {
            return;
        }
        self.start_reveal(cx);
    }

    fn start_reveal(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Review {
            return;
        }
        self.unschedule(cx);
        self.phase = Phase::Reveal;
        self.phase_ends_at = 0;
        self.compute_scoring();

        let reveals = self.story_reveals(cx);
        let logged: Vec<Value> = reveals
            .iter()
            .zip(&self.stories)
            .map(|(reveal, story)| {
                let edits: Vec<Value> = story
                    .edits
                    .iter()
                    .map(|e| {
                        json!({
                            "sentenceIndex": e.sentence, "wordIndex": e.word,
                            "originalWord": e.original, "newWord": e.new,
                        })
                    })
                    .collect();
                let sentences: Vec<Value> = story
                    .sentences
                    .iter()
                    .map(|s| {
                        let author = story.sentences.iter().find(|a| a.round == s.round);
                        json!({
                            "authorUserId": author.map_or("", |a| &a.author_id),
                            "authorName": s.author_name, "text": s.text, "roundNumber": s.round,
                        })
                    })
                    .collect();
                json!({
                    "storyId": story.id, "ownerName": story.owner_name, "prompt": story.prompt,
                    "editorUserId": story.editor, "editorName": reveal["editorName"],
                    "editCount": story.edits.len(), "edits": edits, "sentences": sentences,
                })
            })
            .collect();
        self.log("reveal", json!({ "storyReveals": logged }), cx.now);
        cx.game_action(json!({
            "type": "UE_REVEAL",
            "storyReveals": reveals,
            "matchResults": self.match_results(),
            "scores": self.score_results(cx),
        }));
        cx.start_infinite_phase_timer(true);
    }

    fn match_results(&self) -> Value {
        let results: Map<String, Value> = self
            .guesses
            .iter()
            .map(|(guesser, pairs)| {
                let list: Vec<Value> = pairs
                    .iter()
                    .map(|(story, guess)| {
                        let actual = self.story(story).map_or("", |s| &s.editor);
                        json!({
                            "storyId": story, "guessedEditorId": guess, "actualEditorId": actual,
                            "correct": guess == actual,
                        })
                    })
                    .collect();
                (guesser.clone(), Value::Array(list))
            })
            .collect();
        Value::Object(results)
    }

    fn end_game(&mut self, cx: &mut Cx) {
        if cx.running() {
            cx.finish();
        }
    }

    fn write_sentence(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Write {
            return Self::error(cx, user_id, "Not in WRITE phase");
        }
        let text = data.get("text").and_then(Value::as_str);
        let (Some(story_id), Some(text)) =
            (id(data, "storyId"), text.filter(|t| (MIN_SENTENCE..=MAX_SENTENCE).contains(&units(t))))
        else {
            return Self::error(cx, user_id, "Invalid sentence submission");
        };
        if get(&self.write_for, user_id).map(String::as_str) != Some(story_id) {
            return Self::error(cx, user_id, "Not assigned to this story this round");
        }
        if !self.players.iter().any(|p| p == user_id) {
            return Self::error(cx, user_id, "Not a game participant");
        }
        let clean = sanitize(text);
        let clean = words(&clean).collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            return Self::error(cx, user_id, "Sentence is empty");
        }
        set(&mut self.submissions, user_id, clean.clone());
        let author = cx.env.name(user_id).to_owned();
        cx.player_action(user_id, json!({ "type": "UE_SENTENCE_CONFIRMED", "storyId": story_id, "text": clean }));
        self.broadcast_progress(cx);
        self.log(
            "sentence_submitted",
            json!({ "userId": user_id, "authorName": author, "storyId": story_id, "textLength": units(&clean) }),
            cx.now,
        );
        self.check_write_complete(cx);
    }

    fn unsubmit(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Write {
            return Self::error(cx, user_id, "Not in WRITE phase");
        }
        let Some(story_id) = id(data, "storyId") else {
            return Self::error(cx, user_id, "Invalid unsubmit request");
        };
        if get(&self.write_for, user_id).map(String::as_str) != Some(story_id) {
            return Self::error(cx, user_id, "Not assigned to this story this round");
        }
        if self.submissions.len() >= self.players.len() {
            return Self::error(cx, user_id, "Cannot unsubmit — all submissions are in");
        }
        if get(&self.submissions, user_id).is_some() {
            self.submissions.retain(|(p, _)| p != user_id);
            cx.player_action(user_id, json!({ "type": "UE_SENTENCE_UNSUBMITTED", "storyId": story_id }));
            self.broadcast_progress(cx);
            self.log("sentence_unsubmitted", json!({ "userId": user_id, "storyId": story_id }), cx.now);
        }
    }

    fn edit_words(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Edit {
            return Self::error(cx, user_id, "Not in EDIT phase");
        }
        let parsed = || {
            let story_id = id(data, "storyId")?;
            let list = data.get("edits")?.as_array().filter(|l| (1..=2).contains(&l.len()))?;
            let edits: Option<Vec<(f64, &str)>> = list
                .iter()
                .map(|e| {
                    let index = e.get("wordIndex")?.as_f64()?;
                    let whole = index.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(&index);
                    let word = e.get("newWord")?.as_str()?;
                    let fits = (1..=MAX_WORD).contains(&units(word)) && !word.chars().any(space);
                    (whole && fits).then_some((index, word))
                })
                .collect();
            Some((story_id, edits?))
        };
        let Some((story_id, edits)) = parsed() else {
            return Self::error(cx, user_id, "Invalid edit submission");
        };
        if get(&self.editors, user_id).map(String::as_str) != Some(story_id) {
            return Self::error(cx, user_id, "Not the editor for this story");
        }
        if get(&self.edits_done, user_id) == Some(&true) {
            return Self::error(cx, user_id, "Already edited this round");
        }
        let round = self.write_round;
        let story = self.stories.iter_mut().find(|s| s.id == story_id);
        let Some(story) = story.filter(|s| !s.sentences.is_empty()) else {
            return Self::error(cx, user_id, "No sentences to edit");
        };
        let at = story.sentences.len() - 1;
        let count = story.sentences[at].words.len();
        if edits.iter().any(|(i, _)| *i >= count as f64) {
            return Self::error(cx, user_id, "Invalid word index");
        }
        if edits.len() == 2 && edits[0].0 == edits[1].0 {
            return Self::error(cx, user_id, "Must edit two different words");
        }
        // A replacement that is nothing but markup would drop a word and shift every later index.
        if edits.iter().any(|(_, w)| sanitize(w).trim_matches(space).is_empty()) {
            return Self::error(cx, user_id, "Invalid replacement word");
        }
        for (index, word) in &edits {
            let index = *index as usize;
            let new = sanitize(word).trim_matches(space).to_owned();
            let original = std::mem::replace(&mut story.sentences[at].words[index], new.clone());
            story.edits.push(Edit { sentence: at, word: index, original, new, round });
        }
        story.sentences[at].text = story.sentences[at].words.join(" ");
        set(&mut self.edits_done, user_id, true);
        let logged: Vec<Value> = edits.iter().map(|(i, w)| json!({ "wordIndex": *i as usize, "newWord": w })).collect();
        self.log(
            "edit_applied",
            json!({ "userId": user_id, "storyId": story_id, "sentenceIndex": at, "edits": logged }),
            cx.now,
        );
        cx.player_action(user_id, json!({ "type": "UE_EDIT_CONFIRMED", "storyId": story_id }));
        self.check_edit_complete(cx);
    }

    fn skip_edit(&mut self, user_id: &str, cx: &mut Cx) {
        if self.phase != Phase::Edit {
            return Self::error(cx, user_id, "Not in EDIT phase");
        }
        let Some(story_id) = get(&self.editors, user_id).cloned() else {
            return Self::error(cx, user_id, "Not an editor");
        };
        set(&mut self.edits_done, user_id, true);
        self.log(
            "edit_skipped",
            json!({ "userId": user_id, "storyId": story_id, "writeRound": self.write_round }),
            cx.now,
        );
        cx.player_action(user_id, json!({ "type": "UE_EDIT_CONFIRMED", "storyId": story_id, "skipped": true }));
        self.check_edit_complete(cx);
    }

    fn reading_input(&mut self, user_id: &str, sentence: bool, cx: &mut Cx) {
        if self.phase != Phase::Reading {
            return Self::error(cx, user_id, "Not in READING phase");
        }
        if user_id != cx.env.host_id {
            return Self::error(cx, user_id, "Only the host can advance");
        }
        if !sentence {
            return self.next_story(cx);
        }
        if self.stories.get(self.reading_story).is_some_and(|s| self.reading_sentence >= s.sentences.len()) {
            return Self::error(cx, user_id, "All sentences revealed for this story");
        }
        self.reveal_next_sentence(cx);
    }

    fn submit_matching(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Review {
            return Self::error(cx, user_id, "Not in REVIEW phase");
        }
        let parsed = data
            .get("guesses")
            .and_then(Value::as_object)
            .filter(|map| map.iter().all(|(k, v)| !k.is_empty() && v.as_str().is_some_and(|v| !v.is_empty())));
        let Some(map) = parsed else {
            return Self::error(cx, user_id, "Invalid matching submission");
        };
        if self.locked.iter().any(|p| p == user_id) {
            return Self::error(cx, user_id, "Already locked in");
        }
        // A part of a one-to-one matching of other players' stories to other players.
        let mine = get(&self.editors, user_id);
        let mut pairs: Vec<(String, String)> = Vec::new();
        for (story_id, guess) in map {
            let guess = guess.as_str().unwrap_or_default();
            if self.story(story_id).is_none()
                || Some(story_id) == mine
                || guess == user_id
                || !self.players.iter().any(|p| p == guess)
                || pairs.iter().any(|(_, g)| g == guess)
            {
                return Self::error(cx, user_id, "Invalid matching submission");
            }
            pairs.push((story_id.clone(), guess.to_owned()));
        }
        let count = pairs.len();
        set(&mut self.guesses, user_id, pairs);
        cx.player_action(user_id, json!({ "type": "UE_MATCHING_SAVED", "guesses": map }));
        self.log("matching_submitted", json!({ "userId": user_id, "guessCount": count }), cx.now);
    }

    fn lock_in(&mut self, user_id: &str, cx: &mut Cx) {
        if self.phase != Phase::Review {
            return Self::error(cx, user_id, "Not in REVIEW phase");
        }
        if self.locked.iter().any(|p| p == user_id) {
            return;
        }
        self.locked.push(user_id.to_owned());
        cx.game_action(json!({
            "type": "UE_PLAYER_LOCKED_IN",
            "userId": user_id,
            "userName": cx.env.name(user_id),
            "lockedInCount": self.locked.len(),
            "totalPlayers": self.players.len(),
        }));
        self.log("matching_locked_in", json!({ "userId": user_id }), cx.now);
        self.check_review_complete(cx);
    }

    fn correct_of(&self, pairs: &[(String, String)]) -> i64 {
        pairs.iter().filter(|(story, guess)| self.story(story).is_some_and(|s| s.editor == *guess)).count() as i64
    }

    /// Players, other than the editor, who saved guesses, and for whom `judge` holds of their guess for the story.
    fn guessers(&self, editor: &str, story: &str, judge: impl Fn(Option<&String>) -> bool) -> i64 {
        self.guesses.iter().filter(|(g, pairs)| g != editor && judge(get(pairs, story))).count() as i64
    }

    fn compute_scoring(&mut self) {
        for uid in self.players.clone() {
            let correct = get(&self.guesses, &uid).map_or(0, |pairs| self.correct_of(pairs)) * UE_CORRECT_MATCH_BONUS;
            let edited = get(&self.editors, &uid).and_then(|s| self.story(s));
            let fooled =
                edited.map_or(0, |s| self.guessers(&uid, &s.id, |g| g != Some(&uid))) * UE_FALSE_MATCH_CAUSED_BONUS;
            let chars: usize = self
                .stories
                .iter()
                .flat_map(|s| &s.sentences)
                .filter(|s| s.author_id == uid)
                .map(|s| units(&s.original))
                .sum();
            let chars = chars as i64 * UE_CHAR_WRITTEN_BONUS;
            let edits = edited.map_or(0, |s| s.edits.len() as i64) * UE_WORD_EDITED_BONUS;
            let total = self.score(&uid) + correct + fooled + chars + edits;
            set(&mut self.scores, &uid, total);
            let breakdown = json!({
                "correctMatches": correct, "falseMatchesCaused": fooled,
                "charsWritten": chars, "wordsEdited": edits,
            });
            set(&mut self.breakdowns, &uid, breakdown);
        }
    }

    fn player_infos(&self, cx: &Cx) -> Vec<Value> {
        self.players.iter().map(|p| json!({ "userId": p, "userName": cx.env.name(p) })).collect()
    }

    fn story_views(&self) -> Vec<Value> {
        self.stories
            .iter()
            .map(|s| json!({ "storyId": s.id, "ownerName": s.owner_name, "prompt": s.prompt, "sentences": s.views() }))
            .collect()
    }

    fn broadcast_stories(&self, cx: &mut Cx) {
        cx.game_action(json!({ "type": "UE_STORIES_UPDATED", "stories": self.story_views() }));
    }

    fn broadcast_progress(&self, cx: &mut Cx) {
        cx.game_action(json!({
            "type": "UE_SUBMISSION_PROGRESS",
            "submittedCount": self.submissions.len(),
            "totalPlayers": self.players.len(),
        }));
    }

    /// The last sentence, word by word.
    fn editable(&self, story_id: &str) -> Option<Value> {
        let story = self.story(story_id)?;
        let last = story.sentences.last()?;
        let list: Vec<Value> = last.words.iter().enumerate().map(|(i, w)| json!({ "word": w, "index": i })).collect();
        Some(json!({
            "storyId": story.id,
            "ownerName": story.owner_name,
            "prompt": story.prompt,
            "editableSentence": {
                "authorName": last.author_name,
                "sentenceIndex": story.sentences.len() - 1,
                "words": list,
            },
            "sentences": story.views(),
        }))
    }

    fn story_reveals(&self, cx: &Cx) -> Vec<Value> {
        self.stories
            .iter()
            .map(|story| {
                let edits: Vec<Value> = story
                    .edits
                    .iter()
                    .map(|e| {
                        json!({
                            "storyId": story.id,
                            "sentenceIndex": e.sentence,
                            "wordIndex": e.word,
                            "sentenceAuthor": story.sentences.get(e.sentence).map_or("Unknown", |s| &s.author_name),
                            "originalWord": e.original,
                            "newWord": e.new,
                            "editedOnRound": e.round,
                        })
                    })
                    .collect();
                json!({
                    "storyId": story.id,
                    "ownerName": story.owner_name,
                    "prompt": story.prompt,
                    "editorUserId": story.editor,
                    "editorName": cx.env.name(&story.editor),
                    "edits": edits,
                    "sentences": story.views(),
                })
            })
            .collect()
    }

    fn score_results(&self, cx: &Cx) -> Vec<Value> {
        self.players
            .iter()
            .map(|p| {
                json!({
                    "userId": p,
                    "userName": cx.env.name(p),
                    "score": self.score(p),
                    "breakdown": get(&self.breakdowns, p).cloned().unwrap_or_else(|| json!({})),
                })
            })
            .collect()
    }

    /// What a page cannot rebuild after a reload. The reveal's names go out in the reveal alone.
    fn extras(&self, state: &mut Value, cx: &Cx) {
        match self.phase {
            Phase::Reading => {
                state["readingStories"] = Value::Array(self.reading_list());
                let seen: Vec<Value> = self.stories.get(self.reading_story).map_or_else(Vec::new, |s| {
                    s.sentences.iter().take(self.reading_sentence).map(Sentence::view).collect()
                });
                state["revealedSentences"] = Value::Array(seen);
            }
            Phase::Reveal => {
                state["storyReveals"] = Value::Array(self.story_reveals(cx));
                state["matchResults"] = self.match_results();
                state["scores"] = Value::Array(self.score_results(cx));
            }
            _ => {}
        }
    }

    fn base_state(&self, cx: &Cx) -> Value {
        json!({
            "phase": self.phase.name(),
            "currentWriteRound": self.write_round,
            "currentStep": self.step,
            "totalSteps": self.total_steps,
            "numPlayers": self.players.len(),
            "stories": self.story_views(),
            "players": self.player_infos(cx),
            "readingStoryIndex": self.reading_story,
            "readingSentenceIndex": self.reading_sentence,
        })
    }

    fn final_ranking(&self) -> Vec<(String, i64)> {
        let mut ranked: Vec<(String, i64)> = self.players.iter().map(|p| (p.clone(), self.score(p))).collect();
        ranked.sort_by_key(|(_, score)| -score);
        ranked
    }

    fn awards(&self) -> Vec<Award> {
        let mut awards = Vec::new();
        let mut award = |user_id: &str, title: &str, description: String, icon: &str| {
            awards.push(Award { user_id: user_id.into(), title: title.into(), description, icon: icon.into() });
        };
        // The first of equals in each.
        let detective = self.guesses.iter().map(|(g, pairs)| (g, self.correct_of(pairs))).min_by_key(|x| -x.1);
        if let Some((user, correct)) = detective.filter(|x| x.1 > 0) {
            award(user, "Best Detective", format!("Correctly identified {correct} editor(s)"), "search");
        }
        let disguise = self
            .editors
            .iter()
            .map(|(e, story)| (e, self.guessers(e, story, |g| g.is_some_and(|g| g != e))))
            .min_by_key(|x| -x.1);
        if let Some((user, fooled)) = disguise.filter(|x| x.1 > 0) {
            award(user, "Master of Disguise", format!("Fooled {fooled} player(s) as editor"), "mask");
        }
        let mut counts: Vec<(String, usize)> = Vec::new();
        for sentence in self.stories.iter().flat_map(|s| &s.sentences) {
            let count = get(&counts, &sentence.author_id).copied().unwrap_or(0) + units(&sentence.original);
            set(&mut counts, &sentence.author_id, count);
        }
        let writer = counts.iter().min_by_key(|x| usize::MAX - x.1);
        if let Some((user, count)) = writer.filter(|x| x.1 > 0) {
            award(user, "Prolific Writer", format!("Wrote {count} characters across all stories"), "pen-tool");
        }
        awards
    }

    fn game_log(&self, cx: &Cx) -> Value {
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = self
            .final_ranking()
            .iter()
            .enumerate()
            .map(|(i, (p, score))| json!({ "userId": p, "userName": cx.env.name(p), "score": score, "rank": i + 1 }))
            .collect();
        json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "numPlayers": self.players.len(),
            "totalSteps": self.total_steps,
            "playerCount": cx.env.players.len(),
            "players": players,
            "initialState": {
                "numPlayers": self.players.len(),
                "totalSteps": self.total_steps,
                "storyCount": self.stories.len(),
            },
            "actions": self.action_log,
            "finalResults": finals,
        })
    }
}

impl Minigame for UndercoverEditor {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        let mut ids: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        cx.rng().shuffle(&mut ids);
        let n = ids.len();
        // Each player edits the next one's story.
        for i in 0..n {
            let owner = &ids[i];
            let editor = &ids[(i + 1) % n];
            let available: Vec<usize> = (0..self.prompts.len()).filter(|p| !self.used.contains(p)).collect();
            let at = if available.is_empty() {
                cx.rng().index(self.prompts.len())
            } else {
                available[cx.rng().index(available.len())]
            };
            self.used.push(at);
            self.stories.push(Story {
                id: owner.clone(),
                prompt: self.prompts[at].clone(),
                owner_name: cx.env.name(owner).to_owned(),
                editor: editor.clone(),
                sentences: Vec::new(),
                edits: Vec::new(),
            });
            set(&mut self.editors, editor, owner.clone());
        }
        self.scores = ids.iter().map(|p| (p.clone(), 0)).collect();
        self.total_steps = 2 * n as i64;
        self.phase_ends_at = cx.now;
        // Its own order, so that the round an editor writes for their story is not known.
        let mut order: Vec<String> = self.stories.iter().map(|s| s.id.clone()).collect();
        cx.rng().shuffle(&mut order);
        self.assignment_order = order;
        self.players = ids;

        let list: Vec<Value> = self
            .stories
            .iter()
            .map(|s| json!({ "storyId": s.id, "ownerName": s.owner_name, "prompt": s.prompt }))
            .collect();
        cx.game_action(json!({
            "type": "UE_GAME_START",
            "stories": list,
            "players": self.player_infos(cx),
            "numPlayers": n,
            "totalSteps": self.total_steps,
        }));
        for player in &self.players {
            if let Some(story) = get(&self.editors, player).and_then(|s| self.story(s)) {
                cx.player_action(
                    player,
                    json!({
                        "type": "UE_ROLE_ASSIGNED", "role": "editor",
                        "assignedStoryId": story.id, "storyOwnerName": story.owner_name,
                    }),
                );
            }
        }
        self.start_write(cx);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "WRITE_SENTENCE" => self.write_sentence(user_id, data, cx),
            "UNSUBMIT_SENTENCE" => self.unsubmit(user_id, data, cx),
            "EDIT_WORDS" => self.edit_words(user_id, data, cx),
            "SKIP_EDIT" => self.skip_edit(user_id, cx),
            "SUBMIT_MATCHING" => self.submit_matching(user_id, data, cx),
            "LOCK_IN_MATCHING" => self.lock_in(user_id, cx),
            "NEXT_SENTENCE" => self.reading_input(user_id, true, cx),
            "NEXT_STORY" => self.reading_input(user_id, false, cx),
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "write" => self.end_write(cx),
            "edit" => self.end_edit(cx),
            "review" => {
                if cx.running() && self.phase == Phase::Review {
                    for p in &self.players {
                        if !self.locked.contains(p) {
                            self.locked.push(p.clone());
                        }
                    }
                    self.start_reveal(cx);
                }
            }
            "auto" => {
                self.reading_auto = None;
                if !cx.running() || self.phase != Phase::Reading || Self::host_connected(cx) {
                    return;
                }
                let story = self.stories.get(self.reading_story);
                if story.is_some_and(|s| self.reading_sentence < s.sentences.len()) {
                    self.reveal_next_sentence(cx);
                } else {
                    self.next_story(cx);
                }
                self.arm_autopilot(cx);
            }
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let mut state = self.base_state(cx);
        state["timeRemaining"] = json!(if self.phase_ends_at > 0 {
            (self.phase_ends_at as i64 - cx.now as i64 + 999).div_euclid(1000).max(0)
        } else {
            -1
        });
        state["submittedCount"] = json!(self.submissions.len());
        state["totalPlayers"] = json!(self.players.len());
        state["matchLockedIn"] = json!(self.locked);
        state["myMatchGuesses"] = get(&self.guesses, user_id)
            .map_or(Value::Null, |pairs| Value::Object(pairs.iter().map(|(s, g)| (s.clone(), json!(g))).collect()));
        state["isMatchLockedIn"] = json!(self.locked.iter().any(|p| p == user_id));
        state["myWriteAssignment"] = json!(get(&self.write_for, user_id));
        state["mySubmission"] = json!(get(&self.submissions, user_id));
        self.extras(&mut state, cx);
        if let Some(story_id) = get(&self.editors, user_id) {
            state["assignedStoryId"] = json!(story_id);
            if self.phase == Phase::Edit {
                state["editableStory"] = self.editable(story_id).unwrap_or(Value::Null);
                state["editDone"] = json!(get(&self.edits_done, user_id).copied().unwrap_or(false));
            }
        }
        state
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let mut state = self.base_state(cx);
        state["storyReveals"] = Value::Array(self.story_reveals(cx));
        self.extras(&mut state, cx);
        state["isSpectator"] = json!(true);
        state
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        match self.phase {
            Phase::Edit => {
                if get(&self.editors, user_id).is_some() && get(&self.edits_done, user_id) != Some(&true) {
                    set(&mut self.edits_done, user_id, true);
                    self.check_edit_complete(cx);
                }
            }
            // Nobody else can press "Next": the reading goes on until a host is back.
            Phase::Reading => self.arm_autopilot(cx),
            Phase::Review => self.check_review_complete(cx),
            _ => {}
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if self.phase == Phase::Reading && Self::host_connected(cx) {
            self.stop_autopilot(cx);
        }
        let state = self.state_for_player(user_id, cx);
        cx.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let rankings = self
            .final_ranking()
            .into_iter()
            .enumerate()
            .map(|(i, (user_id, score))| Ranking {
                user_name: cx.env.name(&user_id).to_owned(),
                user_id,
                score: score as f64,
                rank: i as u32 + 1,
                deltas: Default::default(),
            })
            .collect();
        Results {
            rankings,
            awards: self.awards(),
            game_specific_data: json!({
                "storyReveals": self.story_reveals(cx),
                "gameLog": self.game_log(cx),
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    /// The footer's "Next" is offered in the reveal alone, where it ends the game.
    fn host_skip(&mut self, cx: &mut Cx) {
        if cx.running() && self.phase == Phase::Reveal {
            self.end_game(cx);
        }
    }

    fn force_end(&mut self, reason: &str, cx: &mut Cx) {
        if reason == "insufficient_players" {
            return cx.finish();
        }
        match self.phase {
            Phase::Reading => self.start_review(cx),
            Phase::Reveal => self.end_game(cx),
            _ => cx.finish(),
        }
    }
}
