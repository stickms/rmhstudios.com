//! `components/rmhbox/minigames/rhyme-time`.

use kit::T;
use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::constants::{RT_INVALID_PENALTY, RT_MAX_SUBMISSIONS};
use rmhbox_rules::games::rhyme_time::{Ordered, Phase, RootWord, RoundResult, Submission, js_trim};
use serde::{Deserialize, Serialize};

use crate::game::{self, Heard, Out, Screen, Seen, act};

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Type(String),
    Submit,
}

#[derive(Clone, Copy, PartialEq)]
enum Pill {
    Valid,
    Invalid,
    Unknown,
}

struct Mine {
    word: String,
    status: Pill,
    /// The penalty a word that does not rhyme is shown with.
    penalty: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum Tier {
    Rare,
    Uncommon,
    Common,
    DoesNotRhyme,
    Unknown,
}

struct Found {
    word: String,
    /// Who sent it, and whether they got the speed bonus.
    submitters: Vec<(String, String, bool)>,
    tier: Tier,
    points: i64,
    multi: bool,
}

struct Breakdown {
    user_id: String,
    name: String,
    valid: i64,
    invalid: i64,
    score: i64,
}

struct Standing {
    user_id: String,
    name: String,
    total: i64,
}

pub struct State {
    phase: Phase,
    current: i64,
    total: i64,
    root: String,
    duration: i64,
    mine: Vec<Mine>,
    counts: Vec<(String, String, i64)>,
    max: i64,
    penalty: i64,
    words: Vec<Found>,
    breakdowns: Vec<Breakdown>,
    standings: Vec<Standing>,
    value: String,
    /// A word the server would not take, said under the field.
    refused: Option<(&'static str, String)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::RoundStart,
            current: 1,
            total: 0,
            root: String::new(),
            duration: 60,
            mine: Vec::new(),
            counts: Vec::new(),
            max: RT_MAX_SUBMISSIONS,
            penalty: RT_INVALID_PENALTY,
            words: Vec::new(),
            breakdowns: Vec::new(),
            standings: Vec::new(),
            value: String::new(),
            refused: None,
        }
    }
}

/// Everything the server's actions and snapshots carry, each field where its message has it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Said {
    phase: Option<Phase>,
    round: Option<i64>,
    current_round: Option<i64>,
    total_rounds: Option<i64>,
    root_word: Option<RootWord>,
    duration: Option<i64>,
    time_remaining: Option<i64>,
    word: Option<String>,
    is_valid: bool,
    invalid_reason: Option<String>,
    penalty: Option<i64>,
    invalid_penalty: Option<i64>,
    max_submissions: Option<i64>,
    reason: Option<String>,
    user_id: Option<String>,
    count: Option<i64>,
    results: Option<RoundResult>,
    scores: Option<Ordered<i64>>,
    my_submissions: Option<Vec<Submission>>,
    round_results: Option<Vec<RoundResult>>,
    payload: Option<Tick>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Tick {
    time_remaining: Option<i64>,
    total_duration: Option<i64>,
}

impl State {
    /// `buildRoundView`.
    fn round_view(&mut self, round: &RoundResult) {
        self.words.clear();
        self.breakdowns.clear();
        for (_, player) in round.player_results.iter() {
            self.breakdowns.push(Breakdown {
                user_id: player.user_id.clone(),
                name: player.user_name.clone(),
                valid: player.valid_count,
                invalid: player.invalid_count,
                score: player.round_score,
            });
            for w in &player.breakdown {
                let (tier, points, multi, speed) = if w.is_valid {
                    let tier = match w.submitter_count {
                        1 => Tier::Rare,
                        ..=2 => Tier::Uncommon,
                        _ => Tier::Common,
                    };
                    (tier, w.base_points + w.multi_syllable_bonus, w.is_multi_syllable, w.speed_bonus > 0)
                } else if w.invalid_reason.as_deref() == Some("not_in_dictionary") {
                    (Tier::Unknown, w.total_points, false, false)
                } else {
                    (Tier::DoesNotRhyme, w.total_points, false, false)
                };
                let who = (player.user_id.clone(), player.user_name.clone(), speed);
                // Each word once, with everyone who sent it.
                match self.words.iter_mut().find(|f| f.word == w.word) {
                    Some(found) => {
                        if !found.submitters.iter().any(|s| s.0 == who.0) {
                            found.submitters.push(who);
                        }
                    }
                    None => {
                        self.words.push(Found { word: w.word.clone(), submitters: vec![who], tier, points, multi });
                    }
                }
            }
        }
        self.breakdowns.sort_by_key(|b| -b.score);
    }

