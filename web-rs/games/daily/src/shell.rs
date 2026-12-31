//! The one grammar every daily puzzle speaks (`components/daily-puzzles/PuzzleShell.tsx`, `PuzzleLoading.tsx`,
//! `PastPuzzlesSection.tsx`), and [`Daily`], the page a fetched puzzle stands in.
//!
//! The drawing functions take what a press sends as text ([`kit::act`] of the page's own message), so a page with a
//! game of its own (Lights Out, GlobeSet) uses them as they are.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::marker::PhantomData;

use kit::cx::Key;
use kit::json::{self, Raw};
use kit::{Answer, Cx, Game, Html, Start, act, html, use_t};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::icons::Icon;
use crate::leaderboard::{self, Board, Run};
use crate::persist::{self, LightsOutDay, Obj, PuzzleResult, ScoreBody, Store, shapes};
use crate::report::{self, Report};
use crate::seed::{self, Day};
use crate::stats::{self, DailyStats};

// ── Buttons (`components/ui/button.tsx`) ────────────────────────────────────────────────────────────────────────────

pub const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45";
/// Variants.
pub const DEFAULT: &str = "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle";
pub const GHOST: &str = "border-transparent text-site-text hover:bg-site-bg-subtle";
pub const PRIMARY: &str = "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88";
/// Sizes.
pub const SMALL: &str = "h-9 gap-1.5 border-transparent px-4 pointer-coarse:h-11 has-[>svg]:px-3";
pub const MEDIUM: &str = "h-9 gap-2 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
pub const ICON: &str = "size-9 gap-2 pointer-coarse:size-11";

/// A button of the default kind; `size` is `default`, `sm` or `lg`.
pub fn button(press: &str, size: &str, extra: &str, disabled: bool, children: Html) -> Html {
    let size_class = if size == "sm" { "gap-1.5" } else { "gap-2" };
    html! {
        button type="button" data-slot="button" data-variant="default" data-size=(size) data-do=(press) disabled[disabled]
            class={ (BUTTON) " " (DEFAULT) " h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3 " (size_class) " " (extra) } {
            (children)
        }
    }
}

/// A link that looks like one.
pub fn button_link(href: &str, size: &str, class: &str, children: Html) -> Html {
    html! {
        a data-slot="button" data-variant="default" data-size=(size) href=(href)
            class={ (BUTTON) " " (DEFAULT) " " (MEDIUM) " " (class) } { (children) }
    }
}

// ── Tones ───────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Danger,
    Warning,
    Accent,
    Neutral,
}

impl Tone {
    pub fn text(self) -> &'static str {
        match self {
            Self::Success => "text-site-success",
            Self::Danger => "text-site-danger",
            Self::Warning => "text-site-warning",
            Self::Accent => "text-site-accent",
            Self::Neutral => "text-site-text",
        }
    }
    pub fn tint(self) -> &'static str {
        match self {
            Self::Success => "border-site-success/40 bg-site-success/10",
            Self::Danger => "border-site-danger/40 bg-site-danger/10",
            Self::Warning => "border-site-warning/40 bg-site-warning/10",
            Self::Accent => "border-site-accent/40 bg-site-accent/10",
            Self::Neutral => "border-site-border bg-site-surface",
        }
    }
    fn rim(self) -> &'static str {
        match self {
            Self::Success => "border-site-success/40",
            Self::Danger => "border-site-danger/40",
            Self::Warning => "border-site-warning/40",
            Self::Accent => "border-site-accent/40",
            Self::Neutral => "border-site-border",
        }
    }
}

// ── The column and its head ─────────────────────────────────────────────────────────────────────────────────────────

/// The document's ground and scroll (`app/routes/daily.tsx`) and the puzzle column (`PuzzlePage`). `wide` is for a
/// board that wants the room.
pub fn page(wide: bool, children: Html) -> Html {
    html! {
        div class="app-page bg-site-bg text-site-text" {
            div class={ "mx-auto w-full px-4 pt-[calc(1rem+var(--safe-top))] pb-12 " (if wide { "max-w-5xl" } else { "max-w-2xl" }) } {
                (children)
            }
        }
    }
}

pub fn back_link() -> Html {
    let t = use_t("c-daily-puzzles");
    html! {
        a data-slot="button" data-variant="ghost" data-size="sm" href="/daily"
            class={ (BUTTON) " border-transparent hover:bg-site-bg-subtle " (SMALL) " -ms-2 mb-3 text-site-text-muted" } {
            (Icon::ArrowLeft.draw("size-4 shrink-0"))
            (t.s("back-to-daily-puzzles", "Back to Daily Puzzles"))
        }
    }
}

