//! `components/rmhbox/minigames/emoji-cinema`.

mod picker;
mod suggest;

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use kit::{Html, T, html, use_t};
use rmhbox_rules::constants::{EC_MAX_EMOJIS, EC_MAX_GUESSES_PER_PLAYER};
use rmhbox_rules::games::emoji_cinema as wire;
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Pick(String),
    Add(String),
    Remove(usize),
    Type(String),
    Submit,
    Open,
    Close,
    Suggest(String),
    Search(String),
    Category(usize),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Assignment,
    Selection,
    Construction,
    Results,
    Transition,
}

fn phase(word: &str) -> Option<Phase> {
    Some(match word {
        "PRODUCER_ASSIGNMENT" => Phase::Assignment,
        "MOVIE_SELECTION" => Phase::Selection,
        "EMOJI_CONSTRUCTION" => Phase::Construction,
        "ROUND_RESULTS" => Phase::Results,
        "TRANSITION" => Phase::Transition,
        _ => return None,
    })
}

struct Audience {
    user_id: String,
    name: Option<String>,
    points: i64,
    rank: Option<u32>,
}

#[derive(Default)]
struct Results {
    title: String,
    emojis: Vec<String>,
    producer: String,
    producer_points: i64,
    audience: Vec<Audience>,
    skipped: bool,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    producer_id: String,
    producer_name: String,
    movie: String,
    choices: Vec<wire::Movie>,
    max_emojis: Option<i64>,
    max_guesses: Option<i64>,
    emojis: Vec<String>,
    /// What was typed and how it was judged.
    guesses: Vec<(String, String)>,
    correct: bool,
    guess_count: i64,
    correct_count: i64,
    time: i64,
    round: Option<i64>,
    guessers: Vec<wire::Guesser>,
    titles: Vec<String>,
    log: Vec<wire::LogEntry>,
    results: Results,
    typed: String,
    open: bool,
    query: String,
    category: usize,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Tick {
    time_remaining: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ticked {
    payload: Tick,
}

/// The address of twemoji's picture of an emoji.
fn picture(emoji: &str) -> String {
    let joined = emoji.contains('\u{200d}');
    let points: Vec<String> =
        emoji.chars().filter(|c| joined || *c != '\u{fe0f}').map(|c| format!("{:x}", u32::from(c))).collect();
    ["https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.3/assets/72x72/", &points.join("-"), ".png"].concat()
}

fn pictures(emojis: &[String], class: &str) -> Html {
    html! {
        @for e in emojis {
            img src=(picture(e)) alt=(e) class=(class) draggable="false";
        }
    }
}

fn centred(emoji: &str, size: &str, heading: &str, text: Html) -> Html {
    html! {
        div class="flex flex-col items-center justify-center gap-4 p-8 text-center" data-key=(emoji) {
            span class=(size) { (emoji) }
            h2 class="text-2xl font-bold text-app-text" { (heading) }
            (text)
        }
    }
}

fn label(text: &str) -> Html {
    html! { span class="text-xs font-semibold text-app-text-muted uppercase tracking-wide" { (text) } }
}

impl State {
    fn max_emojis(&self) -> i64 {
        self.max_emojis.unwrap_or(EC_MAX_EMOJIS)
    }
    fn max_guesses(&self) -> i64 {
        self.max_guesses.unwrap_or(EC_MAX_GUESSES_PER_PLAYER)
    }

    fn snapshot(&mut self, s: wire::Snapshot) {
        let Some(now) = phase(&s.phase) else { return };
        self.phase = now;
        if !s.producer_user_id.is_empty() {
            self.producer_id = s.producer_user_id;
        }
        if !s.producer_user_name.is_empty() {
            self.producer_name = s.producer_user_name;
        }
        // No film means none is picked yet: last round's is cleared.
        self.movie = s.movie.map(|m| m.title).unwrap_or_default();
        let over = matches!(now, Phase::Results | Phase::Transition);
        if over {
            self.results.title = self.movie.clone();
            self.results.emojis = s.emoji_sequence.clone();
        }
        self.choices = s.movie_choices.unwrap_or_default();
        self.max_emojis = s.max_emojis.or(self.max_emojis);
        self.max_guesses = s.max_guesses.or(self.max_guesses);
        if let Some(mine) = s.my_guesses {
            self.guesses = mine.into_iter().map(|g| (g.text, g.result)).collect();
            self.correct = self.guesses.iter().any(|g| g.1 == "correct");
        }
        if let Some(guessers) = s.correct_guessers {
            self.correct_count = guessers.len() as i64;
            self.guessers = guessers;
        }
        self.guess_count = s.total_guesses.unwrap_or(self.guess_count);
        if let Some(titles) = s.movie_titles {
            self.titles = titles;
        }
        self.emojis = s.emoji_sequence;
        if s.current_round > 0 {
            self.round = Some(s.current_round);
        }
        if let Some(log) = s.guess_log {
            self.log = log;
        }
    }

    fn action(&mut self, kind: &str, data: &str, seen: &Seen, out: &mut Out) {
        if matches!(kind, "TIMER_TICK" | "TIMER_START") {
            if let Some(left) = json::read::<Ticked>(data).and_then(|t| t.payload.time_remaining) {
                self.time = left;
                if kind == "TIMER_TICK" && (1..=5).contains(&left) {
                    out.sfx("countdownBeep");
                }
            }
            return;
        }
        let Some(a) = json::read::<wire::Action>(data) else { return };
        match kind {
            "EC_PRODUCER_ASSIGNED" => {
                *self = Self {
                    producer_id: a.producer_user_id.unwrap_or_default(),
                    producer_name: a.producer_user_name.unwrap_or_default(),
                    round: a.round,
                    max_emojis: self.max_emojis,
                    max_guesses: self.max_guesses,
                    titles: std::mem::take(&mut self.titles),
                    category: self.category,
                    time: self.time,
                    results: std::mem::take(&mut self.results),
                    ..Self::default()
                };
                out.sfx("swoosh");
            }
            "EC_MOVIE_CHOICES" => {
                self.choices = a.movies.unwrap_or_default();
                self.phase = Phase::Selection;
            }
            "EC_MOVIE_SELECTION_START" => {
                if seen.me != self.producer_id {
                    self.phase = Phase::Selection;
                }
            }
            "EC_MOVIE_ASSIGNED" => {
                self.movie = a.movie.map(|m| m.title).unwrap_or_default();
                self.choices.clear();
                self.phase = Phase::Construction;
            }
            "EC_CONSTRUCTION_START" => {
                if let Some(titles) = a.movie_titles {
                    self.titles = titles;
                }
                self.max_emojis = a.max_emojis.or(self.max_emojis);
                self.max_guesses = a.max_guesses.or(self.max_guesses);
                self.phase = Phase::Construction;
            }
            "EC_EMOJI_REJECTED" => {
                if let Some(sequence) = a.emoji_sequence {
                    self.emojis = sequence;
                }
            }
            "EC_EMOJI_UPDATED" => {
                self.emojis = a.emoji_sequence.unwrap_or_default();
                self.phase = Phase::Construction;
                out.sfx("click");
            }
            "EC_GUESS_RESULT" => {
                let result = a.result.unwrap_or_default();
                self.correct |= result == "correct";
                self.guesses.push((a.guess.unwrap_or_default(), result));
            }
            "EC_CLOSE_GUESS" => out.sfx("chime"),
            "EC_CORRECT_GUESS" => {
                if let Some(guessers) = a.correct_guessers {
                    self.correct_count = guessers.len() as i64;
                    self.guessers = guessers;
                }
                out.sfx("scoreDing");
            }
            "EC_GUESS_COUNT" => {
                self.guess_count = a.total_guesses.unwrap_or(self.guess_count);
                self.correct_count = a.correct_guesses.unwrap_or(self.correct_count);
            }
            "EC_GUESS_LOG_ENTRY" => self.log.push(wire::LogEntry {
                user_id: a.user_id.unwrap_or_default(),
                user_name: a.user_name.unwrap_or_default(),
                guess_text: a.guess_text,
                is_correct: a.is_correct == Some(true),
                timestamp: a.timestamp.unwrap_or_default(),
            }),
            "EC_ROUND_OVER" => {
                let guessers = a.correct_guessers.unwrap_or_default();
                let scores = a.round_scores.unwrap_or_default();
                let audience = scores.iter().filter(|(id, _)| **id != self.producer_id);
                self.results = Results {
                    title: a.movie.map(|m| m.title).unwrap_or_default(),
                    emojis: a.emoji_sequence.unwrap_or_default(),
                    producer: self.producer_name.clone(),
                    producer_points: scores.get(&self.producer_id).copied().unwrap_or(0),
                    audience: audience
                        .map(|(id, points)| {
                            let guesser = guessers.iter().find(|g| g.user_id == *id);
                            Audience {
                                user_id: id.clone(),
                                name: guesser.map(|g| g.user_name.clone()),
                                points: *points,
                                rank: guesser.map(|g| g.rank),
                            }
                        })
                        .collect(),
                    skipped: a.no_emojis == Some(true),
                };
                self.phase = Phase::Results;
                out.sfx("victoryFanfare");
            }
            "EC_TRANSITION" => self.phase = Phase::Transition,
            _ => {}
        }
    }

    // ─── Screens ─────────────────────────────────────────────────

    fn sentence(&self, read_only: bool) -> Html {
        html! {
            div class="flex flex-col items-center gap-2 w-full" {
                div class="surface-card flex flex-wrap items-center gap-1 min-h-14 p-3 rounded-app w-86" {
                    @if self.emojis.is_empty() {
                        span class="text-app-text-muted text-sm italic mx-auto" {
                            @if read_only { "Waiting for emojis…" } @else { "Tap emojis below to build your clue" }
                        }
                    } @else {
                        @for (i, emoji) in self.emojis.iter().enumerate() {
                            button type="button" data-key={ (i) (emoji) } disabled[read_only] data-do=(act(Msg::Remove(i)))
                                class={ "p-1 rounded transition-transform " (if read_only { "cursor-default" } else { "hover:scale-110 hover:bg-app-border cursor-pointer" }) }
                                style="width:3rem;height:3rem;display:flex;align-items:center;justify-content:center"
                                title=[(!read_only).then_some("Click to remove")] {
                                img src=(picture(emoji)) alt=(emoji) class="w-8 h-8" draggable="false";
                            }
                        }
                    }
                }
                span class="text-xs text-app-text-muted" { (self.emojis.len()) "/" (self.max_emojis()) " emojis" }
            }
        }
    }

    fn guess_log(&self, t: &T) -> Html {
        html! {
            @if !self.log.is_empty() {
                div class="w-full flex flex-col gap-1" {
                    (label(t.s("guess-log", "Guess Log")))
                    // Laid from the bottom, so the newest stays in sight.
                    div class="flex flex-col-reverse gap-1 max-h-40 overflow-y-auto" role="log" {
                        div class="flex flex-col gap-1" {
                            @for (i, e) in self.log.iter().enumerate() {
                                div data-key=(i) class={ "flex items-center gap-2 px-3 py-1.5 rounded-app-sm bg-app-surface text-sm " (if e.is_correct { "text-app-success" } else { "text-app-text-muted" }) } {
                                    span { @if e.is_correct { "🎉" } @else { "💬" } }
                                    span class="flex-1" {
                                        span class="font-semibold text-app-text" { (e.user_name) }
                                        @if e.is_correct {
                                            (t.s("guessed-the-movie", " guessed the movie!"))
                                        } @else {
                                            (t.s("guessed", " guessed "))
                                            span class="italic" { (e.guess_text.as_deref().unwrap_or_default()) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn input(&self, t: &T) -> Html {
        let used = self.guesses.len() as i64;
        let disabled = self.correct || used >= self.max_guesses();
        let left = self.max_guesses() - used;
        let offered = if self.open && !disabled { suggest::titles(&self.titles, &self.typed) } else { Vec::new() };
        html! {
            div class="flex flex-col gap-1 w-full" {
                form class="flex gap-2" data-submit=(act(Msg::Submit)) {
                    div class="relative flex-1" {
                        input aria-label=(t.s("field-guess", "Your guess")) type="text" autocomplete="off"
                            data-input=(act(Msg::Type("$value".into()))) data-do=(act(Msg::Open))
                            placeholder=(if disabled { t.s("no-guesses-remaining", "No guesses remaining") } else { t.s("guess-the-movie", "Guess the movie…") })
                            value=(self.typed) disabled[disabled]
                            class="surface-field w-full px-3 py-2 rounded-app-sm text-app-text border border-app-border outline-none disabled:opacity-50";
                        @if !offered.is_empty() {
                            div class="surface-overlay absolute top-full left-0 right-0 z-20 mt-1 origin-top rounded-app-sm overflow-hidden max-h-48 overflow-y-auto" {
                                @for title in offered {
                                    button type="button" data-key=(title) data-do=(act(Msg::Suggest(title.to_owned())))
                                        class="w-full text-left px-3 py-2 text-sm text-app-text hover:bg-app-surface-hover transition-colors" { (title) }
                                }
                            }
                        }
                    }
                    button type="submit" disabled[disabled || self.typed.trim().is_empty()]
                        class="px-4 py-2 rounded-app-sm bg-app-accent text-app-accent-fg font-semibold disabled:opacity-50" {
                        (t.s("guess", "Guess"))
                    }
                }
                span class="text-xs text-app-text-muted" {
                    (t.count("guesses-remaining-guess-input", "{{count}} guess remaining", "{{count}} guesses remaining", left))
                }
            }
        }
    }

    fn producer(&self, t: &T) -> Html {
        html! {
            div class="flex flex-col items-center gap-3 p-4 w-full max-w-md mx-auto" {
                div class="flex items-center justify-between w-full" {
                    span class="text-xs text-app-text-muted uppercase tracking-wide" { (t.s("your-movie", "Your Movie")) }
                    span class="text-sm font-mono text-app-text-muted" { (self.time) "s" }
                }
                h2 class="text-xl font-bold text-app-accent text-center" { (self.movie) }
                div class="flex items-end gap-2 w-full" { div class="flex-1" { (self.sentence(false)) } }
                (picker::view(&self.query, self.category))
                div class="flex gap-4 text-xs text-app-text-muted" {
                    span { (t.count("guesses-count", "Guesses: {{count}}", "Guesses: {{count}}", self.guess_count)) }
                    span { (t.count("correct-count", "Correct: {{count}}", "Correct: {{count}}", self.correct_count)) }
                }
                (self.guess_log(t))
            }
        }
    }

    fn audience(&self, t: &T) -> Html {
        html! {
            div class="flex flex-col items-center gap-3 p-4 w-full max-w-md mx-auto" {
                div class="flex items-center justify-between w-full" {
                    span class="text-xs text-app-text-muted" {
                        (t.with("round-producer", "Round {{round}} • Producer: ", &[("round", &self.round.unwrap_or(1))]))
                        span class="font-semibold text-app-text" { (self.producer_name) }
                    }
                    span class="text-sm font-mono text-app-text-muted" { (self.time) "s" }
                }
                (self.sentence(true))
                @if self.correct {
                    div class="text-center py-4" {
                        span class="text-2xl" { "🎉" }
                        p class="text-sm font-semibold text-app-success mt-1" { (t.s("guessed-correctly", "You guessed correctly!")) }
                    }
                } @else {
                    (self.input(t))
                }
                @if !self.guesses.is_empty() {
                    div class="flex flex-col gap-1 w-full max-h-40 overflow-y-auto" {
                        (label(t.s("your-guesses", "Your Guesses")))
                        @for (i, (guess, result)) in self.guesses.iter().enumerate() {
                            @let (icon, class, name) = match result.as_str() {
                                "correct" => ("✅", "text-app-success", t.s("guess-result-correct", "Correct")),
                                "close" => ("🔥", "text-app-warning", t.s("guess-result-close", "Close")),
                                _ => ("❌", "text-app-text-muted", t.s("guess-result-wrong", "Wrong")),
                            };
                            div data-key=(i) class={ "flex items-center gap-2 px-3 py-1.5 rounded-app-sm bg-app-surface text-sm " (class) } {
                                span { (icon) }
                                span class="flex-1" { (guess) }
                                span class="text-xs opacity-70" { (name) }
                            }
                        }
                    }
                }
                @if !self.guessers.is_empty() {
                    div class="w-full flex flex-col gap-1" {
                        (label(t.s("correct-guessers", "Correct Guessers")))
                        div class="flex flex-col gap-1" {
                            @for g in &self.guessers {
                                div data-key=(g.user_id) class="flex items-center gap-2 px-3 py-1.5 rounded-app-sm bg-app-surface text-sm" {
                                    span class="text-app-success" { "✅" }
                                    span class="text-app-text" { (g.user_name) }
                                    span class="ml-auto text-xs text-app-text-muted" { "#" (g.rank) }
                                }
                            }
                        }
                    }
                }
                (self.guess_log(t))
            }
        }
    }

    fn round_results(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let r = &self.results;
        let mut sorted: Vec<&Audience> = r.audience.iter().collect();
        sorted.sort_by_key(|p| std::cmp::Reverse(p.points));
        html! {
            div class="flex flex-col items-center gap-4 p-4 w-full max-w-md mx-auto" {
                p class="text-xs uppercase tracking-wider text-app-text-muted" {
                    (t.with("round-results", "Round {{roundNumber}} Results", &[("roundNumber", &self.round.unwrap_or(1))]))
                }
                div class="flex flex-col items-center gap-3 py-6 duration-700" {
                    span class="text-4xl" { "🎬" }
                    p class="text-sm uppercase tracking-wider text-app-text-muted" { (t.s("the-movie-was", "The movie was…")) }
                    h2 class="text-3xl font-extrabold text-app-accent text-center" { (r.title) }
                }
                div class="flex gap-1 flex-wrap justify-center" { (pictures(&r.emojis, "w-8 h-8 inline-block")) }
                div class="text-sm text-app-text-muted" {
                    (t.s("producer-label", "Producer:")) " "
                    span class="font-semibold text-app-text" { (r.producer) }
                    " — " (r.producer_points) " " (t.s("pts", "pts"))
                }
                div class="w-full flex flex-col gap-1" {
                    (label(t.s("audience-results", "Audience Results")))
                    @for p in sorted {
                        div data-key=(p.user_id) class="flex items-center justify-between px-3 py-2 rounded-app-sm bg-app-surface text-sm" {
                            div class="flex items-center gap-2" {
                                span { @if p.rank.is_some() { "✅" } @else { "❌" } }
                                span class="text-app-text" { (p.name.as_deref().unwrap_or_else(|| seen.name(&p.user_id))) }
                                @if let Some(n) = p.rank {
                                    span class="text-xs text-app-text-muted" { (t.with("guess-number", "(guess #{{n}})", &[("n", &n)])) }
                                }
                            }
                            span class="font-semibold text-app-accent" { (p.points) " " (t.s("pts", "pts")) }
                        }
                    }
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
                if let Some(snapshot) = json::read::<wire::Snapshot>(data) {
                    self.snapshot(snapshot);
                    if let Some((left, _)) = seen.timer {
                        self.time = left;
                    }
                }
            }
            Heard::Action(data) => self.action(&kind(data), data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, _seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Pick(title) => out.input("SELECT_MOVIE", wire::SelectMovie { movie_title: title }),
            Msg::Add(emoji) => {
                let position = self.emojis.len() as i64;
                if position < self.max_emojis() {
                    self.emojis.push(emoji.clone());
                    out.input("ADD_EMOJI", wire::AddEmoji { emoji, position });
                }
            }
            Msg::Remove(i) => {
                if i < self.emojis.len() {
                    self.emojis.remove(i);
                    out.input("REMOVE_EMOJI", wire::RemoveEmoji { position: i as i64 });
                }
            }
            Msg::Type(text) => {
                self.typed = text;
                self.open = true;
            }
            Msg::Submit => {
                let guess = self.typed.trim().to_owned();
                let spent = self.correct || self.guesses.len() as i64 >= self.max_guesses();
                if !guess.is_empty() && !spent {
                    out.input("SUBMIT_GUESS", wire::SubmitGuess { guess });
                    self.typed.clear();
                    self.open = false;
                }
            }
            Msg::Open => self.open = true,
            Msg::Close => self.open = false,
            Msg::Suggest(title) => {
                self.typed = title;
                self.open = false;
                out.focus("form[data-submit] input");
            }
            Msg::Search(query) => self.query = query,
            Msg::Category(at) => {
                self.query.clear();
                self.category = at;
            }
        }
    }

    fn key(&self, key: &kit::Key) -> Option<Msg> {
        (self.open && key.key == "Escape").then_some(Msg::Close)
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let producer = seen.me == self.producer_id;
        let muted = |text: &str| html! { p class="text-sm text-app-text-muted" { (text) } };
        match self.phase {
            Phase::Assignment => {
                let name = if self.producer_name.is_empty() { "Someone" } else { &self.producer_name };
                let heading = if producer {
                    t.s("youre-the-producer", "You're the Producer!").into()
                } else {
                    t.with("someone-is-the-producer", "{{name}} is the Producer", &[("name", &name)])
                };
                let text = if producer {
                    t.s("producer-instruction", "You will pick a movie to describe with emojis")
                } else {
                    t.s("audience-instruction-assignment", "Get ready to guess the movie from emojis")
                };
                centred("🎬", "text-5xl", &heading, muted(text))
            }
            Phase::Selection if producer => html! {
                div class="flex flex-col items-center justify-center gap-4 p-8 text-center" data-key="choose" {
                    span class="text-4xl" { "🎥" }
                    h2 class="text-xl font-bold text-app-text" { (t.s("choose-your-movie", "Choose Your Movie")) }
                    div class="flex flex-col gap-3 w-full max-w-sm" {
                        @for movie in &self.choices {
                            button type="button" data-key=(movie.title) data-do=(act(Msg::Pick(movie.title.clone())))
                                class="surface-card p-4 rounded-app hover:border-app-accent hover:bg-app-border transition-colors text-left" {
                                div class="font-semibold text-app-text" { (movie.title) " (" (movie.year) ")" }
                                div class="text-xs text-app-text-muted mt-1" {
                                    (movie.genre.join(", ")) " • " (movie.difficulty.as_deref().unwrap_or_default())
                                }
                            }
                        }
                    }
                    p class="text-xs text-app-text-muted" {
                        (t.with("time-remaining", "{{seconds}}s remaining", &[("seconds", &self.time)]))
                    }
                }
            },
            Phase::Selection => centred(
                "🤔",
                "text-4xl",
                &t.with("producer-choosing-movie", "{{name}} is choosing a movie…", &[("name", &self.producer_name)]),
                muted(t.s("get-ready-to-guess", "Get ready to guess!")),
            ),
            Phase::Construction => html! {
                div class="relative" data-do=(act(Msg::Close)) {
                    @if producer {
                        (self.producer(t))
                    } @else {
                        @if seen.spectator() && !self.movie.is_empty() {
                            div class="mx-auto mb-3 flex w-full max-w-md items-center gap-2 rounded-app-sm border border-app-accent/30 bg-app-accent/10 px-4 py-2 text-center" {
                                span class="text-xs font-semibold uppercase tracking-wider text-app-accent" { "🎬 " (t.s("answer-label", "Answer:")) }
                                span class="font-bold text-app-text" { (self.movie) }
                            }
                        }
                        (self.audience(t))
                    }
                }
            },
            Phase::Results if self.results.skipped => centred(
                "⏭️",
                "text-5xl",
                t.s("round-skipped-emoji-cinema-game", "Round Skipped"),
                html! {
                    (muted(t.s("round-skipped-reason", "The producer didn't submit any emojis — the round has been skipped.")))
                    p class="text-lg font-semibold text-app-accent" { "🎬 " (self.results.title) }
                },
            ),
            Phase::Results => self.round_results(seen),
            Phase::Transition => html! {
                div class="flex flex-col items-center justify-center gap-3 p-8 text-center" data-key="next" {
                    span class="text-4xl animate-bounce" { "🎬" }
                    (muted(t.s("next-round-starting", "Next round starting…")))
                }
            },
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history(data, seen)
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Logged {
    round: i64,
    producer_user_id: String,
    movie_title: Option<String>,
    reason: Option<String>,
    emoji_sequence: Vec<String>,
    no_emojis: bool,
    correct_guessers: Vec<wire::Guesser>,
    correct_guess_count: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LogAction {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Raw>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    actions: Vec<LogAction>,
    final_scores: BTreeMap<String, i64>,
}

/// `EmojiCinemaHistoryDetail`.
fn history(data: &Raw, seen: &Seen) -> Html {
    let t = use_t("c-rmhbox");
    let log = json::read::<Log>(&data.0).unwrap_or_default();
    let of = |kind: &str| -> Vec<Logged> {
        let entries = log.actions.iter().filter(|a| a.kind == kind);
        entries.filter_map(|a| json::read(&a.payload.as_ref()?.0)).collect()
    };
    let (starts, ends, picks) = (of("round_start"), of("round_end"), of("movie_selected"));
    let unknown = t.s("unknown", "Unknown");
    let name = |id: &str| seen.lobby.players.iter().find(|p| p.user_id == id).map(|p| p.user_name.as_str());
    let mut finals: Vec<(&String, &i64)> = log.final_scores.iter().collect();
    finals.sort_by_key(|f| std::cmp::Reverse(*f.1));
    html! {
        div class="space-y-4" {
            div class="text-sm text-app-text-muted" {
                (t.count("rounds-played", "{{count}} round played", "{{count}} rounds played", starts.len() as i64))
            }
            @for start in &starts {
                @let end = ends.iter().find(|e| e.round == start.round);
                @let title = picks.iter().find(|p| p.round == start.round).and_then(|p| p.movie_title.as_deref())
                    .or_else(|| end.and_then(|e| e.movie_title.as_deref())).unwrap_or("Unknown movie");
                @let emojis = end.map_or(&[][..], |e| &e.emoji_sequence);
                @let skipped = end.is_some_and(|e| e.no_emojis);
                @let guessers = end.map_or(&[][..], |e| &e.correct_guessers);
                @let count = end.and_then(|e| e.correct_guess_count).unwrap_or(guessers.len() as i64);
                @let reason = end.and_then(|e| e.reason.as_deref()).filter(|r| !matches!(*r, "" | "timer" | "no_emojis"));
                div data-key=(start.round) class="rounded-app-sm border border-app-border p-3 space-y-2" {
                    div class="flex items-center justify-between" {
                        span class="text-sm font-semibold text-app-text" { (t.with("round-label", "Round {{num}}", &[("num", &start.round)])) }
                        span class="text-xs text-app-text-muted" {
                            (t.with("producer-label-emoji-cinema-history-detail", "Producer: {{name}}", &[("name", &name(&start.producer_user_id).unwrap_or(unknown))]))
                        }
                    }
                    @if skipped {
                        div class="text-sm text-app-text-muted italic" { (t.s("round-skipped", "Round skipped (no emojis placed)")) }
                    } @else {
                        div class="flex gap-1 flex-wrap" {
                            @if emojis.is_empty() {
                                span class="text-sm text-app-text-muted" { (t.s("no-emojis", "(no emojis)")) }
                            } @else {
                                (pictures(emojis, "w-7 h-7 inline-block"))
                            }
                        }
                    }
                    div class="text-sm text-app-accent" { "🎬 " (title) }
                    @if !guessers.is_empty() {
                        div class="space-y-0.5" {
                            @for g in guessers {
                                div class="text-xs text-app-success" { "#" (g.rank) " " (name(&g.user_id).unwrap_or(&g.user_name)) }
                            }
                        }
                    } @else if count > 0 {
                        div class="text-xs text-app-success" { (t.count("correct-guesses", "{{count}} correct guess", "{{count}} correct guesses", count)) }
                    } @else if !skipped {
                        div class="text-xs text-app-text-muted" { (t.s("no-correct-guesses", "No one guessed correctly")) }
                    }
                    @if let Some(reason) = reason {
                        div class="text-xs text-app-text-muted" {
                            (t.s("round-ended-label", "Ended:")) " "
                            @if reason == "all_correct" { (t.s("all-correct", "Everyone guessed correctly!")) } @else { (reason.replace('_', " ")) }
                        }
                    }
                }
            }
            @if !finals.is_empty() {
                div class="space-y-2" {
                    h4 class="text-sm font-semibold text-app-text" { (t.s("final-scores", "Final Scores")) }
                    div class="space-y-1" {
                        @for (i, (id, score)) in finals.iter().enumerate() {
                            @let score_text = **score;
                            @let phrase = t.count("score-pts", "{{score}} pt", "{{score}} pts", score_text).replace("{{score}}", &score_text.to_string());
                            div data-key=(id) class="flex items-center justify-between rounded-app-sm bg-app-surface px-3 py-1.5 text-sm" {
                                span class="text-app-text" { "#" (i + 1) " " (name(id).unwrap_or(unknown)) }
                                span class="font-medium text-app-accent" { (phrase) }
                            }
                        }
                    }
                }
            }
        }
    }
}
