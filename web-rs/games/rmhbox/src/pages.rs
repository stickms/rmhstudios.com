//! The pages of lists: the leaderboard, the minigames, a minigame's history and a player's record
//! (`app/routes/rmhbox/minigames`, `PlayerStatsPage`, `LeaderboardPanel`, `MinigameLeaderboardModal`). What may be seen is
//! the API's to decide, as for the React pages.

use std::collections::BTreeMap;

use kit::cx::Answer;
use kit::json::{self, Raw};
use kit::{Cx, Html, T, html, number, use_t};
use rmhbox_rules::types::{LobbySettings, LobbyState, LobbyView, PlayerInfo};
use serde::{Deserialize, Serialize};

use crate::app::{App, Modal, Msg, Route};
use crate::icons::icon;
use crate::view::header::{Context, header};
use crate::view::{act, avatar, link};

const BOARD: &str = "/api/rmhbox/leaderboard";
const HISTORY: &str = "/api/rmhbox/history";
const STATS: &str = "/api/rmhbox/stats";
const LIMIT: u32 = 20;

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    rank: i64,
    user_id: String,
    user_name: String,
    avatar_url: Option<String>,
    value: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Board {
    entries: Vec<Entry>,
    user_rank: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Seat {
    user_id: String,
    user_name: String,
    rank: i64,
    score: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Match {
    id: String,
    started_at: String,
    duration_ms: f64,
    player_count: i64,
    players: Vec<Seat>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Matches {
    matches: Vec<Match>,
    total: u32,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Logged {
    game_log: Option<Raw>,
}

#[derive(Default, Deserialize)]
struct One {
    #[serde(rename = "match", default)]
    found: Logged,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Who {
    id: String,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Global {
    total_games_played: f64,
    total_wins: f64,
    total_play_time_ms: f64,
    current_win_streak: f64,
    best_win_streak: f64,
    win_rate: f64,
    favorite_minigame: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PerGame {
    games_played: f64,
    wins: f64,
    best_score: f64,
    average_rank: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Recent {
    match_id: String,
    minigame_id: String,
    rank: i64,
    score: f64,
    player_count: i64,
    played_at: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stats {
    access: String,
    player: Who,
    global: Option<Global>,
    minigames: BTreeMap<String, PerGame>,
    recent_matches: Vec<Recent>,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Date,
    Score,
    Rank,
    Duration,
}

#[derive(Serialize, Deserialize)]
pub enum PageMsg {
    Period(bool),
    Expand(String),
    Sort(Sort),
    Search(String),
    Turn(bool),
    #[serde(skip)]
    Panel(Answer),
    #[serde(skip)]
    Board(u32, Answer),
    #[serde(skip)]
    Matches(u32, Answer),
    #[serde(skip)]
    Log(String, Answer),
    #[serde(skip)]
    Stats(u32, Answer),
}

/// What each minigame's history lets be searched (`history-display-registrations.ts`), as the search field names them.
/// The list of matches carries no game log (`api/rmhbox/history`), so the React page's summaries, filters and searches
/// of a log never had one to read: the labels are what is seen of them.
fn searched(game: &str) -> &'static str {
    match game {
        "rhyme-time" => "root words, submissions",
        "undercover-agent" => "clues given, grid words",
        "category-crash" => "categories, answers",
        "wiki-race" => "articles visited, start/target",
        "minimalist-masterpiece" => "prompts",
        "emoji-cinema" => "movie titles, guesses, emoji sequences",
        "wit-war" => "prompts, answers",
        "fact-or-friction" => "questions, categories",
        "undercover-editor" => "story sentences, editors",
        "ranking-file" => "prompts, items",
        "identity-crisis" => "identity",
        "human-keyboard" => "target sentence",
        _ => "",
    }
}

/// A match's record, and the room its players make for `games::history`.
struct Log {
    log: Option<Raw>,
    room: LobbyView<Raw>,
}

#[derive(Default)]
pub struct Pages {
    /// What follows the address's `?`.
    pub query: String,
    /// Which request an answer is of: an older one is late.
    asked: u32,
    panel: Option<Vec<Entry>>,
    board_id: String,
    weekly: bool,
    board: Option<Board>,
    game: String,
    matches: Option<Matches>,
    offset: u32,
    expanded: Option<String>,
    logs: BTreeMap<String, Option<Log>>,
    sort: Sort,
    ascending: bool,
    search: String,
    stats: Option<Option<Stats>>,
}

fn msg(msg: PageMsg) -> String {
    act(Msg::Page(msg))
}

impl Pages {
    fn filter(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('=')).filter(|v| !v.is_empty())
    }

    pub fn panel(&mut self, cx: &mut Cx<Msg>) {
        cx.get(&format!("{BOARD}?period=all-time&metric=score&limit=10"), |a| Msg::Page(PageMsg::Panel(a)));
    }

    /// The hub's word for the landing page's board.
    pub fn leaderboard_heard(&mut self, data: &str) {
        if let Some(board) = json::read::<Board>(data) {
            self.panel = Some(board.entries);
        }
    }

    pub fn board(&mut self, id: String, weekly: bool, cx: &mut Cx<Msg>) {
        (self.board_id, self.weekly, self.board) = (id, weekly, None);
        self.asked += 1;
        let asked = self.asked;
        let period = if weekly { "weekly" } else { "all-time" };
        let path = format!("{BOARD}?minigame={}&period={period}&limit=20", self.board_id);
        cx.get(&path, move |a| Msg::Page(PageMsg::Board(asked, a)));
    }

    fn matches(&mut self, cx: &mut Cx<Msg>) {
        self.matches = None;
        self.asked += 1;
        let asked = self.asked;
        let mut path = format!("{HISTORY}?minigame={}&limit={LIMIT}&offset={}", self.game, self.offset);
        if let Some(player) = self.filter("player") {
            path.push_str("&userId=");
            path.push_str(player);
        }
        cx.get(&path, move |a| Msg::Page(PageMsg::Matches(asked, a)));
    }

    fn log(&self, id: &str, cx: &mut Cx<Msg>) {
        if !self.logs.contains_key(id) {
            let of = id.to_owned();
            cx.get(&format!("{HISTORY}?matchId={id}"), move |a| Msg::Page(PageMsg::Log(of, a)));
        }
    }

    pub fn enter(&mut self, route: &Route, cx: &mut Cx<Msg>) {
        match route {
            Route::History(id) => {
                (self.game, self.offset, self.search, self.sort, self.ascending) =
                    (id.clone(), 0, String::new(), Sort::Date, false);
                self.expanded = self.filter("match").map(str::to_owned);
                self.matches(cx);
                if let Some(id) = self.expanded.clone() {
                    self.log(&id, cx);
                }
            }
            Route::Player(id) => {
                self.stats = None;
                self.asked += 1;
                let asked = self.asked;
                cx.get(&format!("{STATS}?userId={id}"), move |a| Msg::Page(PageMsg::Stats(asked, a)));
            }
            _ => {}
        }
    }

    pub fn update(&mut self, msg: PageMsg, cx: &mut Cx<Msg>) {
        match msg {
            PageMsg::Period(weekly) => self.board(self.board_id.clone(), weekly, cx),
            PageMsg::Expand(id) => {
                if self.expanded.as_deref() == Some(id.as_str()) {
                    self.expanded = None;
                } else {
                    self.log(&id, cx);
                    self.expanded = Some(id);
                }
            }
            PageMsg::Sort(sort) => {
                if self.sort == sort {
                    self.ascending = !self.ascending;
                } else {
                    (self.sort, self.ascending) = (sort, sort != Sort::Date);
                }
            }
            PageMsg::Search(text) => self.search = text,
            PageMsg::Turn(on) => {
                self.offset = if on { self.offset.saturating_add(LIMIT) } else { self.offset.saturating_sub(LIMIT) };
                self.matches(cx);
            }
            PageMsg::Panel(answer) => self.panel = Some(answer.found::<Board>().unwrap_or_default().entries),
            PageMsg::Board(asked, answer) => {
                if asked == self.asked {
                    self.board = Some(answer.found().unwrap_or_default());
                }
            }
            PageMsg::Matches(asked, answer) => {
                if asked == self.asked {
                    self.matches = Some(answer.found().unwrap_or_default());
                }
            }
            PageMsg::Log(id, answer) => {
                let log = answer.found::<One>().and_then(|one| one.found.game_log);
                let seats =
                    self.matches.iter().flat_map(|m| &m.matches).find(|m| m.id == id).map_or(&[][..], |m| &m.players);
                let log = Log { log, room: room(seats) };
                self.logs.insert(id, Some(log));
            }
            PageMsg::Stats(asked, answer) => {
                if asked == self.asked {
                    self.stats = Some(answer.found());
                }
            }
        }
    }

    pub fn leaderboard_panel(&self, app: &App) -> Html {
        let t = &app.t;
        html! {
            section class="flex flex-col gap-3 rounded-app app-glass px-4 py-4 md:px-6 md:py-5" {
                h2 class="flex items-center gap-2 text-xl font-semibold" {
                    (icon("trophy", "h-5 w-5 text-app-accent")) (t.s("leaderboard", "Leaderboard"))
                }
                @if let Some(entries) = &self.panel {
                    @if entries.is_empty() {
                        p class="text-sm text-app-text-muted" { (t.s("no-entries", "No entries yet.")) }
                    } @else {
                        table class="w-full text-sm" {
                            thead {
                                tr class="text-app-text-muted" {
                                    th class="pb-2 pe-2 text-start font-medium" { "#" }
                                    th class="pb-2 pe-2 text-start font-medium" { (t.s("player", "Player")) }
                                    th class="pb-2 text-end font-medium" { (t.s("score", "Score")) }
                                }
                            }
                            tbody {
                                @for e in entries {
                                    tr data-key=(e.user_id) class="border-t border-app-border" {
                                        td class="py-2 pe-2 font-bold text-app-accent" { (e.rank) }
                                        td class="py-2 pe-2 text-app-text" {
                                            div class="flex items-center gap-2" {
                                                (avatar(e.avatar_url.as_deref(), &e.user_name, "h-6 w-6 text-xs"))
                                                span class="truncate" { (e.user_name) }
                                            }
                                        }
                                        td class="py-2 text-end font-mono text-app-text" { (number(e.value)) }
                                    }
                                }
                            }
                        }
                    }
                } @else {
                    p class="text-sm text-app-text-muted" { (t.s("loading", "Loading…")) }
                }
            }
        }
    }

    /// The inside of a minigame's leaderboard window.
    pub fn board_view(&self, app: &App) -> Html {
        let t = &app.t;
        let tab = |weekly: bool, said: &str| {
            html! {
                button type="button" data-do=(msg(PageMsg::Period(weekly))) aria-pressed=(if self.weekly == weekly { "true" } else { "false" })
                    class={ "min-h-11 flex-1 rounded-app-sm py-2 text-sm font-medium transition-colors " (if self.weekly == weekly { "bg-app-accent text-app-accent-fg" } else { "bg-app-surface-hover text-app-text-muted hover:text-app-text" }) } {
                    (said)
                }
            }
        };
        html! {
            div data-testid="minigame-leaderboard-modal" {
                div class="mb-4 flex gap-2" {
                    (tab(false, t.s("period-all-time", "All-Time")))
                    (tab(true, t.s("period-weekly", "Weekly")))
                }
                @if let Some(board) = &self.board {
                    @if board.entries.is_empty() {
                        p class="py-8 text-center text-sm text-app-text-muted" { (t.s("no-entries", "No entries yet.")) }
                    } @else {
                        table class="w-full text-sm" {
                            thead {
                                tr class="text-app-text-muted" {
                                    th class="pb-2 pe-2 text-start font-medium" { "#" }
                                    th class="pb-2 pe-2 text-start font-medium" { (t.s("col-player", "Player")) }
                                    th class="pb-2 text-end font-medium" { (t.s("col-score", "Score")) }
                                }
                            }
                            tbody {
                                @for e in &board.entries {
                                    tr data-key=(e.user_id) class="border-t border-app-border" {
                                        td class="py-1.5 pe-2 font-bold text-app-accent" { (e.rank) }
                                        td class="py-1.5 pe-2 text-app-text" { (e.user_name) }
                                        td class="py-1.5 text-end font-mono text-app-text" { (number(e.value)) }
                                    }
                                }
                            }
                        }
                    }
                    @if let Some(rank) = board.user_rank {
                        p class="mt-4 text-center text-sm text-app-text-muted" {
                            (t.s("your-rank", "Your Rank:")) " " span class="font-bold text-app-accent" { "#" (rank) }
                        }
                    }
                } @else {
                    p class="py-8 text-center text-sm text-app-text-muted" { (t.s("loading", "Loading…")) }
                }
            }
        }
    }

    pub fn view(&self, app: &App, route: &Route) -> Html {
        match route {
            Route::Minigames => minigames(app),
            Route::History(_) => self.history(app),
            Route::Player(_) => self.player(app),
            _ => html!(),
        }
    }

    fn history(&self, app: &App) -> Html {
        let t = app.t_r();
        let stats = app.t_stats();
        let title = rmhbox_rules::minigame(&self.game).map_or(self.game.as_str(), |g| g.display_name);
        let needle = self.search.to_lowercase();
        let mut shown: Vec<&Match> = self
            .matches
            .iter()
            .flat_map(|m| &m.matches)
            .filter(|m| {
                needle.is_empty()
                    || m.started_at.to_lowercase().contains(&needle)
                    || m.players.iter().any(|p| p.user_name.to_lowercase().contains(&needle))
            })
            .collect();
        let first = |m: &Match, rank: bool| {
            m.players.first().map_or(if rank { 99.0 } else { 0.0 }, |p| if rank { p.rank as f64 } else { p.score })
        };
        // One small sort, as the React list sorts its page of twenty.
        for i in 1..shown.len() {
            let mut j = i;
            while j > 0 {
                let (a, b) = (shown[j - 1], shown[j]);
                let order = match self.sort {
                    // ISO times sort as words.
                    Sort::Date => a.started_at.cmp(&b.started_at),
                    Sort::Duration => a.duration_ms.total_cmp(&b.duration_ms),
                    Sort::Score => first(a, false).total_cmp(&first(b, false)),
                    Sort::Rank => first(a, true).total_cmp(&first(b, true)),
                };
                let wrong = if self.ascending { order.is_gt() } else { order.is_lt() };
                if !wrong {
                    break;
                }
                shown.swap(j - 1, j);
                j -= 1;
            }
        }
        let total = self.matches.as_ref().map_or(0, |m| m.total);
        let sorts = [
            (Sort::Date, t.s("sort-date", "Date")),
            (Sort::Score, t.s("sort-score", "Score")),
            (Sort::Rank, t.s("sort-rank", "Rank")),
            (Sort::Duration, t.s("sort-duration", "Duration")),
        ];
        let page = "min-h-11 rounded-app-sm bg-app-surface-hover px-4 py-2 text-sm text-app-text-muted transition-colors hover:text-app-text disabled:cursor-not-allowed disabled:opacity-50";
        html! {
            div class="app-page" {
                (header(app, Context::Page { back: "/rmhbox/minigames", label: t.s("minigames", "Minigames") }, Some(title)))
                main class="mx-auto w-full max-w-4xl px-4 pt-4 pb-12 md:px-8 md:pt-8" {
                    @if self.filter("player").is_some() {
                        p class="mb-4 flex flex-wrap items-center gap-x-3 px-1 text-sm text-app-text-muted" {
                            span { (stats.s("player-filter", "Showing one player's matches.")) }
                            (link(&["/rmhbox/minigames/", &self.game, "/history"].concat(), "inline-flex min-h-11 items-center font-medium text-app-accent underline", html!((stats.s("player-filter-clear", "Show everyone")))))
                        }
                    }
                    div class="relative mb-4" {
                        (icon("search", "absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-app-text-muted"))
                        input type="text" aria-label=(t.s("field-search-history", "Search history")) value=(self.search) data-input=(msg(PageMsg::Search("$value".into())))
                            placeholder=(if searched(&self.game).is_empty() { t.s("search-games", "Search games...").into() } else { t.with("search-by-fields", "Search by {{fields}}, players...", &[("fields", &searched(&self.game))]) }) data-testid="history-search"
                            class="w-full rounded-app-sm border border-app-border bg-app-bg py-3 ps-10 pe-4 text-sm text-app-text placeholder:text-app-text-dim";
                    }
                    div class="mb-4 flex flex-wrap items-center gap-x-4 px-1" {
                        span class="text-xs text-app-text-muted" { (t.s("sort-by", "Sort by:")) }
                        @for (sort, said) in sorts {
                            button type="button" data-do=(msg(PageMsg::Sort(sort))) aria-pressed=(if self.sort == sort { "true" } else { "false" })
                                class={ "flex min-h-11 items-center gap-1 text-xs font-medium transition-colors " (if self.sort == sort { "text-app-accent" } else { "text-app-text-muted hover:text-app-text" }) } {
                                (said) (icon("arrow-up-down", "h-3 w-3"))
                            }
                        }
                    }
                    @if self.matches.is_none() {
                        p class="py-12 text-center text-sm text-app-text-muted" { (t.s("loading-history", "Loading history...")) }
                    } @else if shown.is_empty() {
                        p class="py-12 text-center text-sm text-app-text-muted" {
                            (if self.search.is_empty() { t.s("no-game-history", "No game history yet.") } else { t.s("no-matches-found", "No matches found.") })
                        }
                    } @else {
                        div class="space-y-2" {
                            @for m in shown { (self.match_row(app, t, m)) }
                        }
                    }
                    @if total > LIMIT {
                        div class="mt-6 flex items-center justify-center gap-4" {
                            button type="button" data-do=(msg(PageMsg::Turn(false))) disabled[self.offset == 0] class=(page) { (t.s("pagination-previous", "Previous")) }
                            span class="text-sm text-app-text-muted" {
                                (t.with("pagination-range", "{{from}}–{{to}} of {{total}}", &[("from", &(self.offset + 1)), ("to", &(self.offset + LIMIT).min(total)), ("total", &total)]))
                            }
                            button type="button" data-do=(msg(PageMsg::Turn(true))) disabled[self.offset + LIMIT >= total] class=(page) { (t.s("pagination-next", "Next")) }
                        }
                    }
                }
            }
        }
    }

    fn match_row(&self, app: &App, t: T, m: &Match) -> Html {
        let open = self.expanded.as_deref() == Some(m.id.as_str());
        let winner = m.players.iter().find(|p| p.rank == 1);
        let seconds = (m.duration_ms / 1000.0) as i64;
        let lasted = if seconds >= 60 { format!("{}m {}s", seconds / 60, seconds % 60) } else { format!("{seconds}s") };
        html! {
            div class="surface-card overflow-hidden rounded-app-sm" data-key=(m.id) data-testid={ "history-entry-" (m.id) } {
                button type="button" data-do=(msg(PageMsg::Expand(m.id.clone()))) aria-expanded=(if open { "true" } else { "false" })
                    class="flex w-full items-center gap-4 p-4 text-start transition-colors hover:bg-app-surface-hover" {
                    div class="min-w-0 flex-1" {
                        div class="flex flex-wrap items-center gap-3 text-sm" {
                            span class="text-app-text-muted" { (date_time(&m.started_at, true)) }
                            span class="text-app-text-muted" { "·" }
                            span class="text-app-text" { (t.count("player-count", "{{count}} player", "{{count}} players", m.player_count)) }
                            span class="text-app-text-muted" { "·" }
                            span class="text-app-text-muted" { (lasted) }
                        }
                        div class="mt-1 text-xs text-app-text-muted" {
                            (t.s("winner-label", "Winner:")) " "
                            span class="font-medium text-app-accent" { (winner.map_or(t.s("winner-none", "None"), |w| &w.user_name)) }
                        }
                    }
                    (icon(if open { "chevron-up" } else { "chevron-down" }, "h-4 w-4 shrink-0 text-app-text-muted"))
                }
                @if open {
                    div class="border-t border-app-border bg-app-bg p-4" {
                        @match self.logs.get(&m.id) {
                            Some(Some(Log { log: Some(log), room })) => {
                                @let detail = crate::games::history(&self.game, log, &crate::game::Seen { me: app.user.as_ref().map_or("", |u| &u.id), lobby: room, t: &app.t, timer: None });
                                // Not every game has a view of its past rounds.
                                @if detail.clone().into_string().is_empty() {
                                    p class="py-4 text-center text-sm text-app-text-muted" { (t.s("game-log-unavailable", "Game log not available.")) }
                                } @else {
                                    (detail)
                                }
                            }
                            Some(_) => p class="py-4 text-center text-sm text-app-text-muted" { (t.s("game-log-unavailable", "Game log not available.")) },
                            None => p class="py-4 text-center text-sm text-app-text-muted" { (t.s("loading-detail", "Loading details…")) },
                        }
                    }
                }
            }
        }
    }

    fn player(&self, app: &App) -> Html {
        let t = use_t("rmhbox-stats");
        let data = self.stats.as_ref().and_then(Option::as_ref);
        let title = data.map_or(t.s("title", "Player stats"), |d| &d.player.name);
        let back = "mt-4 inline-flex min-h-11 items-center text-sm font-medium text-app-accent underline";
        let body = match &self.stats {
            None => html! {
                div class="space-y-3" role="status" aria-live="polite" {
                    span class="sr-only" { (t.s("loading", "Loading stats")) }
                    div class="h-7 w-48 rounded-app-sm bg-app-surface-hover" {}
                    div class="h-4 w-full rounded-app-sm bg-app-surface-hover" {}
                    div class="h-4 w-full rounded-app-sm bg-app-surface-hover" {}
                    div class="h-4 w-2/3 rounded-app-sm bg-app-surface-hover" {}
                }
            },
            Some(None) => html! {
                div class="py-8" {
                    h2 class="text-lg font-semibold text-app-text" { (t.s("not-found-title", "Player not found")) }
                    p class="mt-1 text-sm text-app-text-muted" { (t.s("not-found-body-v2", "There is no RMH Box player at this address.")) }
                    (link("/rmhbox", back, html!((t.s("back-to-rmhbox-v2", "Back to RMH Box")))))
                }
            },
            Some(Some(data)) if data.access == "private" => html! {
                p class="py-8 text-sm text-app-text-muted" { (t.with("private", "{{name}} keeps their game activity private.", &[("name", &data.player.name)])) }
            },
            Some(Some(data)) => match data.global.as_ref().filter(|g| g.total_games_played > 0.0) {
                None => html! {
                    div class="py-8" {
                        h2 class="text-lg font-semibold text-app-text" { (t.s("empty-title-v2", "No RMH Box matches yet")) }
                        (link("/rmhbox", back, html!((t.s("start-lobby", "Start a lobby")))))
                    }
                },
                Some(global) => record(app, t, data, global),
            },
        };
        html! {
            div class="app-page" {
                (header(app, Context::Page { back: "/rmhbox", label: t.s("home", "Home") }, Some(title)))
                main class="mx-auto w-full max-w-4xl px-4 pt-4 pb-12 md:px-8 md:pt-8" { (body) }
            }
        }
    }
}

fn record(app: &App, t: T, data: &Stats, g: &Global) -> Html {
    let name = |id: &str| rmhbox_rules::minigame(id).map_or_else(|| id.to_owned(), |m| m.display_name.to_owned());
    let totals = [
        (t.s("stat-played", "Games played"), number(g.total_games_played)),
        (t.s("stat-wins", "Wins"), number(g.total_wins)),
        (
            t.s("stat-win-rate", "Win rate"),
            format!("{}%", kit::js::short(f64::from(kit::js::round(g.win_rate * 100.0)) / 100.0)),
        ),
        (t.s("stat-streak", "Current win streak"), number(g.current_win_streak)),
        (t.s("stat-best-streak", "Best win streak"), number(g.best_win_streak)),
        (t.s("stat-time", "Time played"), play_time(g.total_play_time_ms)),
        (
            t.s("stat-favorite", "Favourite minigame"),
            g.favorite_minigame.as_deref().map_or_else(|| t.s("none", "None yet").to_owned(), name),
        ),
    ];
    // Most played first, then the id.
    let mut rows: Vec<(&String, &PerGame)> = Vec::new();
    for row in &data.minigames {
        let at = rows.iter().position(|(_, s)| s.games_played < row.1.games_played).unwrap_or(rows.len());
        rows.insert(at, row);
    }
    let placing = |m: &Recent| {
        let (key, english): (&str, &'static str) = match ordinal(m.rank).as_str() {
            "one" => ("placing-one", "{{rank}}st of {{count}}"),
            "two" => ("placing-two", "{{rank}}nd of {{count}}"),
            "few" => ("placing-few", "{{rank}}rd of {{count}}"),
            _ => ("placing-other", "{{rank}}th of {{count}}"),
        };
        t.with(key, english, &[("rank", &m.rank), ("count", &m.player_count)])
    };
    let history = |game: &str, query: String| ["/rmhbox/minigames/", game, "/history?", &query].concat();
    let linked = "inline-flex min-h-11 items-center text-app-accent underline";
    let th = "py-2 pe-3 font-medium";
    html! {
        div class="space-y-8" {
            section aria-label=(t.s("totals-heading", "Totals")) {
                dl class="grid grid-cols-2 gap-x-6 sm:grid-cols-3" {
                    @for (label, value) in totals {
                        div class="border-b border-app-border py-3" {
                            dt class="text-xs text-app-text-muted" { (label) }
                            dd class="mt-0.5 text-lg font-semibold text-app-text" { (value) }
                        }
                    }
                }
            }
            @if data.access == "totals" {
                p class="text-sm text-app-text-muted" {
                    a href="/login" class="font-medium text-app-accent underline" { (t.s("sign-in-link", "Sign in")) }
                    " " (t.s("sign-in-rest", "to see their minigames and recent matches."))
                }
            } @else {
                section {
                    h2 class="mb-2 text-lg font-semibold text-app-text" { (t.s("minigames-heading", "Minigames")) }
                    div class="overflow-x-auto" {
                        table class="w-full text-sm" {
                            caption class="sr-only" { (t.s("minigames-caption", "Record in each minigame")) }
                            thead {
                                tr class="border-b border-app-border text-app-text-muted" {
                                    th scope="col" class={ (th) " text-start" } { (t.s("col-game", "Minigame")) }
                                    th scope="col" class={ (th) " text-end" } { (t.s("col-played", "Played")) }
                                    th scope="col" class={ (th) " text-end" } { (t.s("col-wins", "Wins")) }
                                    th scope="col" class={ (th) " text-end" } { (t.s("col-best", "Best score")) }
                                    th scope="col" class="py-2 text-end font-medium" { (t.s("col-average", "Average placing")) }
                                }
                            }
                            tbody {
                                @for (id, s) in rows {
                                    tr data-key=(id) class="border-b border-app-border" {
                                        th scope="row" class="py-2 pe-3 text-start font-medium" {
                                            (link(&history(id, format!("player={}", data.player.id)), linked, html!((name(id)))))
                                        }
                                        td class="py-2 pe-3 text-end font-mono" { (number(s.games_played)) }
                                        td class="py-2 pe-3 text-end font-mono" { (number(s.wins)) }
                                        td class="py-2 pe-3 text-end font-mono" { (number(s.best_score)) }
                                        td class="py-2 text-end font-mono" {
                                            (s.average_rank.map_or_else(|| "–".to_owned(), |r| kit::js::short(f64::from(kit::js::round(r * 10.0)) / 10.0)))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                section {
                    h2 class="mb-2 text-lg font-semibold text-app-text" { (t.s("recent-heading", "Recent matches")) }
                    div class="overflow-x-auto" {
                        table class="w-full text-sm" {
                            caption class="sr-only" { (t.s("recent-caption", "The most recent matches")) }
                            thead {
                                tr class="border-b border-app-border text-app-text-muted" {
                                    th scope="col" class={ (th) " text-start" } { (t.s("col-game", "Minigame")) }
                                    th scope="col" class={ (th) " text-start" } { (t.s("col-placing", "Placing")) }
                                    th scope="col" class={ (th) " text-end" } { (t.s("col-score", "Score")) }
                                    th scope="col" class="py-2 text-end font-medium" { (t.s("col-when", "When")) }
                                }
                            }
                            tbody {
                                @for m in &data.recent_matches {
                                    tr data-key=(m.match_id) class="border-b border-app-border" {
                                        th scope="row" class="py-2 pe-3 text-start font-medium" {
                                            (link(&history(&m.minigame_id, format!("player={}&match={}", data.player.id, m.match_id)), linked, html!((name(&m.minigame_id)))))
                                        }
                                        td class="py-2 pe-3" { (placing(m)) }
                                        td class="py-2 pe-3 text-end font-mono" { (number(m.score)) }
                                        td class="py-2 text-end text-app-text-muted" { (date_time(&m.played_at, false)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if app.user.as_ref().is_some_and(|u| u.id == data.player.id) {
                p class="text-sm text-app-text-muted" {
                    (t.s("privacy-line", "Who can see this page follows your game activity setting.")) " "
                    a href="/settings/privacy" class="font-medium text-app-accent underline" { (t.s("privacy-link", "Change it in privacy settings")) }
                }
            }
        }
    }
}

fn minigames(app: &App) -> Html {
    let t = app.t_r();
    let button = "flex min-h-11 flex-1 items-center justify-center gap-2 rounded-app-sm py-2 text-sm font-medium transition-colors";
    html! {
        div class="app-page" {
            (header(app, Context::Page { back: "/rmhbox", label: t.s("home", "Home") }, None))
            main class="mx-auto w-full max-w-4xl px-4 pt-4 pb-12 md:px-8 md:pt-8" {
                h2 class="mb-4 text-2xl font-bold text-app-text md:mb-6" { (t.s("minigames", "Minigames")) }
                div class="grid gap-4 sm:grid-cols-2 md:gap-6" {
                    @for game in rmhbox_rules::MINIGAMES {
                        div data-key=(game.id) class="surface-card flex flex-col rounded-app px-4 py-4 md:px-6 md:py-5" data-testid={ "minigame-card-" (game.id) } {
                            div class="mb-3 flex items-start gap-3" {
                                div class="flex size-10 shrink-0 items-center justify-center rounded-app-sm bg-app-accent/10" {
                                    (icon(game.icon, "h-5 w-5 text-app-accent"))
                                }
                                div class="min-w-0 flex-1" {
                                    h3 class="text-lg font-semibold text-app-text" { (game.display_name) }
                                    div class="mt-0.5 flex items-center gap-2" {
                                        span class={ "inline-block rounded-full px-2 py-0.5 text-xs font-medium " (match game.category {
                                            "word" => "bg-app-success/20 text-app-success",
                                            "trivia" => "bg-app-info/20 text-app-info",
                                            "action" => "bg-app-warning/20 text-app-warning",
                                            "creative" => "bg-app-rare/20 text-app-rare",
                                            _ => "",
                                        }) } { (game.category) }
                                        span class="text-xs text-app-text-muted" {
                                            (t.with("player-range", "{{minPlayers}}–{{maxPlayers}} players", &[("minPlayers", &game.min_players), ("maxPlayers", &game.max_players)]))
                                        }
                                    }
                                }
                            }
                            p class="mb-4 flex-1 text-sm text-app-text-muted" { (game.description) }
                            div class="flex gap-2" {
                                button type="button" data-do=(act(Msg::Open(Modal::Board(game.id.into())))) data-testid={ "leaderboard-btn-" (game.id) }
                                    class={ (button) " bg-app-surface-hover text-app-text-muted hover:bg-app-border hover:text-app-text" } {
                                    (icon("trophy", "h-4 w-4")) (t.s("leaderboard", "Leaderboard"))
                                }
                                a href={ "/rmhbox/minigames/" (game.id) "/history" } data-do=(act(Msg::Go(format!("/rmhbox/minigames/{}/history", game.id)))) data-testid={ "history-btn-" (game.id) }
                                    class={ (button) " bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" } {
                                    (icon("history", "h-4 w-4")) (t.s("history", "History"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A room of the players of a match, for the screens that ask one for names.
fn room(seats: &[Seat]) -> LobbyView<Raw> {
    LobbyView {
        lobby_id: String::new(),
        host_user_id: String::new(),
        state: LobbyState::Playing,
        settings: LobbySettings {
            is_public: false,
            max_players: 16,
            max_spectators: 0,
            allow_mid_game_join: false,
            allow_spectator_promotion: false,
            auto_start_threshold: None,
            game_duration_override: None,
        },
        players: seats
            .iter()
            .map(|s| PlayerInfo {
                user_id: s.user_id.clone(),
                user_name: s.user_name.clone(),
                avatar_url: None,
                is_connected: true,
                is_ready: true,
                is_away: false,
                score: s.score,
                round_score: 0.0,
                is_host: false,
            })
            .collect(),
        spectators: Vec::new(),
        current_game: None,
        selected_game: None,
        round_number: 0,
        chat: Vec::new(),
        my_role: "spectator".into(),
        my_user_id: String::new(),
        seq: 0,
        match_history: Vec::new(),
        timer: None,
    }
}

/// An ISO time as the reader's language writes it: with the year and the clock, or medium and short.
#[cfg(target_arch = "wasm32")]
fn date_time(iso: &str, short_month: bool) -> String {
    let options = js_sys::Object::new();
    let set = |key: &str, value: &str| {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    };
    if short_month {
        set("month", "short");
        set("day", "numeric");
        set("year", "numeric");
        set("hour", "2-digit");
        set("minute", "2-digit");
    } else {
        set("dateStyle", "medium");
        set("timeStyle", "short");
    }
    let date = js_sys::Date::new(&iso.into());
    date.to_locale_string(kit::words::language(), &options).into()
}

#[cfg(not(target_arch = "wasm32"))]
fn date_time(iso: &str, _: bool) -> String {
    iso.to_owned()
}

/// "3 hr 5 min" in the reader's language.
fn play_time(ms: f64) -> String {
    let minutes = (ms.max(0.0) / 60_000.0).floor() as i64;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, m) => unit(m, "minute"),
        (h, 0) => unit(h, "hour"),
        (h, m) => format!("{} {}", unit(h, "hour"), unit(m, "minute")),
    }
}

#[cfg(target_arch = "wasm32")]
fn unit(value: i64, unit: &str) -> String {
    let options = js_sys::Object::new();
    for (key, word) in [("style", "unit"), ("unit", unit), ("unitDisplay", "short")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &word.into());
    }
    let languages = js_sys::Array::of1(&kit::words::language().into());
    let format = js_sys::Intl::NumberFormat::new(&languages, &options).format();
    let said = format.call1(&options, &(value as f64).into()).ok().and_then(|v| v.as_string());
    said.unwrap_or_else(|| value.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn unit(value: i64, unit: &str) -> String {
    format!("{value} {}", if unit == "hour" { "hr" } else { "min" })
}

/// The ordinal plural category of a placing.
#[cfg(target_arch = "wasm32")]
fn ordinal(rank: i64) -> String {
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"type".into(), &"ordinal".into());
    let languages = js_sys::Array::of1(&kit::words::language().into());
    js_sys::Intl::PluralRules::new(&languages, &options).select(rank as f64).into()
}

#[cfg(not(target_arch = "wasm32"))]
fn ordinal(rank: i64) -> String {
    match (rank % 10, rank % 100) {
        (1, n) if n != 11 => "one",
        (2, n) if n != 12 => "two",
        (3, n) if n != 13 => "few",
        _ => "other",
    }
    .to_owned()
}
