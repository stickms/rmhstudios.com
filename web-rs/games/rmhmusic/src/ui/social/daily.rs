//! `/rmhmusic/daily`: `social/DailyBoard.tsx`. Nothing polls: the board is read on visit and on Refresh.

use kit::{Answer, Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use super::intl;
use super::line::SOCIAL;
use super::parts::{TEXT_BUTTON, avatar, switch};
use super::report::{self, Done, Report};
use super::text::{board_row_sentence, board_status_sentence, learner_name, next_board_line};
use crate::engine::sprint::social::{Board, BoardRow, Social, SocialBody, board_date};
use crate::ui::shell::{Page, page, t, tabs};
use crate::ui::{Msg as App, Screen, Shared};

const BOARD: &str = "/api/rmhmusic/sprint/board";
const ROW: &str = "flex h-14 items-center gap-3 ps-4 pe-1";
const ROW_YOU: &str = "flex h-14 items-center gap-3 ps-4 pe-1 bg-app-surface-hover";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Scope {
    #[default]
    Everyone,
    Friends,
}

impl Scope {
    fn id(self) -> &'static str {
        match self {
            Scope::Everyone => "everyone",
            Scope::Friends => "friends",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Loaded(Scope, u32, Answer),
    #[serde(skip)]
    Social(Answer),
    #[serde(skip)]
    Saved(Answer),
    Scope(Scope),
    Reload,
    ShowBoard(bool),
    ShowFriends,
    Report(String),
    CloseReport,
    Reported(report::Msg),
}

fn app(msg: Msg) -> App {
    App::Daily(msg)
}
fn reported(msg: report::Msg) -> App {
    App::Daily(Msg::Reported(msg))
}

/// One tab's board.
#[derive(Default)]
struct Read {
    board: Option<Board>,
    failed: bool,
    /// Its number: an answer to an older question is dropped.
    asked: u32,
    /// What it holds is out of date.
    stale: bool,
}

#[derive(Default)]
pub struct Daily {
    yesterday: bool,
    now: f64,
    date: String,
    scope: Scope,
    reads: [Read; 2],
    social: Option<Social>,
    saving: bool,
    switch_failed: bool,
    report: Option<Report>,
    reported: Option<Done>,
}

impl Daily {
    pub fn new(yesterday: bool) -> Self {
        Self { yesterday, ..Self::default() }
    }

    fn read(&mut self, cx: &mut Cx<App>) {
        let scope = self.scope;
        let at = &mut self.reads[scope as usize];
        at.asked += 1;
        at.stale = false;
        at.failed = false;
        let asked = at.asked;
        let url = [BOARD, "?date=", &self.date, "&scope=", scope.id()].concat();
        cx.get(&url, move |answer| app(Msg::Loaded(scope, asked, answer)));
    }

    fn set_switch(&mut self, body: SocialBody, cx: &mut Cx<App>) {
        if self.saving {
            return;
        }
        self.saving = true;
        self.switch_failed = false;
        cx.send("PUT", SOCIAL, Some(&body), |answer| app(Msg::Saved(answer)));
    }

    fn list(rows: &[BoardRow]) -> Html {
        let t = t();
        html! {
            ol class="rmm-sheet divide-y divide-app-border" {
                @for row in rows {
                    @let name = learner_name(row.user.name.as_deref());
                    li data-key=(row.row_id) aria-current=[row.you.then_some("true")] class=(if row.you { ROW_YOU } else { ROW }) {
                        span class="sr-only" { (board_row_sentence(row)) }
                        span aria-hidden="true" dir="ltr" class="w-8 shrink-0 font-mono text-sm tabular-nums text-app-text-muted" {
                            (row.rank)
                        }
                        (avatar(row.user.image.as_deref(), 32))
                        span aria-hidden="true" class="min-w-0 flex-1" {
                            span class="block truncate text-base leading-6 text-app-text" { (name) }
                            @if row.without_chords {
                                span class="block truncate text-xs leading-4 text-app-text-muted" {
                                    (t.s("board-without-chords", "without chords"))
                                }
                            }
                        }
                        span aria-hidden="true" dir="ltr" class="shrink-0 text-end font-mono tabular-nums" {
                            span class="block text-base leading-6 text-app-text" { (row.score as i64) }
                            span class="block text-xs leading-4 text-app-text-muted" {
                                @if let Some(avg) = row.avg_ms {
                                    @let seconds = intl::seconds(avg);
                                    (t.with("board-seconds", "{{seconds}} s", &[("seconds", &seconds)]))
                                }
                            }
                        }
                        @if row.you {
                            span class="h-11 w-11 shrink-0" {}
                        } @else {
                            button type="button" data-do=(act(&app(Msg::Report(row.row_id.clone()))))
                                aria-label=(t.with("board-report", "Report the score of {{name}}", &[("name", &name)]))
                                class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text" {
                                (flag())
                            }
                        }
                    }
                }
            }
        }
    }

    fn board(&self, board: &Board) -> Html {
        let t = t();
        html! {
            div class="space-y-4 arrive" data-key="board" {
                @if board.friends_off == Some(true) {
                    div class="rmm-sheet space-y-2 p-4" {
                        p class="text-base leading-6 text-app-text" {
                            (t.s("board-friends-off", "Friends are people you follow who follow you back. You see them here while you share your own progress with friends."))
                        }
                        button type="button" disabled[self.saving] data-do=(act(&app(Msg::ShowFriends))) class=(TEXT_BUTTON) {
                            (t.s("board-friends-turn-on", "Share my progress with friends"))
                        }
                    }
                } @else if board.rows.is_empty() {
                    p class="rmm-sheet p-4 text-base leading-6 text-app-text-muted" {
                        @if self.scope == Scope::Friends {
                            (t.s("board-empty-friends", "None of your friends is on this board yet."))
                        } @else {
                            (t.s("board-empty", "No one is on this board yet."))
                        }
                    }
                } @else {
                    (Self::list(&board.rows))
                }
                @if let Some(around) = &board.around {
                    section class="space-y-2" {
                        h2 class="text-sm leading-5 font-semibold text-app-text-muted" { (t.s("board-around", "Around you")) }
                        (Self::list(around))
                    }
                }
                @if let Some(done) = self.reported {
                    p role="status" class="text-sm leading-5 text-app-text" data-key="reported" { (done.words()) }
                }
                button type="button" data-do=(act(&app(Msg::Reload))) class=(TEXT_BUTTON) { (t.s("board-refresh", "Refresh")) }
            }
        }
    }
}

/// lucide `Flag`.
fn flag() -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="h-4 w-4"
            aria-hidden="true" {
            path d="M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528" {}
        }
    }
}