    fn stand(&mut self, scores: &Ordered<i64>, seen: &Seen) {
        self.standings = scores
            .iter()
            .map(|(id, total)| {
                let player = seen.lobby.players.iter().find(|p| &p.user_id == id);
                let name = player.map_or_else(|| id.clone(), |p| p.user_name.clone());
                Standing { user_id: id.clone(), name, total: *total }
            })
            .collect();
        self.standings.sort_by_key(|s| -s.total);
    }

    fn enter_input(&mut self, out: &mut Out) {
        if self.phase != Phase::Input {
            self.phase = Phase::Input;
            out.focus("#rt-word");
        }
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let kind = game::kind(data);
        let Some(said) = json::read::<Said>(data) else { return };
        match kind.as_str() {
            "RT_ROUND_START" => {
                self.phase = Phase::RoundStart;
                self.root = said.root_word.map(|r| r.word).unwrap_or_default();
                self.current = said.round.unwrap_or(1);
                self.total = said.total_rounds.unwrap_or(0);
                self.duration = said.duration.unwrap_or(0);
                self.mine.clear();
                self.counts.clear();
                self.value.clear();
                self.refused = None;
                out.sfx("goFanfare");
            }
            "RT_INPUT_START" => {
                self.duration = said.duration.unwrap_or(self.duration);
                self.enter_input(out);
            }
            "RT_RHYME_SUBMITTED" => {
                self.max = said.max_submissions.unwrap_or(self.max);
                let status = if said.is_valid {
                    Pill::Valid
                } else if said.invalid_reason.as_deref() == Some("not_in_dictionary") {
                    Pill::Unknown
                } else {
                    Pill::Invalid
                };
                let penalty = said.penalty.unwrap_or(self.penalty);
                self.mine.push(Mine { word: said.word.unwrap_or_default(), status, penalty });
                self.refused = None;
                out.sfx(if said.is_valid { "scoreDing" } else { "buzzer" });
            }
            "RT_RHYME_REJECTED" => {
                self.max = said.max_submissions.unwrap_or(self.max);
                out.sfx("buzzer");
                let t = seen.t;
                self.refused = Some(match said.reason.as_deref() {
                    Some("duplicate") => {
                        let word = said.word.unwrap_or_default();
                        let text =
                            t.with("rt-rejected-duplicate", "You already submitted \"{{word}}\"", &[("word", &word)]);
                        ("warning", text.into_owned())
                    }
                    Some("max_submissions") => {
                        let text =
                            t.with("rt-rejected-max", "Submission limit reached ({{max}})", &[("max", &self.max)]);
                        ("warning", text.into_owned())
                    }
                    _ => ("warning", t.s("rt-rejected-invalid", "That word can't be submitted").to_owned()),
                });
            }
            "RT_SUBMISSION_COUNT" => {
                let (Some(id), Some(count)) = (said.user_id, said.count) else { return };
                match self.counts.iter_mut().find(|c| c.0 == id) {
                    Some(entry) => entry.2 = count,
                    None => {
                        let player = seen.lobby.players.iter().find(|p| p.user_id == id);
                        let name = player.map_or_else(|| id.clone(), |p| p.user_name.clone());
                        self.counts.push((id, name, count));
                    }
                }
            }
            "RT_ROUND_RESULTS" => {
                self.phase = Phase::Scoring;
                out.sfx("victoryFanfare");
                if let Some(results) = said.results {
                    self.round_view(&results);
                }
            }
            "RT_INTERMISSION" => {
                self.phase = Phase::Intermission;
                out.sfx("swoosh");
                if let Some(scores) = said.scores {
                    self.stand(&scores, seen);
                }
            }
            "RT_GAME_OVER" => self.phase = Phase::GameOver,
            "TIMER_START" => {
                self.duration = said.payload.and_then(|p| p.total_duration).unwrap_or(self.duration);
            }
            "TIMER_TICK" => {
                let remaining = said.payload.and_then(|p| p.time_remaining).or(said.time_remaining);
                if remaining.is_some_and(|r| r > 0 && r <= 5) {
                    out.sfx("countdownBeep");
                }
            }
            _ => {}
        }
    }

