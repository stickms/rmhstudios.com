//! Today's board under a result, the Friends tab beside it, and the score that goes up
//! (`DailyPuzzleLeaderboard.tsx`, `FollowingBoard.tsx`, `RankRowsPending.tsx`).
//!
//! A page keeps a [`Board`]. When its run is finished it calls [`Board::open`] (again after any change does nothing
//! more); [`Msg`] comes back through the function it gave, to [`Board::update`], and [`Board::view`] draws it.

use kit::json::{self, Raw};
use kit::{Answer, Cx, Html, T, html, use_t};
use serde::{Deserialize, Serialize};

use crate::icons::Icon;
use crate::modes::{GLOBESET, LIGHTS_OUT};

/// What a finished run is ranked by, and what is sent of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub mode: String,
    pub date: String,
    /// Points, for all but Lights Out.
    pub score: Option<f64>,
    pub moves: Option<f64>,
    pub hint_used: bool,
    pub dnf: bool,
    /// The run's own shape; none for a score with nothing to replay.
    pub result: Option<Raw>,
    /// None leaves `timeSeconds` out; `Some(None)` writes `null`.
    pub time: Option<Option<f64>>,
}

/// The body of `POST /api/daily-puzzles/score`, as this component writes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body<'a> {
    game_mode: &'a str,
    date_key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    moves: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint_used: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dnf: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result_json: Option<&'a Raw>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_seconds: Option<Option<f64>>,
}

impl Run {
    /// Whether this run is one to send.
    fn counts(&self) -> bool {
        match self.mode.as_str() {
            LIGHTS_OUT => self.moves.is_some() || self.dnf,
            // A timed run with no time is a replay of a past day.
            GLOBESET => self.time.flatten().is_some_and(|t| t > 0.0),
            _ => self.score.is_some_and(|s| s > 0.0),
        }
    }

    fn body(&self) -> Option<String> {
        let lights = self.mode == LIGHTS_OUT;
        let timed = self.mode == GLOBESET;
        json::write(&Body {
            game_mode: &self.mode,
            date_key: &self.date,
            score: if lights {
                None
            } else if timed {
                Some(self.score.unwrap_or(0.0))
            } else {
                self.score
            },
            moves: if lights { self.moves } else { None },
            hint_used: (lights || timed).then_some(self.hint_used),
            dnf: (lights || timed).then_some(self.dnf),
            result_json: self.result.as_ref(),
            time_seconds: self.time,
        })
    }
}

/// One row, of the board or of the friends'.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub rank: u32,
    pub is_you: bool,
    pub score: Option<f64>,
    pub moves: Option<f64>,
    pub dnf: bool,
    pub hint_used: bool,
    pub time_seconds: Option<f64>,
    pub display_name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Msg {
    Loaded(u16, String),
    Posted(u16),
    Again,
    Tab(bool),
    Friends(u16, String),
}

#[derive(Clone, Debug, Default)]
enum Friends {
    #[default]
    Unasked,
    Pending,
    Failed,
    Ready(Vec<Entry>),
}

#[derive(Debug, Default)]
pub struct Board {
    pub signed_in: bool,
    run: Option<Run>,
    entries: Vec<Entry>,
    loading: bool,
    /// Sent, or being sent.
    submitted: bool,
    retries: u32,
    tab: bool,
    friends: Friends,
}

fn read_rows(answer: &Answer, name: &str) -> Option<Vec<Entry>> {
    if !answer.ok() {
        return None;
    }
    let body = crate::persist::Obj::read(&answer.text)?;
    json::read(&body.get(name)?.0)
}

impl Board {
    pub fn new(signed_in: bool) -> Self {
        Self { signed_in, ..Self::default() }
    }

