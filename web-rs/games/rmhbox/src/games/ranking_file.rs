//! `components/rmhbox/minigames/ranking-file`: the five items to order, the reveal and the history.

use kit::json::{self, Raw};
use kit::{Html, T, html, use_t};
use rmhbox_rules::games::ranking_file::{Lock, Reorder, Reveal, Snapshot, format_value};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};

/// The words of the game.
const NS: &str = "ranking-file";

const UP: &str = r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#;
const DOWN: &str = r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#;
const LOCK: &str = r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#;

fn icon(drawing: &'static str) -> Html {
    html! {
        svg class="size-4" xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped_const(drawing))
        }
    }
}

/// Where the keyboard goes after a move: the row's name, its up and its down button.
const SPOTS: [[&str; 3]; 5] = [
    [r#"[data-rf="name-0"]"#, r#"[data-rf="up-0"]"#, r#"[data-rf="down-0"]"#],
    [r#"[data-rf="name-1"]"#, r#"[data-rf="up-1"]"#, r#"[data-rf="down-1"]"#],
    [r#"[data-rf="name-2"]"#, r#"[data-rf="up-2"]"#, r#"[data-rf="down-2"]"#],
    [r#"[data-rf="name-3"]"#, r#"[data-rf="up-3"]"#, r#"[data-rf="down-3"]"#],
    [r#"[data-rf="name-4"]"#, r#"[data-rf="up-4"]"#, r#"[data-rf="down-4"]"#],
];
const NAME: usize = 0;
const UPWARD: usize = 1;
const DOWNWARD: usize = 2;

#[derive(Default, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    Ordering,
    Reveal,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    round: i64,
    total: i64,
    prompt: String,
    category: String,
    labels: Vec<String>,
    locked: bool,
    locked_ids: Vec<String>,
    time: i64,
    reveal: Option<Reveal>,
    score: i64,
    /// The row a mouse holds, and the row it is over.
    drag: Option<(usize, usize)>,
    announcement: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    /// From one place to another; then the keyboard goes to the name (0), up (1) or down (2) there.
    Move(usize, usize, usize),
    /// Alt and an arrow on a name.
    Nudge(usize, String),
    Lock,
    Drag(usize),
    Over(usize),
    Drop,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Said {
    round_index: i64,
    total_rounds: i64,
    prompt: String,
    category: String,
    labels: Vec<String>,
    order: Option<Vec<String>>,
    duration: Option<i64>,
    user_id: String,
    scores: std::collections::BTreeMap<String, i64>,
    payload: Option<Ticked>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Ticked {
    time_remaining: Option<i64>,
}

impl State {
    fn set_score(&mut self, score: i64, out: &mut Out) {
        self.score = score;
        out.score(Some(score as f64));
    }

    fn move_row(&mut self, from: usize, to: usize, focus: usize, seen: &Seen, out: &mut Out) {
        if seen.spectator() || self.locked || to >= self.labels.len() || from >= self.labels.len() || from == to {
            return;
        }
        let item = self.labels.remove(from);
        self.labels.insert(to, item.clone());
        self.announcement = use_t(NS)
            .with(
                "moved-announce",
                "{{label}}, now {{position}} of {{total}}",
                &[("label", &item), ("position", &(to + 1)), ("total", &self.labels.len())],
            )
            .into_owned();
        // A move button is disabled once its item reaches an end.
        let end = focus == UPWARD && to == 0 || focus == DOWNWARD && to + 1 == self.labels.len();
        if let Some(spot) = SPOTS.get(to) {
            out.focus(spot[if end { NAME } else { focus }]);
        }
        out.input("reorder", Reorder { order: &self.labels });
    }

    fn order_list(&self, t: T, disabled: bool) -> Html {
        let total = self.labels.len();
        let button = "flex size-9 shrink-0 items-center justify-center rounded-app-sm border border-app-border bg-app-surface text-app-text transition-colors hover:bg-app-surface-hover disabled:cursor-not-allowed disabled:opacity-40 pointer-coarse:size-11";
        html! {
            div class="flex w-full flex-col gap-2" {
                ol aria-label=(t.s("order-list-label", "Your order, first place at the top"))
                    class="flex w-full flex-col border-t border-app-border"
                    data-up=[self.drag.map(|_| act(Msg::Drop))] {
                    @for (i, label) in self.labels.iter().enumerate() {
                        li data-key=(label)
                            class={ "flex items-center gap-3 border-b border-app-border py-2 " (if self.drag.is_some_and(|d| d.0 == i) { "opacity-60" } else { "" }) }
                            data-over=[self.drag.map(|_| act(Msg::Over(i)))] {
                            span class="w-6 shrink-0 text-center font-mono text-sm text-app-text-muted tabular-nums" aria-hidden="true" { (i + 1) }
                            button type="button" data-rf={ "name-" (i) } disabled[disabled]
                                data-down=(act(Msg::Drag(i)))
                                data-keys="Alt+ArrowUp Alt+ArrowDown" data-onkey=(act(Msg::Nudge(i, "$value".into())))
                                aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                                aria-label=(t.with("item-position", "{{label}}, {{position}} of {{total}}", &[("label", label), ("position", &(i + 1)), ("total", &total)]))
                                class="min-h-9 flex-1 rounded-app-sm px-2 text-start text-base font-medium text-app-text disabled:cursor-default" {
                                (label)
                            }
                            button type="button" data-rf={ "up-" (i) } disabled[disabled || i == 0]
                                data-do=(act(Msg::Move(i, i.wrapping_sub(1), UPWARD)))
                                aria-label=(t.with("move-up", "Move {{label}} up", &[("label", label)]))
                                class=(button) { (icon(UP)) }
                            button type="button" data-rf={ "down-" (i) } disabled[disabled || i + 1 == total]
                                data-do=(act(Msg::Move(i, i + 1, DOWNWARD)))
                                aria-label=(t.with("move-down", "Move {{label}} down", &[("label", label)]))
                                class=(button) { (icon(DOWN)) }
                        }
                    }
                }
                @if !disabled {
                    p class="text-xs text-app-text-muted" {
                        (t.s("keyboard-hint", "Focus an item and press Alt with the up or down arrow to move it, or use the buttons."))
                    }
                }
                div role="status" aria-live="polite" class="sr-only" { (self.announcement) }
            }
        }
    }
}

fn waiting(text: &str) -> Html {
    html! {
        div class="flex items-center justify-center p-8" {
            p class="text-sm text-app-text-muted" { (text) }
        }
    }
}

fn round_reveal(t: T, reveal: &Reveal, me: &str, my_order: Option<&[String]>) -> Html {
    let mine = reveal.results.iter().find(|r| r.user_id == me);
    let order = mine.map(|r| r.order.as_slice()).or(my_order);
    let title = t.s("official-order", "The official order");
    html! {
        div class="flex w-full flex-col gap-5" data-testid="rf-reveal" {
            div {
                h3 class="text-base font-semibold text-app-text" { (title) }
                p class="text-sm text-app-text-muted" { (reveal.prompt) }
            }
            ol aria-label=(title) class="border-t border-app-border" {
                @for (i, item) in reveal.official.iter().enumerate() {
                    @let off = order.and_then(|o| o.iter().position(|l| *l == item.label)).map(|at| at.abs_diff(i));
                    li data-key=(item.label) class="flex items-center gap-3 border-b border-app-border py-2" {
                        span class="w-6 shrink-0 text-center font-mono text-sm text-app-text-muted tabular-nums" { (i + 1) }
                        span class="flex-1 text-base font-medium text-app-text" { (item.label) }
                        span class="font-mono text-sm tabular-nums text-app-text-muted" { (format_value(item.value, &item.unit)) }
                        @if let Some(off) = off {
                            span class={ "w-20 text-end text-xs " (if off == 0 { "text-app-success" } else { "text-app-text-muted" }) } {
                                @if off == 0 {
                                    (t.s("place-right", "Right place"))
                                } @else {
                                    (t.count("place-off", "{{count}} off", "{{count}} off", (off) as i64))
                                }
                            }
                        }
                    }
                }
            }
            div {
                h3 class="mb-1 text-base font-semibold text-app-text" { (t.s("round-results", "This round")) }
                ul class="border-t border-app-border" {
                    @for r in &reveal.results {
                        li data-key=(r.user_id)
                            class={ "flex items-center gap-3 border-b border-app-border py-2 " (if r.user_id == me { "font-semibold" } else { "" }) } {
                            span class="flex-1 truncate text-sm text-app-text" {
                                bdi { (r.user_name) }
                                @if r.perfect {
                                    span class="ms-2 text-xs text-app-success" { (t.s("perfect", "Perfect order")) }
                                }
                            }
                            span class="text-xs text-app-text-muted" {
                                (t.count("distance-places", "{{count}} place off", "{{count}} places off", r.distance))
                            }
                            span class="w-16 text-end font-mono text-sm tabular-nums text-app-text" { "+" (r.points) }
                            span class="w-16 text-end font-mono text-sm tabular-nums text-app-text-muted" { (r.new_total_score) }
                        }
                    }
                }
                p class="mt-2 text-xs text-app-text-muted" {
                    (t.with("source-line", "Source: {{source}}", &[("source", &reveal.source)]))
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
                let Some(s) = json::read::<Snapshot>(data) else { return };
                self.phase = match s.phase.as_str() {
                    "ORDERING" => Phase::Ordering,
                    "REVEAL" => Phase::Reveal,
                    _ => return,
                };
                (self.round, self.total) = (s.current_round_index, s.total_rounds);
                (self.prompt, self.category) = (s.prompt, s.category);
                self.labels = s.my_order.unwrap_or(s.labels);
                self.locked = s.my_locked;
                self.locked_ids = s.locked_player_ids;
                self.time = s.time_remaining.unwrap_or(self.time);
                self.reveal = s.reveal.filter(|r| !r.official.is_empty());
                self.drag = None;
                if let Some(score) = s.scores.get(seen.me) {
                    self.set_score(*score, out);
                }
            }
            Heard::Action(data) => {
                let Some(said) = json::read::<Said>(data) else { return };
                match kind(data).as_str() {
                    "RF_ROUND" => {
                        self.phase = Phase::Ordering;
                        (self.round, self.total) = (said.round_index, said.total_rounds);
                        (self.prompt, self.category) = (said.prompt, said.category);
                        self.labels = said.labels;
                        self.locked = false;
                        self.locked_ids.clear();
                        self.reveal = None;
                        self.drag = None;
                        self.announcement.clear();
                        self.time = said.duration.unwrap_or(self.time);
                        out.sfx("swoosh");
                    }
                    "RF_LOCKED" => {
                        self.locked = true;
                        self.drag = None;
                        if let Some(order) = said.order {
                            self.labels = order;
                        }
                        out.sfx("click");
                    }
                    "RF_PLAYER_LOCKED" => {
                        if !self.locked_ids.contains(&said.user_id) {
                            self.locked_ids.push(said.user_id);
                        }
                    }
                    "RF_REVEAL" => {
                        self.phase = Phase::Reveal;
                        self.drag = None;
                        self.reveal = json::read::<Reveal>(data);
                        let mine = self.reveal.iter().flat_map(|r| &r.results).find(|r| r.user_id == seen.me);
                        if let Some(mine) = mine {
                            out.sfx(if mine.perfect { "scoreDing" } else { "click" });
                        }
                    }
                    "RF_SCORE_UPDATE" => {
                        if let Some(score) = said.scores.get(seen.me) {
                            self.set_score(*score, out);
                        }
                    }
                    "TIMER_START" | "TIMER_TICK" => {
                        if let Some(left) = said.payload.and_then(|p| p.time_remaining) {
                            self.time = left;
                            if (1..=3).contains(&left) && kind(data) == "TIMER_TICK" {
                                out.sfx("countdownBeep");
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Move(from, to, focus) => self.move_row(from, to, focus, seen, out),
            Msg::Nudge(from, key) => {
                let to = if key.ends_with("Up") { from.wrapping_sub(1) } else { from + 1 };
                self.move_row(from, to, NAME, seen, out);
            }
            Msg::Lock => {
                if !seen.spectator() && !self.locked {
                    self.locked = true;
                    self.drag = None;
                    out.input("lock", Lock {});
                }
            }
            Msg::Drag(at) => {
                if !seen.spectator() && !self.locked {
                    self.drag = Some((at, at));
                }
            }
            Msg::Over(at) => {
                if let Some(drag) = &mut self.drag {
                    drag.1 = at;
                }
            }
            Msg::Drop => {
                if let Some((from, to)) = self.drag.take() {
                    self.move_row(from, to, NAME, seen, out);
                }
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = use_t(NS);
        if self.phase == Phase::Reveal {
            return match &self.reveal {
                Some(reveal) => round_reveal(t, reveal, seen.me, (!seen.spectator()).then_some(self.labels.as_slice())),
                None => waiting(t.s("revealing", "Revealing the order…")),
            };
        }
        if self.labels.is_empty() {
            return waiting(t.s("waiting-round", "Waiting for the next round…"));
        }
        let left = seen.timer.map_or(self.time, |(left, _)| left).max(0);
        let players = seen.lobby.players.iter().filter(|p| p.is_connected).count();
        html! {
            div class="flex w-full flex-col gap-4" data-testid="rf-ordering" {
                div class="flex items-start justify-between gap-4" {
                    div {
                        p class="text-xs text-app-text-muted" {
                            (t.with("round-of", "Round {{current}} of {{total}}", &[("current", &(self.round + 1)), ("total", &self.total)]))
                            @if !self.category.is_empty() { " · " (self.category) }
                        }
                        h2 class="text-lg font-semibold text-app-text" { (self.prompt) }
                    }
                    span class="font-mono text-sm tabular-nums text-app-text-muted" role="timer" aria-label=(t.s("time-left", "Seconds left")) {
                        (t.count("seconds-short", "{{count}}s", "{{count}}s", left))
                    }
                }
                (self.order_list(t, seen.spectator() || self.locked))
                div class="flex flex-wrap items-center justify-between gap-3" {
                    p class="text-sm text-app-text-muted" {
                        (t.with("locked-count", "{{locked}} of {{total}} locked in", &[("locked", &self.locked_ids.len()), ("total", &players)]))
                        @if self.score > 0 {
                            " · " (t.with("your-score", "Score {{score}}", &[("score", &self.score)]))
                        }
                    }
                    @if seen.spectator() {
                        p class="text-sm text-app-text-muted" { (t.s("watching", "You are watching this round.")) }
                    } @else if self.locked {
                        p class="text-sm text-app-text-muted" { (t.s("locked-waiting", "Locked in. Waiting for the others.")) }
                    } @else {
                        button type="button" data-do=(act(Msg::Lock))
                            class="flex min-h-9 items-center gap-2 rounded-app-sm bg-app-accent px-4 text-sm font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover pointer-coarse:min-h-11" {
                            (icon(LOCK))
                            (t.s("lock-in", "Lock in"))
                        }
                    }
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
    final_results: Vec<Final>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LoggedReveal {
    unit: String,
}

/// `RankingFileHistoryDetail`.
fn history(data: &Raw, seen: &Seen) -> Html {
    let t = use_t(NS);
    let mut log = json::read::<Log>(&data.0).unwrap_or_default();
    log.final_results.sort_by_key(|p| p.rank);
    // The log's official order has its values; the unit is beside it.
    let rounds: Vec<(Reveal, String)> = log
        .actions
        .iter()
        .filter(|a| a.kind == "round_reveal")
        .filter_map(|a| a.payload.as_ref())
        .filter_map(|p| Some((json::read::<Reveal>(&p.0)?, json::read::<LoggedReveal>(&p.0)?.unit)))
        .collect();
    html! {
        div class="space-y-6" data-testid="rf-history-detail" {
            @for (round, unit) in &rounds {
                @let title = t.with("history-round", "Round {{num}}", &[("num", &(round.round_index + 1))]);
                section data-key=(round.round_index) aria-label=(title) {
                    div class="mb-1 flex items-baseline justify-between gap-3" {
                        h4 class="text-sm font-semibold text-app-text" { (title) }
                        span class="text-xs text-app-text-muted" { (round.category) }
                    }
                    p class="mb-2 text-sm text-app-text-muted" { (round.prompt) }
                    ol class="border-t border-app-border" aria-label=(t.s("official-order", "The official order")) {
                        @for (i, item) in round.official.iter().enumerate() {
                            li data-key=(item.label) class="flex items-center gap-3 border-b border-app-border py-1.5 text-sm" {
                                span class="w-6 shrink-0 text-center font-mono text-app-text-muted tabular-nums" { (i + 1) }
                                span class="flex-1 text-app-text" { (item.label) }
                                span class="font-mono text-xs tabular-nums text-app-text-muted" { (format_value(item.value, unit)) }
                            }
                        }
                    }
                    ul class="mt-2" {
                        @for r in &round.results {
                            @let name = log.final_results.iter().find(|p| p.user_id == r.user_id).map_or(&r.user_id, |p| &p.user_name);
                            li data-key=(r.user_id)
                                class={ "flex items-center justify-between gap-3 py-1 text-xs " (if r.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text-muted" }) } {
                                span class="truncate" {
                                    bdi { (name) }
                                    @if r.perfect { " · " (t.s("perfect", "Perfect order")) }
                                }
                                span class="font-mono tabular-nums" {
                                    (t.count("distance-places", "{{count}} place off", "{{count}} places off", r.distance))
                                    " · +" (r.points)
                                }
                            }
                        }
                    }
                    p class="mt-1 text-xs text-app-text-muted" {
                        (t.with("source-line", "Source: {{source}}", &[("source", &round.source)]))
                    }
                }
            }
            section {
                h4 class="mb-1 text-sm font-semibold text-app-text" { (t.s("final-scores", "Final scores")) }
                ul class="border-t border-app-border" {
                    @for p in &log.final_results {
                        li data-key=(p.user_id)
                            class={ "flex justify-between border-b border-app-border py-1.5 text-sm " (if p.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text" }) } {
                            span { "#" (p.rank) " " bdi { (p.user_name) } }
                            span class="font-mono tabular-nums" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}
