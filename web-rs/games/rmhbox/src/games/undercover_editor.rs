//! `components/rmhbox/minigames/undercover-editor`: writing, editing in secret, reading aloud, matching and the reveal.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use kit::{Html, T, html};
use rmhbox_rules::games::undercover_editor::{
    EditWords, EditableStory, MAX_EDITS, MAX_SENTENCE, MAX_WORD, MIN_SENTENCE, MatchResult, Matching, NewWord, Nothing,
    Player, ReadingStory, Said, Score, Sentence, Story, StoryReveal, Unsubmit, WordEdit, WriteSentence,
};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};

const CHEVRON: &str = r#"<path d="m9 18 6-6-6-6"/>"#;
const CLOCK: &str = r#"<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>"#;
const CHECK: &str = r#"<path d="M20 6 9 17l-5-5"/>"#;
const CROSS: &str = r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#;
const SEND: &str = r#"<path d="M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"/><path d="m21.854 2.147-10.94 10.939"/>"#;
const SKIP: &str = r#"<polygon points="5 4 15 12 5 20 5 4"/><line x1="19" x2="19" y1="5" y2="19"/>"#;

fn icon(drawing: &'static str, class: &str) -> Html {
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped_const(drawing))
        }
    }
}

/// The dropdowns of the matching, to give one the keyboard back.
const GUESSES: [&str; 10] = [
    r#"[data-ue-guess="0"]"#,
    r#"[data-ue-guess="1"]"#,
    r#"[data-ue-guess="2"]"#,
    r#"[data-ue-guess="3"]"#,
    r#"[data-ue-guess="4"]"#,
    r#"[data-ue-guess="5"]"#,
    r#"[data-ue-guess="6"]"#,
    r#"[data-ue-guess="7"]"#,
    r#"[data-ue-guess="8"]"#,
    r#"[data-ue-guess="9"]"#,
];

#[derive(Default, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    Lobby,
    Write,
    Edit,
    Reading,
    Review,
    Reveal,
}

struct Assignment {
    story_id: String,
    prompt: String,
    sentences: Vec<Sentence>,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    mine: Option<String>,
    stories: Vec<Story>,
    players: Vec<Player>,
    step: i64,
    total_steps: i64,
    write_round: i64,
    time: i64,

    assignment: Option<Assignment>,
    submission: Option<String>,
    submitted_count: usize,
    total_players: usize,
    /// What is in the sentence field, and whether it has gone.
    text: String,
    sent: bool,

    editable: Option<EditableStory>,
    edit_done: bool,
    pending: Vec<NewWord>,
    editing: Option<usize>,
    word: String,
    edits_sent: bool,

    reading: Vec<ReadingStory>,
    reading_story: usize,
    reading_sentence: usize,
    revealed: Vec<Sentence>,

    guesses: BTreeMap<String, String>,
    locked: bool,
    locked_players: Vec<String>,

    reveals: Vec<StoryReveal>,
    matches: BTreeMap<String, Vec<MatchResult>>,
    scores: Vec<Score>,

    error: Option<String>,
    errors: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Sentence(String),
    Submit,
    Unsubmit,
    Word(usize),
    WordText(String),
    ConfirmWord,
    CancelWord,
    RemoveEdit(usize),
    SubmitEdits,
    Skip,
    NextSentence,
    NextStory,
    /// The story by its place among all, and the editor guessed.
    Guess(usize, String),
    LockIn,
    ClearError(u32),
}

