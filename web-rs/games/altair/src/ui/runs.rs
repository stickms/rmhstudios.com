//! `RunsScreen.tsx` with `CoopRecordLine.tsx`, and the view shapes of `engine/runs.ts`. Every number is the server's.

use kit::{Answer, Cx, Html, act, html, number, use_t};
use serde::Deserialize;

use super::hud::clock;
use super::icons::icon;
use super::{Altair, Msg, web};
use crate::engine::data;

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SoloResult {
    outcome: String,
    time_survived: f64,
    kills: f64,
    level: f64,
    bosses: f64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SoloView {
    id: String,
    class_id: String,
    #[serde(default)]
    double_time: bool,
    issued_at: String,
    status: String,
    #[serde(default)]
    result: Option<SoloResult>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    coins_credited: f64,
    #[serde(default)]
    first_clear: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Teammate {
    kind: String,
    #[serde(default)]
    name: String,
    class_id: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Mine {
    class_id: String,
    final_level: f64,
    kills: f64,
    time_survived: f64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    played_at: String,
    victory: bool,
    #[serde(default)]
    duration_ms: Option<f64>,
    player_count: f64,
    #[serde(default)]
    double_time: bool,
    #[serde(default)]
    me: Mine,
    #[serde(default)]
    teammates: Vec<Teammate>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    runs: f64,
    wins: f64,
    win_rate: f64,
    revives_given: f64,
    revives_received: f64,
    kills: f64,
    favourite_class: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    runs: Vec<SoloView>,
    matches: Vec<Match>,
    next_cursor: Option<String>,
    coop_record: Option<Record>,
}

/// How the newest request stands.
#[derive(Clone, PartialEq)]
enum State {
    Loading,
    More,
    Done,
    /// The status, and the server's own words.
    Failed(u16, Option<String>),
}

pub struct Runs {
    coop: bool,
    /// Which request is awaited: an older answer is dropped.
    count: u32,
    state: State,
    solo: Vec<SoloView>,
    matches: Vec<Match>,
    next: Option<String>,
    record: Option<Record>,
}

fn class_name(id: &str) -> &str {
    data::class(id).map_or(id, |class| class.name.0)
}

fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

impl Altair {
    pub(super) fn open_runs(&mut self, cx: &mut Cx<Msg>) {
        self.ask_runs(false, 0, cx);
        // Into the screen, for a keyboard and a screen reader.
        cx.focus("#altair-runs-title");
    }

    pub(super) fn runs_tab(&mut self, coop: bool, cx: &mut Cx<Msg>) {
        if let Some(runs) = self.runs.as_ref().filter(|runs| runs.coop != coop) {
            let count = runs.count;
            self.ask_runs(coop, count, cx);
        }
    }

    fn ask_runs(&mut self, coop: bool, had: u32, cx: &mut Cx<Msg>) {
        let count = had + 1;
        self.runs = Some(Runs {
            coop,
            count,
            state: State::Loading,
            solo: Vec::new(),
            matches: Vec::new(),
            next: None,
            record: None,
        });
        let path = ["/api/altair/runs?kind=", if coop { "coop" } else { "solo" }].concat();
        cx.get(&path, move |answer| Msg::RunsLoaded(count, answer));
    }

    pub(super) fn runs_more(&mut self, cx: &mut Cx<Msg>) {
        let Some(runs) = self.runs.as_mut().filter(|runs| runs.state != State::More) else { return };
        let Some(next) = &runs.next else { return };
        runs.state = State::More;
        runs.count += 1;
        let count = runs.count;
        let kind = if runs.coop { "coop" } else { "solo" };
        let path = ["/api/altair/runs?kind=", kind, "&cursor=", &encoded(next)].concat();
        cx.get(&path, move |answer| Msg::RunsLoaded(count, answer));
    }

    pub(super) fn runs_retry(&mut self, cx: &mut Cx<Msg>) {
        if let Some(runs) = &self.runs {
            let (coop, count) = (runs.coop, runs.count);
            self.ask_runs(coop, count, cx);
        }
    }

    pub(super) fn runs_loaded(&mut self, count: u32, answer: Answer) {
        let Some(runs) = self.runs.as_mut().filter(|runs| runs.count == count) else { return };
        let status = answer.status;
        #[derive(Deserialize)]
        struct Refusal {
            error: String,
        }
        let words = kit::json::read::<Refusal>(&answer.text).map(|refusal| refusal.error);
        match answer.found::<Page>() {
            Some(page) => {
                runs.solo.extend(page.runs);
                runs.matches.extend(page.matches);
                runs.next = page.next_cursor;
                runs.record = runs.record.take().or(page.coop_record);
                runs.state = State::Done;
            }
            None => runs.state = State::Failed(status, words),
        }
    }

    pub(super) fn runs_view(&self) -> Html {
        let Some(runs) = &self.runs else { return html! {} };
        let t = use_t("altair-runs");
        let tab = |coop: bool, words: &str| {
            let on = runs.coop == coop;
            html! {
                button type="button" role="tab" aria-selected=(if on { "true" } else { "false" })
                    data-do=(act(&Msg::RunsTab(coop)))
                    class={
                        "flex-1 min-h-9 pointer-coarse:min-h-11 rounded-(--altair-radius) text-sm font-semibold transition-colors "
                        (if on { "bg-(--altair-accent) text-(--altair-accent-fg)" } else { "text-(--altair-text-muted) hover:bg-(--altair-surface-hover)" })
                    } {
                    (words)
                }
            }
        };
        let empty = if runs.coop { runs.matches.is_empty() } else { runs.solo.is_empty() };
        let quiet = "text-sm text-(--altair-text-muted) py-6 text-center";
        html! {
            div class="altair-scan flex flex-col items-center flex-1 px-4 pt-4 pb-12" data-key="runs" {
                div class="w-full max-w-xl" {
                    h2 id="altair-runs-title" tabindex="-1" class="text-xl font-semibold text-(--altair-text) mb-3" {
                        (t.s("title", "Your runs"))
                    }
                    div role="tablist" aria-label=(t.s("tabs-label", "Run type"))
                        class="flex gap-1 p-0.5 mb-3 rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface)" {
                        (tab(false, t.s("tab-solo", "Solo")))
                        (tab(true, t.s("tab-coop", "Co-op")))
                    }
                    @if runs.state == State::Loading {
                        p class=(quiet) role="status" { (t.s("loading", "Loading your runs")) }
                    }
                    @if let State::Failed(status, words) = &runs.state {
                        @if *status == 401 {
                            p class={ (quiet) " arrive" } { (t.s("signed-out", "Sign in to see your runs")) }
                        } @else {
                            div class="py-6 text-center arrive" {
                                p class="text-sm text-(--altair-danger)" role="alert" {
                                    @if let Some(words) = words { (words) } @else { (use_t("errors").s("generic", "Something went wrong")) }
                                }
                                button type="button" data-do=(act(&Msg::Retry)) class="altair-btn altair-btn--ghost mt-3 px-4 py-2" {
                                    (t.s("retry", "Try again"))
                                }
                            }
                        }
                    }
                    @if matches!(runs.state, State::Done | State::More) || !empty {
                        div class="arrive" {
                            @if let Some(record) = runs.record.as_ref().filter(|_| runs.coop) { (record_line(record)) }
                            @if empty {
                                p class=(quiet) { (t.s("empty", "No finished runs yet")) }
                            } @else {
                                ul class="m-0 p-0 list-none" {
                                    @if runs.coop {
                                        @for one in &runs.matches { (match_row(one)) }
                                    } @else {
                                        @for one in &runs.solo { (solo_row(one)) }
                                    }
                                }
                            }
                            @if runs.next.is_some() {
                                button type="button" data-do=(act(&Msg::More)) disabled[runs.state == State::More]
                                    class="altair-btn altair-btn--ghost mt-3 w-full py-2" {
                                    (t.s("load-more", "Show more"))
                                }
                            }
                        }
                    }
                    button type="button" data-do=(act(&Msg::CloseRuns)) class="altair-btn altair-btn--ghost mt-4 w-full py-3" {
                        (t.s("back", "Back"))
                    }
                }
            }
        }
    }
}

fn record_line(record: &Record) -> Html {
    let t = use_t("altair-coop");
    let given = record.revives_given as i64;
    let received = record.revives_received as i64;
    let wins = t
        .count("record-wins", "{{count}} win ({{rate}}%)", "{{count}} wins ({{rate}}%)", record.wins as i64)
        .replace("{{rate}}", &number(record.win_rate));
    html! {
        section aria-label=(t.s("record-label", "Your co-op record")) class="border-b border-(--altair-border) pb-3 mb-1" {
            h3 class="text-sm font-semibold text-(--altair-text)" { (t.s("record-title", "Co-op record")) }
            p class="text-sm text-(--altair-text) mt-1 tabular-nums flex flex-wrap items-center gap-x-3 gap-y-1" {
                span { (t.count("record-runs", "{{count}} run", "{{count}} runs", record.runs as i64)) }
                span { (wins) }
                span { (t.count("record-revives-given", "Revives given {{count}}", "Revives given {{count}}", given)) }
                span { (t.count("record-revives-received", "Revives received {{count}}", "Revives received {{count}}", received)) }
                span { (t.count("record-kills", "{{count}} kill", "{{count}} kills", record.kills as i64)) }
            }
            @if let Some(class) = &record.favourite_class {
                p class="text-xs text-(--altair-text-muted) mt-1" {
                    (t.with("record-favourite", "Most played: {{class}}", &[("class", &class_name(class))]))
                }
            }
        }
    }
}

fn status_words(status: &str) -> &'static str {
    let t = use_t("altair-runs");
    match status {
        "verified" => t.s("status-verified", "Verified"),
        "submitted" => t.s("status-submitted", "Being checked"),
        "rejected" => t.s("status-rejected", "Refused"),
        "unverified" => t.s("status-unverified", "Not checked"),
        "abandoned" => t.s("status-abandoned", "Abandoned"),
        "expired" => t.s("status-expired", "Expired"),
        _ => "",
    }
}

fn reason_words(reason: &str) -> &'static str {
    let t = use_t("altair-runs");
    match reason {
        "invalid_log" => t.s("reason-invalid-log", "The recording of the run was not readable"),
        "setup_mismatch" => t.s("reason-setup-mismatch", "The run did not start the way the server issued it"),
        "stale_sim" => t.s("reason-stale-sim", "The game was updated during the run, so it could not be replayed"),
        "too_long_for_wall_clock" => t.s("reason-too-long", "The run lasted longer than the time it took"),
        "illegal_event" => t.s("reason-illegal-event", "The recording held an input the game does not allow"),
        "stalled" => t.s("reason-stalled", "The run stopped making progress"),
        "end_mismatch" => t.s("reason-end-mismatch", "The replay ended differently from the run"),
        "step_mismatch" => t.s("reason-step-mismatch", "The replay took a different number of steps"),
        "timeout" => t.s("reason-timeout", "The replay took too long to check"),
        "claim_mismatch" => t.s("reason-claim-mismatch", "The numbers sent did not match the replay"),
        "error" => t.s("reason-error", "The server hit an error while checking the run"),
        "no_run" => t.s("reason-no-run", "The server had no record of this run"),
        _ => t.s("reason-unknown", "The run could not be checked"),
    }
}

fn solo_row(run: &SoloView) -> Html {
    let t = use_t("altair-runs");
    html! {
        li class="border-b border-(--altair-border) py-3" data-key=(run.id) {
            div class="flex items-baseline gap-2" {
                span class="flex-1 min-w-0 truncate text-sm font-semibold text-(--altair-text)" {
                    (class_name(&run.class_id))
                    @if run.double_time {
                        span class="ml-2 text-xs font-normal text-(--altair-warning)" { (t.s("double-time", "Double Time")) }
                    }
                }
                span class="text-xs text-(--altair-text-muted)" { (status_words(&run.status)) }
            }
            p class="text-xs text-(--altair-text-dim) mt-0.5" { (web::date_time(&run.issued_at)) }
            @if let Some(result) = &run.result {
                p class="text-sm text-(--altair-text) mt-1 tabular-nums flex flex-wrap items-center gap-x-3 gap-y-1" {
                    span class="inline-flex items-center gap-1" {
                        (icon(if result.outcome == "victory" { "Trophy" } else { "Skull" }, 13, ""))
                        (t.with("survived", "Survived {{time}}", &[("time", &clock(result.time_survived))]))
                    }
                    span { (t.count("kills", "{{count}} kill", "{{count}} kills", result.kills as i64)) }
                    span { (t.with("level", "Level {{level}}", &[("level", &(result.level as i64))])) }
                    span { (t.count("bosses", "{{count}} boss", "{{count}} bosses", result.bosses as i64)) }
                }
            }
            @if run.status == "verified" && run.coins_credited > 0.0 {
                p class="text-xs text-(--altair-amber) mt-1 tabular-nums" {
                    (t.with("coins", "{{coins}} coins", &[("coins", &number(run.coins_credited))]))
                    @if run.first_clear { " · " (t.s("first-clear", "First clear")) }
                }
            }
            @if let Some(reason) = &run.reason {
                p class="text-xs text-(--altair-danger) mt-1" { (reason_words(reason)) }
            }
        }
    }
}

fn match_row(one: &Match) -> Html {
    let t = use_t("altair-runs");
    html! {
        li class="border-b border-(--altair-border) py-3" data-key=(one.id) {
            div class="flex items-baseline gap-2" {
                span class="flex-1 min-w-0 truncate text-sm font-semibold text-(--altair-text)" {
                    (icon("Swords", 13, "inline mr-1"))
                    @if one.victory { (t.s("victory", "Victory")) } @else { (t.s("defeat", "Defeat")) }
                    @if one.double_time {
                        span class="ml-2 text-xs font-normal text-(--altair-warning)" { (t.s("double-time", "Double Time")) }
                    }
                }
                span class="text-xs text-(--altair-text-muted) tabular-nums" {
                    (t.count("players", "{{count}} player", "{{count}} players", one.player_count as i64))
                    @if let Some(ms) = one.duration_ms { " · " (clock(ms / 1000.0)) }
                }
            }
            p class="text-xs text-(--altair-text-dim) mt-0.5" { (web::date_time(&one.played_at)) }
            p class="text-sm text-(--altair-text) mt-1 tabular-nums flex flex-wrap items-center gap-x-3 gap-y-1" {
                span { (class_name(&one.me.class_id)) }
                span { (t.count("kills", "{{count}} kill", "{{count}} kills", one.me.kills as i64)) }
                span { (t.with("level", "Level {{level}}", &[("level", &(one.me.final_level as i64))])) }
                span { (t.with("survived", "Survived {{time}}", &[("time", &clock(one.me.time_survived))])) }
            }
            @if !one.teammates.is_empty() {
                p class="text-xs text-(--altair-text-muted) mt-1" {
                    (t.s("with", "With")) " "
                    @for (i, mate) in one.teammates.iter().enumerate() {
                        span {
                            @if i > 0 { ", " }
                            @match mate.kind.as_str() {
                                "player" => bdi dir="auto" { (mate.name) },
                                "deleted" => (t.s("deleted-user", "Deleted user")),
                                _ => (t.s("a-player", "A player")),
                            }
                            " (" (class_name(&mate.class_id)) ")"
                        }
                    }
                }
            }
        }
    }
}