impl Screen for Daily {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        self.now = cx.clock;
        self.date = board_date(self.yesterday, self.now);
        self.read(cx);
        cx.get(SOCIAL, |answer| app(Msg::Social(answer)));
    }

    fn update(&mut self, msg: App, _shared: &mut Shared, cx: &mut Cx<App>) {
        let App::Daily(msg) = msg else { return };
        match msg {
            Msg::Loaded(scope, asked, answer) => {
                let at = &mut self.reads[scope as usize];
                if at.asked != asked {
                    return;
                }
                match answer.found::<Board>() {
                    Some(board) => at.board = Some(board),
                    // A failed re-read keeps what is shown.
                    None => at.failed = at.board.is_none(),
                }
            }
            Msg::Social(answer) => self.social = answer.found::<Social>().or(self.social),
            Msg::Saved(answer) => {
                self.saving = false;
                match answer.found::<Social>() {
                    Some(social) => self.social = Some(social),
                    None => self.switch_failed = true,
                }
                // Either way the board may have changed: every board is stale, and the one shown is read again.
                for read in &mut self.reads {
                    read.stale = true;
                }
                self.read(cx);
            }
            Msg::Scope(scope) => {
                self.scope = scope;
                let at = &self.reads[scope as usize];
                if at.asked == 0 || at.stale || at.failed {
                    self.read(cx);
                }
            }
            Msg::Reload => {
                self.reads[self.scope as usize].board = None;
                self.reported = None;
                self.read(cx);
            }
            Msg::ShowBoard(on) => self.set_switch(SocialBody { board: Some(on), friends: None }, cx),
            Msg::ShowFriends => self.set_switch(SocialBody { board: None, friends: Some(true) }, cx),
            Msg::Report(row) => {
                self.reported = None;
                self.report = Some(Report::new(row));
            }
            Msg::CloseReport => self.report = None,
            Msg::Reported(msg) => {
                if let Some(report) = &mut self.report
                    && let Some(done) = report.update(msg, cx, reported)
                {
                    self.report = None;
                    self.reported = Some(done);
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        (key.dialog && key.key == "Escape" && self.report.is_some()).then(|| app(Msg::CloseReport))
    }

    fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let read = &self.reads[self.scope as usize];
        let board = read.board.as_ref();
        let failed = board.is_none() && read.failed;
        let loading = board.is_none() && !failed;
        let title = if self.yesterday {
            t.s("board-title-yesterday", "Yesterday's board")
        } else {
            t.s("board-title-today", "Today's board")
        };
        let on = format!("{TEXT_BUTTON} text-app-text no-underline");
        let day = |yesterday: bool, href: &str, label: &str| {
            let current = self.yesterday == yesterday;
            html! {
                a href=(href) aria-current=[current.then_some("page")] class=(if current { on.as_str() } else { TEXT_BUTTON }) {
                    (label)
                }
            }
        };
        let body = html! {
            p class="text-base leading-6 text-app-text-muted" {
                (t.s("board-about", "Everyone's first Daily challenge run of the day, best score first. Faster reading breaks a tie."))
            }
            nav aria-label=(t.s("board-days", "Which day")) class="flex flex-wrap gap-x-5" {
                (day(false, "/rmhmusic/daily", t.s("board-today", "Today")))
                (day(true, "/rmhmusic/daily?day=yesterday", t.s("board-yesterday", "Yesterday")))
            }
            section class="rmm-sheet divide-y divide-app-border" {
                div class="flex min-h-16 items-center justify-between gap-4 px-4 py-3" {
                    div class="min-w-0" {
                        p role="status" class="min-h-6 text-base leading-6 text-app-text" {
                            @if let Some(board) = board {
                                // With the friends switch off the line is the Everyone board's.
                                (board_status_sentence(&board.me, self.yesterday, board.friends_off != Some(true) && self.scope == Scope::Friends))
                            }
                        }
                        p class="min-h-5 text-sm leading-5 text-app-text-muted" {
                            @if !self.yesterday {
                                (next_board_line(self.now))
                            } @else if board.is_some_and(|b| b.is_final) {
                                (t.s("board-final", "This board is final."))
                            }
                        }
                    }
                }
                div class="flex min-h-16 items-center justify-between gap-4 px-4 py-3" {
                    div class="min-w-0" {
                        label for="rmm-board-switch" class="text-sm leading-5 font-medium text-app-text" {
                            (t.s("social-board-label", "Show my Daily challenge scores on the board"))
                        }
                        p id="rmm-board-help" class="text-sm leading-5 text-app-text-muted" {
                            (t.s("social-board-help", "Signed-in learners see your name, picture and score. Off hides every day at once."))
                        }
                        @if self.switch_failed {
                            p role="status" class="text-sm leading-5 text-app-danger" {
                                (t.s("board-switch-failed", "Couldn't save. Try again."))
                            }
                        }
                    }
                    @let checked = self.social.is_some_and(|s| s.board);
                    (switch("rmm-board-switch", checked, self.social.is_none() || self.saving, "rmm-board-help", &app(Msg::ShowBoard(!checked))))
                }
            }
            (tabs(t.s("board-scope", "Whose scores"), "rmm-board", self.scope.id(), &[
                ("everyone", t.s("board-everyone", "Everyone"), app(Msg::Scope(Scope::Everyone))),
                ("friends", t.s("board-friends", "Friends"), app(Msg::Scope(Scope::Friends))),
            ]))
            @if loading {
                div data-key="loading" {
                    p role="status" class="sr-only" { (t.s("board-loading", "Loading the board…")) }
                    ol aria-hidden="true" class="rmm-sheet divide-y divide-app-border" {
                        @for _ in 0..10 {
                            li class="flex h-14 items-center gap-3 px-4" {
                                span class="h-4 w-6 rounded-app-sm bg-app-surface-hover" {}
                                span class="h-8 w-8 rounded-full bg-app-surface-hover" {}
                                span class="h-4 w-32 rounded-app-sm bg-app-surface-hover" {}
                            }
                        }
                    }
                }
            } @else if failed {
                div class="rmm-sheet space-y-2 p-4 arrive" data-key="failed" {
                    p class="text-app-text" { (t.s("board-failed", "Couldn't load the board.")) }
                    button type="button" data-do=(act(&app(Msg::Reload))) class=(TEXT_BUTTON) { (t.s("retry", "Try again")) }
                }
            } @else if let Some(board) = board {
                (self.board(board))
            }
            @if let Some(report) = &self.report {
                (report.view(reported, &app(Msg::CloseReport)))
            }
        };
        let back = t.s("board-back", "Back to sight reading");
        page(shared, Page { back: Some(("/rmhmusic/sprint", back)), busy: loading, ..Page::titled(title) }, body)
    }
}