    /// A full state from the server (mount, reconnect, a spectator's switch).
    fn snapshot(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let Some(said) = json::read::<Said>(data) else { return };
        let Some(phase) = said.phase else { return };
        self.current = said.current_round.filter(|n| *n > 0).unwrap_or(self.current);
        self.total = said.total_rounds.filter(|n| *n > 0).unwrap_or(self.total);
        self.max = said.max_submissions.unwrap_or(self.max);
        self.penalty = said.invalid_penalty.unwrap_or(self.penalty);
        if let Some(root) = said.root_word {
            self.root = root.word;
        }
        let penalty = self.penalty;
        self.mine = said
            .my_submissions
            .unwrap_or_default()
            .into_iter()
            .map(|s| {
                let status = if s.is_valid {
                    Pill::Valid
                } else if s.invalid_reason.as_deref() == Some("not_in_dictionary") {
                    Pill::Unknown
                } else {
                    Pill::Invalid
                };
                Mine { word: s.word, status, penalty }
            })
            .collect();
        if phase == Phase::Scoring
            && let Some(all) = &said.round_results
            && let Some(round) = all.iter().find(|r| r.round_number == self.current).or(all.last())
        {
            self.round_view(round);
        }
        if phase == Phase::Intermission
            && let Some(scores) = &said.scores
        {
            self.stand(scores, seen);
        }
        if phase == Phase::Input {
            self.enter_input(out);
        } else {
            self.phase = phase;
        }
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        match heard {
            Heard::Snapshot(data) => self.snapshot(data, seen, out),
            Heard::Action(data) => self.action(data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Type(value) => self.value = value,
            Msg::Submit => {
                let word = js_trim(&self.value).to_lowercase();
                if word.is_empty() || self.at_limit(seen) {
                    return;
                }
                #[derive(Serialize)]
                struct Word {
                    word: String,
                }
                out.input("SUBMIT_RHYME", Word { word });
                self.value.clear();
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        match self.phase {
            Phase::RoundStart => html! {
                div data-key="rt-start" class="flex flex-col items-center justify-center gap-4 text-app-text" {
                    p class="text-sm uppercase tracking-wider text-app-text-muted" {
                        @if self.total > 0 {
                            (t.with("round-of-category-crash-results", "Round {{current}} of {{total}}",
                                &[("current", &self.current), ("total", &self.total)]))
                        } @else {
                            (t.with("round-number-rhyme-time-game", "Round {{current}}", &[("current", &self.current)]))
                        }
                    }
                    h1 class="text-6xl font-extrabold text-app-accent" { (self.root) }
                    p class="text-sm text-app-text-muted" { (t.s("get-ready-to-rhyme", "Get ready to rhyme!")) }
                }
            },
            Phase::Input => html! {
                div data-key="rt-input" class="flex w-full items-start justify-center" { (self.input_view(seen)) }
            },
            Phase::Scoring => html! { div data-key="rt-scoring" { (self.results_view(seen)) } },
            Phase::Intermission | Phase::GameOver => html! {
                div data-key="rt-board" { (self.scoreboard(seen)) }
            },
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history(&data.0, seen.me, seen.t)
    }
}

impl State {
    fn at_limit(&self, seen: &Seen) -> bool {
        self.mine.len() as i64 >= self.max || seen.spectator()
    }

    fn input_view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let (remaining, total) = seen.timer.unwrap_or((self.duration, self.duration));
        let ratio = if total > 0 { remaining as f64 / total as f64 } else { 0.0 };
        let colour = if remaining <= 10 { "var(--app-danger)" } else { "var(--app-accent)" };
        let style = format!("transform: scaleX({}); background-color: {colour}", kit::js::short(ratio));
        let limit = self.at_limit(seen);
        let placeholder = if limit {
            t.s("max-submissions-reached", "Max submissions reached")
        } else {
            t.s("type-a-rhyming-word", "Type a rhyming word...")
        };
        let mut counts: Vec<&(String, String, i64)> = self.counts.iter().collect();
        counts.sort_by_key(|c| -c.2);
        html! {
            div class="flex w-full max-w-4xl gap-6" {
                div class="flex flex-1 flex-col items-center gap-6 text-app-text" {
                    div class="h-1.5 w-full overflow-hidden rounded-full bg-app-border" {
                        div class="h-full w-full origin-left transition-[transform,background-color] duration-1000 ease-linear"
                            style=(style) {}
                    }
                    div class="flex items-center gap-2 text-sm text-app-text-muted" {
                        (icon("h-4 w-4", CLOCK))
                        span class="font-mono font-semibold" { (remaining) "s" }
                    }
                    div class="text-center" {
                        p class="text-xs uppercase tracking-wider text-app-text-muted" { (t.s("rhyme-with", "Rhyme with")) }
                        h2 class="mt-1 text-5xl font-extrabold text-app-accent" { (self.root) }
                    }
                    form class="flex w-full max-w-md gap-2" data-submit=(act(Msg::Submit)) {
                        input id="rt-word" aria-label=(t.s("field-rhyme", "Your rhyme")) type="text" autocomplete="off"
                            autocapitalize="off" value=(self.value) data-input=(act(Msg::Type("$value".into())))
                            disabled[limit] placeholder=(placeholder)
                            class="surface-field flex-1 rounded-app-sm border border-app-border px-4 py-2 text-sm text-app-text placeholder:text-app-text-muted focus:outline-none focus:ring-2 focus:ring-app-accent disabled:opacity-50";
                        button type="submit" disabled[limit || js_trim(&self.value).is_empty()]
                            class="flex items-center gap-2 rounded-app-sm bg-app-accent px-4 py-2 text-sm font-medium text-app-accent-fg transition-opacity hover:opacity-90 disabled:opacity-40" {
                            (icon("h-4 w-4", SEND)) " " (t.s("send", "Send"))
                        }
                    }
                    @if let Some((_, text)) = &self.refused {
                        p role="status" class="text-sm text-app-warning" { (text) }
                    }
                    p class="text-xs text-app-text-muted" { (self.mine.len()) " / " (self.max) }
                    @if !self.mine.is_empty() {
                        div class="flex flex-wrap justify-center gap-2" {
                            @for (i, mine) in self.mine.iter().enumerate() {
                                (pill(i, mine, t))
                            }
                        }
                    }
                }
                aside class="app-glass hidden w-52 shrink-0 rounded-app p-4 md:block" {
                    h3 class="mb-3 flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-app-text-muted" {
                        (icon("h-3.5 w-3.5", USERS)) " " (t.s("submissions", "Submissions"))
                    }
                    ul class="space-y-1.5" {
                        @for (id, name, count) in counts {
                            li data-key=(id) class="flex items-center justify-between text-sm text-app-text" {
                                span class="truncate" { (name) }
                                span class="font-mono text-app-text-muted" { (count) }
                            }
                        }
                    }
                }
            }
        }
    }

    fn results_view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let tiers = [Tier::Rare, Tier::Uncommon, Tier::Common, Tier::DoesNotRhyme, Tier::Unknown];
        html! {
            div class="mx-auto flex w-full max-w-2xl flex-col gap-5 p-4 text-app-text" {
                div class="text-center" {
                    h2 class="text-2xl font-bold" {
                        (t.with("round-results-heading", "Round {{number}} Results", &[("number", &self.current)]))
                    }
                    p class="mt-1 text-sm text-app-text-muted" {
                        (t.s("root-word-label", "Root word:")) " " span class="font-semibold text-app-accent" { (self.root) }
                    }
                }
                @for tier in tiers {
                    @let words: Vec<&Found> = self.words.iter().filter(|w| w.tier == tier).collect();
                    @if !words.is_empty() {
                        (tier_card(tier, &words, seen))
                    }
                }
                div class="surface-card rounded-app p-3" {
                    h3 class="mb-2 flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-app-text-muted" {
                        (icon("h-4 w-4", STAR)) " " (t.s("player-breakdown", "Player Breakdown"))
                    }
                    table class="w-full text-sm" {
                        thead {
                            tr class="text-start text-app-text-muted" {
                                th class="pb-1.5 text-start font-medium" { (t.s("col-player", "Player")) }
                                th class="pb-1.5 text-end font-medium" { (t.s("col-valid", "Valid")) }
                                th class="pb-1.5 text-end font-medium" { (t.s("col-invalid", "Invalid")) }
                                th class="pb-1.5 text-end font-medium" { (t.s("col-score", "Score")) }
                            }
                        }
                        tbody {
                            @for p in &self.breakdowns {
                                @let own = if p.user_id == seen.me { "text-app-accent" } else { "" };
                                tr data-key=(p.user_id) class={ "border-t border-app-border " (own) } {
                                    td class="py-1 font-medium" { (p.name) }
                                    td class="py-1 text-end font-mono text-app-success" { (p.valid) }
                                    td class="py-1 text-end font-mono text-app-danger" { (p.invalid) }
                                    td class="py-1 text-end font-mono font-bold" { (p.score) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn scoreboard(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let over = self.phase == Phase::GameOver;
        html! {
            div class="mx-auto flex w-full max-w-xl flex-col gap-6 p-6 text-app-text" {
                div class="text-center" {
                    h2 class="text-2xl font-bold" {
                        @if over { (t.s("final-scores", "Final Scores")) } @else { (t.s("scoreboard", "Scoreboard")) }
                    }
                    @if !over {
                        p class="mt-1 text-sm text-app-text-muted" {
                            (t.with("after-round", "After round {{round}} of {{total}}",
                                &[("round", &self.current), ("total", &self.total)]))
                        }
                    }
                }
                div class="app-glass rounded-app p-4" {
                    ul class="space-y-2" {
                        @for (i, player) in self.standings.iter().enumerate() {
                            @let mvp = i == 0;
                            @let tone = if mvp {
                                "bg-app-warning/10 ring-1 ring-app-warning/30"
                            } else if player.user_id == seen.me {
                                "bg-app-accent/10 ring-1 ring-app-accent/30"
                            } else {
                                ""
                            };
                            li data-key=(player.user_id)
                                class={ "flex gap-3 items-center justify-between rounded-app-sm px-3 py-2 text-sm " (tone) } {
                                div class="flex items-center gap-3" {
                                    span class="w-6 text-end font-mono font-bold text-app-text-muted" { (i + 1) }
                                    @if mvp { (icon("h-4 w-4 text-app-warning", TROPHY)) }
                                    span class="font-semibold" { (player.name) }
                                    @if mvp {
                                        span class="rounded-full bg-app-warning/20 px-2 py-0.5 text-[10px] font-medium text-app-warning border border-app-warning/30" {
                                            (t.s("mvp", "MVP"))
                                        }
                                    }
                                }
                                div class="flex items-center gap-3" {
                                    span class="font-mono font-bold text-app-accent" { (player.total) }
                                }
                            }
                        }
                    }
                }
                @if !over {
                    p class="text-center text-sm text-app-text-muted" {
                        (t.with("next-up-round", "Next up: Round {{round}} of {{total}}",
                            &[("round", &(self.current + 1)), ("total", &self.total)]))
                    }
                }
            }
        }
    }
}

fn pill(i: usize, mine: &Mine, t: &T) -> Html {
    let style = match mine.status {
        Pill::Valid => "bg-app-success/20 text-app-success border-app-success/40",
        Pill::Invalid => "bg-app-danger/20 text-app-danger border-app-danger/40 line-through",
        Pill::Unknown => "bg-app-text-dim/10 text-app-text-dim border-app-text-dim/30",
    };
    let reason = match mine.status {
        Pill::Valid => None,
        Pill::Unknown => Some(t.s("rt-not-in-dictionary", "Not in dictionary (no penalty)").to_owned()),
        Pill::Invalid => {
            Some(t.with("rt-does-not-rhyme", "Doesn't rhyme ({{penalty}})", &[("penalty", &mine.penalty)]).into_owned())
        }
    };
    html! {
        span data-key=(format!("{}-{i}", mine.word)) tabindex=[reason.as_ref().map(|_| "0")]
            class={ "group relative inline-flex items-center rounded-full border px-3 py-1 text-xs font-medium my-0.5 " (style) } {
            (mine.word)
            @if let Some(reason) = reason {
                span class="surface-overlay absolute -top-8 left-1/2 z-10 hidden -translate-x-1/2 whitespace-nowrap rounded px-2 py-1 text-[10px] text-app-text-muted group-hover:block group-focus:block" {
                    (reason)
                }
            }
        }
    }
}

fn tier_card(tier: Tier, words: &[&Found], seen: &Seen) -> Html {
    let t = seen.t;
    let (label, color, bg) = match tier {
        Tier::Rare => (t.s("rarity-rare", "Rare"), "text-app-rare", "bg-app-rare/20 border-app-rare/40"),
        Tier::Uncommon => (t.s("rarity-uncommon", "Uncommon"), "text-app-info", "bg-app-info/20 border-app-info/40"),
        Tier::Common => {
            (t.s("rarity-common", "Common"), "text-app-text-muted", "bg-app-text-muted/20 border-app-text-muted/40")
        }
        Tier::DoesNotRhyme => {
            (t.s("rarity-does-not-rhyme", "Doesn't Rhyme"), "text-app-danger", "bg-app-danger/20 border-app-danger/40")
        }
        Tier::Unknown => (
            t.s("rarity-not-in-dictionary", "Not In Dictionary"),
            "text-app-text-dim",
            "bg-app-text-dim/10 border-app-text-dim/30",
        ),
    };
    let dimmed = if matches!(tier, Tier::DoesNotRhyme | Tier::Unknown) { "opacity-60" } else { "" };
    let word_class = match tier {
        Tier::DoesNotRhyme => "line-through text-app-danger",
        Tier::Unknown => "text-app-text-dim",
        _ => "",
    };
    html! {
        div class="surface-card rounded-app p-3" {
            h3 class={ "mb-2 flex items-center gap-2 text-xs font-semibold uppercase tracking-wider " (color) } {
                @if tier == Tier::Rare { (icon("h-4 w-4", SPARKLES)) }
                (label) " — " (words.len()) " " (t.count("word-count", "word", "word", words.len() as i64))
            }
            ul class="space-y-1" {
                @for w in words {
                    @let own = if w.submitters.iter().any(|s| s.0 == seen.me) {
                        "bg-app-accent/10 ring-1 ring-app-accent/30"
                    } else {
                        ""
                    };
                    li data-key=(w.word)
                        class={ "flex gap-3 items-center justify-between rounded-app-sm px-3 py-1.5 text-sm " (own) " " (dimmed) } {
                        div class="flex items-center gap-2" {
                            span class={ "font-semibold " (word_class) } { (w.word) }
                            @if w.multi {
                                span class="rounded-full bg-app-warning/20 px-1.5 py-0.5 text-[10px] font-medium text-app-warning border border-app-warning/30" {
                                    (t.s("multi-syllable", "multi"))
                                }
                            }
                            span class={ "rounded-full border px-2 py-0.5 text-[10px] font-medium " (bg) " " (color) } { (label) }
                        }
                        div class="flex items-center gap-3" {
                            span class="flex items-center gap-1.5 text-xs text-app-text-muted" {
                                @for (i, (id, name, speed)) in w.submitters.iter().enumerate() {
                                    span class="inline-flex items-center gap-0.5" {
                                        @if i > 0 { span class="text-app-text-dim" { "," } }
                                        span class=(if id == seen.me { "font-semibold text-app-accent" } else { "" }) { (name) }
                                        @if *speed {
                                            span title=(t.s("speed-bonus", "Speed bonus")) { (icon("inline h-3 w-3 text-app-warning", ZAP)) }
                                        }
                                    }
                                }
                            }
                            @let tone = if w.points < 0 {
                                "text-app-danger"
                            } else if w.points == 0 {
                                "text-app-text-dim"
                            } else {
                                "text-app-accent"
                            };
                            span class={ "font-mono font-semibold " (tone) } {
                                @if w.points > 0 { "+" } (w.points)
                            }
                        }
                    }
                }
            }
        }
    }
}

// ─── History ─────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Past {
    #[serde(rename = "gameLog")]
    game_log: Log,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    initial_state: Option<Initial>,
    actions: Vec<Logged>,
    final_results: Vec<Final>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Initial {
    rounds: Option<i64>,
    seconds_per_round: Option<i64>,
    max_submissions_per_round: Option<i64>,
}

#[derive(Deserialize)]
struct Logged {
    seq: i64,
    #[serde(rename = "type")]
    kind: String,
    payload: Raw,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Final {
    user_id: String,
    user_name: String,
    score: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LoggedRound {
    round: Option<i64>,
    root_word: String,
    difficulty: Option<String>,
    round_winner: Option<String>,
    submissions: Vec<LoggedWord>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LoggedWord {
    user_id: String,
    word: String,
    valid: Option<bool>,
    is_valid: Option<bool>,
    rarity_tier: Option<String>,
    score: i64,
    is_multi_syllable: bool,
}

impl LoggedWord {
    fn ok(&self) -> bool {
        self.valid.or(self.is_valid).unwrap_or(true)
    }
}

/// A word of a past round with everyone who sent it.
struct Deduped {
    word: String,
    valid: bool,
    tier: String,
    score: i64,
    multi: bool,
    submitters: Vec<(String, bool)>,
}

fn dedupe(subs: &[LoggedWord]) -> Vec<Deduped> {
    let mut out: Vec<Deduped> = Vec::new();
    for sub in subs {
        match out.iter_mut().find(|d| d.word == sub.word && d.valid == sub.ok()) {
            Some(d) => {
                if !d.submitters.iter().any(|s| s.0 == sub.user_id) {
                    d.submitters.push((sub.user_id.clone(), false));
                }
            }
            None => out.push(Deduped {
                word: sub.word.clone(),
                valid: sub.ok(),
                tier: if sub.ok() {
                    sub.rarity_tier.clone().unwrap_or_else(|| "common".into())
                } else {
                    "invalid".into()
                },
                score: sub.score,
                multi: sub.is_multi_syllable,
                submitters: vec![(sub.user_id.clone(), false)],
            }),
        }
    }
    // A shared word's first sender has the speed bonus.
    for d in &mut out {
        if d.tier != "invalid" && d.submitters.len() > 1 {
            let first = subs.iter().find(|s| s.ok() && s.word == d.word).map(|s| s.user_id.clone());
            if let Some(s) = d.submitters.iter_mut().find(|s| Some(&s.0) == first.as_ref()) {
                s.1 = true;
            }
        }
    }
    out
}

fn history(data: &str, me: &str, t: &T) -> Html {
    let Some(Past { game_log: log }) = json::read(data) else { return html! {} };
    let starts: Vec<&Logged> = log.actions.iter().filter(|a| a.kind == "round_start").collect();
    let ends: Vec<&Logged> = log.actions.iter().filter(|a| a.kind == "round_end").collect();
    let name = |id: &str| log.final_results.iter().find(|p| p.user_id == id).map_or(id, |p| &p.user_name).to_owned();
    let mut finals: Vec<&Final> = log.final_results.iter().collect();
    finals.sort_by_key(|p| -p.score);
    html! {
        div class="space-y-4" data-testid="rhyme-time-history-detail" {
            @if let Some(initial) = &log.initial_state {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-1" { (t.s("game-settings", "Game Settings")) }
                    div class="flex flex-wrap gap-3 text-xs text-app-text-muted" {
                        span { (t.count("rounds-count", "Rounds: {{count}}", "Rounds: {{count}}", initial.rounds.unwrap_or(starts.len() as i64))) }
                        @if let Some(seconds) = initial.seconds_per_round {
                            span { (t.with("time-per-round", "Time per Round: {{seconds}}s", &[("seconds", &seconds)])) }
                        }
                        @if let Some(max) = initial.max_submissions_per_round {
                            span { (t.count("max-submissions", "Max Submissions: {{count}}", "Max Submissions: {{count}}", max)) }
                        }
                    }
                }
            }
            @for (i, start) in starts.iter().enumerate() {
                (history_round(i, start, &starts, ends.get(i).copied(), &log.actions, me, &name, t))
            }
            div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                h4 class="text-sm font-semibold text-app-text-muted mb-2" { (t.s("final-scores", "Final Scores")) }
                div class="space-y-1" {
                    @for (i, p) in finals.iter().enumerate() {
                        @let tone = if p.user_id == me { "text-app-accent font-semibold" } else { "text-app-text" };
                        div class={ "flex justify-between text-sm " (tone) } {
                            span { "#" (i + 1) " " (p.user_name) }
                            span class="font-mono" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn history_round(
    i: usize,
    start: &Logged,
    starts: &[&Logged],
    end: Option<&Logged>,
    actions: &[Logged],
    me: &str,
    name: &dyn Fn(&str) -> String,
    t: &T,
) -> Html {
    let begun: LoggedRound = json::read(&start.payload.0).unwrap_or_default();
    let ended: LoggedRound = end.and_then(|e| json::read(&e.payload.0)).unwrap_or_default();
    let number = begun.round.unwrap_or(i as i64 + 1);
    let subs: Vec<LoggedWord> = if ended.submissions.is_empty() {
        let next = starts.get(i + 1).map_or(i64::MAX, |n| n.seq);
        actions
            .iter()
            .filter(|a| a.kind == "submission" && a.seq > start.seq && a.seq < next)
            .filter_map(|a| json::read(&a.payload.0))
            .collect()
    } else {
        ended.submissions.clone()
    };
    let words = dedupe(&subs);
    let mut scores: Vec<(&str, i64)> = Vec::new();
    for sub in subs.iter().filter(|s| s.ok()) {
        match scores.iter_mut().find(|s| s.0 == sub.user_id) {
            Some(s) => s.1 += sub.score,
            None => scores.push((&sub.user_id, sub.score)),
        }
    }
    scores.sort_by_key(|s| -s.1);
    let tiers = [
        ("rare", "text-app-warning", t.s("tier-rare", "★ Rare")),
        ("uncommon", "text-app-info", t.s("tier-uncommon", "Uncommon")),
        ("common", "text-app-text", t.s("tier-common", "Common")),
        ("invalid", "text-app-danger", t.s("tier-invalid", "Invalid")),
    ];
    html! {
        div data-key=(number) class="rounded-app-sm border border-app-border bg-app-bg p-4" {
            div class="flex items-center justify-between mb-3" {
                h4 class="text-sm font-semibold text-app-text-muted" { (t.with("round-num", "Round {{num}}", &[("num", &number)])) }
                div class="flex items-center gap-2" {
                    span class="text-lg font-bold text-app-accent" { "\u{201c}" (begun.root_word) "\u{201d}" }
                    @if let Some(difficulty) = &begun.difficulty {
                        @let tone = match difficulty.as_str() {
                            "hard" => "bg-app-danger/20 text-app-danger",
                            "medium" => "bg-app-warning/20 text-app-warning",
                            _ => "bg-app-success/20 text-app-success",
                        };
                        span class={ "text-xs px-1.5 py-0.5 rounded-full " (tone) } { (difficulty) }
                    }
                }
            }
            @for (tier, color, label) in tiers {
                @let of: Vec<&Deduped> = words.iter().filter(|w| w.tier == tier).collect();
                @if !of.is_empty() {
                    div class="mb-2" {
                        span class={ "text-xs font-medium uppercase " (color) } { (label) " (" (of.len()) ")" }
                        div class="flex flex-wrap gap-1 mt-1" {
                            @for w in of {
                                @let own = if w.submitters.iter().any(|s| s.0 == me) {
                                    "bg-app-accent/20 text-app-accent font-semibold"
                                } else {
                                    "bg-app-surface-hover text-app-text-muted"
                                };
                                @let struck = if tier == "invalid" { "line-through" } else { "" };
                                span class={ "inline-flex items-center rounded-full px-2 py-0.5 text-xs " (own) " " (struck) } {
                                    (w.word)
                                    @if w.multi { span class="ms-0.5 text-app-warning" { "✦" } }
                                    span class="ms-1 opacity-60" { @if w.score > 0 { "+" } (w.score) }
                                    span class="ms-1 opacity-40 text-[10px]" {
                                        "("
                                        @for (j, (id, speed)) in w.submitters.iter().enumerate() {
                                            span {
                                                @if j > 0 { ", " }
                                                (name(id))
                                                @if *speed { (icon("inline h-2.5 w-2.5 text-app-warning ms-0.5", ZAP)) }
                                            }
                                        }
                                        ")"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if !scores.is_empty() {
                div class="mt-3 pt-2 border-t border-app-border" {
                    span class="text-xs font-medium text-app-text-muted uppercase" { (t.s("round-scores", "Round Scores")) }
                    div class="flex flex-wrap gap-3 mt-1" {
                        @for (id, score) in scores {
                            span class=(if id == me { "text-xs text-app-accent font-semibold" } else { "text-xs text-app-text-muted" }) {
                                (name(id)) ": " @if score > 0 { "+" } (score)
                            }
                        }
                    }
                }
            }
            @if let Some(winner) = &ended.round_winner {
                div class="mt-2 text-xs text-app-text-muted" {
                    (t.s("round-winner", "🏆 Round winner:")) " "
                    span class="font-semibold text-app-accent" { (name(winner)) }
                }
            }
        }
    }
}

// ─── Icons (lucide) ──────────────────────────────────────────────

const CLOCK: &str = r#"<circle cx="12" cy="12" r="10"></circle><path d="M12 6v6l4 2"></path>"#;
const SEND: &str = r#"<path d="M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z"></path><path d="M20.7 3.3 9.34 14.66"></path>"#;
const USERS: &str = r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><path d="M16 3.128a4 4 0 0 1 0 7.744"></path><path d="M22 21v-2a4 4 0 0 0-3-3.87"></path><circle cx="9" cy="7" r="4"></circle>"#;
const SPARKLES: &str = r#"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"></path><path d="M20 2v4"></path><path d="M22 4h-4"></path><circle cx="4" cy="20" r="2"></circle>"#;
const ZAP: &str = r#"<path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z"></path>"#;
const STAR: &str = r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"></path>"#;
const TROPHY: &str = r#"<path d="M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2"></path><path d="M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2"></path><path d="M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3"></path><path d="M4 22h16"></path><path d="M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z"></path><path d="M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3"></path>"#;

fn icon(class: &str, body: &'static str) -> Html {
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor"
            stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped_const(body))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The screens read all the server said in the recorded games, as `ada` would hear it, and draw after each.
    #[test]
    fn hears_every_recorded_message() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/rhyme_time.jsonl");
        let lobby = json::read(
            r#"{"lobbyId":"TRACE1","hostUserId":"ada","state":"PLAYING","settings":{"isPublic":false,"maxPlayers":8,"maxSpectators":20,"allowMidGameJoin":true,"allowSpectatorPromotion":true,"autoStartThreshold":null,"gameDurationOverride":null},"players":[],"spectators":[],"currentGame":null,"selectedGame":null,"roundNumber":1,"chat":[],"myRole":"player","myUserId":"ada","seq":0,"matchHistory":[]}"#,
        )
        .unwrap();
        let t = kit::use_t("c-rmhbox");
        let seen = Seen { me: "ada", lobby: &lobby, t: &t, timer: None };
        let mut state = State::default();
        let (mut heard, mut score) = (0, None);
        for line in trace.lines().filter(|l| l.starts_with("{\"step\"")) {
            #[derive(serde::Deserialize)]
            struct Line {
                said: Vec<serde_json::Value>,
            }
            for said in serde_json::from_str::<Line>(line).unwrap().said {
                let mut cx = kit::Cx::new(0.0, 0.0, 1);
                let mut out = Out { cx: &mut cx, lobby_id: "TRACE1", score: &mut score, volume: 0.56 };
                let to = said["to"].as_str().unwrap_or_default();
                let data = said["data"].to_string();
                match said["event"].as_str() {
                    Some("rmhbox:game:action") if to == "lobby" || to == "player:ada" => {
                        assert!(!game::kind(&data).is_empty());
                        state.hear(Heard::Action(&data), &seen, &mut out);
                    }
                    Some("state") if said["data"].get("phase").is_some() => {
                        state.hear(Heard::Snapshot(&data), &seen, &mut out);
                        assert_eq!(serde_json::to_value(state.phase).unwrap(), said["data"]["phase"], "{data}");
                    }
                    Some("results") => {
                        let past = said["data"]["gameSpecificData"].to_string();
                        let page = <State as Screen>::history(&Raw(past), &seen).into_string();
                        assert!(page.contains("history-detail"));
                    }
                    _ => continue,
                }
                assert!(!state.view(&seen).into_string().is_empty());
                heard += 1;
            }
        }
        assert!(heard > 100, "{heard}");
    }
}
