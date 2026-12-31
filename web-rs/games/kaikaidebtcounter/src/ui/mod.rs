//! The page (`components/kaikai-debt/KaikaiDebtCounter.tsx`): its state, what changes it, and the frame of the view.

mod books;
#[cfg(target_arch = "wasm32")]
mod browser;
mod charts;
#[rustfmt::skip]
mod icons;
mod parts;
pub mod sound;
pub mod space;
#[cfg(target_arch = "wasm32")]
mod stage;
mod tab;
pub mod words;

use std::cell::RefCell;
use std::rc::Rc;

use kit::{Answer, Cx, Game, Html, Piece, Pointer, Pointing, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::credit;
use crate::engine::debt::{Entry, MAX_CLAIM_CHARS, MAX_QUESTION_CHARS};
use crate::engine::stats::{self, Stats};

const MUTED: &str = "rmh-kaikai-debt-muted";
const MAX_FRESH: usize = 24;
const TICK_MS: f64 = 2_000.0;

/// What `/api/kaikai-debt` answers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub basis_cents: f64,
    pub principal_cents: f64,
    pub member_principal_cents: f64,
    pub entry_count: f64,
    pub member_entry_count: f64,
    pub contributor_count: f64,
    pub oldest_ms: f64,
    pub category_count: f64,
    pub as_of_ms: f64,
    pub entries: Vec<Entry>,
    pub next_cursor: Option<String>,
    pub ai_enabled: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LogPage {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    generated: bool,
    basis_cents: f64,
    principal_cents: f64,
    entry_count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Added {
    entry: Option<Entry>,
    basis_cents: f64,
    contributor_count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Event {
    entry: Option<Entry>,
    basis_cents: f64,
    principal_cents: f64,
    member_principal_cents: f64,
    entry_count: f64,
    member_entry_count: f64,
    contributor_count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    error: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Frame {
    r#type: String,
    text: String,
    message: String,
}

#[derive(Serialize)]
struct Claim<'a> {
    claim: &'a str,
}

#[derive(Serialize)]
struct Question<'a> {
    question: &'a str,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Tick,
    #[serde(skip)]
    Snapshot(Answer),
    Reload,
    #[serde(skip)]
    Stats(Answer),
    Refetch,
    /// A line from the stream, and whether the reader has pressed anything yet.
    #[serde(skip)]
    Heard(String, bool),
    LowEnd(bool),
    Sound,
    Claim(String),
    Add,
    #[serde(skip)]
    Added(u32, Answer),
    GiveUp(u32),
    Question(String),
    Ask,
    #[serde(skip)]
    Answered(Piece),
    More,
    /// The one retry of a log that has caught up.
    Stalled,
    #[serde(skip)]
    Paged(Answer),
    Toast(u32),
    Tab(u8),
    Category(usize),
    ClearFilter,
    LogScale,
    LogCounts,
    ByCount,
    Horizon(u8),
    Pause,
    Window(u8),
    Volatility(String),
    /// Once a second while the score's chart is looked at.
    Summary(f64),
    #[serde(skip)]
    Chart(Pointer),
    Space(space::Act),
}

#[derive(Default)]
pub struct Log {
    pub entries: Vec<Entry>,
    pub cursor: Option<String>,
    pub loading: bool,
    pub error: bool,
    pub stalled: bool,
}

#[derive(Default)]
pub struct Ask {
    pub question: String,
    pub answer: String,
    pub busy: bool,
    pub error: Option<String>,
    buffer: String,
    started: bool,
}

pub struct App {
    pub signed_in: bool,
    pub now: f64,
    /// The log's clock, which moves every thirty seconds.
    pub log_now: f64,
    ticks: u32,
    pub snap: Option<Snapshot>,
    pub failed: bool,
    /// The basis and the members' lines as the page began with them: what the panel falls back to.
    pub boot: (f64, f64),
    pub live: Vec<Entry>,
    pub fresh: Vec<String>,
    /// The rows that were there first; one outside it fades in.
    pub baseline: Vec<String>,
    seen: Vec<String>,
    pub low_end: bool,
    pub muted: bool,
    pub claim: String,
    pub submitting: bool,
    attempt: u32,
    pub ask: Ask,
    pub log: Log,
    pub toasts: Vec<(u32, bool, String)>,
    next: u32,
    pub stats: Option<Stats>,
    pub stats_pending: bool,
    pub stats_error: bool,
    pub filter: [bool; 8],
    pub tab: usize,
    pub log_scale: bool,
    pub log_counts: bool,
    pub by_count: bool,
    pub horizon: usize,
    pub hover: Option<(String, usize)>,
    pub paused: bool,
    pub window: usize,
    pub volatility: f64,
    pub summary_at: f64,
    pub scrub: Option<(f64, f64)>,
    pub scene: Rc<RefCell<space::Scene>>,
}

impl App {
    fn toast(&mut self, cx: &mut Cx<Msg>, error: bool, text: String) {
        self.next += 1;
        self.toasts.push((self.next, error, text));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.later(4_000.0, Msg::Toast(self.next));
    }

    fn play(&self, cx: &mut Cx<Msg>, sounds: Vec<kit::sound::Sound>) {
        if !self.muted {
            cx.play(sounds);
        }
    }

    fn accept(&mut self, entry: Entry) -> bool {
        if self.seen.contains(&entry.id) {
            return false;
        }
        self.seen.push(entry.id.clone());
        self.fresh.push(entry.id.clone());
        if self.fresh.len() > MAX_FRESH {
            self.fresh.remove(0);
        }
        self.live.insert(0, entry);
        true
    }

    fn rows_seen(&mut self) {
        if self.baseline.is_empty() {
            self.baseline = self.all_rows().map(|e| e.id.clone()).collect();
        }
    }

    /// What arrived live, above what was paged in.
    pub fn all_rows(&self) -> impl Iterator<Item = &Entry> {
        let paged = &self.log.entries;
        self.live.iter().filter(move |e| !paged.iter().any(|p| p.id == e.id)).chain(paged.iter())
    }

    pub fn credit_inputs(&self) -> credit::Inputs {
        let Some(snap) = &self.snap else { return credit::Inputs::default() };
        credit::Inputs {
            basis: snap.basis_cents,
            member_count: snap.member_entry_count,
            oldest_ms: snap.oldest_ms,
            categories: snap.category_count,
        }
    }

    /// The panel's aggregates: the answer, or nothing but zeroes.
    pub fn books(&self) -> Stats {
        self.stats.clone().unwrap_or_else(|| stats::empty(self.snap.as_ref().map_or(0.0, |s| s.as_of_ms)))
    }

    fn load_more(&mut self, cx: &mut Cx<Msg>) {
        let Some(cursor) = &self.log.cursor else { return };
        if self.log.loading {
            return;
        }
        self.log.loading = true;
        self.log.error = false;
        let path = ["/api/kaikai-debt/ledger?cursor=", &parts::encoded(cursor)].concat();
        cx.get(&path, Msg::Paged);
    }

    fn heard(&mut self, frame: &Frame) {
        match frame.r#type.as_str() {
            "delta" => self.ask.answer.push_str(&frame.text),
            "error" => self.ask.error = Some(frame.message.clone()),
            _ => {}
        }
    }

    fn chart_pointer(&mut self, p: &Pointer) {
        if p.width <= 0.0 || p.height <= 0.0 {
            return;
        }
        let leave = matches!(p.what, Pointing::Leave | Pointing::Cancel);
        if p.on == "credit" {
            self.scrub = None;
            let x = p.x / p.width * 720.0;
            if !leave && (44.0..=710.0).contains(&x) {
                let span = credit::WINDOWS[self.window];
                let at = self.summary_at - span * (1.0 - (x - 44.0) / 666.0);
                self.scrub = Some((at, credit::score(&self.credit_inputs(), at, self.volatility)));
            }
            return;
        }
        if p.what == Pointing::Wheel {
            return;
        }
        let books = self.books();
        let at = if leave { None } else { charts::hit(self, &books, &p.on, p.x / p.width, p.y / p.height) };
        if p.what == Pointing::Down
            && let Some(at) = at
        {
            let category = match p.on.as_str() {
                "bars" => charts::ranked(&books, self.by_count, self.now).get(at).map(|row| row.0),
                "tree" => charts::tiles(&books, self.now).0.get(at).map(|tile| tile.index),
                _ => None,
            };
            if let Some(on) = category.and_then(|c| self.filter.get_mut(c)) {
                *on = !*on;
            }
        }
        self.hover = at.map(|at| (p.on.clone(), at));
    }
}

impl Game for App {
    type Msg = Msg;
    const ID: &'static str = "kaikaidebtcounter";
    const NAME: &'static str = "The Kaikai Debt Counter";

    fn cover() -> Html {
        html! {
            div class="kd-root kd-page" {
                header class="surface-chrome sticky top-3 z-20 mx-3 border-b border-site-border" {
                    div class="mx-auto flex w-full max-w-3xl items-center gap-2 px-4 py-3 sm:gap-3" {
                        span class="min-h-11" {}
                    }
                }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        cx.get("/api/kaikai-debt", Msg::Snapshot);
        cx.get("/api/kaikai-debt/stats", Msg::Stats);
        cx.later(TICK_MS, Msg::Tick);
        cx.later(120_000.0, Msg::Refetch);
        #[cfg(target_arch = "wasm32")]
        cx.run(browser::start);
        Self {
            signed_in: start.user.is_some(),
            now: cx.clock,
            log_now: cx.clock,
            ticks: 0,
            snap: None,
            failed: false,
            boot: (0.0, 0.0),
            live: Vec::new(),
            fresh: Vec::new(),
            baseline: Vec::new(),
            seen: Vec::new(),
            low_end: false,
            muted: start.read(MUTED).as_deref() == Some("1"),
            claim: String::new(),
            submitting: false,
            attempt: 0,
            ask: Ask::default(),
            log: Log::default(),
            toasts: Vec::new(),
            next: 0,
            stats: None,
            stats_pending: true,
            stats_error: false,
            filter: [false; 8],
            tab: 0,
            log_scale: true,
            log_counts: false,
            by_count: false,
            horizon: 1,
            hover: None,
            paused: false,
            window: 1,
            volatility: 1.0,
            summary_at: 0.0,
            scrub: None,
            scene: Rc::default(),
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let t = use_t("c-kaikai-debt");
        self.now = cx.clock;
        match msg {
            Msg::Tick => {
                self.scene.borrow_mut().load(&self.books(), self.now);
                self.ticks += 1;
                if self.ticks.is_multiple_of(15) {
                    self.log_now = cx.clock;
                }
                cx.later(TICK_MS, Msg::Tick);
            }
            Msg::Reload => {
                self.failed = false;
                cx.get("/api/kaikai-debt", Msg::Snapshot);
            }
            Msg::Snapshot(answer) => match answer.found::<Snapshot>() {
                Some(mut snap) => {
                    self.log.entries = std::mem::take(&mut snap.entries);
                    self.log.cursor = snap.next_cursor.take();
                    self.seen = self.log.entries.iter().map(|e| e.id.clone()).collect();
                    self.summary_at = snap.as_of_ms;
                    self.boot = (snap.basis_cents, snap.member_entry_count);
                    self.log_now = cx.clock;
                    self.snap = Some(snap);
                    self.rows_seen();
                }
                None => self.failed = true,
            },
            Msg::Refetch => {
                cx.get("/api/kaikai-debt/stats", Msg::Stats);
                cx.later(120_000.0, Msg::Refetch);
            }
            Msg::Stats(answer) => {
                self.stats_pending = false;
                match answer.found::<Stats>() {
                    Some(stats) => {
                        self.stats = Some(stats);
                        self.stats_error = false;
                    }
                    None => self.stats_error = true,
                }
                self.scene.borrow_mut().load(&self.books(), self.now);
            }
            Msg::Heard(text, active) => {
                let Some(event) = kit::json::read::<Event>(&text) else { return };
                let Some(snap) = &mut self.snap else { return };
                snap.basis_cents = event.basis_cents;
                snap.principal_cents = event.principal_cents;
                snap.entry_count = event.entry_count;
                snap.member_principal_cents = event.member_principal_cents;
                snap.member_entry_count = event.member_entry_count;
                snap.contributor_count = event.contributor_count;
                if let Some(entry) = event.entry
                    && self.accept(entry)
                    && active
                {
                    self.play(cx, sound::remote());
                }
                self.rows_seen();
            }
            Msg::LowEnd(low) => self.low_end = low,
            Msg::Sound => {
                self.muted = !self.muted;
                cx.store(MUTED, if self.muted { "1" } else { "0" });
            }
            Msg::Claim(text) => self.claim = words::cut(&text, MAX_CLAIM_CHARS),
            Msg::Add => {
                let claim = self.claim.trim().to_owned();
                let ai = self.snap.as_ref().is_some_and(|s| s.ai_enabled);
                if claim.is_empty() || self.submitting || !ai {
                    return;
                }
                self.submitting = true;
                self.attempt += 1;
                let attempt = self.attempt;
                // A key of the version-4 shape, from the clock and three throws.
                let key = words::key(cx.clock, [cx.random(), cx.random(), cx.random()]);
                let body = kit::json::write(&Claim { claim: &claim });
                cx.send_once("POST", "/api/kaikai-debt/entries", body, vec![("Idempotency-Key", key)], move |answer| {
                    Msg::Added(attempt, answer)
                });
                // `api()` gives up after fifteen seconds.
                cx.later(15_000.0, Msg::GiveUp(attempt));
            }
            Msg::GiveUp(attempt) => {
                if attempt == self.attempt && self.submitting {
                    self.submitting = false;
                    self.attempt += 1;
                    self.play(cx, sound::rejected());
                    self.toast(cx, true, t.s("add.offline", "Network trouble. Try again.").into());
                }
            }
            Msg::Added(attempt, answer) => {
                if attempt != self.attempt {
                    return;
                }
                self.submitting = false;
                let added =
                    answer.clone().found::<Added>().and_then(|a| Some((a.entry?, a.basis_cents, a.contributor_count)));
                let Some((entry, basis, contributors)) = added else {
                    self.play(cx, sound::rejected());
                    let said = kit::json::read::<Said>(&answer.text).and_then(|s| s.error);
                    let text = match (answer.status, said) {
                        (0, _) => t.s("add.offline", "Network trouble. Try again.").to_owned(),
                        (_, Some(said)) => said,
                        (422, None) => t.s("add.declined", "The appraiser declined that one.").to_owned(),
                        _ => t.s("add.failed", "Could not add that to his tab. Try again.").to_owned(),
                    };
                    self.toast(cx, true, text);
                    return;
                };
                self.play(cx, sound::added());
                self.claim.clear();
                let (item, amount) = (entry.item.clone(), entry.amount_cents);
                if let Some(snap) = &mut self.snap {
                    snap.basis_cents = basis;
                    snap.contributor_count = contributors;
                    // As React does, also when the stream told of this line first.
                    snap.member_entry_count += 1.0;
                    snap.entry_count += 1.0;
                    snap.principal_cents += amount;
                    snap.member_principal_cents += amount;
                }
                self.accept(entry);
                self.rows_seen();
                let text = t.with("add.success", "Added to his tab: {{item}}", &[("item", &item)]).into_owned();
                self.toast(cx, false, text);
            }
            Msg::Question(text) => self.ask.question = words::cut(&text, MAX_QUESTION_CHARS),
            Msg::Ask => {
                let question = self.ask.question.trim().to_owned();
                let ai = self.snap.as_ref().is_some_and(|s| s.ai_enabled);
                if question.is_empty() || self.ask.busy || !ai {
                    return;
                }
                self.ask.busy = true;
                self.ask.answer.clear();
                self.ask.buffer.clear();
                self.ask.error = None;
                self.ask.started = false;
                cx.stream(0, "/api/kaikai-debt/ask", &Question { question: &question }, Msg::Answered);
            }
            Msg::Answered(piece) => match piece {
                Piece::Text(text) => {
                    if !self.ask.started {
                        self.ask.started = true;
                        self.play(cx, sound::answer_start());
                    }
                    self.ask.buffer.push_str(&text);
                    let mut frames: Vec<String> = self.ask.buffer.split("\n\n").map(str::to_owned).collect();
                    self.ask.buffer = frames.pop().unwrap_or_default();
                    for frame in frames {
                        let line = frame.split('\n').find_map(|l| l.strip_prefix("data:"));
                        if let Some(event) = line.and_then(|l| kit::json::read::<Frame>(l.trim())) {
                            self.heard(&event);
                        }
                    }
                }
                Piece::End => self.ask.busy = false,
                Piece::Refused(answer) => {
                    self.ask.busy = false;
                    let said = kit::json::read::<Said>(&answer.text).and_then(|s| s.error);
                    self.ask.error = Some(match (answer.status, said) {
                        (0, _) => t.s("ask.offline", "Network trouble. Try again.").to_owned(),
                        (_, Some(said)) => said,
                        _ => t.s("ask.failed", "The debt desk is not answering right now.").to_owned(),
                    });
                }
            },
            Msg::More => self.load_more(cx),
            Msg::Stalled => {
                if self.log.stalled {
                    self.load_more(cx);
                }
            }
            Msg::Paged(answer) => {
                self.log.loading = false;
                let Some(page) = answer.found::<LogPage>() else {
                    self.log.error = true;
                    return;
                };
                let before = self.log.entries.len();
                for entry in page.entries {
                    if !self.log.entries.iter().any(|e| e.id == entry.id) {
                        self.log.entries.push(entry);
                    }
                }
                self.log.cursor = page.next_cursor;
                let stalled = self.log.entries.len() == before;
                if stalled && !self.log.stalled {
                    cx.later(2_500.0, Msg::Stalled);
                }
                self.log.stalled = stalled;
                if let Some(snap) = &mut self.snap {
                    snap.basis_cents = page.basis_cents;
                    snap.principal_cents = page.principal_cents;
                    snap.entry_count = page.entry_count;
                }
                if page.generated {
                    self.play(cx, sound::extended());
                }
            }
            Msg::Toast(id) => self.toasts.retain(|toast| toast.0 != id),
            Msg::Tab(tab) => {
                self.tab = usize::from(tab);
                self.hover = None;
                let mut scene = self.scene.borrow_mut();
                *scene = space::Scene::new(self.tab);
                scene.filter = self.filter;
                scene.load(&self.books(), self.now);
            }
            Msg::Category(c) => {
                if let Some(on) = self.filter.get_mut(c) {
                    *on = !*on;
                }
            }
            Msg::ClearFilter => self.filter = [false; 8],
            Msg::LogScale => self.log_scale = !self.log_scale,
            Msg::LogCounts => self.log_counts = !self.log_counts,
            Msg::ByCount => self.by_count = !self.by_count,
            Msg::Horizon(h) => {
                self.horizon = usize::from(h).min(2);
                self.hover = None;
            }
            Msg::Pause => self.paused = !self.paused,
            Msg::Window(w) => {
                self.window = usize::from(w).min(3);
                self.scrub = None;
            }
            Msg::Volatility(value) => self.volatility = value.parse::<u32>().map_or(1.0, |v| f64::from(v) / 100.0),
            Msg::Summary(at) => self.summary_at = at,
            Msg::Chart(pointer) => self.chart_pointer(&pointer),
            Msg::Space(act) => self.scene.borrow_mut().act(act, cx.now),
        }
        let mut scene = self.scene.borrow_mut();
        scene.filter = self.filter;
        scene.dirty = true;
    }

    fn pointer(&self, p: &Pointer) -> Option<Msg> {
        if p.on == "stage" {
            return Some(Msg::Space(space::Act::Pointer {
                what: space::what(p.what)?,
                id: p.id,
                x: p.x - p.width / 2.0,
                y: p.y - p.height / 2.0,
            }));
        }
        // A wheel stays the page's: a message for it would hold the scroll.
        (p.what != Pointing::Wheel).then(|| Msg::Chart(p.clone()))
    }

    #[cfg(target_arch = "wasm32")]
    fn shown(&mut self, root: &kit::browser::web_sys::Element) {
        stage::follow(root, &self.scene);
    }

    fn view(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        let title = t.s("page.title", "The Kaikai Debt Counter");
        html! {
            div class="kd-root kd-page" {
                (books::backdrop(self.low_end))
                header class="surface-chrome sticky top-3 z-20 mx-3 border-b border-site-border" {
                    div class="mx-auto flex w-full max-w-3xl items-center gap-2 px-4 py-3 sm:gap-3" {
                        a href="/" class="flex min-h-11 shrink-0 items-center gap-1.5 rounded-site-sm px-2 text-sm whitespace-nowrap text-site-text-muted transition-colors hover:text-site-text" {
                            (parts::icon(parts::icons::ARROW_LEFT, "size-4"))
                            (t.s("page.back", "RMH Studios"))
                        }
                        span aria-hidden="true" class="shrink-0 text-site-text-muted" { "/" }
                        span class="min-w-0 truncate text-sm font-medium text-site-text" { (title) }
                        div class="ml-auto shrink-0" { (tab::sound_toggle(self.muted)) }
                    }
                }
                main id="main-content" class="mx-auto w-full max-w-3xl px-4 pt-4 pb-12 sm:pt-8" {
                    div class="flex flex-col gap-4 sm:gap-6" {
                        div class="flex flex-col gap-2" {
                            h1 class="font-display text-2xl font-semibold text-balance text-site-text sm:text-4xl" { (title) }
                            p class="max-w-prose text-sm text-pretty text-site-text-muted" {
                                (t.s("page.description", "A live, compounding, permanently public record of everything Kaikai owes. Anyone can add to it. Nobody can pay it down."))
                            }
                        }
                        @if let Some(snap) = &self.snap {
                            (tab::hero(self, snap))
                            div class="grid grid-cols-1 gap-4 lg:grid-cols-2" {
                                (tab::add_form(self, snap))
                                (tab::ask_panel(self, snap))
                            }
                            @if !snap.ai_enabled {
                                p class="surface-field rounded-site-sm p-4 text-sm text-site-text-muted" {
                                    (t.s("page.aiOffline", "The appraiser is offline, so nothing new can be added or answered right now. The counter and the log below still work."))
                                }
                            }
                            (tab::desks())
                            (books::panel(self, snap))
                            section class="flex flex-col gap-3" {
                                div class="flex flex-wrap items-baseline justify-between gap-2" {
                                    h2 class="font-display text-xl font-semibold text-site-text" { (t.s("log.title", "Why he’s in debt")) }
                                    (tab::subtotal(snap.principal_cents, snap.entry_count))
                                }
                                p class="text-sm text-site-text-muted" {
                                    (t.s("log.help", "Every line he never paid, newest first. Keep scrolling and the ledger keeps digging — each receipt it recovers is saved for everyone who comes after you."))
                                }
                                (tab::log(self))
                            }
                        } @else if self.failed {
                            div class="flex flex-col items-center gap-2 py-6 text-center" {
                                p class="text-sm text-site-danger" { (t.s("log.loadFailed", "Could not read any further back.")) }
                                button type="button" class=(parts::button_class(parts::Look::Default, false)) data-do=(kit::act(&Msg::Reload)) {
                                    (t.s("log.retry", "Try again"))
                                }
                            }
                        }
                    }
                }
                div class="kd-toasts" role="region" aria-live="polite" {
                    @for (id, error, text) in &self.toasts {
                        div data-key=(id) role=(if *error { "alert" } else { "status" })
                            class={ "rounded-site border bg-site-surface p-4 text-sm shadow-lg " (if *error { "border-site-danger text-site-danger" } else { "border-site-border text-site-text" }) } { (text) }
                    }
                }
            }
        }
    }
}