/// What of `value.slice(0, max)` a field keeps.
fn cut(text: &str, max: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

fn length(text: &str) -> usize {
    text.trim().encode_utf16().count()
}

impl State {
    fn reset_editor(&mut self) {
        self.pending.clear();
        self.editing = None;
        self.word.clear();
        self.edits_sent = false;
    }

    fn clear_sentence(&mut self) {
        self.text.clear();
        self.sent = false;
    }

    fn assign(&mut self, assignment: Assignment, out: &mut Out, seen: &Seen) {
        let new = self.assignment.as_ref().is_none_or(|a| a.story_id != assignment.story_id);
        self.assignment = Some(assignment);
        if new && !seen.spectator() {
            self.clear_sentence();
            out.focus("[data-ue-sentence]");
        }
    }

    /// `handleStateSnapshot`.
    fn snapshot(&mut self, s: Said, seen: &Seen, out: &mut Out) {
        let phase = s.phase.as_deref().unwrap_or_default();
        self.phase = match phase {
            "SETUP" => Phase::Lobby,
            "WRITE" => Phase::Write,
            "EDIT" => Phase::Edit,
            "READING" => Phase::Reading,
            "REVIEW" => Phase::Review,
            "REVEAL" => Phase::Reveal,
            _ => self.phase,
        };
        self.mine = s.assigned_story_id.or_else(|| self.mine.take());
        self.step = s.current_step.unwrap_or(self.step);
        self.total_steps = s.total_steps.unwrap_or(self.total_steps);
        self.write_round = s.current_write_round.unwrap_or(self.write_round);
        self.time = s.time_remaining.unwrap_or(self.time);
        self.submitted_count = s.submitted_count.unwrap_or(self.submitted_count);
        self.total_players = s.total_players.unwrap_or(self.total_players);
        if let Some(stories) = s.stories {
            if let Some(id) = &s.my_write_assignment
                && let Some(story) = stories.iter().find(|x| x.story_id == *id)
            {
                let assignment = Assignment {
                    story_id: id.clone(),
                    prompt: story.prompt.clone(),
                    sentences: story.sentences.clone(),
                };
                self.assign(assignment, out, seen);
            }
            self.stories = stories;
        }
        if let Some(players) = s.players {
            self.players = players;
        }
        self.submission = s.my_submission;
        if s.editable_story.is_some() && s.editable_story != self.editable {
            self.editable = s.editable_story;
            self.reset_editor();
        }
        if let Some(guesses) = s.my_match_guesses {
            self.guesses = guesses;
        }
        self.locked |= s.is_match_locked_in.unwrap_or(false);
        self.locked_players = s.match_locked_in.unwrap_or_else(|| std::mem::take(&mut self.locked_players));
        self.reading_story = s.reading_story_index.unwrap_or(self.reading_story);
        self.reading_sentence = s.reading_sentence_index.unwrap_or(self.reading_sentence);
        self.edit_done = s.edit_done.unwrap_or(self.edit_done);
        if let Some(stories) = s.reading_stories {
            self.reading = stories;
        }
        if let Some(sentences) = s.revealed_sentences {
            self.revealed = sentences;
        }
        if let Some(reveals) = s.story_reveals
            && phase == "REVEAL"
        {
            self.reveals = reveals;
        }
        if let Some(matches) = s.match_results {
            self.matches = matches;
        }
        if let Some(scores) = s.scores {
            self.scores = scores;
        }
    }

    /// `handleGameAction`.
    fn action(&mut self, kind: &str, data: &str, seen: &Seen, out: &mut Out) {
        if kind == "TIMER_TICK" {
            #[derive(Deserialize, Default)]
            #[serde(rename_all = "camelCase", default)]
            struct Left {
                time_remaining: Option<i64>,
            }
            #[derive(Deserialize, Default)]
            #[serde(default)]
            struct Tick {
                payload: Option<Left>,
            }
            let left = json::read::<Tick>(data).and_then(|t| t.payload?.time_remaining);
            if let Some(left) = left {
                self.time = left;
                if (1..=3).contains(&left) {
                    out.sfx("countdownBeep");
                }
            }
            return;
        }
        let Some(s) = json::read::<Said>(data) else { return };
        match kind {
            "UE_GAME_START" => {
                let mine = self.mine.take();
                *self = State {
                    mine,
                    stories: s.stories.unwrap_or_default(),
                    players: s.players.unwrap_or_default(),
                    total_steps: s.total_steps.unwrap_or(0),
                    total_players: s.num_players.unwrap_or(0),
                    time: 45,
                    ..State::default()
                };
                out.sfx("swoosh");
            }
            "UE_ROLE_ASSIGNED" => {
                self.mine = s.assigned_story_id;
                out.sfx("chime");
            }
            "UE_WRITE_START" => {
                self.phase = Phase::Write;
                self.write_round = s.write_round.unwrap_or(1);
                self.step = s.step.unwrap_or(1);
                self.total_steps = s.total_steps.unwrap_or(self.total_steps);
                self.time = s.write_duration_seconds.unwrap_or(self.time);
                self.submission = None;
                self.assignment = None;
                self.submitted_count = 0;
                self.edit_done = false;
                self.clear_sentence();
                out.sfx("chime");
            }
            "UE_WRITE_ASSIGNMENT" => {
                let assignment = Assignment {
                    story_id: s.story_id.unwrap_or_default(),
                    prompt: s.prompt.unwrap_or_default(),
                    sentences: s.sentences.unwrap_or_default(),
                };
                self.assign(assignment, out, seen);
            }
            "UE_SENTENCE_CONFIRMED" => {
                self.submission = s.text;
                self.clear_sentence();
                out.sfx("click");
            }
            "UE_SENTENCE_UNSUBMITTED" => {
                self.submission = None;
                out.focus("[data-ue-sentence]");
            }
            "UE_SUBMISSION_PROGRESS" => {
                self.submitted_count = s.submitted_count.unwrap_or(self.submitted_count);
                self.total_players = s.total_players.unwrap_or(self.total_players);
            }
            "UE_EDIT_START" => {
                self.phase = Phase::Edit;
                self.step = s.step.unwrap_or(self.step + 1);
                self.edit_done = false;
                self.editable = None;
                self.reset_editor();
                self.time = s.edit_duration_seconds.unwrap_or(self.time);
            }
            "UE_EDIT_PROMPT" => {
                if s.story.is_some() {
                    self.editable = s.story;
                    self.reset_editor();
                }
                out.sfx("chime");
            }
            "UE_EDIT_CONFIRMED" => {
                self.edit_done = true;
                self.reset_editor();
                out.sfx("click");
            }
            "UE_STORIES_UPDATED" => {
                if let Some(stories) = s.stories {
                    self.stories = stories;
                }
            }
            "UE_READING_START" => {
                self.phase = Phase::Reading;
                if let Some(stories) = s.stories {
                    // The same field, with a count where the sentences are elsewhere.
                    #[derive(Deserialize)]
                    struct Board {
                        stories: Vec<ReadingStory>,
                    }
                    self.reading = json::read::<Board>(data).map_or_else(Vec::new, |b| b.stories);
                    drop(stories);
                }
                self.reading_story = s.reading_story_index.unwrap_or(0);
                self.reading_sentence = s.reading_sentence_index.unwrap_or(0);
                self.revealed.clear();
                out.sfx("swoosh");
            }
            "UE_READING_SENTENCE" => {
                if let Some(sentence) = s.sentence {
                    self.revealed.push(sentence);
                    self.reading_sentence = s.sentence_index.map_or(self.reading_sentence, |i| i + 1);
                }
                out.sfx("click");
            }
            "UE_READING_NEXT_STORY" => {
                self.reading_story = s.reading_story_index.unwrap_or(self.reading_story);
                self.reading_sentence = 0;
                self.revealed.clear();
                out.sfx("swoosh");
            }
            "UE_REVIEW_START" => {
                self.phase = Phase::Review;
                if let Some(stories) = s.stories {
                    self.stories = stories;
                }
                if let Some(players) = s.players {
                    self.players = players;
                }
                self.guesses.clear();
                self.locked = false;
                self.locked_players.clear();
                out.sfx("swoosh");
            }
            "UE_MATCHING_SAVED" => {
                if let Some(guesses) = s.guesses {
                    self.guesses = guesses;
                }
            }
            "UE_PLAYER_LOCKED_IN" => {
                if let Some(user) = s.user_id
                    && !self.locked_players.contains(&user)
                {
                    self.locked_players.push(user);
                }
                out.sfx("click");
            }
            "UE_REVEAL" => {
                self.phase = Phase::Reveal;
                if let Some(reveals) = s.story_reveals {
                    self.reveals = reveals;
                }
                if let Some(matches) = s.match_results {
                    self.matches = matches;
                }
                if let Some(scores) = s.scores {
                    self.scores = scores;
                }
                out.sfx("victoryFanfare");
            }
            "UE_ERROR" => {
                if let Some(message) = s.message {
                    self.error = Some(message);
                    self.errors += 1;
                    out.later(3000.0, Msg::ClearError(self.errors));
                }
            }
            _ => {}
        }
    }

    fn story_number(&self, id: &str) -> usize {
        let at = self.stories.iter().position(|s| s.story_id == id);
        at.or_else(|| self.reading.iter().position(|s| s.story_id == id)).map_or(1, |i| i + 1)
    }

    fn write_view(&self, seen: &Seen, left: i64) -> Html {
        let t = *seen.t;
        html! {
            div data-key="write" class="flex w-full flex-col items-center gap-4" {
                div class="text-center" {
                    p class="text-xs font-medium text-app-text-muted uppercase tracking-wider" {
                        (t.with("ue-write-step", "Step {{currentStep}} / {{totalSteps}} · Writing Round {{writeRound}}",
                            &[("currentStep", &self.step), ("totalSteps", &self.total_steps), ("writeRound", &self.write_round)]))
                    }
                    p class="text-sm text-app-text-muted" {
                        (t.with("ue-players-submitted", "{{submittedCount}}/{{totalPlayers}} players submitted",
                            &[("submittedCount", &self.submitted_count), ("totalPlayers", &self.total_players)]))
                    }
                }
                @if seen.spectator() {
                    p class="text-xs text-app-text-muted italic text-center" { (t.s("ue-watching-players-write", "Watching players write…")) }
                } @else if let Some(assignment) = &self.assignment {
                    div class="w-full max-w-lg flex flex-col gap-3" {
                        @if let Some(submission) = &self.submission {
                            div class="flex items-center gap-2" {
                                p class="flex-1 rounded-app-sm bg-app-success-dim border border-app-success/30 px-3 py-2 text-sm text-app-success" {
                                    "✓ " (submission)
                                }
                                button type="button" data-do=(act(Msg::Unsubmit))
                                    class="surface-card rounded-app-sm px-3 py-2 text-xs text-app-text-muted hover:bg-app-border transition-colors" {
                                    (t.s("edit", "Edit"))
                                }
                            }
                        } @else {
                            (self.write_input(t, assignment, left))
                        }
                    }
                } @else {
                    p class="text-xs text-app-text-muted italic text-center" { (t.s("ue-waiting-for-assignment", "Waiting for assignment…")) }
                }
            }
        }
    }

    /// `WriteInput`.
    fn write_input(&self, t: T, assignment: &Assignment, left: i64) -> Html {
        let count = length(&self.text);
        let ready = (MIN_SENTENCE..=MAX_SENTENCE).contains(&count);
        let number = self.story_number(&assignment.story_id);
        html! {
            div class="flex w-full max-w-xl flex-col gap-4 text-app-text" {
                div class="flex items-center justify-center gap-2 text-sm text-app-text-muted" {
                    (icon(CLOCK, "h-4 w-4"))
                    span class="font-mono font-semibold" { (left) "s" }
                }
                div class="surface-card rounded-app-sm p-3" {
                    p class="mb-2 text-[10px] uppercase tracking-wider text-app-text-muted" {
                        (t.with("story-so-far", "Story {{storyNumber}} so far", &[("storyNumber", &number)]))
                    }
                    div class="space-y-1.5" {
                        p class="text-sm leading-relaxed text-app-text" {
                            span class="opacity-50 text-xs" { "(" (t.s("prompt-label", "prompt")) ")" }
                            " " (assignment.prompt)
                        }
                        @for s in &assignment.sentences {
                            p class="text-sm leading-relaxed text-app-text" {
                                span class="opacity-50 text-xs" { "(" (s.author_name) ")" }
                                " " (s.text)
                            }
                        }
                    }
                }
                div class="relative" {
                    textarea data-key={ "ue-sentence-" (self.write_round) } data-ue-sentence
                        aria-label=(t.s("field-story-sentence", "Your sentence"))
                        data-input=(act(Msg::Sentence("$value".into())))
                        data-keys="Enter" data-onkey=(act(Msg::Submit))
                        disabled[self.sent] maxlength=(MAX_SENTENCE)
                        placeholder=(t.s("continue-placeholder", "Continue the story with a sentence…"))
                        rows="3"
                        class="surface-field w-full resize-none rounded-app-sm border border-app-border px-4 py-3 text-sm text-app-text placeholder:text-app-text-muted focus:outline-none focus:ring-2 focus:ring-app-accent disabled:opacity-50" {
                        (self.text)
                    }
                    span class={ "absolute bottom-2 right-3 text-[10px] font-mono " (if count < MIN_SENTENCE { "text-app-text-muted" } else if count >= MAX_SENTENCE { "text-app-danger" } else { "text-app-success" }) } {
                        (count) "/" (MAX_SENTENCE)
                    }
                }
                @if count > 0 && count < MIN_SENTENCE {
                    p class="text-center text-[10px] text-app-text-muted" {
                        (t.count("chars-needed", "{{count}} more character needed", "{{count}} more characters needed", (MIN_SENTENCE - count) as i64))
                    }
                }
                button type="button" data-do=(act(Msg::Submit)) disabled[!ready || self.sent]
                    class="flex items-center justify-center gap-2 rounded-app-sm bg-app-accent px-4 py-2.5 text-sm font-medium text-app-accent-fg transition-opacity hover:opacity-90 disabled:opacity-40" {
                    (icon(SEND, "h-4 w-4"))
                    @if self.sent { (t.s("submitted", "Submitted!")) } @else { (t.s("submit-sentence", "Submit Sentence")) }
                }
            }
        }
    }

    fn edit_view(&self, seen: &Seen, left: i64) -> Html {
        let t = *seen.t;
        html! {
            div data-key="edit" class="flex w-full flex-col items-center gap-4" {
                div class="text-center" {
                    p class="text-xs font-medium text-app-text-muted uppercase tracking-wider" {
                        (t.with("ue-edit-step", "Step {{currentStep}} / {{totalSteps}} · Editing",
                            &[("currentStep", &self.step), ("totalSteps", &self.total_steps)]))
                    }
                }
                @if self.edit_done {
                    div class="flex flex-col items-center gap-3 p-8" {
                        p class="text-lg font-bold text-app-success" { "✓ " (t.s("ue-edit-complete", "Edit Complete")) }
                        p class="text-sm text-app-text-muted" { (t.s("ue-waiting-for-editors", "Waiting for other editors…")) }
                    }
                } @else if let Some(story) = self.editable.as_ref().filter(|_| !seen.spectator()) {
                    (self.editor(t, story, left))
                } @else {
                    div class="flex flex-col items-center gap-3 p-8" {
                        p class="text-sm text-app-text-muted italic" {
                            @if seen.spectator() {
                                (t.s("ue-watching-editors-work", "Watching editors work…"))
                            } @else {
                                (t.s("ue-editors-reviewing", "Editors are reviewing the stories…"))
                            }
                        }
                    }
                }
            }
        }
    }

    /// `StoryEditor`.
    fn editor(&self, t: T, story: &EditableStory, left: i64) -> Html {
        let sentence = &story.editable_sentence;
        let more = self.pending.len() < MAX_EDITS;
        let original = |at: usize| sentence.words.iter().find(|w| w.index == at).map_or("", |w| &w.word);
        let replaceable = !self.word.trim().is_empty() && !self.word.trim().contains(' ');
        html! {
            div class="flex w-full max-w-2xl flex-col gap-4 text-app-text" {
                div class="flex items-center justify-between rounded-app border border-app-rare/30 bg-app-rare-dim p-3" {
                    div class="flex items-center gap-2" {
                        span class="text-xs uppercase tracking-wider text-app-rare" { "✏️ " (t.s("secret-editor", "Secret Editor")) }
                        span class="rounded-app-sm bg-app-rare/30 px-2 py-0.5 text-xs text-app-rare" {
                            (t.count("edits-selected", "{{count}}/{{max}} edits selected", "{{count}}/{{max}} edits selected", (self.pending.len()) as i64).replace("{{max}}", &(MAX_EDITS).to_string()))
                        }
                    }
                    div class="flex items-center gap-1.5 text-sm text-app-text-muted" {
                        (icon(CLOCK, "h-3.5 w-3.5"))
                        span class="font-mono font-semibold" { (left) "s" }
                    }
                }
                p class="text-center text-xs text-app-text-muted" {
                    (t.s("select-words-instruction", "Select")) " "
                    span class="font-bold text-app-rare" { (t.s("one-or-two-words", "1 or 2 words")) }
                    " " (t.s("in-latest-sentence", "in the latest sentence to replace.")) " "
                    @if more {
                        (t.s("tap-word-to-edit", "Tap an underlined word to edit it."))
                    } @else {
                        (t.s("ready-to-submit", "Ready to submit!"))
                    }
                }
                div class="surface-card rounded-app p-3" {
                    p class="text-[10px] uppercase tracking-wider text-app-text-muted mb-1" { (t.s("prompt-label-story-editor", "Prompt")) }
                    p class="text-sm italic text-app-accent" { "“" (story.prompt) "”" }
                }
                @if story.sentences.len() > 1 {
                    div class="surface-card rounded-app p-3 opacity-60" {
                        p class="mb-1 text-[10px] uppercase tracking-wider text-app-text-muted" { (t.s("previous-sentences", "Previous sentences")) }
                        @for s in story.sentences.iter().take(story.sentences.len() - 1) {
                            p class="text-sm text-app-text-muted leading-relaxed" {
                                span class="text-xs opacity-50" { "(" (s.author_name) ")" }
                                " " (s.text)
                            }
                        }
                    }
                }
                div class="surface-card rounded-app border border-app-rare/30 p-4" {
                    p class="mb-2 text-[10px] text-app-text-muted" {
                        (t.with("latest-sentence-by", "Latest sentence — by {{author}}", &[("author", &sentence.author_name)]))
                    }
                    div class="flex flex-wrap gap-1 leading-relaxed" {
                        @for token in &sentence.words {
                            @if self.editing == Some(token.index) {
                                span data-key={ "field-" (token.index) } class="inline-flex items-center gap-1" {
                                    input type="text" data-ue-word aria-label=(t.s("field-edit-word", "Replacement word"))
                                        value=(self.word) maxlength=(MAX_WORD)
                                        data-input=(act(Msg::WordText("$value".into())))
                                        data-keys="Enter" data-onkey=(act(Msg::ConfirmWord))
                                        class="surface-field w-24 rounded border border-app-rare/50 px-1.5 py-0.5 text-sm text-app-text focus:outline-none focus:ring-1 focus:ring-app-rare";
                                    button type="button" data-do=(act(Msg::ConfirmWord)) disabled[!replaceable]
                                        aria-label=(t.s("confirm", "Confirm"))
                                        class="rounded p-0.5 text-app-success hover:bg-app-success-dim disabled:opacity-30" { (icon(CHECK, "h-3.5 w-3.5")) }
                                    button type="button" data-do=(act(Msg::CancelWord)) aria-label=(t.s("cancel", "Cancel"))
                                        class="rounded p-0.5 text-app-danger hover:bg-app-danger-dim" { (icon(CROSS, "h-3.5 w-3.5")) }
                                }
                            } @else if let Some(edit) = self.pending.iter().find(|e| e.word_index == token.index) {
                                button type="button" data-key={ "pending-" (token.index) } data-do=(act(Msg::RemoveEdit(token.index)))
                                    class="inline-flex items-center gap-1 rounded bg-app-rare-dim px-1 py-0.5 cursor-pointer"
                                    title=(t.s("click-to-undo-edit", "Click to undo this edit")) {
                                    span class="line-through text-app-danger/70 text-sm" { (original(token.index)) }
                                    span class="text-app-success font-semibold text-sm" { (edit.new_word) }
                                    (icon(CROSS, "h-3 w-3 text-app-text-muted"))
                                }
                            } @else if more {
                                button type="button" data-key={ "word-" (token.index) } data-do=(act(Msg::Word(token.index)))
                                    class="text-sm cursor-pointer underline decoration-(--app-rare)/50 text-app-text hover:bg-app-rare-dim rounded px-0.5 transition-colors" {
                                    (token.word)
                                }
                            } @else {
                                span data-key={ "word-" (token.index) } class="text-sm text-app-text opacity-60" { (token.word) }
                            }
                        }
                    }
                }
                @if !self.pending.is_empty() {
                    div class="flex flex-wrap gap-2 justify-center" {
                        @for edit in &self.pending {
                            span data-key=(edit.word_index) class="inline-flex items-center gap-1 rounded-full bg-app-rare-dim px-2 py-0.5 text-xs" {
                                span class="line-through text-app-danger" { (original(edit.word_index)) }
                                span class="text-app-text-muted" { "→" }
                                span class="text-app-success font-medium" { (edit.new_word) }
                            }
                        }
                    }
                }
                div class="flex items-center justify-center gap-3" {
                    button type="button" data-do=(act(Msg::SubmitEdits)) disabled[self.pending.is_empty() || self.edits_sent]
                        class="flex items-center justify-center gap-2 rounded-app-sm bg-app-accent px-4 py-2 text-sm font-medium text-app-accent-fg transition-opacity hover:opacity-90 disabled:opacity-40" {
                        (icon(SEND, "h-4 w-4"))
                        @if self.edits_sent { (t.s("submitted", "Submitted!")) } @else { (t.s("submit-edits", "Submit Edits")) }
                    }
                    button type="button" data-do=(act(Msg::Skip)) disabled[self.edits_sent]
                        class="flex items-center justify-center gap-2 rounded-app-sm border border-app-border px-4 py-2 text-sm text-app-text-muted transition-colors hover:bg-app-surface-hover disabled:opacity-40" {
                        (icon(SKIP, "h-4 w-4"))
                        (t.s("skip", "Skip"))
                    }
                }
            }
        }
    }

    fn reading_view(&self, seen: &Seen) -> Html {
        let t = *seen.t;
        let next = "flex items-center gap-1.5 rounded-app-sm bg-app-accent px-4 py-2 text-sm font-medium text-app-accent-fg hover:opacity-90 transition-opacity";
        html! {
            div data-key="reading" class="flex w-full flex-col items-center gap-4" {
                div class="text-center" {
                    p class="text-xs font-medium text-app-text-muted uppercase tracking-wider" {
                        (t.with("ue-reading-stories", "Reading Stories · {{current}} / {{total}}",
                            &[("current", &(self.reading_story + 1)), ("total", &self.reading.len())]))
                    }
                }
                @if let Some(story) = self.reading.get(self.reading_story) {
                    div class="w-full max-w-lg flex flex-col gap-3" {
                        div class="surface-card rounded-app-sm p-3" {
                            p class="mb-2 text-[10px] uppercase tracking-wider text-app-text-muted" {
                                (t.with("ue-story-number", "Story {{number}}", &[("number", &(self.reading_story + 1))]))
                            }
                            div class="space-y-1.5" aria-live="polite" {
                                p class="text-sm leading-relaxed text-app-text" {
                                    span class="opacity-50 text-xs" { "(prompt)" }
                                    " " (story.prompt)
                                }
                                @for s in &self.revealed {
                                    p class="text-sm leading-relaxed text-app-text" {
                                        span class="opacity-50 text-xs" { "(" (s.author_name) ")" }
                                        " " (s.text)
                                    }
                                }
                            }
                            @if self.revealed.is_empty() {
                                p class="mt-2 text-xs text-app-text-muted italic text-center" {
                                    (t.s("ue-press-next-sentence", "Press \"Next Sentence\" to begin reading…"))
                                }
                            }
                        }
                        @if seen.host() {
                            div class="flex items-center justify-center gap-3" {
                                @if self.reading_sentence < story.sentence_count {
                                    button type="button" data-do=(act(Msg::NextSentence)) class=(next) {
                                        (t.s("ue-next-sentence", "Next Sentence"))
                                        (icon(CHEVRON, "h-4 w-4"))
                                    }
                                } @else {
                                    button type="button" data-do=(act(Msg::NextStory)) class=(next) {
                                        @if self.reading_story + 1 < self.reading.len() {
                                            (t.s("ue-next-story", "Next Story"))
                                        } @else {
                                            (t.s("ue-start-matching", "Start Matching"))
                                        }
                                        (icon(CHEVRON, "h-4 w-4"))
                                    }
                                }
                            }
                        } @else {
                            p class="text-xs text-app-text-muted italic text-center" { (t.s("ue-host-controlling-pace", "The host is controlling the reading pace…")) }
                        }
                        p class="text-xs text-app-text-muted text-center" {
                            ({
                                let total = story.sentence_count as i64;
                                t.count("ue-sentences-revealed", "{{revealed}} / {{total}} sentence revealed", "{{revealed}} / {{total}} sentences revealed", total)
                                    .replace("{{revealed}}", &self.reading_sentence.to_string())
                                    .replace("{{total}}", &total.to_string())
                            })
                        }
                    }
                }
            }
        }
    }

    /// `MatchingPanel`.
    fn matching(&self, seen: &Seen) -> Html {
        let t = *seen.t;
        let locked = self.locked || seen.spectator();
        let guessable: Vec<(usize, &Story)> =
            self.stories.iter().enumerate().filter(|(_, s)| Some(&s.story_id) != self.mine.as_ref()).collect();
        let all = guessable.iter().all(|(_, s)| self.guesses.get(&s.story_id).is_some_and(|g| !g.is_empty()));
        let name =
            |id: &str| self.players.iter().find(|p| p.user_id == id).map_or(id.to_owned(), |p| p.user_name.clone());
        html! {
            div data-key="review" class="w-full" {
                div class="mx-auto flex w-full max-w-2xl flex-col items-center gap-6 text-app-text" {
                    div class="flex flex-col items-center gap-1" {
                        h2 class="text-lg font-bold" { (t.s("match-the-editors", "Match the Editors")) }
                        p class="text-xs text-app-text-muted" { (t.s("match-the-editors-subtitle", "For each story, guess which player was its undercover editor")) }
                    }
                    div class="flex flex-col items-center gap-1 text-xs text-app-text-muted" {
                        span {
                            (t.with("players-locked-in", "{{lockedCount}}/{{totalPlayers}} players locked in",
                                &[("lockedCount", &self.locked_players.len()), ("totalPlayers", &self.players.len())]))
                        }
                        @if !self.locked_players.is_empty() {
                            div class="flex flex-wrap justify-center gap-1.5 mt-1" {
                                @for id in &self.locked_players {
                                    span data-key=(id) class="rounded-full bg-app-success-dim px-2 py-0.5 text-[10px] text-app-success" { "✓ " (name(id)) }
                                }
                            }
                        }
                    }
                    div class="flex w-full flex-col gap-4" {
                        @for (n, (at, story)) in guessable.iter().enumerate() {
                            @let guess = self.guesses.get(&story.story_id).map_or("", String::as_str);
                            @let mut sentences = story.sentences.clone();
                            div data-key=(story.story_id) class="surface-card flex flex-col gap-3 rounded-app p-4" {
                                div class="flex items-center justify-between" {
                                    span class="text-sm font-semibold" { (t.with("story-number", "Story {{number}}", &[("number", &(n + 1))])) }
                                }
                                div class="flex flex-col gap-1 rounded-app-sm bg-app-surface/60 p-3 text-sm leading-relaxed" {
                                    span class="text-app-text" {
                                        span class="opacity-50 text-xs" { (t.s("prompt-label-matching-panel", "(prompt)")) }
                                        " " (story.prompt)
                                    }
                                    @for s in { sentences.sort_by_key(|s| s.round_number); &sentences } {
                                        span { (s.text) " " }
                                    }
                                }
                                label class="flex flex-col gap-1" {
                                    span class="text-xs font-medium text-app-text-muted" { (t.s("who-was-the-editor", "Who was the editor?")) }
                                    select data-key={ "guess-" (story.story_id) "-" (guess) } data-ue-guess=(at)
                                        disabled[locked] data-change=(act(Msg::Guess(*at, "$value".into())))
                                        class="surface-field min-h-11 w-full rounded-app-sm border border-app-border px-3 text-sm text-app-text" {
                                        option value="" selected[guess.is_empty()] { (t.s("select-a-player", "— select a player —")) }
                                        @for p in self.players.iter().filter(|p| p.user_id != seen.me) {
                                            option value=(p.user_id) selected[p.user_id == guess] { (p.user_name) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div class="flex flex-col items-center gap-2 pb-4" {
                        @if locked {
                            div class="flex items-center gap-1.5 rounded-full bg-app-success-dim px-4 py-1.5 text-sm font-semibold text-app-success" {
                                "✓ " (t.s("locked-in", "Locked In"))
                            }
                        } @else {
                            button type="button" disabled[!all] data-do=(act(Msg::LockIn))
                                class="rounded-app border border-app-accent bg-app-accent/15 px-6 py-2 text-sm font-semibold text-app-accent transition-opacity disabled:opacity-40" {
                                (t.s("lock-in-guesses", "Lock In Guesses"))
                            }
                        }
                        @if !locked && !all {
                            p class="text-[11px] text-app-text-muted" { (t.s("assign-editor-hint", "Assign an editor for every story to lock in")) }
                        }
                    }
                }
            }
        }
    }

    fn reveal_view(&self, seen: &Seen) -> Html {
        let t = *seen.t;
        let mut scores = self.scores.clone();
        scores.sort_by_key(|s| -s.score);
        html! {
            div data-key="reveal" class="mx-auto flex w-full max-w-2xl flex-col items-center gap-6 text-app-text" {
                div class="flex flex-col items-center gap-1" {
                    h2 class="text-lg font-bold" { (t.s("ue-truth-revealed", "The Truth Revealed")) }
                    p class="text-xs text-app-text-muted" { (t.s("ue-full-stories-edits-highlighted", "Full stories with edits highlighted")) }
                }
                div class="flex w-full flex-col gap-4" {
                    @for (n, reveal) in self.reveals.iter().enumerate() {
                        @let guess = self.matches.get(seen.me).and_then(|list| list.iter().find(|m| m.story_id == reveal.story_id));
                        @let mut sentences = reveal.sentences.clone();
                        div data-key=(reveal.story_id) class="surface-card flex flex-col gap-3 rounded-app p-4" {
                            div class="flex items-center justify-between" {
                                span class="text-sm font-semibold" { (t.with("ue-story-number", "Story {{number}}", &[("number", &(n + 1))])) }
                                @if let Some(guess) = guess {
                                    span class={ "text-xs px-2 py-0.5 rounded-full " (if guess.correct { "bg-app-success-dim text-app-success" } else { "bg-app-danger-dim text-app-danger" }) } {
                                        @if guess.correct { "✓ " (t.s("correct", "Correct")) } @else { "✗ " (t.s("wrong", "Wrong")) }
                                    }
                                }
                            }
                            p class="text-sm text-app-text-muted" {
                                (t.s("ue-edited-by", "Edited by:")) " "
                                span class="font-bold text-app-accent" { (reveal.editor_name) }
                            }
                            div class="flex flex-col gap-1 rounded-app-sm bg-app-surface/60 p-3 text-sm leading-relaxed" {
                                span class="text-app-text" {
                                    span class="opacity-50 text-xs" { "(prompt)" }
                                    " " (reveal.prompt)
                                }
                                @for (i, sentence) in { sentences.sort_by_key(|s| s.round_number); &sentences }.iter().enumerate() {
                                    span { (with_edits(sentence, &reveal.edits, i)) " " }
                                }
                            }
                        }
                    }
                }
                @if !scores.is_empty() {
                    div class="w-full max-w-sm" {
                        h3 class="text-sm font-bold text-app-text mb-2 text-center" { (t.s("scores", "Scores")) }
                        div class="flex flex-col gap-1" {
                            @for s in &scores {
                                div data-key=(s.user_id) class="flex items-center justify-between rounded-app-sm bg-app-surface px-3 py-1.5 text-sm" {
                                    span class=(if s.user_id == seen.me { "font-bold text-app-accent" } else { "text-app-text" }) { (s.user_name) }
                                    span class="font-mono text-app-text-muted" { (s.score) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A sentence with each edited word shown as what was struck out and what took its place.
fn with_edits(sentence: &Sentence, edits: &[WordEdit], at: usize) -> Html {
    // The last edit of a word is the one shown.
    let edit = |word: usize| edits.iter().rev().find(|e| e.sentence_index == at && e.word_index == word);
    html! {
        @if edits.iter().all(|e| e.sentence_index != at) {
            (sentence.text)
        } @else {
            @for (i, word) in sentence.text.split_whitespace().enumerate() {
                @if i > 0 { " " }
                @if let Some(edit) = edit(i) {
                    span class="inline-flex items-center gap-0.5 rounded bg-app-rare-dim px-1 py-0.5 text-[inherit]" {
                        span class="line-through text-app-danger" { (edit.original_word) }
                        span class="text-app-text-muted text-[0.75em]" { "→" }
                        span class="text-app-success font-medium" { (edit.new_word) }
                    }
                } @else {
                    (word)
                }
            }
        }
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        match heard {
            Heard::Snapshot(data) => {
                if let Some(said) = json::read::<Said>(data) {
                    self.snapshot(said, seen, out);
                }
            }
            Heard::Action(data) => self.action(&kind(data), data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        let spectator = seen.spectator();
        match msg {
            Msg::Sentence(text) => self.text = cut(&text, MAX_SENTENCE),
            Msg::Submit => {
                let text = self.text.trim();
                if !spectator
                    && !self.sent
                    && (MIN_SENTENCE..=MAX_SENTENCE).contains(&length(text))
                    && let Some(a) = &self.assignment
                {
                    out.input("WRITE_SENTENCE", WriteSentence { story_id: &a.story_id, text });
                    self.sent = true;
                }
            }
            Msg::Unsubmit => {
                if !spectator && let Some(a) = &self.assignment {
                    out.input("UNSUBMIT_SENTENCE", Unsubmit { story_id: &a.story_id });
                }
            }
            Msg::Word(at) => {
                if self.pending.len() < MAX_EDITS && self.pending.iter().all(|e| e.word_index != at) {
                    let word = self.editable.iter().flat_map(|s| &s.editable_sentence.words).find(|w| w.index == at);
                    self.word = word.map_or_else(String::new, |w| w.word.clone());
                    self.editing = Some(at);
                    out.focus("[data-ue-word]");
                }
            }
            Msg::WordText(word) => self.word = cut(&word, MAX_WORD),
            Msg::ConfirmWord => {
                let word = self.word.trim();
                if let Some(at) = self.editing
                    && !word.is_empty()
                    && !word.contains(' ')
                {
                    self.pending.push(NewWord { word_index: at, new_word: word.to_owned() });
                    self.editing = None;
                    self.word.clear();
                }
            }
            Msg::CancelWord => {
                self.editing = None;
                self.word.clear();
            }
            Msg::RemoveEdit(at) => self.pending.retain(|e| e.word_index != at),
            Msg::SubmitEdits => {
                if !spectator
                    && !self.edits_sent
                    && (1..=MAX_EDITS).contains(&self.pending.len())
                    && let Some(story) = &self.editable
                {
                    out.input("EDIT_WORDS", EditWords { story_id: &story.story_id, edits: &self.pending });
                    self.edits_sent = true;
                }
            }
            Msg::Skip => {
                if !spectator {
                    out.input("SKIP_EDIT", Nothing {});
                }
            }
            Msg::NextSentence => out.input("NEXT_SENTENCE", Nothing {}),
            Msg::NextStory => out.input("NEXT_STORY", Nothing {}),
            Msg::Guess(at, editor) => {
                if spectator || self.locked {
                    return;
                }
                let Some(story) = self.stories.get(at).map(|s| s.story_id.clone()) else { return };
                if editor.is_empty() {
                    self.guesses.remove(&story);
                } else {
                    // One story to an editor: theirs elsewhere goes.
                    self.guesses.retain(|s, e| *e != editor || *s == story);
                    self.guesses.insert(story, editor);
                }
                out.input("SUBMIT_MATCHING", Matching { guesses: &self.guesses });
                if let Some(spot) = GUESSES.get(at) {
                    out.focus(spot);
                }
            }
            Msg::LockIn => {
                if !spectator {
                    out.input("LOCK_IN_MATCHING", Nothing {});
                    self.locked = true;
                }
            }
            Msg::ClearError(n) => {
                if n == self.errors {
                    self.error = None;
                }
            }
        }
    }

    fn key(&self, key: &kit::Key) -> Option<Msg> {
        (key.key == "Escape" && self.editing.is_some()).then_some(Msg::CancelWord)
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = *seen.t;
        let left = seen.timer.map_or(self.time, |(left, _)| left).max(0);
        html! {
            div class="flex w-full flex-col items-center gap-4" {
                @if seen.spectator() {
                    div class="rounded-app-sm bg-app-rare-dim border border-app-rare/30 px-3 py-1.5 text-xs font-medium text-app-rare" {
                        "👁 " (t.s("spectating", "Spectating"))
                    }
                }
                @if let Some(error) = &self.error {
                    div role="alert" class="rounded-app-sm bg-app-danger-dim border border-app-danger/30 px-3 py-1.5 text-xs text-app-danger" { (error) }
                }
                @match self.phase {
                    Phase::Lobby => {
                        div data-key="lobby" class="flex items-center justify-center p-8" {
                            p class="text-sm text-app-text-muted" { (t.s("ue-setting-up-stories", "Setting up the stories…")) }
                        }
                    }
                    Phase::Write => (self.write_view(seen, left)),
                    Phase::Edit => (self.edit_view(seen, left)),
                    Phase::Reading => (self.reading_view(seen)),
                    Phase::Review => (self.matching(seen)),
                    Phase::Reveal => @if !self.reveals.is_empty() { (self.reveal_view(seen)) },
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history(data, seen)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LogAction {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Raw>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Initial {
    total_steps: Option<i64>,
    num_players: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Final {
    user_id: String,
    user_name: String,
    score: i64,
    rank: u32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Log {
    actions: Vec<LogAction>,
    initial_state: Option<Initial>,
    final_results: Vec<Final>,
}

/// `UndercoverEditorHistoryDetail`.
fn history(data: &Raw, seen: &Seen) -> Html {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Revealed {
        story_reveals: Vec<StoryReveal>,
    }
    let t = *seen.t;
    let mut log = json::read::<Log>(&data.0).unwrap_or_default();
    log.final_results.sort_by_key(|p| p.rank);
    let payload = log.actions.iter().find(|a| a.kind == "reveal").and_then(|a| a.payload.as_ref());
    let reveals = payload.and_then(|p| json::read::<Revealed>(&p.0)).unwrap_or_default().story_reveals;
    // The log keeps each sentence's author beside it.
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Authored {
        story_reveals: Vec<Authors>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Authors {
        sentences: Vec<Author>,
    }
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Author {
        author_user_id: String,
    }
    let authors = payload.and_then(|p| json::read::<Authored>(&p.0)).unwrap_or_default().story_reveals;
    let box_class = "rounded-app-sm border border-app-border bg-app-bg p-4";
    html! {
        div class="space-y-4" data-testid="undercover-editor-history-detail" {
            @if let Some(initial) = &log.initial_state {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-1" { (t.s("game-settings", "Game Settings")) }
                    div class="flex flex-wrap gap-3 text-xs text-app-text-muted" {
                        @if let Some(steps) = initial.total_steps {
                            span { (t.count("steps-value", "Steps: {{count}}", "Steps: {{count}}", steps)) }
                        }
                        @if let Some(players) = initial.num_players {
                            span { (t.count("players-value", "Players: {{count}}", "Players: {{count}}", players)) }
                        }
                    }
                }
            }
            @for (n, reveal) in reveals.iter().enumerate() {
                div data-key=(reveal.story_id) class=(box_class) {
                    h4 class="text-sm font-semibold text-app-text-muted mb-3" {
                        "📖 " (t.with("story-number", "Story {{number}}", &[("number", &(n + 1))]))
                    }
                    div class="space-y-2 mb-3" {
                        @for (i, s) in reveal.sentences.iter().enumerate() {
                            @let author = authors.get(n).and_then(|a| a.sentences.get(i)).map_or("", |a| &a.author_user_id);
                            @let count = reveal.edits.iter().filter(|e| e.sentence_index == i).count();
                            div class="rounded-app-sm bg-app-surface p-3" {
                                p class="text-sm leading-relaxed text-app-text" { (with_edits(s, &reveal.edits, i)) }
                                p class={ "mt-1 text-[10px] " (if author == seen.me { "text-app-accent font-semibold" } else { "text-app-text-muted" }) } {
                                    "— " (s.author_name) " · "
                                    (t.with("round-number", "Round {{number}}", &[("number", &s.round_number)]))
                                    @if count > 0 {
                                        span class="text-app-rare" { " · " (t.count("edit-count", "{{count}} edit(s)", "{{count}} edit(s)", (count) as i64)) }
                                    }
                                }
                            }
                        }
                    }
                    div class="text-sm" {
                        p class="text-app-text" {
                            (t.s("editor-label", "Editor:")) " "
                            span class={ "font-bold " (if reveal.editor_user_id == seen.me { "text-app-accent" } else { "text-app-rare" }) } { (reveal.editor_name) }
                        }
                    }
                }
            }
            div class=(box_class) {
                h4 class="text-sm font-semibold text-app-text-muted mb-2" { (t.s("final-scores", "Final Scores")) }
                div class="space-y-1" {
                    @for p in &log.final_results {
                        div data-key=(p.user_id)
                            class={ "flex justify-between text-sm " (if p.user_id == seen.me { "text-app-accent font-semibold" } else { "text-app-text" }) } {
                            span { "#" (p.rank) " " (p.user_name) }
                            span class="font-mono" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}
