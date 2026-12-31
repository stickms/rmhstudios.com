//! `MenuScreen.tsx` with its leaderboard, `PatchnotesModal.tsx`, and the question co-op asks of a visitor
//! (`SignInRequiredDialog`).

use kit::data::{List, Text};
use kit::{Answer, Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::hud::clock;
use super::icons::icon;
use super::tables::{PatchCategory, PatchEntry, PatchVersion};
use super::{Altair, C, Msg, R, web};
use crate::render;

static PATCH_NOTES: List<PatchVersion> = kit::table!("patchNotes");

/// What the menu's keyboard walks.
pub const ITEMS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Gold,
    Xp,
    Survival,
    Kills,
    Time,
    CoopWins,
    CoopRevives,
}

impl Category {
    const ALL: [Self; 7] =
        [Self::Gold, Self::Xp, Self::Survival, Self::Kills, Self::Time, Self::CoopWins, Self::CoopRevives];

    fn word(self) -> &'static str {
        match self {
            Self::Gold => "gold",
            Self::Xp => "xp",
            Self::Survival => "survival",
            Self::Kills => "kills",
            Self::Time => "time",
            Self::CoopWins => "coop-wins",
            Self::CoopRevives => "coop-revives",
        }
    }
    fn coop(self) -> bool {
        matches!(self, Self::CoopWins | Self::CoopRevives)
    }
    fn label(self) -> (&'static str, &'static str) {
        let coop = use_t("altair-coop");
        match self {
            Self::Gold => ("Coins", "Gold"),
            Self::Xp => ("Sparkles", "XP"),
            Self::Survival => ("Clock", "Time"),
            Self::Kills => ("Crosshair", "Kills"),
            Self::Time => ("Trophy", "Best Run"),
            Self::CoopWins => ("Swords", coop.s("tab-coop-wins", "Co-op wins")),
            Self::CoopRevives => ("HeartPulse", coop.s("tab-coop-revives", "Revives")),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Row {
    username: String,
    best_time: f64,
    total_kills: f64,
    #[serde(rename = "totalXP")]
    total_xp: f64,
    total_gold: f64,
    total_time_survived: f64,
    games_played: f64,
    total_coop_wins: Option<f64>,
    total_revives_given: f64,
    total_coop_runs: f64,
}

#[derive(Clone, Copy, Deserialize)]
struct Place {
    place: f64,
    value: f64,
    runs: f64,
}

pub struct Board {
    category: Category,
    loading: bool,
    failed: bool,
    rows: Vec<Row>,
    place: Option<Place>,
}

/// `formatTime` of the leaderboard.
fn long(seconds: f64) -> String {
    let s = seconds.max(0.0) as i64;
    if s >= 3600 { format!("{}h {}m", s / 3600, s % 3600 / 60) } else { clock(seconds) }
}

fn value(row: &Row, category: Category) -> String {
    if let Some(wins) = row.total_coop_wins {
        return number(if category == Category::CoopRevives { row.total_revives_given } else { wins });
    }
    match category {
        Category::Gold => number(row.total_gold),
        Category::Xp => number(row.total_xp),
        Category::Survival => long(row.total_time_survived),
        Category::Kills => number(row.total_kills),
        Category::Time => long(row.best_time),
        Category::CoopWins | Category::CoopRevives => number(0.0),
    }
}

/// Behind a modal: a press on it closes.
fn scrim(class: &str) -> Html {
    html! { div class=(class) data-do=(act(&Msg::CloseModal)) aria-hidden="true" {} }
}

fn close_button() -> Html {
    let t = use_t(C);
    html! {
        button type="button" data-do=(act(&Msg::CloseModal)) aria-label=(t.s("close", "Close"))
            class="p-1.5 pointer-coarse:p-3.5 rounded-(--altair-radius-sm) text-(--altair-text-dim) hover:text-(--altair-text) hover:bg-(--altair-surface-hover) transition-colors" {
            (icon("X", 16, ""))
        }
    }
}

impl Altair {
    pub(super) fn open_board(&mut self, category: Category, cx: &mut Cx<Msg>) {
        self.board = Some(Board { category, loading: true, failed: false, rows: Vec::new(), place: None });
        cx.get(&["/api/altair/leaderboard?type=", category.word()].concat(), move |answer| {
            Msg::BoardLoaded(category, answer)
        });
    }

    pub(super) fn board_loaded(&mut self, category: Category, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(board) = self.board.as_mut().filter(|board| board.category == category) else { return };
        board.loading = false;
        match answer.found::<Vec<Row>>() {
            Some(rows) => board.rows = rows,
            None => board.failed = true,
        }
        // The member's own place, when they are outside the ten the co-op board lists.
        if category.coop() {
            cx.get(&["/api/altair/coop-place?type=", category.word()].concat(), move |answer| {
                Msg::PlaceLoaded(category, answer)
            });
        }
    }

    pub(super) fn place_loaded(&mut self, category: Category, answer: Answer) {
        if let Some(board) = self.board.as_mut().filter(|board| board.category == category) {
            board.place = answer.found();
        }
    }

    pub(super) fn codex_badge(&self) -> Html {
        let (found, total) = self.codex_progress();
        let pct = (found * 100 + total / 2).checked_div(total).unwrap_or(0);
        let words = use_t("f-worlds").with("codex-badge", "Codex {{pct}}%", &[("pct", &pct)]);
        html! { span class="ml-1 text-xs opacity-70" { (words) } }
    }

    pub(super) fn menu_view(&self) -> Html {
        if self.runs.is_some() {
            return self.runs_view();
        }
        let t = use_t(C);
        let button = |msg: Msg, at: usize, class: &str, name: &str, size: u32, words: &str, more: Html| {
            html! {
                button type="button" data-do=(act(&msg)) data-focused=[(self.focus == at).then_some("true")] class=(class) {
                    (icon(name, size, ""))
                    (words)
                    (more)
                }
            }
        };
        let ghost = "altair-btn altair-btn--ghost py-3";
        let coins = self.meta.coins() as i64;
        let coin_words = t.count("coins-count", "{{coins}} coin", "{{coins}} coins", coins);
        let coin_words = coin_words.replace("{{coins}}", &coins.to_string());
        let runs = self.meta.runs() as i64;
        html! {
            div class="altair-scan flex flex-col items-center justify-center flex-1 px-4 py-8" data-key="menu" {
                (render::backdrop())
                div class="text-center mb-12" {
                    h1 class="text-5xl sm:text-7xl md:text-8xl tracking-[0.12em] mb-3 pl-[0.12em]" {
                        span class="altair-glitch" data-text="ALTAIR" { "ALTAIR" }
                    }
                    p class="altair-label" { (t.s("signal-lost", "Fragmented memory · Echo detected")) }
                    @if self.meta.double_time_unlocked() {
                        div class="mt-3 inline-flex items-center gap-1 px-2 py-0.5 rounded-(--altair-radius) bg-(--altair-warning-dim) text-(--altair-warning) text-xs font-bold" {
                            (icon("Zap", 12, ""))
                            (t.s("double-time-unlocked", "Double Time Unlocked"))
                        }
                    }
                }
                div class="flex flex-col gap-2 w-full max-w-xs" {
                    (button(Msg::ClassSelect, 0, "altair-btn py-4 text-base", "Play", 18, t.s("play", "PLAY"), html! {}))
                    (button(Msg::Multiplayer, 1, "altair-btn py-3", "Users", 16, t.s("multiplayer", "MULTIPLAYER"), html! {}))
                    (button(Msg::Shop, 2, "altair-btn altair-btn--ghost px-4 py-3", "ShoppingBag", 16, t.s("meta-shop", "Meta Shop"), html! {
                        span class="ml-auto text-sm text-(--altair-amber) font-mono" { (coin_words) }
                    }))
                    (button(Msg::OpenSettings, 3, ghost, "Settings", 16, t.s("settings", "Settings"), html! {}))
                    (button(Msg::Leaderboard, 4, ghost, "Trophy", 16, t.s("leaderboard", "Leaderboard"), html! {}))
                    (button(Msg::Bestiary, 5, ghost, "Book", 16, t.s("bestiary", "Bestiary"), self.codex_badge()))
                    (button(Msg::Runs, 6, ghost, "History", 16, use_t("altair-runs").s("your-runs", "Your runs"), html! {}))
                    (button(Msg::PatchNotes, 7, ghost, "ScrollText", 16, t.s("patch-notes", "Patch Notes"), html! {}))
                    a href="/games" data-focused=[(self.focus == 8).then_some("true")] class=(ghost) {
                        (icon("LogOut", 16, ""))
                        (t.s("quit", "Quit"))
                    }
                }
                div class="mt-8 text-center altair-label" {
                    p { (t.with("runs-played", "Runs played: {{totalRuns}}", &[("totalRuns", &runs)])) }
                }
                @if let Some(board) = &self.board { (leaderboard(board)) }
                @if let Some(open) = &self.patch_notes { (patch_notes(open)) }
            }
        }
    }
}

fn leaderboard(board: &Board) -> Html {
    let t = use_t(C);
    let coop_t = use_t("altair-coop");
    let runs_words = |runs: f64| {
        let word = t.count("run-label", "run", "runs", runs as i64);
        format!("{} {word}", runs as i64)
    };
    let place = |place: &Place| {
        let said = number(place.place);
        let vars = [("place", &said as &dyn std::fmt::Display)];
        match web::ordinal(place.place).as_str() {
            "one" => coop_t.with("own-place-one", "You: {{place}}st", &vars),
            "two" => coop_t.with("own-place-two", "You: {{place}}nd", &vars),
            "few" => coop_t.with("own-place-few", "You: {{place}}rd", &vars),
            _ => coop_t.with("own-place-other", "You: {{place}}th", &vars),
        }
    };
    const RANKS: [&str; 3] = ["var(--altair-warning)", "#c0c0c0", "#cd7f32"];
    let refresh = t.s("refresh", "Refresh");
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center altair-overlay" data-key="leaderboard" {
            (scrim("absolute inset-0 bg-(--altair-hud-scrim)/60"))
            div class="altair-scan-surface bg-(--altair-surface) border border-(--altair-border) rounded-(--altair-radius-lg) w-full max-w-lg mx-4 altair-modal overflow-hidden max-h-[90dvh] overflow-y-auto"
                role="dialog" aria-modal="true" aria-label=(t.s("leaderboard", "Leaderboard")) {
                div class="flex items-center justify-between px-5 pt-5 pb-3" {
                    h2 class="text-xl font-bold text-(--altair-text) flex items-center gap-2" {
                        (icon("Trophy", 20, "text-(--altair-warning)"))
                        (t.s("leaderboard", "Leaderboard"))
                    }
                    div class="flex items-center gap-2" {
                        button type="button" data-do=(act(&Msg::Board(board.category))) aria-label=(refresh) title=(refresh)
                            class="p-1.5 pointer-coarse:p-3.5 rounded-(--altair-radius-sm) text-(--altair-text-dim) hover:text-(--altair-text) hover:bg-(--altair-surface-hover) transition-colors" {
                            (icon("RefreshCw", 16, if board.loading { "animate-spin" } else { "" }))
                        }
                        (close_button())
                    }
                }
                div class="flex flex-wrap gap-1 px-5 pb-3" {
                    @for category in Category::ALL {
                        @let (name, label) = category.label();
                        @let active = category == board.category;
                        button type="button" data-do=(act(&Msg::Board(category)))
                            aria-pressed=(if active { "true" } else { "false" })
                            class={
                                "flex-1 min-w-20 flex items-center justify-center gap-1.5 py-2 rounded-(--altair-radius) text-xs font-semibold transition-colors "
                                (if active {
                                    "bg-(--altair-accent) text-(--altair-accent-fg)"
                                } else {
                                    "bg-(--altair-bg) text-(--altair-text-muted) hover:bg-(--altair-surface-hover)"
                                })
                            } {
                            (icon(name, 13, ""))
                            (label)
                        }
                    }
                }
                div class="px-5 pb-5" {
                    @if board.failed {
                        p class="text-sm text-(--altair-danger) text-center py-6 arrive" role="alert" {
                            "Failed to load leaderboard"
                        }
                    } @else if board.loading {
                        div role="status" class="flex justify-center py-8" {
                            div aria-hidden="true"
                                class="animate-spin w-6 h-6 border-2 border-t-transparent rounded-full border-(--altair-accent)"
                                style="border-top-color:transparent" {}
                            span class="sr-only" { (t.s("runs-loading", "Loading…")) }
                        }
                    } @else if board.rows.is_empty() {
                        p class="text-sm text-(--altair-text-muted) text-center py-6 arrive" {
                            (t.s("no-entries-yet", "No entries yet. Play a game to get on the board!"))
                        }
                    } @else {
                        div class="space-y-1.5 arrive" {
                            @for (i, row) in board.rows.iter().enumerate() {
                                div class="flex items-center gap-3 px-3 py-2.5 rounded-(--altair-radius) bg-(--altair-bg) border border-(--altair-border)/50" {
                                    span class="w-6 text-center font-black text-sm"
                                        style=(["color:", RANKS.get(i).copied().unwrap_or("var(--altair-text-dim)")].concat()) {
                                        (i + 1)
                                    }
                                    span dir="auto" class="flex-1 text-sm font-semibold text-(--altair-text) truncate" { (row.username) }
                                    span class="text-sm font-bold text-(--altair-accent) tabular-nums" { (value(row, board.category)) }
                                    span class="text-xs text-(--altair-text-dim) w-10 text-right" {
                                        (runs_words(if row.total_coop_wins.is_some() { row.total_coop_runs } else { row.games_played }))
                                    }
                                }
                            }
                            @if let Some(own) = board.place.filter(|_| board.category.coop()) {
                                div data-testid="altair-own-place"
                                    class="flex items-center gap-3 px-3 py-2.5 rounded-(--altair-radius) bg-(--altair-bg) border border-(--altair-accent) arrive" {
                                    span class="flex-1 text-sm font-semibold text-(--altair-text) truncate" { (place(&own)) }
                                    span class="text-sm font-bold text-(--altair-accent) tabular-nums" { (number(own.value)) }
                                    span class="text-xs text-(--altair-text-dim) w-10 text-right" { (runs_words(own.runs)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn patch_notes(open: &[usize]) -> Html {
    let t = use_t(C);
    let title = t.s("patch-notes", "Patch Notes");
    // Each entry's place among all of them.
    let mut next = 0;
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center altair-overlay" data-key="patch-notes" {
            (scrim("absolute inset-0 bg-(--altair-hud-scrim)/60"))
            div class="altair-scan-surface bg-(--altair-surface) border border-(--altair-border) rounded-(--altair-radius-lg) w-full max-w-2xl mx-4 altair-modal overflow-hidden flex flex-col"
                style="max-height:min(85vh, 700px)" role="dialog" aria-modal="true" aria-label=(title) {
                div class="flex items-center justify-between px-5 pt-5 pb-3 shrink-0" {
                    h2 class="text-xl font-bold text-(--altair-text) flex items-center gap-2" {
                        (icon("ScrollText", 20, "text-(--altair-accent)"))
                        (title)
                    }
                    (close_button())
                }
                div class="overflow-y-auto px-5 pb-5 min-h-0 flex-1 altair-scrollbar" {
                    div class="space-y-6" {
                        @for (vi, patch) in PATCH_NOTES.iter().enumerate() {
                            div {
                                div class="flex items-center gap-3 mb-2" {
                                    span class="text-lg font-black text-(--altair-accent) tracking-wider" { (patch.version) }
                                    span class="text-sm font-semibold text-(--altair-text)" { (patch.title) }
                                }
                                p class="text-xs text-(--altair-text-muted) italic leading-relaxed mb-3" { (patch.summary) }
                                div class="space-y-4" {
                                    @for category in &patch.categories {
                                        div {
                                            div class="flex items-center gap-2 mb-2" {
                                                (super::icons::tinted(&category.icon, 14, "", Some(&["color:", &category.color].concat())))
                                                h3 class="text-sm font-bold text-(--altair-text)"
                                                    style=(["color:", &category.color].concat()) { (category.label) }
                                                div class="flex-1 h-px bg-(--altair-border)" {}
                                            }
                                            div class="space-y-1" {
                                                @for entry in &category.entries {
                                                    @let at = { next += 1; next - 1 };
                                                    @let expanded = open.contains(&at);
                                                    div {
                                                        button type="button"
                                                            data-do=[entry.detail.map(|_| act(&Msg::Note(at)))]
                                                            aria-expanded=[entry.detail.map(|_| if expanded { "true" } else { "false" })]
                                                            class={
                                                                "w-full text-left flex items-start gap-2 px-2.5 py-1.5 rounded-(--altair-radius-sm) text-xs leading-relaxed transition-colors "
                                                                (if entry.detail.is_some() { "hover:bg-(--altair-bg) cursor-pointer" } else { "cursor-default" })
                                                                (if expanded { " bg-(--altair-bg)" } else { "" })
                                                            } {
                                                            span class="mt-1 shrink-0 w-1.5 h-1.5 rounded-full"
                                                                style=(format!("background-color:{};opacity:0.6", category.color)) {}
                                                            span class="text-(--altair-text) flex-1" {
                                                                (entry.text)
                                                                @if entry.detail.is_some() && !expanded {
                                                                    span class="text-(--altair-text-dim) ml-1" { "..." }
                                                                }
                                                            }
                                                        }
                                                        @if let Some(detail) = entry.detail.filter(|_| expanded) {
                                                            div class="ml-6 px-2.5 pb-1.5 text-xs text-(--altair-text-muted) leading-relaxed" { (detail) }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                @if vi + 1 < PATCH_NOTES.len() { div class="mt-4 border-t border-(--altair-border)" {} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Co-op needs an account: asked here, so that a visitor keeps the game they are in.
pub fn sign_in() -> Html {
    let t = use_t("shared");
    let feature = use_t(R).s("multiplayer-feature", "Playing Altair with someone else");
    let title = t.s("sign-in-required-title", "This part needs an account");
    let english = "{{feature}} needs an account. Everything else here works signed out, and your progress on this device is kept either way.";
    html! {
        div data-key="sign-in" {
            (scrim("fixed inset-0 z-50 bg-(--altair-hud-scrim)/70"))
            div class="fixed left-1/2 top-1/2 z-50 w-[calc(100dvw-2rem)] max-w-sm -translate-x-1/2 -translate-y-1/2 p-5 outline-none"
                role="dialog" aria-modal="true" aria-label=(title)
                style="background:var(--altair-surface);color:var(--altair-text);border:1px solid var(--altair-border);border-radius:var(--altair-radius-lg);box-shadow:var(--altair-shadow)" {
                div class="flex items-center gap-2" {
                    (super::icons::tinted("LogIn", 16, "size-4 shrink-0", Some("color:var(--altair-accent)")))
                    h2 class="text-base font-semibold" { (title) }
                }
                p class="mt-2 text-sm leading-relaxed text-(--altair-text-muted)" {
                    (t.with("sign-in-required-feature", english, &[("feature", &feature)]))
                }
                div class="mt-4 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end" {
                    button type="button" data-do=(act(&Msg::CloseModal))
                        class="px-3 py-2 min-h-11 text-sm font-medium transition-colors bg-(--altair-surface-hover) rounded-(--altair-radius)" {
                        (t.s("sign-in-required-later", "Keep playing"))
                    }
                    a href="/login?callbackURL=%2Faltair"
                        class="px-3 py-2 min-h-11 text-center text-sm font-semibold transition-colors bg-(--altair-accent) text-(--altair-accent-fg) rounded-(--altair-radius)" {
                        (t.s("sign-in-required-go", "Sign in"))
                    }
                }
            }
        }
    }
}