/// Back link and the centred title block. `icon` is decoration; `children` sits under the subtitle.
pub fn header(icon: Option<Html>, title: &str, subtitle: Option<Html>, children: Html) -> Html {
    html! {
        (back_link())
        header class="mb-6 flex flex-col items-center gap-2 text-center" {
            h1 class="flex items-center justify-center gap-2 text-3xl font-bold tracking-tight text-site-text sm:text-4xl" {
                @if let Some(icon) = icon {
                    span aria-hidden="true" class="inline-flex shrink-0 items-center text-site-accent [&_svg]:size-7 sm:[&_svg]:size-8" { (icon) }
                }
                (title)
            }
            @if let Some(subtitle) = subtitle { p class="text-sm text-site-text-muted" { (subtitle) } }
            (children)
        }
    }
}

/// The instruction callout.
pub fn notice(tone: Tone, title: Option<&str>, children: Option<Html>) -> Html {
    html! {
        div role="note" class={ "rounded-site-sm border px-4 py-3 text-center " (tone.tint()) } {
            @if let Some(title) = title { p class={ "text-sm font-semibold " (tone.text()) } { (title) } }
            @if let Some(children) = children {
                div class={ "text-xs text-site-text-muted " (if title.is_some() { "mt-1" } else { "" }) } { (children) }
            }
        }
    }
}

// ── The result ──────────────────────────────────────────────────────────────────────────────────────────────────────

pub struct Stat {
    pub icon: Option<Html>,
    pub value: Html,
    pub label: Cow<'static, str>,
    pub tone: Tone,
}

impl Stat {
    pub fn new(value: Html, label: impl Into<Cow<'static, str>>) -> Self {
        Self { icon: None, value, label: label.into(), tone: Tone::Neutral }
    }
    #[must_use]
    pub fn icon(mut self, icon: Html) -> Self {
        self.icon = Some(icon);
        self
    }
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

pub fn result_card(tone: Tone, emoji: Option<Html>, title: &str, description: Option<Html>, stats: Vec<Stat>) -> Html {
    html! {
        section class={ "surface-panel flex flex-col items-center gap-4 rounded-site border px-4 py-5 text-center sm:px-6 " (tone.rim()) } {
            div class="flex flex-col items-center gap-1" {
                @if let Some(emoji) = emoji { div aria-hidden="true" class="text-3xl" { (emoji) } }
                h2 class={ "text-2xl font-bold " (tone.text()) } { (title) }
                @if let Some(description) = description { p class="text-sm text-site-text-muted" { (description) } }
            }
            @if !stats.is_empty() {
                dl class="flex w-full flex-wrap items-start justify-center gap-x-8 gap-y-4 border-t border-site-border pt-4" {
                    @for s in stats {
                        div class="flex min-w-16 flex-col items-center gap-1" {
                            @if let Some(icon) = s.icon { span aria-hidden="true" class="text-site-text-muted [&_svg]:size-5" { (icon) } }
                            dd class={ "order-2 text-2xl font-bold tabular-nums " (s.tone.text()) } { (s.value) }
                            dt class="order-3 text-xs text-site-text-muted" { (s.label) }
                        }
                    }
                }
            }
        }
    }
}

/// A detail card under the result.
pub fn section(icon: Option<Html>, title: Option<&str>, children: Html) -> Html {
    html! {
        section class="surface-card flex flex-col gap-3 rounded-site px-4 py-4" {
            @if let Some(title) = title {
                h3 class="site-section-label flex items-center gap-2" {
                    @if let Some(icon) = icon { span aria-hidden="true" class="inline-flex text-site-text-muted [&_svg]:size-4" { (icon) } }
                    (title)
                }
            }
            (children)
        }
    }
}

pub fn stack(children: Html) -> Html {
    html! { div class="mt-6 flex flex-col gap-3" { (children) } }
}

pub fn footnote(text: &str) -> Html {
    html! { p class="text-center text-xs text-site-text-muted" { (text) } }
}

/// A score saved with nothing to replay (another device): the score and the time only.
pub fn played_elsewhere(score: f64, seconds: Option<f64>) -> Html {
    let t = use_t("c-daily-puzzles");
    let mut stats = vec![Stat::new(html! { (leaderboard::whole(score)) }, t.s("points", "points")).tone(Tone::Warning)];
    if let Some(s) = seconds.filter(|s| *s > 0.0) {
        stats.push(Stat::new(html! { (crate::share::clock(s as i64)) }, t.s("time", "time")));
    }
    stack(result_card(
        Tone::Neutral,
        None,
        t.s("played-elsewhere", "Played on another device"),
        Some(
            html! { (t.s("played-elsewhere-detail", "Your score for this puzzle was saved, but not your answers. Only the score and time are shown.")) },
        ),
        stats,
    ))
}

// ── The share row ───────────────────────────────────────────────────────────────────────────────────────────────────

/// The state of a copy button: the check for two seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Copying {
    pub copied: bool,
    n: u32,
}

