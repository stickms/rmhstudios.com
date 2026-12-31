//! `/daily`: today's puzzles (`components/daily-puzzles/DailyPuzzlesHub.tsx`) and the Mutator and Connections tabs.

pub mod connections;
pub mod mutator;

use daily::icons::Icon;
use daily::leaderboard;
use daily::modes::{self, LIGHTS_OUT, MODES, Mode};
use daily::persist::{self, LightsOutDay, PuzzleResult, Store, shapes};
use daily::seed::{self, Day};
use daily::shell::{self, Summary};
use daily::stats::{self, DailyStats};
use kit::cx::Key;
use kit::{Answer, Cx, Game, Html, Start, act, html, number, use_t};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    All,
    Todo,
    Done,
}

/// The page's three sections, each an address of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Puzzles,
    Mutator,
    Connections,
}

impl Tab {
    fn address(self) -> &'static str {
        match self {
            Self::Puzzles => "/daily",
            Self::Mutator => "/daily?tab=mutator",
            Self::Connections => "/daily?tab=connections",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    Tick,
    Filter(Filter),
    Open(usize),
    Share,
    Copied(bool),
    Uncopy(u32),
    /// A mode's runs from the server: status and body.
    Synced(String, u16, String),
    /// Today's Lights Out from the server.
    Lights(u16, String),
    Stats(u16, String),
    Friends(u16, String),
    Mutator(u16, String),
    Grids(u16, String),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FriendsBody {
    modes: Vec<Summary>,
}

#[derive(Debug)]
pub struct Hub {
    signed_in: bool,
    tab: Tab,
    today: Day,
    clock: f64,
    store: Store,
    /// Lights Out's own save of today, and its history.
    lights: Option<LightsOutDay>,
    history: Vec<LightsOutDay>,
    server: Option<DailyStats>,
    friends: Vec<Summary>,
    mutator: mutator::State,
    grids: connections::State,
    /// The shape of the grid lists this device last saw.
    shape: Option<String>,
    filter: Filter,
    /// Whether the last copy worked, while it is said.
    copied: Option<bool>,
    copies: u32,
}

/// What one mode says for today: nothing, or its result in the badge (`readStatus`).
#[derive(Debug, PartialEq)]
pub enum Status {
    Open,
    Dnf,
    Done(String),
}

fn moves(value: Option<f64>) -> String {
    value.map_or_else(|| "undefined".to_owned(), leaderboard::whole)
}

impl Hub {
    pub fn status(&self, mode: &str) -> Status {
        let date = self.today.key();
        if mode == LIGHTS_OUT {
            if let Some(save) = &self.lights {
                return if save.dnf { Status::Dnf } else { Status::Done(moves(save.moves)) };
            }
            return match self.store.result(mode, &date) {
                None => Status::Open,
                Some(r) => {
                    let shape = shapes::LightsOut::read(&r.result_json);
                    if shape.dnf { Status::Dnf } else { Status::Done(moves(Some(shape.moves.unwrap_or(r.score)))) }
                }
            };
        }
        self.store.result(mode, &date).map_or(Status::Open, |r| Status::Done(leaderboard::whole(r.score)))
    }

    fn done(&self, mode: &str) -> bool {
        self.status(mode) != Status::Open
    }

    pub fn solved(&self) -> usize {
        MODES.iter().filter(|m| self.done(m.id)).count()
    }

    pub fn points(&self) -> f64 {
        let date = self.today.key();
        let runs = MODES.iter().filter(|m| m.id != LIGHTS_OUT).filter_map(|m| self.store.result(m.id, &date));
        runs.map(|r: PuzzleResult| r.score).sum()
    }

    fn lights_days(&self) -> Vec<String> {
        let mut days: Vec<String> = self.store.completed(LIGHTS_OUT).into_iter().map(|(date, _)| date).collect();
        days.extend(self.history.iter().map(|day| day.date_key.clone()));
        days.sort_unstable();
        days.dedup();
        days
    }

    /// The days in a row with anything done, on the server's word for a member.
    pub fn streak(&self) -> u32 {
        if let Some(server) = &self.server {
            return server.current_streak;
        }
        let mut days = self.lights_days();
        for mode in MODES.iter().filter(|m| m.id != LIGHTS_OUT) {
            days.extend(self.store.completed(mode.id).into_iter().map(|(date, _)| date));
        }
        stats::streaks(days.iter().map(String::as_str), self.today).0
    }

    pub fn all_time(&self) -> usize {
        if let Some(server) = &self.server {
            return server.total_solves as usize;
        }
        let others = MODES.iter().filter(|m| m.id != LIGHTS_OUT).map(|m| self.store.completed(m.id).len());
        others.sum::<usize>() + self.lights_days().len()
    }

    /// What `Share today` copies.
    pub fn share_text(&self) -> String {
        let row: Vec<String> =
            MODES.iter().map(|m| [m.emoji, if self.done(m.id) { "✅" } else { "⬜" }].concat()).collect();
        let (streak, points) = (self.streak(), self.points());
        let bonus: Vec<String> = [
            (streak > 0).then(|| ["🔥 ", &streak.to_string()].concat()),
            (points > 0.0).then(|| ["🏆 ", &leaderboard::whole(points), " pts"].concat()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let head = [
            "🧩 RMH Daily Puzzles #",
            &self.today.puzzle_number().to_string(),
            " — ",
            &self.solved().to_string(),
            "/",
            &MODES.len().to_string(),
        ]
        .concat();
        [
            head,
            String::new(),
            row.join(" "),
            bonus.join(" · "),
            String::new(),
            "https://rmhstudios.com/daily".to_owned(),
        ]
        .join("\n")
    }

    /// The device's stores as they are now: another tab, or the way back to this page, may have written.
    fn reread(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            let kept = kit::browser::kept;
            self.store.refresh();
            self.lights = persist::lights_out_save_in(kept(persist::LIGHTS_OUT_SAVE_KEY), &self.today.key());
            self.history = persist::lights_out_history_in(kept(persist::LIGHTS_OUT_HISTORY_KEY));
        }
    }
}

impl Game for Hub {
    const ID: &'static str = "daily-puzzles";
    const NAME: &'static str = "Daily Puzzles";
    type Msg = Msg;

    fn cover() -> Html {
        shell::page(
            true,
            html! {
                div aria-hidden="true" class="flex flex-col gap-4 sm:gap-6" {
                    div class="h-10 rounded-site-sm bg-site-bg-subtle" {}
                    div class="mx-auto h-28 w-56 max-w-full rounded-site-sm bg-site-bg-subtle" {}
                    div class="grid grid-cols-2 gap-3 sm:grid-cols-4" {
                        @for _ in 0..4 { div class="h-[4.25rem] rounded-site-sm bg-site-bg-subtle" {} }
                    }
                }
            },
        )
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let today = seed::today(cx.clock);
        let date = today.key();
        let signed_in = start.user.is_some();
        let tab = match start.query("tab") {
            Some("mutator") => Tab::Mutator,
            Some("connections") => Tab::Connections,
            _ => Tab::Puzzles,
        };
        if tab == Tab::Connections {
            cx.get(connections::PATH, |a| Msg::Grids(a.status, a.text));
        } else if tab == Tab::Mutator {
            cx.get(mutator::PATH, |a| Msg::Mutator(a.status, a.text));
        } else if signed_in {
            for mode in MODES.iter().filter(|m| m.id != LIGHTS_OUT) {
                let id = mode.id;
                cx.get(&persist::results_path(id), move |a| Msg::Synced(id.to_owned(), a.status, a.text));
            }
            cx.get(&persist::result_path(LIGHTS_OUT, &date), |a| Msg::Lights(a.status, a.text));
            cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
            cx.get(&["/api/daily-puzzles/following/summary?date=", &date].concat(), |a| Msg::Friends(a.status, a.text));
        }
        cx.later(1000.0, Msg::Tick);
        Self {
            signed_in,
            tab,
            today,
            clock: cx.clock,
            store: Store::load(start),
            lights: persist::lights_out_save(start, &date),
            history: persist::lights_out_history(start),
            server: None,
            friends: Vec::new(),
            mutator: mutator::State::Loading,
            grids: connections::State::Loading,
            shape: start.read(connections::SHAPE_KEY),
            filter: Filter::All,
            copied: None,
            copies: 0,
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Tick => {
                self.clock = cx.clock;
                // A tab left open past the drop is drawn anew for the new puzzle.
                if seed::today(cx.clock) != self.today {
                    cx.go(self.tab.address());
                    return;
                }
                self.reread();
                cx.later(1000.0, Msg::Tick);
            }
            Msg::Filter(filter) => self.filter = filter,
            Msg::Open(i) => {
                if let Some(mode) = MODES.get(i) {
                    cx.go(&["/daily/", mode.id].concat());
                }
            }
            Msg::Share => {
                let text = self.share_text();
                cx.copy(&text, Msg::Copied);
            }
            Msg::Copied(ok) => {
                self.copied = Some(ok);
                self.copies += 1;
                cx.later(3000.0, Msg::Uncopy(self.copies));
            }
            Msg::Uncopy(n) => {
                if n == self.copies {
                    self.copied = None;
                }
            }
            Msg::Synced(mode, status, text) => self.store.sync(cx, &mode, &Answer { status, text }),
            Msg::Lights(status, text) => {
                if let Some((raw, _)) = persist::server_result(&Answer { status, text }) {
                    self.store.keep(cx, LIGHTS_OUT, &[(self.today.key(), raw)]);
                }
            }
            Msg::Stats(status, text) => self.server = Answer { status, text }.found(),
            Msg::Friends(status, text) => {
                self.friends = Answer { status, text }.found::<FriendsBody>().unwrap_or_default().modes;
            }
            Msg::Mutator(status, text) => self.mutator = mutator::State::heard(&Answer { status, text }),
            Msg::Grids(status, text) => {
                self.grids = connections::State::heard(&Answer { status, text });
                if let connections::State::Found(lists) = &self.grids {
                    let shape = lists.shape();
                    if self.shape.as_ref() != Some(&shape) {
                        cx.store(connections::SHAPE_KEY, &shape);
                        self.shape = Some(shape);
                    }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let n: usize = key.key.parse().ok()?;
        (self.tab == Tab::Puzzles && !key.dialog && (1..=MODES.len()).contains(&n)).then(|| Msg::Open(n - 1))
    }

    fn view(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        shell::page(
            true,
            html! {
                div class="relative flex flex-col gap-4 sm:gap-6" {
                    @if self.tab == Tab::Puzzles { (aurora()) }
                    (self.sections())
                    @match self.tab {
                        Tab::Puzzles => (self.puzzles()),
                        Tab::Mutator => {
                            div {
                                h1 class="t-title mb-2 text-site-text" { (t.s("daily-mutator-heading", "Daily mutator")) }
                                (mutator::view(&self.mutator, self.signed_in, self.clock))
                            }
                        }
                        Tab::Connections => {
                            div {
                                h1 class="t-title mb-2 text-site-text" { (t.s("daily-connections-heading", "Connections grids")) }
                                (connections::view(&self.grids, self.signed_in, self.shape.as_deref()))
                            }
                        }
                    }
                }
            },
        )
    }
}

/// The segmented strip of a full-screen app (`components/ui/tabs.tsx`).
fn strip(label: &str, tabs: Html) -> Html {
    html! {
        div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-fit="equal" data-tab-appearance="thumb"
                class="relative w-full min-w-0 p-1" {
                (tabs)
            }
        }
    }
}

fn tab_class(on: bool) -> &'static str {
    if on {
        "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap pointer-coarse:min-h-11 text-[color:var(--app-text,var(--site-text))]"
    } else {
        "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap pointer-coarse:min-h-11 text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]"
    }
}

fn thumb(on: bool) -> Html {
    html! {
        @if on {
            span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
            }
        }
    }
}

/// Soft colour behind the hub. It stands still.
fn aurora() -> Html {
    const BLOBS: [(usize, &str); 3] = [
        (2, "left-[-8%] top-[2%] h-72 w-72"),
        (4, "right-[-6%] top-[18%] h-80 w-80"),
        (1, "left-[24%] top-[40%] h-64 w-64"),
    ];
    html! {
        div aria-hidden="true" class="pointer-events-none absolute inset-0 -z-10 overflow-hidden" {
            @for (mode, class) in BLOBS {
                div class={ "absolute rounded-full blur-3xl " (class) }
                    style={ "background:color-mix(in srgb, " (MODES[mode].accent) " 14%, transparent)" } {}
            }
        }
    }
}

const LIST_CHECKS: &str = r#"<path d="M13 5h8"></path><path d="M13 12h8"></path><path d="M13 19h8"></path><path d="m3 17 2 2 4-4"></path><path d="m3 7 2 2 4-4"></path>"#;
const FLAME: &str =
    r#"<path d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"></path>"#;
const STAR: &str = r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"></path>"#;
const CHART: &str = r#"<path d="M3 3v16a2 2 0 0 0 2 2h16"></path><path d="M18 17V9"></path><path d="M13 17V5"></path><path d="M8 17v-3"></path>"#;
const LOG_OUT: &str = r#"<path d="m16 17 5-5-5-5"></path><path d="M21 12H9"></path><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>"#;

fn drawing(body: &'static str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor"
            stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(class) aria-hidden="true" {
            (maud::Html::from_already_escaped_const(body))
        }
    }
}

fn tile(icon: Html, label: &str, value: &str, highlight: bool) -> Html {
    html! {
        div class={ "surface-card flex flex-col gap-1 rounded-site border px-4 py-3 " (if highlight { "border-site-accent/50" } else { "border-transparent" }) } {
            div class="flex items-center gap-2 text-site-text-muted" {
                span class=(if highlight { "text-site-accent" } else { "" }) { (icon) }
                span class="text-xs font-medium" { (label) }
            }
            div class="text-2xl font-bold tabular-nums text-site-text" { (value) }
        }
    }
}

/// `Monday, December 30`, in the page's language.
fn date_label(day: Day) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        for (name, value) in [("weekday", "long"), ("month", "long"), ("day", "numeric"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        }
        let at = js_sys::Date::new(&((day.number() * 86_400_000 + 43_200_000) as f64).into());
        at.to_locale_date_string(kit::words::language(), &options).into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    day.key()
}

fn countdown(ms: f64) -> String {
    let total = (ms / 1000.0).max(0.0) as i64;
    let two = |n: i64| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [two(total / 3600), two(total % 3600 / 60), two(total % 60)].join(":")
}

impl Hub {
    /// The strip of the page's three sections. Each is an address of its own.
    fn sections(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let tabs = [
            (Tab::Puzzles, t.s("daily-tab-puzzles", "Puzzles")),
            (Tab::Mutator, t.s("daily-tab-mutator", "Mutator")),
            (Tab::Connections, t.s("daily-tab-connections", "Connections")),
        ];
        strip(
            t.s("daily-sections-label", "Daily sections"),
            html! {
                @for (tab, label) in tabs {
                    @let on = tab == self.tab;
                    a href=(tab.address()) role="tab" aria-selected=(if on { "true" } else { "false" }) aria-current=[on.then_some("page")]
                        data-tab-active=(if on { "true" } else { "false" }) class={ (tab_class(on)) " min-h-10 px-4.5 py-2.5 text-sm" } {
                        (thumb(on))
                        span class="liquid-tabs__label relative z-1" { (label) }
                    }
                }
            },
        )
    }

    fn puzzles(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let solved = self.solved();
        let all_done = solved == MODES.len();
        let (streak, all) = (self.streak(), MODES.len().to_string());
        let number_of = self.today.puzzle_number().to_string();
        let filters = [
            (Filter::All, t.s("filter-all", "All"), MODES.len()),
            (Filter::Todo, t.s("filter-todo", "To do"), MODES.len() - solved),
            (Filter::Done, t.s("filter-done", "Done"), solved),
        ];
        let shown: Vec<(usize, &'static Mode)> = MODES
            .iter()
            .enumerate()
            .filter(|(_, m)| match self.filter {
                Filter::All => true,
                Filter::Todo => !self.done(m.id),
                Filter::Done => self.done(m.id),
            })
            .collect();
        let progress = t.s("todays-progress", "Today's progress");
        html! {
            div class="flex flex-col gap-4 sm:gap-6" {
                header class="flex flex-col items-center gap-2 text-center" {
                    p class="inline-flex items-center gap-2 text-sm font-semibold text-site-accent" {
                        (Icon::Sparkles.draw("size-4 shrink-0"))
                        (t.s("daily-puzzles-title", "Daily Puzzles"))
                    }
                    h1 class="text-3xl font-bold tracking-tight text-site-text sm:text-4xl" { (t.s("hub-headline", "Today's Puzzles")) }
                    p class="text-sm text-site-text-muted" {
                        (date_label(self.today)) " · " (t.with("puzzle-number", "Puzzle #{{n}}", &[("n", &number_of)]))
                    }
                    div class="surface-card inline-flex items-center gap-2 rounded-full px-4 py-2 text-sm" {
                        (Icon::Clock.draw("size-4 shrink-0 text-site-accent"))
                        span class="text-site-text-muted" { (t.s("next-drop-in", "Next drop in")) }
                        span class="font-mono font-semibold tabular-nums text-site-text" {
                            (countdown(seed::ms_to_next_midnight(self.clock)))
                        }
                    }
                }
                section class="grid grid-cols-2 gap-3 sm:grid-cols-4" aria-label=(progress) {
                    (tile(drawing(LIST_CHECKS, "size-4"), t.s("stat-solved-today", "Solved today"), &[&solved.to_string(), "/", &all].concat(), all_done))
                    (tile(Icon::Trophy.draw("size-4"), t.s("stat-points-today", "Points today"), &number(self.points()), false))
                    (tile(drawing(FLAME, if streak > 0 { "size-4 text-site-warning" } else { "size-4" }), t.s("stat-streak", "Day streak"), &number(streak.into()), streak >= 3))
                    (tile(drawing(STAR, "size-4"), t.s("stat-all-time", "All-time solves"), &number(self.all_time() as f64), false))
                }
                div role="progressbar" aria-valuemin="0" aria-valuemax=(all) aria-valuenow=(solved) aria-label=(progress)
                    class="h-2 overflow-hidden rounded-full bg-site-surface" {
                    div class="h-full w-full origin-left rounded-full bg-site-accent rtl:origin-right"
                        style={ "transform:scaleX(" (kit::js::short(solved as f64 / MODES.len() as f64)) ")" } {}
                }
                div class="flex flex-wrap items-center justify-between gap-3" {
                    (strip(t.s("filter-label", "Filter puzzles"), html! {
                        @for (filter, label, count) in filters {
                            @let on = filter == self.filter;
                            button type="button" role="tab" aria-selected=(if on { "true" } else { "false" })
                                data-do=(act(&Msg::Filter(filter))) data-tab-active=(if on { "true" } else { "false" })
                                class={ (tab_class(on)) " min-h-9 px-3.5 py-2 text-xs" } {
                                (thumb(on))
                                span class="liquid-tabs__label relative z-1" { (label) }
                                span class="relative z-1 text-xs tabular-nums opacity-70" { (count) }
                            }
                        }
                    }))
                    div class="flex flex-wrap items-center gap-2" {
                        (shell::button(&act(&Msg::Share), "sm", "", solved == 0, html! {
                            (Icon::Share.draw("size-4 shrink-0"))
                            (t.s("share-today", "Share today"))
                        }))
                        a href="/daily/stats" class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::SMALL) } {
                            (drawing(CHART, "size-4 shrink-0"))
                            (use_t("daily-stats").s("statistics", "Statistics"))
                        }
                        a href="/games" class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::SMALL) } {
                            (drawing(LOG_OUT, "size-4 shrink-0 rtl:-scale-x-100"))
                            (t.s("quit", "Quit"))
                        }
                    }
                }
                p role="status" class=(if self.copied.is_some() { "text-center text-sm text-site-text" } else { "sr-only" }) {
                    @match self.copied {
                        Some(true) => (t.s("copied", "Copied!")),
                        Some(false) => (t.s("copy-failed", "Could not copy to clipboard.")),
                        None => {}
                    }
                }
                @if all_done {
                    div class="flex items-center justify-center gap-2 rounded-site border border-site-success/40 bg-site-success/10 px-4 py-3 text-center text-sm font-medium text-site-text" {
                        (Icon::CircleCheck.draw("size-5 shrink-0 text-site-success"))
                        (t.s("all-cleared", "🎉 All puzzles cleared today — nice!"))
                    }
                }
                section class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3" {
                    @for (i, mode) in &shown { (self.card(*i, mode)) }
                }
                @if shown.is_empty() {
                    p class="text-center text-sm text-site-text-muted" {
                        @if self.filter == Filter::Done {
                            (t.s("none-done-yet", "Nothing solved yet — pick a puzzle to start."))
                        } @else {
                            (t.s("all-done-filter", "All caught up! Every puzzle is solved."))
                        }
                    }
                }
                p class="text-center text-xs text-site-text-muted" {
                    (t.s("hub-footer", "New puzzles every day at midnight EST — same for everyone worldwide."))
                }
            }
        }
    }

    fn card(&self, i: usize, mode: &'static Mode) -> Html {
        let t = use_t("c-daily-puzzles");
        let status = self.status(mode.id);
        let done = status != Status::Open;
        let (title, play) = (modes::desk_title(t, mode), t.s("play", "Play"));
        let call = if done { t.s("view-results-short", "View") } else { play };
        let friends = self.friends.iter().find(|f| f.game_mode == mode.id);
        let summary = ["friends-", mode.id].concat();
        let unit = if mode.id == LIGHTS_OUT { t.s("moves-suffix", "moves") } else { t.s("pts-suffix", "pts") };
        html! {
            a data-key=(mode.id) href={ "/daily/" (mode.id) } aria-label={ (title) " — " (call) }
                aria-describedby=[friends.map(|_| summary.as_str())]
                class="surface-card surface-press group relative flex h-full w-full flex-col gap-2 overflow-hidden rounded-site px-4 py-4 text-start" {
                span aria-hidden="true" class="absolute inset-x-0 top-0 h-1 opacity-70 group-hover:opacity-100"
                    style={ "background:linear-gradient(90deg, transparent, " (mode.accent) ", transparent)" } {}
                div class="flex items-start justify-between gap-2" {
                    span class="text-4xl" aria-hidden="true" { (mode.emoji) }
                    @if done {
                        span data-slot="badge" data-variant="success"
                            class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border border-site-success px-1.5 py-px text-caption font-medium whitespace-nowrap text-site-success" {
                            (Icon::CircleCheck.draw("size-3 shrink-0"))
                            @match &status {
                                Status::Done(value) => { (value) " " (unit) }
                                _ => "DNF",
                            }
                        }
                    } @else {
                        span aria-hidden="true" class="rounded-site-sm border border-site-border px-2 py-0.5 font-mono text-xs text-site-text-muted" { (i + 1) }
                    }
                }
                h3 class="text-lg font-bold text-site-text" { (title) }
                p class="flex-1 text-sm text-site-text-muted" { (modes::desk_description(t, mode)) }
                @if let Some(friends) = friends { (summary_line(friends, &summary)) }
                span class="mt-2 inline-flex items-center gap-2 text-sm font-semibold text-site-text" {
                    (call)
                    span style={ "color:" (mode.accent) } { (Icon::ArrowRight.draw("size-4 shrink-0 rtl:-scale-x-100")) }
                }
            }
        }
    }
}

/// `FollowingSummaryLine`.
fn summary_line(s: &Summary, id: &str) -> Html {
    let t = use_t("daily-following");
    html! {
        span id=(id) class="flex flex-col gap-0.5 text-xs text-site-text-muted" {
            span {
                @if s.finished > 0 {
                    (t.count("summary-finished", "{{count}} friend finished", "{{count}} friends finished", s.finished.into()))
                } @else {
                    (t.s("summary-none", "No friends have finished yet"))
                }
                @if let Some(best) = &s.best {
                    " · " (t.s("summary-best", "Best")) " " bdi { (best.display_name) } " "
                    (leaderboard::result_text(t, &s.game_mode, best.score, best.moves, false, best.time_seconds))
                }
            }
            @if let Some(you) = &s.you {
                span {
                    (t.s("summary-you", "You")) " "
                    (leaderboard::result_text(t, &s.game_mode, you.score, you.moves, you.dnf, you.time_seconds))
                }
            }
        }
    }
}

kit::page!(Hub);