    /// The run is finished: the board is asked for and the score sent.
    pub fn open<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M, run: Run) {
        if self.run.as_ref().is_some_and(|had| had.mode == run.mode && had.date == run.date) {
            // A retry waits with the newest figures.
            self.run = Some(run);
            return;
        }
        self.run = Some(run);
        self.entries.clear();
        self.submitted = false;
        self.retries = 0;
        self.friends = Friends::Unasked;
        self.load(cx, wrap);
        self.submit(cx, wrap);
    }

    /// Nothing finished is on the page any more.
    pub fn close(&mut self) {
        self.run = None;
        self.entries.clear();
        self.friends = Friends::Unasked;
    }

    fn query(run: &Run) -> String {
        ["?gameMode=", &run.mode, "&date=", &run.date].concat()
    }

    fn load<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        let Some(run) = &self.run else { return };
        self.loading = true;
        let path = ["/api/daily-puzzles/leaderboard", &Self::query(run)].concat();
        cx.get(&path, move |a| wrap(Msg::Loaded(a.status, a.text)));
    }

    fn load_friends<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        let Some(run) = &self.run else { return };
        self.friends = Friends::Pending;
        let path = ["/api/daily-puzzles/following", &Self::query(run)].concat();
        cx.get(&path, move |a| wrap(Msg::Friends(a.status, a.text)));
    }

    fn submit<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        let Some(run) = &self.run else { return };
        if !self.signed_in || self.submitted || !run.counts() {
            return;
        }
        let Some(body) = run.body() else { return };
        self.submitted = true;
        cx.send("POST", crate::persist::SCORE_PATH, Some(&Raw(body)), move |a| wrap(Msg::Posted(a.status)));
    }

    pub fn update<M: 'static>(&mut self, msg: Msg, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        match msg {
            Msg::Loaded(status, text) => {
                self.loading = false;
                if let Some(entries) = read_rows(&Answer { status, text }, "leaderboard") {
                    self.entries = entries;
                }
            }
            Msg::Posted(status) => {
                // A server that failed, or a limit, is worth another try; any other refusal is final.
                if status == 0 || status >= 500 || status == 429 {
                    if self.retries < 3 {
                        self.retries += 1;
                        cx.later(4000.0 * f64::from(self.retries), wrap(Msg::Again));
                    }
                } else {
                    self.load(cx, wrap);
                    self.friends = Friends::Unasked;
                    if self.tab {
                        self.load_friends(cx, wrap);
                    }
                }
            }
            Msg::Again => {
                self.submitted = false;
                self.submit(cx, wrap);
            }
            Msg::Tab(friends) => {
                self.tab = friends;
                if friends && self.signed_in && !matches!(self.friends, Friends::Ready(_) | Friends::Pending) {
                    self.load_friends(cx, wrap);
                }
            }
            Msg::Friends(status, text) => {
                self.friends = match read_rows(&Answer { status, text }, "entries") {
                    Some(rows) => Friends::Ready(rows),
                    None => Friends::Failed,
                };
            }
        }
    }

    /// Nothing until the run is finished. `class` is the outer spacing (`mt-6` under a result).
    pub fn view(&self, wrap: &dyn Fn(Msg) -> String, class: &str) -> Html {
        let Some(run) = &self.run else { return html! {} };
        let t = use_t("c-daily-puzzles");
        let lights = run.mode == LIGHTS_OUT;
        let timed = run.mode == GLOBESET;
        let axis = if lights {
            t.s("least-moves", "least moves")
        } else if timed {
            t.s("fastest-time", "fastest time")
        } else {
            t.s("highest-score", "highest score")
        };
        html! {
            section data-key="board" class={ "surface-card flex flex-col gap-3 rounded-site px-4 py-4 " (class) } {
                div class="flex flex-wrap items-center gap-2" {
                    (Icon::Trophy.draw("size-5 text-site-warning"))
                    h2 class="site-section-label" { (t.s("todays-leaderboard", "Today's Leaderboard")) }
                    span class="text-xs text-site-text-muted" { "(" (axis) ")" }
                }
                @if !self.signed_in {
                    div class="rounded-site-sm border border-site-warning/40 bg-site-warning/10 px-4 py-3 text-center" {
                        p class="text-sm text-site-text" {
                            a href="/login" class="font-semibold underline" { (t.s("sign-in", "Sign in")) }
                            " "
                            (t.s("sign-in-prompt", "to save your score to the leaderboard and sync progress across devices."))
                        }
                    }
                }
                @if self.signed_in { (tabs(self.tab, wrap)) }
                @if self.signed_in && self.tab {
                    (self.friends_view(&run.mode))
                } @else if self.loading {
                    (rows_pending(t.s("loading-board", "Loading the leaderboard…")))
                } @else if self.entries.is_empty() {
                    p class="py-3 text-center text-sm text-site-text-muted" {
                        (t.s("no-scores-yet", "No scores yet."))
                        " "
                        @if self.signed_in { (t.s("youre-the-first", "You're the first!")) }
                    }
                } @else {
                    ol class="flex flex-col gap-2" {
                        @for e in &self.entries {
                            li class="flex items-center justify-between gap-3 rounded-site-sm bg-site-bg-subtle px-3 py-2" {
                                span class="w-8 shrink-0 font-mono text-sm text-site-text-muted" { "#" (e.rank) }
                                span class="min-w-0 flex-1 truncate font-medium text-site-text" { (e.display_name) }
                                span class="flex items-center gap-2" {
                                    @if (lights || timed) && e.hint_used {
                                        span title=(t.s("used-hint", "Used hint")) {
                                            (Icon::Lightbulb.draw("size-4 shrink-0 text-site-accent"))
                                            span class="sr-only" { (t.s("used-hint", "Used hint")) }
                                        }
                                    }
                                    span class={ "font-mono font-semibold " (if (lights || timed) && e.dnf { "text-site-danger" } else { "text-site-text" }) } {
                                        @if lights {
                                            @if e.dnf { "DNF" } @else { (e.moves.map(whole).unwrap_or_default()) }
                                        } @else if timed {
                                            @match e.time_seconds {
                                                Some(s) if !e.dnf => (duration(s)),
                                                _ => "DNF",
                                            }
                                        } @else {
                                            (e.score.map(whole).unwrap_or_default())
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

    fn friends_view(&self, mode: &str) -> Html {
        let t = use_t("daily-following");
        match &self.friends {
            Friends::Unasked | Friends::Pending => {
                rows_pending(t.s("loading", "Loading your friends' results…"))
            }
            Friends::Failed => html! {
                p role="alert" class="py-3 text-center text-sm text-site-text-muted" {
                    (t.s("load-failed", "Could not load your friends' results. Try again in a moment."))
                }
            },
            Friends::Ready(rows) => {
                let alone = rows.iter().all(|e| e.is_you);
                html! {
                    div class="flex flex-col gap-2" {
                        @if !rows.is_empty() {
                            ol class="flex flex-col gap-2" {
                                @for e in rows {
                                    li class="flex items-center justify-between gap-3 rounded-site-sm bg-site-bg-subtle px-3 py-2" {
                                        span class="w-8 shrink-0 font-mono text-sm text-site-text-muted" { "#" (e.rank) }
                                        span class="min-w-0 flex-1 truncate font-medium text-site-text" {
                                            bdi { (e.display_name) }
                                            @if e.is_you {
                                                span class="ms-2 text-xs font-normal text-site-text-muted" { (t.s("you", "You")) }
                                            }
                                        }
                                        span class={ "font-mono font-semibold " (if e.dnf { "text-site-danger" } else { "text-site-text" }) } {
                                            (result_text(t, mode, e.score, e.moves, e.dnf, e.time_seconds))
                                        }
                                    }
                                }
                            }
                        }
                        @if alone {
                            p class="py-3 text-center text-sm text-site-text-muted" {
                                @if rows.is_empty() {
                                    (t.s("empty-none", "No friends have finished this puzzle yet."))
                                } @else {
                                    (t.s("empty-only-you", "None of your friends have finished this puzzle yet."))
                                }
                                " " (t.s("empty-explain", "Friends are people you follow who follow you back.")) " "
                                a href="/follows" class="underline" { (t.s("empty-link", "See who you follow")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Words on a rule (`components/ui/tabs.tsx`, the site's look): the chosen one has ink and a line under it.
fn tabs(friends: bool, wrap: &dyn Fn(Msg) -> String) -> Html {
    let t = use_t("daily-following");
    let tab = |on: bool, to_friends: bool, label: &str| {
        html! {
            button type="button" role="tab" aria-selected=(if on { "true" } else { "false" })
                data-do=(wrap(Msg::Tab(to_friends)))
                class={ "relative flex min-h-9 shrink-0 items-center gap-1.5 whitespace-nowrap py-2.5 text-sm font-medium pointer-coarse:min-h-11 after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] "
                    (if on { "text-site-text after:opacity-100" } else { "text-site-text-muted hover:text-site-text after:opacity-0" }) } {
                (label)
            }
        }
    };
    html! {
        div role="tablist" aria-label=(t.s("tabs-label", "Whose results")) class="flex gap-5.5 border-b border-site-border" {
            (tab(!friends, false, t.s("tab-everyone", "Everyone")))
            (tab(friends, true, t.s("tab-friends", "Friends")))
        }
    }
}

fn rows_pending(label: &str) -> Html {
    html! {
        ol class="flex flex-col gap-2" role="status" aria-label=(label) {
            @for _ in 0..5 { li aria-hidden="true" class="h-10 rounded-site-sm bg-site-bg-subtle" {} }
        }
    }
}

/// A stored number as script writes it: whole ones without a point.
pub fn whole(value: f64) -> String {
    if value.fract() == 0.0 { (value as i64).to_string() } else { kit::js::short(value) }
}

/// `formatDuration`: `h:mm:ss` past an hour, else `m:ss`.
pub fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as i64;
    let h = s / 3600;
    if h > 0 {
        let m = (100 + s % 3600 / 60).to_string();
        let sec = (100 + s % 60).to_string();
        [&h.to_string(), ":", &m[1..], ":", &sec[1..]].concat()
    } else {
        crate::share::clock(s)
    }
}

/// A result in words and numbers, by the mode's own axis (`resultText`). `t` is `daily-following`.
pub fn result_text(t: T, mode: &str, score: Option<f64>, moves: Option<f64>, dnf: bool, time: Option<f64>) -> String {
    if mode == LIGHTS_OUT {
        return match moves {
            Some(moves) if !dnf => {
                t.count("result-moves", "{{count}} move", "{{count}} moves", moves as i64).into_owned()
            }
            _ => t.s("result-dnf", "DNF").to_owned(),
        };
    }
    if mode == GLOBESET {
        return match time {
            Some(time) if !dnf => duration(time),
            _ => t.s("result-dnf", "DNF").to_owned(),
        };
    }
    t.count("result-points", "{{count}} pt", "{{count}} pts", score.unwrap_or(0.0) as i64).into_owned()
}