impl Copying {
    pub const BACK_MS: f64 = 2000.0;

    /// The clipboard answered: whether to send the message that turns it back, and which.
    pub fn done(&mut self, ok: bool) -> Option<u32> {
        if !ok {
            return None;
        }
        self.copied = true;
        self.n += 1;
        Some(self.n)
    }

    pub fn back(&mut self, n: u32) {
        if n == self.n {
            self.copied = false;
        }
    }
}

pub struct ShareRow<'a> {
    /// What the share button sends.
    pub copy: &'a str,
    pub copied: bool,
    pub label: Option<&'a str>,
    pub disabled: bool,
    /// The mode's id and streak, above the row.
    pub streak: Option<(&'a str, u32)>,
    /// Under the row: the report's button.
    pub under: Option<Html>,
}

pub fn share_row(row: ShareRow) -> Html {
    let t = use_t("c-daily-puzzles");
    let ui = use_t("c-ui");
    let ShareRow { copy, copied, label, disabled, streak, under } = row;
    let buttons = html! {
        div class="flex flex-wrap items-center justify-center gap-2" {
            button type="button" data-slot="button" data-variant="default" data-size="sm" data-do=(copy) disabled[disabled]
                class={ (BUTTON) " " (DEFAULT) " h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3" } {
                @if copied { (Icon::Check.draw("size-4 shrink-0 text-site-success")) } @else { (Icon::Share.draw("size-4 shrink-0")) }
                span {
                    @if copied { (ui.s("copied", "Copied")) } @else { (label.unwrap_or_else(|| t.s("share-result", "Share Result"))) }
                }
                span class="sr-only" role="status" aria-live="polite" { @if copied { (ui.s("copied", "Copied")) } }
            }
            (button_link("/daily", "default", "", html! {
                (Icon::ArrowLeft.draw("size-4 shrink-0"))
                (t.s("all-puzzles", "All Puzzles"))
            }))
        }
    };
    let Some((mode, streak)) = streak else { return buttons };
    html! {
        div class="flex flex-col items-center gap-3" {
            (stats::streak_note(mode, streak))
            (buttons)
            @if let Some(under) = under { (under) }
        }
    }
}

// ── Loading ─────────────────────────────────────────────────────────────────────────────────────────────────────────

/// The puzzle's own head over the board's place.
pub fn loading(title: &str, emoji: &str) -> Html {
    let t = use_t("c-daily-puzzles");
    header_loading(Some(html! { (emoji) }), title, t.s("loading-puzzle", "Preparing today's puzzle…"))
}

fn header_loading(icon: Option<Html>, title: &str, label: &str) -> Html {
    html! {
        (header(icon, title, None, html! {
            div data-slot="skeleton-text" aria-hidden="true" class="w-full" {
                div class="t-body flex h-[1lh] items-center justify-center text-sm" {
                    div data-slot="skeleton" class="h-[0.72em] w-28 max-w-full rounded-site-sm bg-site-bg-subtle" {}
                }
            }
        }))
        div role="status" aria-label=(label) {
            div data-slot="skeleton" aria-hidden="true" class="min-h-100 w-full rounded-site-sm bg-site-bg-subtle" {}
        }
    }
}

// ── Past puzzles (`PastPuzzlesSection.tsx`) ─────────────────────────────────────────────────────────────────────────

/// The days before `today` a page offers.
pub const PAST_DAYS: i64 = 14;

/// What a viewer's friends did on the day being looked at.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    pub game_mode: String,
    pub finished: u32,
    pub best: Option<leaderboard::Entry>,
    pub you: Option<leaderboard::Entry>,
}

