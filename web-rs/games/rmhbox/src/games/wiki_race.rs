//! `components/rmhbox/minigames/wiki-race`. The article is the server's sanitized markup; its links become buttons, so
//! that they are pressed by finger and by keyboard alike.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::games::wiki_race::{Action, ArticleRef, PlayerResult, Racer, Snapshot};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act};
use crate::icons::icon;

#[derive(Default, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    Reveal,
    Navigation,
    Results,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    start: Option<ArticleRef>,
    target: Option<ArticleRef>,
    difficulty: String,
    time: i64,
    title: String,
    html: String,
    /// The article with its links made buttons, written when it comes.
    article: String,
    /// Counts articles, so that a new one is a new element and starts at its top.
    articles: u32,
    path: Vec<String>,
    clicks: i64,
    finished: bool,
    rank: i64,
    loading: bool,
    others: BTreeMap<String, Racer>,
    results: Option<BTreeMap<String, PlayerResult>>,
    error: Option<String>,
    errors: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Navigate(String),
    Back(usize),
    Forget(u32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Go<'a> {
    target_title: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Back<'a> {
    target_title: &'a str,
    path_index: usize,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Ticked {
    time_remaining: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Timer {
    payload: Ticked,
}

/// Every `<a` the server writes is a link to another article, `<a data-wiki-target="…" class="wiki-link">`; all other
/// text in it is escaped. Each becomes a button that sends its title.
fn buttons(html: &str) -> String {
    const OPEN: &str = "<a data-wiki-target=\"";
    let mut out = String::with_capacity(html.len() + html.len() / 4);
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        rest = &rest[at + OPEN.len()..];
        let Some(end) = rest.find('"') else { break };
        let title = kit::diff::unescape(&rest[..end]);
        let message = act(Msg::Navigate(title));
        out.push_str("<button type=\"button\" data-wiki-target=\"");
        out.push_str(&rest[..end]);
        out.push_str("\" data-do=\"");
        out.push_str(&message.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"));
        out.push('"');
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.replace("</a>", "</button>")
}

const STYLE: &str = ".wiki-frame [data-wiki-target]{color:#3366cc;text-decoration:underline;cursor:pointer;display:inline;\
background:none;border:0;padding:0;font:inherit;text-align:inherit}\
.wiki-frame.wiki-frame-disabled{opacity:0.7}\
.wiki-frame.wiki-frame-disabled [data-wiki-target]{color:inherit;text-decoration:none;cursor:default}\
.wiki-frame .stripped-link{color:inherit}\
.wiki-frame h2{font-size:1.25rem;font-weight:700;margin-top:1em;margin-bottom:0.5em;padding-bottom:0.25em;border-bottom:1px solid var(--app-border)}\
.wiki-frame h3{font-size:1.1rem;font-weight:700;margin-top:1em;margin-bottom:0.5em}\
.wiki-frame h4{font-weight:700;margin-top:0.75em;margin-bottom:0.4em}\
.wiki-frame p{margin-bottom:0.5em}\
.wiki-frame ul,.wiki-frame ol{padding-left:1.5em;margin-bottom:0.5em}\
.wiki-frame li{margin-bottom:0.15em}\
.wiki-frame table{border-collapse:collapse;margin-bottom:0.75em;font-size:0.8125rem}\
.wiki-frame th,.wiki-frame td{border:1px solid var(--app-border);padding:0.35em 0.65em;text-align:left;vertical-align:top}\
.wiki-frame th{background-color:var(--app-surface);font-weight:600}\
.wiki-frame tr:nth-child(even) td{background-color:rgba(255,255,255,0.03)}\
.wiki-frame caption{caption-side:top;font-weight:600;font-size:0.875rem;margin-bottom:0.25em;text-align:left}\
.wiki-frame figure{margin:0.5em 0}\
.wiki-frame figcaption{font-size:0.75rem;color:var(--app-text-muted);margin-top:0.25em}\
.wiki-frame img{max-width:200px;height:auto}\
.wiki-frame sup{font-size:0.75em;vertical-align:super}\
.wiki-frame sub{font-size:0.75em;vertical-align:sub}";

fn short(title: &str, most: usize) -> String {
    if title.chars().count() <= most {
        return title.to_owned();
    }
    title.chars().take(most - 3).chain(['…']).collect()
}

fn difficulty_style(difficulty: &str) -> &'static str {
    match difficulty {
        "easy" => "bg-app-success/20 text-app-success",
        "hard" => "bg-app-danger/20 text-app-danger",
        _ => "bg-app-warning/20 text-app-warning",
    }
}

impl State {
    fn show(&mut self, title: String, html: String) {
        if title != self.title || html != self.html {
            self.articles += 1;
            self.article = buttons(&html);
        }
        self.title = title;
        self.html = html;
    }

    fn hydrate(&mut self, snapshot: Snapshot) {
        self.phase = match snapshot.phase.as_str() {
            "NAVIGATION" => Phase::Navigation,
            "RESULTS" => Phase::Results,
            _ => Phase::Reveal,
        };
        self.start = Some(snapshot.start_article);
        self.target = Some(snapshot.target_article);
        self.difficulty = snapshot.difficulty;
        self.time = snapshot.time_remaining;
        if let Some(Some(mine)) = snapshot.my_state {
            let missing = mine.current_article_html.is_none();
            let html = mine.current_article_html.unwrap_or_else(|| self.html.clone());
            self.show(mine.current_article_title, html);
            self.loading = self.phase == Phase::Navigation && (mine.is_loading || missing);
            self.path = mine.path;
            self.clicks = mine.click_count;
            self.finished = mine.has_finished;
            self.rank = mine.finish_rank;
        }
        if let Some(others) = snapshot.other_players {
            self.others = others;
        }
        self.results = snapshot.player_results.filter(|_| self.phase == Phase::Results);
    }

    fn say(&mut self, error: String, ms: f64, out: &mut Out) {
        self.errors += 1;
        self.error = Some(error);
        out.later(ms, Msg::Forget(self.errors));
    }

    fn other(&mut self, user_id: &str) -> &mut Racer {
        self.others.entry(user_id.to_owned()).or_insert_with(|| Racer {
            user_id: user_id.to_owned(),
            user_name: user_id.to_owned(),
            ..Racer::default()
        })
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        if let Some(timer) = json::read::<Timer>(data)
            && let Some(left) = timer.payload.time_remaining
        {
            let kind = crate::game::kind(data);
            if kind == "TIMER_START" || kind == "TIMER_TICK" {
                self.time = left;
                if kind == "TIMER_TICK" && left <= 5 && left > 0 {
                    out.sfx("countdownBeep");
                }
                return;
            }
        }
        let Some(action) = json::read::<Action>(data) else { return };
        match action.kind.as_str() {
            "WR_ARTICLES_REVEALED" => {
                let articles = self.articles;
                *self = State { articles, errors: self.errors, ..State::default() };
                self.start = action.start_article;
                self.target = action.target_article;
                self.difficulty = action.difficulty.unwrap_or_default();
                self.time = action.duration.unwrap_or(0);
                out.sfx("swoosh");
            }
            "WR_NAVIGATION_START" => {
                self.phase = Phase::Navigation;
                self.time = action.time_remaining.or(action.duration).unwrap_or(0);
                self.loading = self.html.is_empty();
            }
            "WR_ARTICLE_CONTENT" => {
                let title = action.title.unwrap_or_default();
                if self.path.last() != Some(&title) {
                    self.path.push(title.clone());
                }
                self.show(title, action.html.unwrap_or_default());
                self.loading = false;
            }
            "WR_PLAYER_PROGRESS" | "WR_PLAYER_FINISHED" => {
                let finished = action.kind == "WR_PLAYER_FINISHED";
                let Some(user_id) = action.user_id else { return };
                let clicks = action.click_count.unwrap_or(0);
                if user_id == seen.me {
                    if finished {
                        self.finished = true;
                        self.rank = action.rank.unwrap_or(0);
                    } else {
                        self.clicks = clicks;
                    }
                } else {
                    let racer = self.other(&user_id);
                    racer.click_count = clicks;
                    racer.path_length = action.path_length;
                    if finished {
                        racer.has_finished = true;
                        racer.finish_rank = action.rank.unwrap_or(0);
                    }
                }
                if finished {
                    out.sfx("scoreDing");
                }
            }
            "WR_RESULTS" => {
                self.phase = Phase::Results;
                self.results = action.player_results;
                out.sfx("victoryFanfare");
            }
            "WR_NAVIGATE_REJECTED" => {
                let reason = action.reason.unwrap_or_default();
                // The first click's page is still on its way.
                if reason == "navigation_pending" {
                    return;
                }
                self.loading = false;
                if let Some(path) = action.path {
                    self.path = path;
                }
                if let Some(title) = action.current_title {
                    self.title = title;
                }
                let message = if reason == "article_unavailable" {
                    seen.t.s("wr-article-unavailable", "This article is unavailable. Try another link.").to_owned()
                } else {
                    reason
                };
                self.say(message, 2000.0, out);
                out.sfx("buzzer");
            }
            "WR_ROUND_UNAVAILABLE" => {
                self.loading = false;
                let message = seen
                    .t
                    .s("wr-round-unavailable", "Wikipedia could not be reached, so this round was skipped.")
                    .to_owned();
                self.say(message, 6000.0, out);
            }
            _ => {}
        }
    }

    fn reveal(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let (Some(start), Some(target)) = (&self.start, &self.target) else { return html! {} };
        html! {
            div class="flex flex-col items-center gap-6 py-6" data-key="wr-reveal" {
                h2 class="text-xl font-bold" { "Wiki-Race" }
                div class={ "rounded-full px-3 py-1 text-xs font-semibold uppercase " (difficulty_style(&self.difficulty)) } {
                    (self.difficulty)
                }
                div class="flex w-full items-center justify-center gap-4" {
                    div class="app-glass flex-1 rounded-app p-4" {
                        div class="mb-2 flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-app-text-muted" {
                            (icon("book-open", "h-3 w-3")) (t.s("wiki-race-start-label", "Start"))
                        }
                        h3 class="text-lg font-bold text-app-accent" { (start.title) }
                        p class="mt-1 text-sm text-app-text-muted" { (start.description) }
                    }
                    div { (icon("arrow-right", "h-6 w-6 text-app-accent rtl:rotate-180")) }
                    div class="flex-1 rounded-app border-2 border-app-accent/50 bg-app-accent/5 p-4" {
                        div class="mb-2 flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-app-accent" {
                            (icon("target", "h-3 w-3")) (t.s("wiki-race-target-label", "Target"))
                        }
                        h3 class="text-lg font-bold" { (target.title) }
                        p class="mt-1 text-sm text-app-text-muted" { (target.description) }
                    }
                }
                p class="text-sm text-app-text-muted" {
                    (t.s("wiki-race-navigate-instruction", "Navigate from Start → Target by clicking only wiki links!"))
                }
            }
        }
    }

    fn trail(&self, disabled: bool) -> Html {
        if self.path.is_empty() {
            return html! {};
        }
        let start = self.start.as_ref().map_or("", |a| &a.title);
        let target = self.target.as_ref().map_or("", |a| &a.title);
        let last = self.path.len() - 1;
        // A row laid from its end starts scrolled to its end.
        html! {
            div class="surface-card flex flex-row-reverse overflow-x-auto rounded-app-sm px-3 py-2 scrollbar-thin" {
                div class="me-auto flex items-center gap-1" {
                    span class="mr-1 text-xs font-medium text-app-text-muted shrink-0" { "Path (" (self.path.len()) "):" }
                    @for (i, title) in self.path.iter().enumerate() {
                        @let pressable = !disabled && i != last;
                        @let look = if i == last {
                            "bg-app-accent/20 text-app-accent font-bold"
                        } else if title == start {
                            "text-app-success hover:bg-app-success/10"
                        } else if title == target {
                            "text-app-warning hover:bg-app-warning/10"
                        } else {
                            "text-app-text-muted hover:bg-app-surface-hover hover:text-app-text"
                        };
                        span class="flex items-center gap-1 shrink-0" {
                            @if i > 0 { (icon("chevron-right", "h-2.5 w-2.5 text-app-text-muted/50 rtl:rotate-180")) }
                            button type="button" data-do=(act(Msg::Back(i))) disabled[!pressable]
                                title=(if pressable { format!("Go back to \"{title}\"") } else { title.clone() })
                                class={ "flex items-center gap-1 rounded px-1.5 py-0.5 text-xs font-medium transition-colors " (look) " " (if pressable { "cursor-pointer" } else { "cursor-default" }) } {
                                @if title == start { (icon("map-pin", "h-2.5 w-2.5")) }
                                @if title == target { (icon("target", "h-2.5 w-2.5")) }
                                (short(title, 25))
                            }
                        }
                    }
                }
            }
        }
    }

    fn frame(&self, disabled: bool, seen: &Seen) -> Html {
        let title = if self.title.is_empty() { seen.t.s("loading", "Loading…") } else { &self.title };
        let dim = if self.loading { "opacity-40" } else { "" };
        let off = if disabled { "wiki-frame wiki-frame-disabled" } else { "wiki-frame" };
        html! {
            div class="app-glass relative rounded-app overflow-hidden" {
                div class="flex items-center justify-between border-b border-app-border bg-app-surface px-4 py-2" {
                    h3 class="text-sm font-bold truncate" { (title) }
                    @if self.loading { (icon("loader-2", "h-3.5 w-3.5 motion-safe:animate-spin text-app-accent")) }
                }
                @if self.loading && self.html.is_empty() {
                    div class="flex h-64 items-center justify-center" {
                        (icon("loader-2", "h-6 w-6 motion-safe:animate-spin text-app-accent"))
                    }
                }
                @if !self.html.is_empty() {
                    div class={ "max-h-[50vh] overflow-y-auto px-4 py-3 text-sm leading-relaxed " (dim) }
                        data-key={ "wr-page-" (self.articles) } tabindex="0" {
                        // The disabled look is out here: the article inside is never walked over again.
                        div class=(off) style="color:var(--app-text)" {
                            div data-key="wr-article" { (Html::from_already_escaped(self.article.clone())) }
                        }
                    }
                }
                style { (Html::from_already_escaped_const(STYLE)) }
            }
        }
    }

    fn navigation(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let disabled = self.finished || seen.spectator();
        let urgent = if self.time <= 15 {
            "bg-app-danger-dim text-app-danger motion-safe:animate-pulse"
        } else {
            "bg-app-surface text-app-text-muted"
        };
        html! {
            div class="flex flex-col gap-3" data-key="wr-navigation" {
                div class="surface-card flex items-center justify-between rounded-app-sm px-4 py-2" {
                    div class="flex flex-col gap-0.5 text-sm" {
                        div class="flex items-center gap-2" {
                            span class="text-app-text-muted" { (t.s("target-label", "Target:")) }
                            span class="font-bold text-app-accent" { (self.target.as_ref().map_or("", |a| &a.title)) }
                        }
                        @if let Some(target) = &self.target && !target.description.is_empty() {
                            span class="text-xs text-app-text-muted italic" { (target.description) }
                        }
                    }
                    div class={ "shrink-0 rounded-app-sm px-3 py-1 text-sm font-medium " (urgent) } { (self.time) "s" }
                }
                @if self.finished {
                    div class="rounded-app-sm bg-app-success-dim border border-app-success/40 px-4 py-3 text-center" data-key="wr-done" {
                        span class="text-lg font-bold text-app-success" {
                            (icon("flag", "h-5 w-5 inline")) " "
                            (t.with("finished-rank", "Finished! Rank #{{rank}}", &[("rank", &self.rank)]))
                        }
                        p class="text-sm text-app-success/70" {
                            (t.with("finished-clicks-wiki-race-game", "{{clicks}} clicks • Viewing target article", &[("clicks", &self.clicks)]))
                        }
                    }
                }
                (self.trail(disabled))
                (self.frame(disabled, seen))
                @if !self.others.is_empty() {
                    div class="surface-card flex flex-col gap-1.5 rounded-app-sm p-3" {
                        span class="text-xs font-medium uppercase tracking-wider text-app-text-muted" {
                            (t.s("other-players", "Other Players"))
                        }
                        @for p in self.others.values() {
                            @let listed = seen.lobby.players.iter().find(|l| l.user_id == p.user_id);
                            div class="flex items-center justify-between text-sm" {
                                div class="flex items-center gap-2" {
                                    @if p.has_finished {
                                        (icon("trophy", if p.finish_rank == 1 { "h-3 w-3 text-app-warning" } else { "h-3 w-3 text-app-text-muted" }))
                                    }
                                    span class=(if p.has_finished { "font-semibold" } else { "" }) {
                                        (listed.map_or(p.user_name.as_str(), |l| l.user_name.as_str()))
                                    }
                                }
                                div class="flex items-center gap-2" {
                                    span class="text-xs text-app-text-muted" {
                                        (p.click_count) " click" (if p.click_count == 1 { "" } else { "s" })
                                    }
                                    @if p.has_finished {
                                        span class="rounded bg-app-success-dim px-1.5 py-0.5 text-[10px] font-semibold text-app-success" {
                                            "#" (p.finish_rank)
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

    fn standings(&self, results: &BTreeMap<String, PlayerResult>, seen: &Seen) -> Html {
        let t = seen.t;
        let start = self.start.as_ref().map_or("", |a| &a.title);
        let target = self.target.as_ref().map_or("", |a| &a.title);
        let mut sorted: Vec<(&String, &PlayerResult)> = results.iter().collect();
        sorted.sort_by_key(|(_, r)| std::cmp::Reverse(r.score));
        html! {
            div class="flex flex-col gap-6" data-key="wr-results" {
                div class="text-center" {
                    h3 class="text-xl font-bold flex items-center justify-center gap-1.5" {
                        (icon("flag", "h-5 w-5")) " " (t.s("race-results", "Race Results"))
                    }
                    div class="mt-2 flex items-center justify-center gap-3 text-sm text-app-text-muted" {
                        span class="flex items-center gap-1" { (icon("map-pin", "h-3 w-3 text-app-success")) " " (start) }
                        span { "→" }
                        span class="flex items-center gap-1" { (icon("target", "h-3 w-3 text-app-warning")) " " (target) }
                    }
                }
                div class="flex flex-col gap-3" {
                    @for (i, (user_id, p)) in sorted.iter().enumerate() {
                        @let me = user_id.as_str() == seen.me;
                        div data-key={ "wr-r-" (user_id) } class={ "surface-card rounded-app border p-4 " (if me { "border-app-accent/50 bg-app-accent/5" } else { "border-app-border" }) } {
                            div class="mb-2 flex items-center justify-between" {
                                div class="flex items-center gap-2" {
                                    span class="flex h-6 w-6 items-center justify-center rounded-full bg-app-surface text-xs font-bold" { (i + 1) }
                                    @if i == 0 { (icon("trophy", "h-3.5 w-3.5 text-app-warning")) }
                                    span class="font-semibold" {
                                        (p.user_name)
                                        @if me { span class="ml-1 text-xs text-app-accent" { (t.s("you-label", "(you)")) } }
                                    }
                                }
                                span class="text-lg font-bold text-app-accent" { (p.score) }
                            }
                            div class="mb-2 flex items-center gap-4 text-xs text-app-text-muted" {
                                span { (t.count("click-count", "{{count}} click", "{{count}} clicks", p.click_count)) }
                                span {
                                    (t.count("articles-visited", "{{count}} article visited", "{{count}} articles visited", p.path.len() as i64))
                                }
                                @if p.has_finished {
                                    span class="text-app-success font-medium" {
                                        (t.with("finished-rank-wiki-race-results", "Finished #{{rank}}", &[("rank", &p.finish_rank)]))
                                    }
                                } @else {
                                    span class="text-app-danger font-medium" { (t.s("dnf", "DNF")) }
                                }
                            }
                            div class="flex flex-wrap items-center gap-1" {
                                @for (pi, title) in p.path.iter().enumerate() {
                                    @let look = if title == target {
                                        "bg-app-success/20 text-app-success"
                                    } else if pi == 0 {
                                        "bg-app-info/20 text-app-info"
                                    } else if pi == p.path.len() - 1 {
                                        "bg-app-danger/20 text-app-danger"
                                    } else {
                                        "bg-app-surface text-app-text-muted"
                                    };
                                    span class="flex items-center gap-1" {
                                        @if pi > 0 { span class="text-app-text-muted/40" { "→" } }
                                        span class={ "rounded px-1.5 py-0.5 text-[10px] font-medium " (look) } { (short(title, 20)) }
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

// ─── The history ─────────────────────────────────────────────

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Round {
    round: i64,
    start_article: String,
    target_article: String,
    difficulty: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Payload {
    round: Option<i64>,
    user_id: String,
    to_article: String,
    path: Vec<String>,
    rank: i64,
    time_ms: Option<f64>,
    reason: Option<String>,
    finished_count: i64,
    total_players: i64,
    scores: BTreeMap<String, i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Act {
    #[serde(rename = "type")]
    kind: String,
    payload: Payload,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Initial {
    rounds: Vec<Round>,
    time_limit_seconds: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Final {
    user_id: String,
    user_name: String,
    score: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    initial_state: Initial,
    actions: Vec<Act>,
    final_results: Vec<Final>,
}

fn round_section(round: &Round, log: &Log, players: &[&Final], many: bool, seen: &Seen) -> Html {
    let t = seen.t;
    let acts: Vec<&Act> = log.actions.iter().filter(|a| a.payload.round.unwrap_or(1) == round.round).collect();
    let of = |kind: &str, user_id: &str| {
        acts.iter().find(|a| a.kind == kind && a.payload.user_id == user_id).map(|a| &a.payload)
    };
    let end = acts.iter().find(|a| a.kind == "game_end").map(|a| &a.payload);
    let scores = acts.iter().find(|a| a.kind == "round_end").map(|a| &a.payload.scores);
    let limit = log.initial_state.time_limit_seconds;
    let mut sorted: Vec<&&Final> = players.iter().collect();
    sorted.sort_by_key(|p| of("player_finish", &p.user_id).map_or((1, 0), |f| (0, f.rank)));
    html! {
        div class="space-y-3" {
            div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                div class="flex items-center justify-between mb-2" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase" {
                        @if many { (t.with("round-n", "Round {{round}}", &[("round", &round.round)])) }
                        @else { (t.s("race-details", "Race Details")) }
                    }
                    div class="flex items-center gap-2" {
                        @if let Some(difficulty) = &round.difficulty {
                            span class={ "text-xs px-2 py-0.5 rounded-full " (difficulty_style(difficulty)) } { (difficulty) }
                        }
                    }
                }
                div class="flex items-center gap-2 text-sm" {
                    span class="font-medium text-app-text" { (round.start_article) }
                    span class="text-app-text-muted" { "→" }
                    span class="font-bold text-app-accent" { (round.target_article) }
                }
                @if !many && let Some(seconds) = limit {
                    div class="text-xs text-app-text-muted mt-1" {
                        (t.with("time-limit-seconds", "Time limit: {{seconds}}s", &[("seconds", &seconds)]))
                    }
                }
            }
            div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                h4 class="text-sm font-semibold text-app-text-muted mb-3" { (t.s("player-paths", "Player Paths")) }
                div class="space-y-3" {
                    @for p in sorted {
                        @let finish = of("player_finish", &p.user_id);
                        @let timeout = of("player_timeout", &p.user_id);
                        @let walked: Vec<&str> = std::iter::once(round.start_article.as_str())
                            .chain(acts.iter().filter(|a| a.kind == "navigate" && a.payload.user_id == p.user_id)
                                .map(|a| a.payload.to_article.as_str()))
                            .collect();
                        @let path: Vec<&str> = finish.or(timeout).filter(|f| !f.path.is_empty())
                            .map_or(walked, |f| f.path.iter().map(String::as_str).collect());
                        @let backs = acts.iter().filter(|a| a.kind == "back_click" && a.payload.user_id == p.user_id).count() as i64;
                        @let me = p.user_id == seen.me;
                        div class={ "rounded border border-app-border p-3 " (if me { "border-app-accent/30 bg-app-accent/5" } else { "" }) } {
                            div class="flex items-center justify-between mb-2" {
                                span class={ "text-sm font-semibold " (if me { "text-app-accent" } else { "text-app-text" }) } {
                                    @if let Some(finish) = finish { span class="mr-1" { "#" (finish.rank) } }
                                    (p.user_name)
                                }
                                div class="flex items-center gap-2 text-xs" {
                                    @if let Some(finish) = finish {
                                        span class="text-app-success font-medium" {
                                            (t.with("finished-clicks", "✓ Finished — {{clicks}} clicks", &[("clicks", &(path.len() - 1))]))
                                            @if let Some(ms) = finish.time_ms { " • " ((ms / 1000.0).round() as i64) "s" }
                                        }
                                    } @else if timeout.is_some() {
                                        span class="text-app-danger font-medium" {
                                            (t.with("timeout-clicks", "✗ Timeout — {{clicks}} clicks", &[("clicks", &(path.len() - 1))]))
                                        }
                                    } @else {
                                        span class="text-app-text-muted" { (t.s("in-progress", "In progress")) }
                                    }
                                    @if backs > 0 {
                                        span class="text-app-text-muted" {
                                            (t.count("n-back", "({{count}} back)", "({{count}} back)", backs))
                                        }
                                    }
                                    @if let Some(score) = scores.and_then(|s| s.get(&p.user_id)) {
                                        span class="text-app-text-muted font-mono" { "+" (score) }
                                    }
                                }
                            }
                            div class="flex flex-wrap items-center gap-0.5 text-xs text-app-text-muted" {
                                @for (i, article) in path.iter().enumerate() {
                                    span class="flex items-center" {
                                        @if i > 0 { span class="mx-0.5 text-app-text-muted/50" { "→" } }
                                        span class=(if *article == round.target_article {
                                            "text-app-success font-semibold"
                                        } else if *article == round.start_article {
                                            "text-app-text font-medium"
                                        } else {
                                            ""
                                        }) { (article) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if let Some(end) = end {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-1" {
                        @if many { (t.with("round-n-end", "Round {{round}} End", &[("round", &round.round)])) }
                        @else { (t.s("game-end", "Game End")) }
                    }
                    div class="text-xs text-app-text-muted" {
                        span class="text-app-text" {
                            @if let Some(reason) = &end.reason { (reason.replace('_', " ")) }
                            @else { (t.s("game-over", "Game over")) }
                        }
                        " — "
                        (t.count("players-finished", "{{finished}}/{{total}} player finished", "{{finished}}/{{total}} players finished", end.total_players)
                            .replace("{{finished}}", &end.finished_count.to_string())
                            .replace("{{total}}", &end.total_players.to_string()))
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
                if let Some(snapshot) = json::read(data) {
                    self.hydrate(snapshot);
                }
            }
            Heard::Action(data) => self.action(data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        let disabled = self.finished || seen.spectator();
        match msg {
            Msg::Forget(n) => {
                if n == self.errors {
                    self.error = None;
                }
            }
            Msg::Navigate(title) => {
                if !disabled && self.phase == Phase::Navigation {
                    self.loading = true;
                    out.input("NAVIGATE", Go { target_title: &title });
                    out.sfx("click");
                }
            }
            Msg::Back(index) => {
                if disabled || index + 1 >= self.path.len() {
                    return;
                }
                self.loading = true;
                self.path.truncate(index + 1);
                let title = self.path[index].clone();
                out.input("GO_BACK", Back { target_title: &title, path_index: index });
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        html! {
            div class="flex w-full max-w-4xl flex-col gap-4 text-app-text" {
                @if let Some(error) = &self.error {
                    div class="rounded-app-sm bg-app-danger/20 border border-app-danger/40 px-4 py-2 text-center text-sm text-app-danger"
                        role="alert" data-key="wr-error" {
                        (error)
                    }
                }
                @match self.phase {
                    Phase::Reveal => (self.reveal(seen)),
                    Phase::Navigation => (self.navigation(seen)),
                    Phase::Results => {
                        @if let Some(results) = &self.results { (self.standings(results, seen)) }
                    }
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        let t = seen.t;
        let log = json::read::<Log>(&data.0).unwrap_or_default();
        let rounds = &log.initial_state.rounds;
        let many = rounds.len() > 1;
        let mut players: Vec<&Final> = log.final_results.iter().collect();
        players.sort_by_key(|p| std::cmp::Reverse(p.score));
        html! {
            div class="space-y-4" data-testid="wiki-race-history-detail" {
                @if many {
                    div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                        div class="flex items-center justify-between" {
                            h4 class="text-xs font-semibold text-app-text-muted uppercase" {
                                (t.count("wiki-race-n-rounds", "Wiki-Race — {{count}} Round", "Wiki-Race — {{count}} Rounds", rounds.len() as i64))
                            }
                            @if let Some(seconds) = log.initial_state.time_limit_seconds {
                                span class="text-xs text-app-text-muted" {
                                    (t.with("time-limit-per-round", "{{seconds}}s per round", &[("seconds", &seconds)]))
                                }
                            }
                        }
                    }
                }
                @for round in rounds {
                    (round_section(round, &log, &players, many, seen))
                }
                div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                    h4 class="text-sm font-semibold text-app-text-muted mb-2" {
                        @if many { (t.s("cumulative-scores", "Cumulative Scores")) }
                        @else { (t.s("final-scores", "Final Scores")) }
                    }
                    div class="space-y-1" {
                        @for (i, p) in players.iter().enumerate() {
                            div class={ "flex justify-between text-sm " (if p.user_id == seen.me { "text-app-accent font-semibold" } else { "text-app-text" }) } {
                                span { "#" (i + 1) " " (p.user_name) }
                                span class="font-mono" { (p.score) }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message of the recorded games, heard by a player and by a spectator, leaves a page that can be walked.
    #[test]
    fn draws_every_recorded_message() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/wiki_race.jsonl");
        for spectator in [false, true] {
            let (drawn, history) = crate::games::replayed::replay::<State>(trace, spectator, |state, seen, _| {
                kit::diff::check(&state.view(seen).into_string()).unwrap();
            });
            assert!(drawn.len() > 10_000);
            assert!(history.len() > 500, "{history}");
            kit::diff::check(&history).unwrap();
        }
    }
}