fn summary_line(s: &Summary) -> Html {
    let t = use_t("daily-following");
    html! {
        span class="flex flex-col gap-0.5 text-xs text-site-text-muted" {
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

struct Past<'a> {
    today: Day,
    selected: Day,
    open: bool,
    completed: &'a [(String, PuzzleResult)],
    summary: Option<&'a Summary>,
}

fn past_section(past: &Past, toggle: &str, pick: &dyn Fn(Day) -> String) -> Html {
    let t = use_t("c-daily-puzzles");
    let is_today = past.selected == past.today;
    html! {
        div data-key="past" class="mt-6 flex flex-col gap-3" {
            @if !is_today {
                div class="text-center" {
                    (button(&pick(past.today), "sm", "", false, html! {
                        (Icon::ArrowLeft.draw("size-4 shrink-0"))
                        (t.s("back-to-todays-puzzle", "Back to today's puzzle"))
                    }))
                }
                @if let Some(summary) = past.summary { p class="text-center" { (summary_line(summary)) } }
            }
            button type="button" data-slot="button" data-variant="default" data-do=(toggle)
                aria-expanded=(if past.open { "true" } else { "false" })
                class={ (BUTTON) " " (DEFAULT) " " (MEDIUM) " w-full" } {
                (Icon::Calendar.draw("size-4 shrink-0"))
                (t.s("past-puzzles", "Past Puzzles"))
                @if past.open { (Icon::ChevronUp.draw("size-4 shrink-0")) } @else { (Icon::ChevronDown.draw("size-4 shrink-0")) }
            }
            @if past.open {
                div class="overflow-hidden" {
                    ul class="surface-card flex flex-col gap-2 rounded-site p-4" {
                        @for i in 1..=PAST_DAYS {
                            @let day = past.today.add(-i);
                            @let key = day.key();
                            @let result = past.completed.iter().find(|(date, _)| *date == key).map(|(_, r)| r);
                            li class="flex items-center justify-between gap-3 rounded-site-sm bg-site-bg-subtle px-3 py-2" {
                                div class="flex items-center gap-3" {
                                    span class="font-mono text-sm text-site-text-muted" { (key) }
                                    @if result.is_some() { (Icon::CircleCheck.draw("size-4 shrink-0 text-site-success")) }
                                }
                                @if let Some(result) = result {
                                    span class="font-mono text-sm font-semibold text-site-text" {
                                        (t.count("score-pts", "{{score}} pt", "{{score}} pts", result.score as i64)
                                            .replace("{{score}}", &leaderboard::whole(result.score)))
                                    }
                                } @else {
                                    (button(&pick(day), "sm", "", false, html! {
                                        (Icon::Play.draw("size-4 shrink-0"))
                                        (t.s("play", "Play"))
                                    }))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ── The page a fetched puzzle stands in ─────────────────────────────────────────────────────────────────────────────

/// One puzzle of a mode, as it is played.
pub trait Puzzle: Sized + 'static {
    /// The mode's id, which names it in the store and at the server.
    const MODE: &'static str;
    const NAME: &'static str;
    const EMOJI: &'static str;
    /// Whether a half-played board is kept (`rmh-outcast-progress:<date>`).
    const PROGRESS: bool = false;
    type Msg: Serialize + DeserializeOwned + 'static;

    /// The server's puzzle (its `puzzle` object as written), or the built-in one for the day when there is none or it
    /// cannot be read.
    fn new(day: Day, data: Option<&str>) -> Self;
    /// Shows a saved run. False when there is nothing in it this page takes.
    fn restore(&mut self, result: &PuzzleResult) -> bool;
    /// A half-played board.
    fn resume(&mut self, _saved: shapes::Outcast) {}
    fn update(&mut self, msg: Self::Msg, on: &mut On<Self::Msg>);
    fn view(&self, page: &Page) -> Html;
    /// The finished run, for the board and the score.
    fn run(&self) -> Option<Run>;
    /// What the share button copies.
    fn share(&self) -> String;
}

/// What a message to a puzzle may do.
pub struct On<'a, M> {
    /// For the clock and what else a message does.
    pub cx: &'a mut Cx<Msg<M>>,
    pub date: &'a str,
    signed_in: bool,
    store: &'a mut Store,
    progress: &'a mut BTreeMap<String, shapes::Outcast>,
}

impl<M: 'static> On<'_, M> {
    /// `saveResultWithSync`.
    pub fn finish(&mut self, mode: &str, score: f64, seconds: Option<f64>, result: &impl Serialize) {
        let run = PuzzleResult::now(self.cx, self.date, score, seconds, result);
        self.store.finish(self.cx, mode, self.date, &run, self.signed_in, Msg::Posted);
    }

    pub fn later(&mut self, ms: f64, msg: M) {
        self.cx.later(ms, Msg::Own(msg));
    }

    /// Keeps a half-played board, or forgets it.
    pub fn progress(&mut self, saved: Option<shapes::Outcast>) {
        let key = persist::outcast_progress_key(self.date);
        match saved {
            Some(saved) => {
                self.cx.store_json(&key, &saved);
                self.progress.insert(self.date.to_owned(), saved);
            }
            None => {
                self.cx.forget(&key);
                self.progress.remove(self.date);
            }
        }
    }
}

/// What a puzzle's view is drawn with.
pub struct Page<'a> {
    pub day: Day,
    pub date: &'a str,
    pub today: bool,
    mode: &'static str,
    copied: bool,
    streak: u32,
    report: &'a Report,
    signed_in: bool,
}

impl Page<'_> {
    pub fn number(&self) -> i64 {
        self.day.puzzle_number()
    }

    /// `PuzzleShareRow` with the mode's streak, and the report's button for a member.
    pub fn share_row(&self, label: Option<&str>) -> Html {
        let under =
            (self.signed_in && report::reportable(self.mode)).then(|| self.report.entry(&|m| act(&Wire::Report(m))));
        share_row(ShareRow {
            copy: &act(&Wire::Copy),
            copied: self.copied,
            label,
            disabled: false,
            streak: Some((self.mode, self.streak)),
            under,
        })
    }
}

/// What a press on the page's own elements sends; a puzzle's is [`own`].
type Wire = Msg<()>;

/// The value of `data-do` for a puzzle's message.
pub fn own<M: Serialize>(msg: &M) -> String {
    #[derive(Serialize)]
    enum Wrap<'a, M> {
        Own(&'a M),
    }
    json::write(&Wrap::Own(msg)).unwrap_or_default()
}

#[derive(Serialize, Deserialize)]
pub enum Msg<M> {
    Own(M),
    /// The puzzle of a date came.
    Loaded(String, u16, String),
    /// It took too long.
    Slow(String),
    /// The member's saved run of a date.
    Saved(String, u16, String),
    /// The score was sent; with what, to send once more.
    Posted(u16, ScoreBody),
    Repost(ScoreBody),
    Reposted(u16),
    Copy,
    Copied(bool),
    Uncopy(u32),
    Board(leaderboard::Msg),
    Report(report::Msg),
    History,
    Pick(String),
    Synced(String, u16, String),
    Summary(String, u16, String),
    Stats(u16, String),
}

pub struct Daily<P: Puzzle> {
    today: Day,
    day: Day,
    date: String,
    signed_in: bool,
    store: Store,
    lights: Vec<LightsOutDay>,
    progress: BTreeMap<String, shapes::Outcast>,
    puzzle: Option<P>,
    board: Board,
    report: Report,
    copying: Copying,
    history: bool,
    summary: Option<Summary>,
    server_streak: u32,
    asked_stats: bool,
    mode: PhantomData<P>,
}

fn board_wrap<M>(msg: leaderboard::Msg) -> Msg<M> {
    Msg::Board(msg)
}

fn report_wrap<M>(msg: report::Msg) -> Msg<M> {
    Msg::Report(msg)
}

impl<P: Puzzle> Daily<P> {
    pub fn puzzle(&self) -> Option<&P> {
        self.puzzle.as_ref()
    }

    pub fn date(&self) -> &str {
        &self.date
    }

    fn open(&mut self, day: Day, cx: &mut Cx<Msg<P::Msg>>) {
        self.day = day;
        self.date = day.key();
        self.puzzle = None;
        self.summary = None;
        self.board.close();
        self.copying = Copying::default();
        self.asked_stats = false;
        self.report.about(P::MODE, &self.date);
        let path = ["/api/daily-puzzles/puzzle?gameMode=", P::MODE, "&date=", &self.date].concat();
        let date = self.date.clone();
        cx.get(&path, move |a| Msg::Loaded(date, a.status, a.text));
        // A stalled connection must not leave the puzzle on its loading screen.
        cx.later(12_000.0, Msg::Slow(self.date.clone()));
        if self.signed_in {
            let date = self.date.clone();
            cx.get(&persist::results_path(P::MODE), move |a| Msg::Synced(date, a.status, a.text));
            if day != self.today {
                let date = self.date.clone();
                let path = ["/api/daily-puzzles/following/summary?date=", &date].concat();
                cx.get(&path, move |a| Msg::Summary(date, a.status, a.text));
            }
        }
    }

    fn ready(&mut self, data: Option<&str>, cx: &mut Cx<Msg<P::Msg>>) {
        let mut puzzle = P::new(self.day, data);
        self.store.refresh();
        let kept = self.store.result(P::MODE, &self.date);
        match &kept {
            Some(result) => {
                puzzle.restore(result);
            }
            None => {
                if let Some(saved) = self.progress.get(&self.date) {
                    puzzle.resume(saved.clone());
                }
                if self.signed_in {
                    let date = self.date.clone();
                    let path = persist::result_path(P::MODE, &date);
                    cx.get(&path, move |a| Msg::Saved(date, a.status, a.text));
                }
            }
        }
        self.puzzle = Some(puzzle);
    }

    /// After every message: a run that is finished opens the board and asks for the streak.
    fn settle(&mut self, cx: &mut Cx<Msg<P::Msg>>) {
        let Some(mut run) = self.puzzle.as_ref().and_then(Puzzle::run) else { return };
        run.mode = P::MODE.to_owned();
        run.date.clone_from(&self.date);
        if self.day == self.today {
            self.board.open(cx, board_wrap, run);
        }
        if self.signed_in && !self.asked_stats {
            self.asked_stats = true;
            cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
        }
    }

    fn take(&mut self, msg: Msg<P::Msg>, cx: &mut Cx<Msg<P::Msg>>) {
        match msg {
            Msg::Own(msg) => {
                if let Some(puzzle) = &mut self.puzzle {
                    let mut on = On {
                        cx,
                        date: &self.date,
                        signed_in: self.signed_in,
                        store: &mut self.store,
                        progress: &mut self.progress,
                    };
                    puzzle.update(msg, &mut on);
                }
            }
            Msg::Loaded(date, status, text) => {
                if date == self.date && self.puzzle.is_none() {
                    let answer = Answer { status, text };
                    let data = if answer.ok() { Obj::read(&answer.text) } else { None };
                    let data = data.and_then(|body| body.get("puzzle").cloned()).filter(|p| p.0.trim() != "null");
                    self.ready(data.as_ref().map(|d| d.0.as_str()), cx);
                }
            }
            Msg::Slow(date) => {
                if date == self.date && self.puzzle.is_none() {
                    self.ready(None, cx);
                }
            }
            Msg::Saved(date, status, text) => {
                if date != self.date {
                    return;
                }
                let Some((raw, result)) = persist::server_result(&Answer { status, text }) else { return };
                if self.puzzle.as_mut().is_some_and(|p| p.restore(&result)) {
                    self.store.keep(cx, P::MODE, &[(date, raw)]);
                }
            }
            Msg::Posted(status, body) => {
                if persist::worth_retry(status) {
                    cx.later(persist::RETRY_MS, Msg::Repost(body));
                }
            }
            Msg::Repost(body) => persist::post(cx, &body, Msg::Reposted),
            Msg::Reposted(_) => {}
            Msg::Copy => {
                if let Some(puzzle) = &self.puzzle {
                    cx.copy(&puzzle.share(), Msg::Copied);
                }
            }
            Msg::Copied(ok) => {
                if let Some(n) = self.copying.done(ok) {
                    cx.later(Copying::BACK_MS, Msg::Uncopy(n));
                }
            }
            Msg::Uncopy(n) => self.copying.back(n),
            Msg::Board(msg) => self.board.update(msg, cx, board_wrap),
            Msg::Report(msg) => self.report.update(msg, cx, report_wrap),
            Msg::History => self.history = !self.history,
            Msg::Pick(date) => {
                if let Some(day) = Day::parse(&date).filter(|&day| day != self.day && day <= self.today) {
                    self.open(day, cx);
                }
            }
            Msg::Synced(_, status, text) => {
                self.store.sync(cx, P::MODE, &Answer { status, text });
            }
            Msg::Summary(date, status, text) => {
                if date == self.date {
                    let answer = Answer { status, text };
                    let body = if answer.ok() { Obj::read(&answer.text) } else { None };
                    let modes: Vec<Summary> =
                        body.and_then(|b| b.get("modes").and_then(|m| json::read(&m.0))).unwrap_or_default();
                    self.summary = modes.into_iter().find(|s| s.game_mode == P::MODE);
                }
            }
            Msg::Stats(status, text) => {
                if let Some(all) = (Answer { status, text }).found::<DailyStats>() {
                    self.server_streak = stats::server_streak(&all, P::MODE);
                }
            }
        }
    }
}

impl<P: Puzzle> Game for Daily<P> {
    const ID: &'static str = "daily-puzzles";
    const NAME: &'static str = P::NAME;
    type Msg = Msg<P::Msg>;

    fn new(start: &Start, cx: &mut Cx<Self::Msg>) -> Self {
        let today = seed::today(cx.clock);
        let mut progress = BTreeMap::new();
        if P::PROGRESS {
            for i in 0..=PAST_DAYS {
                let date = today.add(-i).key();
                if let Some(saved) = persist::outcast_progress(start, &date) {
                    progress.insert(date, saved);
                }
            }
        }
        let signed_in = start.user.is_some();
        let mut game = Self {
            today,
            day: today,
            date: today.key(),
            signed_in,
            store: Store::load(start),
            lights: persist::lights_out_history(start),
            progress,
            puzzle: None,
            board: Board::new(signed_in),
            report: Report::default(),
            copying: Copying::default(),
            history: false,
            summary: None,
            server_streak: 0,
            asked_stats: false,
            mode: PhantomData,
        };
        game.open(today, cx);
        game
    }

    fn update(&mut self, msg: Self::Msg, cx: &mut Cx<Self::Msg>) {
        self.take(msg, cx);
        self.settle(cx);
    }

    fn view(&self) -> Html {
        let rows = stats::local_rows(&self.store, &self.lights);
        let streak = stats::mode_streak(&rows, P::MODE, self.today).max(self.server_streak);
        let pick = |day: Day| act(&Wire::Pick(day.key()));
        let completed = if self.history { self.store.completed(P::MODE) } else { Vec::new() };
        let past = Past {
            today: self.today,
            selected: self.day,
            open: self.history,
            completed: &completed,
            summary: self.summary.as_ref(),
        };
        let shown = Page {
            day: self.day,
            date: &self.date,
            today: self.day == self.today,
            mode: P::MODE,
            copied: self.copying.copied,
            streak,
            report: &self.report,
            signed_in: self.signed_in,
        };
        page(
            false,
            html! {
                @if let Some(puzzle) = &self.puzzle {
                    div data-key=(self.date) class="arrive-group" { (puzzle.view(&shown)) }
                } @else {
                    div data-key="loading" { (loading(P::NAME, P::EMOJI)) }
                }
                (self.board.view(&|m| act(&Wire::Board(m)), "mt-6"))
                (past_section(&past, &act(&Wire::History), &pick))
                (self.report.dialog(&|m| act(&Wire::Report(m))))
            },
        )
    }

    fn key(&self, key: &Key) -> Option<Self::Msg> {
        (key.key == "Escape" && self.report.is_open()).then_some(Msg::Report(report::Msg::Close))
    }
}

/// A run as the board takes it, for [`Puzzle::run`]: the page says which mode and day.
pub fn run(score: f64, result: Option<Raw>, time: Option<Option<f64>>) -> Run {
    Run { score: Some(score), result, time, ..Run::default() }
}

// ── A tag (`components/ui/badge.tsx`) ───────────────────────────────────────────────────────────────────────────────

/// `tone` Success, Warning and Danger carry their glyph unless `plain`; any other is a label.
pub fn badge(tone: Tone, plain: bool, text: &str) -> Html {
    let (class, icon) = match tone {
        Tone::Success => ("border-site-success text-site-success", Some(Icon::Check)),
        Tone::Warning => ("border-site-warning text-site-warning", Some(Icon::Alert)),
        Tone::Danger => ("border-site-danger text-site-danger", Some(Icon::X)),
        Tone::Accent | Tone::Neutral => ("border-site-border text-site-text-muted", None),
    };
    html! {
        span data-slot="badge" class={ "inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap " (class) } {
            @if let Some(icon) = icon.filter(|_| !plain) { (icon.draw("size-3")) }
            (text)
        }
    }
}
