//! The touch-typing course and the daily passage (`LessonsIndex`, `LessonRunner`, `DailyPage`).

use kit::{Cx, Html, Key, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{self, Back, Look, Size, button, icon, link};
use super::{App, Msg, Page};
use crate::engine::{self, Lesson, lessons, run, text};

const DAILY_WINDOW_MS: f64 = 15.0 * 60.0 * 1000.0;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProgressRow {
    pub lesson_id: String,
    pub best_wpm: f64,
    pub stars: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Progress {
    progress: Vec<ProgressRow>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Recorded {
    next_lesson_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Drill {
    test: DrillTest,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct DrillTest {
    text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DailyResult {
    pub wpm: f64,
    pub accuracy: f64,
    pub time_ms: f64,
    pub rank: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DailyState {
    pub day: String,
    pub status: String,
    pub passage_length: f64,
    pub text: Option<String>,
    pub started_at: Option<String>,
    pub server_now: String,
    pub result: Option<DailyResult>,
    pub streak: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct BoardRow {
    rank: f64,
    user_id: String,
    name: String,
    wpm: f64,
    accuracy: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Board {
    rows: Vec<BoardRow>,
    me: Option<BoardRow>,
}

#[derive(Default, PartialEq)]
enum Save {
    #[default]
    Idle,
    Saving,
    Saved,
    Failed,
}

/// A typed run with its hidden field.
#[derive(Default)]
struct Typer {
    text: String,
    run: run::Run,
}

impl Typer {
    fn new(text: &str) -> Self {
        Self { text: text.into(), run: run::Run::new(text) }
    }
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Practice {
    #[default]
    Idle,
    Typing,
    Done,
}

#[derive(Default)]
pub struct Lessons {
    /// Which visit an answer is for.
    visit: u32,
    rows: Option<Vec<ProgressRow>>,
    index_failed: bool,
    typer: Option<Typer>,
    load_failed: bool,
    result: Option<run::Result>,
    save: Save,
    next: Option<String>,
    // The daily.
    state: Option<DailyState>,
    failed: bool,
    skew: f64,
    starting: bool,
    start_failed: bool,
    sending: bool,
    send_failed: bool,
    rejected: bool,
    report: Option<(f64, f64)>,
    practice: Practice,
    practice_result: Option<run::Result>,
    yesterday: bool,
    friends: bool,
    board: Option<Board>,
    board_failed: bool,
    /// The day, the scope and the state the board on the page is of.
    board_key: String,
    copied: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum LessonsMsg {
    Layout(String),
    LoadIndex,
    Index(u32, u16, String),
    Again,
    Drill(u32, u16, String),
    Press(String),
    Refocus,
    SaveAgain,
    Recorded(u32, u16, String),
    // The daily.
    Load,
    State(u32, u16, String),
    Start,
    Started(u32, u16, String),
    Send,
    Sent(u32, u16, String),
    Refetched(u32, u16, String),
    PracticeNow,
    PracticeClose,
    Day(String),
    Scope(String),
    Board(u32, String, u16, String),
    ReloadBoard,
    Share,
}

fn msg(msg: LessonsMsg) -> Msg {
    Msg::Lessons(msg)
}

fn ok(status: u16) -> bool {
    (200..300).contains(&status)
}

fn ask_index(app: &App, cx: &mut Cx<Msg>) {
    let visit = app.lessons.visit;
    cx.get("/api/rmhtype/lessons/progress", move |a| msg(LessonsMsg::Index(visit, a.status, a.text)));
}

pub fn enter_index(app: &mut App, cx: &mut Cx<Msg>) {
    app.lessons.visit += 1;
    app.lessons.index_failed = false;
    ask_index(app, cx);
}

pub fn enter_lesson(app: &mut App, id: &str, cx: &mut Cx<Msg>) {
    app.lessons.visit += 1;
    let visit = app.lessons.visit;
    let l = &mut app.lessons;
    (l.typer, l.load_failed, l.result, l.save, l.next) = (None, false, None, Save::Idle, None);
    match lessons::by_id(id) {
        Some(lesson) => {
            let seed = (cx.random() * 4_294_967_296.0).floor();
            app.lessons.typer = Some(Typer::new(&lessons::drill(lesson, seed)));
            cx.focus("[data-typing]");
        }
        None if id == lessons::PRACTICE_ID => {
            #[derive(Serialize)]
            struct Body<'a> {
                length: u32,
                layout: &'a str,
            }
            let body = Body { length: 20, layout: &app.s.layout };
            cx.send("POST", "/api/rmhtype/practice-test", Some(&body), move |a| {
                msg(LessonsMsg::Drill(visit, a.status, a.text))
            });
        }
        None => cx.go(&["/rmhtype/lessons/", id].concat()),
    }
}

pub fn enter_daily(app: &mut App, cx: &mut Cx<Msg>) {
    app.lessons.visit += 1;
    let l = &mut app.lessons;
    (l.state, l.failed, l.starting, l.start_failed) = (None, false, false, false);
    (l.sending, l.send_failed, l.rejected, l.report) = (false, false, false, None);
    (l.practice, l.practice_result, l.yesterday, l.friends) = (Practice::Idle, None, false, false);
    (l.board, l.board_failed, l.copied) = (None, false, false);
    l.board_key.clear();
    fetch_state(app, cx);
    fetch_board(app, cx);
}

fn fetch_state(app: &App, cx: &mut Cx<Msg>) {
    let visit = app.lessons.visit;
    cx.get("/api/rmhtype/daily", move |a| msg(LessonsMsg::State(visit, a.status, a.text)));
}

fn today(app: &App, cx: &Cx<Msg>) -> String {
    app.lessons.state.as_ref().map_or_else(|| text::day_key((cx.clock / 86_400_000.0) as i64), |s| s.day.clone())
}

fn fetch_board(app: &mut App, cx: &mut Cx<Msg>) {
    let day = today(app, cx);
    let day = if app.lessons.yesterday { text::shift_day(&day, -1) } else { day };
    let scope = if app.lessons.friends { "friends" } else { "global" };
    let key = [&day, scope].join("&scope=");
    if app.lessons.board_key != key {
        app.lessons.board = None;
    }
    app.lessons.board_key.clone_from(&key);
    app.lessons.board_failed = false;
    let visit = app.lessons.visit;
    let path = ["/api/rmhtype/daily/leaderboard?day=", &key].concat();
    cx.get(&path, move |a| msg(LessonsMsg::Board(visit, key, a.status, a.text)));
}

/// A state of the daily the server sent.
fn accept(app: &mut App, body: &str, cx: &mut Cx<Msg>) -> bool {
    let Some(next) = kit::json::read::<DailyState>(body).filter(|s| !s.day.is_empty()) else { return false };
    let l = &mut app.lessons;
    l.skew = text::parse_instant(&next.server_now).unwrap_or(cx.clock) - cx.clock;
    // The board is looked at again when the run's standing changes.
    let standing = |s: &DailyState| (s.status.clone(), s.result.as_ref().map(|r| r.rank as i64), s.day.clone());
    let changed = l.state.as_ref().map(standing) != Some(standing(&next));
    let running = next.status == "running";
    if let Some(passage) = next.text.as_deref().filter(|_| running)
        && l.typer.as_ref().is_none_or(|t| t.text != passage || l.practice != Practice::Idle)
    {
        l.typer = Some(Typer::new(passage));
        l.practice = Practice::Idle;
        cx.focus("[data-typing]");
    }
    let first = l.state.is_none();
    l.state = Some(next);
    if changed && !first || first {
        fetch_board(app, cx);
    }
    true
}

fn send(app: &mut App, cx: &mut Cx<Msg>) {
    let Some((state, (correct, total))) = app.lessons.state.as_ref().zip(app.lessons.report) else { return };
    #[derive(Serialize)]
    struct Body<'a> {
        day: &'a str,
        correct: f64,
        total: f64,
    }
    let visit = app.lessons.visit;
    cx.send("POST", "/api/rmhtype/daily/finish", Some(&Body { day: &state.day, correct, total }), move |a| {
        msg(LessonsMsg::Sent(visit, a.status, a.text))
    });
    app.lessons.sending = true;
    app.lessons.send_failed = false;
}

fn record(app: &mut App, lesson: &Lesson, cx: &mut Cx<Msg>) {
    let Some(result) = &app.lessons.result else { return };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Body<'a> {
        lesson_id: &'a str,
        wpm: f64,
        accuracy: f64,
    }
    let body = Body { lesson_id: &lesson.id, wpm: result.wpm, accuracy: result.accuracy };
    let visit = app.lessons.visit;
    cx.send("POST", "/api/rmhtype/lessons/progress", Some(&body), move |a| {
        msg(LessonsMsg::Recorded(visit, a.status, a.text))
    });
    app.lessons.save = Save::Saving;
}

fn lesson_id(app: &App) -> &str {
    match &app.page {
        Page::Lesson(id) => id,
        _ => "",
    }
}

fn key_stats(app: &App, result: &run::Result, layout: &str, cx: &mut Cx<Msg>) {
    if let Some(body) = run::key_stats_body(app.s.settings.record_key_stats, layout, &result.key_stats) {
        cx.tell("POST", "/api/rmhtype/keystats", Some(&body));
    }
}

/// A key in the hidden field.
fn press(app: &mut App, key: &str, cx: &mut Cx<Msg>) {
    let Some(typer) = &mut app.lessons.typer else { return };
    if typer.run.done() {
        return;
    }
    if key == "Backspace" {
        return typer.run.backspace(cx.now);
    }
    typer.run.type_key(key, cx.now);
    if !typer.run.done() {
        return;
    }
    let result = typer.run.result();
    match app.page.clone() {
        Page::Lesson(id) => {
            let layout = lessons::by_id(&id).map_or_else(|| app.s.layout.clone(), |l| lessons::layout_of(&l.id).into());
            key_stats(app, &result, &layout, cx);
            app.lessons.result = Some(result);
            if let Some(lesson) = lessons::by_id(&id) {
                record(app, lesson, cx);
            }
        }
        Page::Daily => {
            key_stats(app, &result, &app.s.layout.clone(), cx);
            if app.lessons.practice == Practice::Typing {
                app.lessons.practice_result = Some(result);
                app.lessons.practice = Practice::Done;
            } else {
                app.lessons.report = Some((result.keystrokes - result.error_keystrokes, result.keystrokes));
                send(app, cx);
            }
        }
        _ => {}
    }
}

pub fn update(app: &mut App, m: LessonsMsg, cx: &mut Cx<Msg>) {
    let visit = app.lessons.visit;
    match m {
        LessonsMsg::Layout(layout) => app.s.set_layout(cx, &layout),
        LessonsMsg::LoadIndex => {
            app.lessons.index_failed = false;
            ask_index(app, cx);
        }
        LessonsMsg::Index(v, status, body) if v == visit => {
            match kit::json::read::<Progress>(&body).filter(|_| ok(status)) {
                Some(progress) => app.lessons.rows = Some(progress.progress),
                None => app.lessons.index_failed = true,
            }
        }
        LessonsMsg::Again => {
            let id = lesson_id(app).to_owned();
            enter_lesson(app, &id, cx);
        }
        LessonsMsg::Drill(v, status, body) if v == visit => {
            let drill = kit::json::read::<Drill>(&body).filter(|_| ok(status)).map(|d| d.test.text);
            match drill.filter(|text| !text.is_empty()) {
                Some(drill) => {
                    app.lessons.typer = Some(Typer::new(&drill));
                    cx.focus("[data-typing]");
                }
                None => app.lessons.load_failed = true,
            }
        }
        LessonsMsg::Press(key) => press(app, &key, cx),
        LessonsMsg::Refocus => cx.focus("[data-typing]"),
        LessonsMsg::SaveAgain => {
            if let Some(lesson) = lessons::by_id(lesson_id(app)) {
                record(app, lesson, cx);
            }
        }
        LessonsMsg::Recorded(v, status, body) if v == visit => {
            if ok(status) {
                app.lessons.next = kit::json::read::<Recorded>(&body).unwrap_or_default().next_lesson_id;
                app.lessons.save = Save::Saved;
            } else {
                app.lessons.save = Save::Failed;
            }
        }
        LessonsMsg::Load => {
            app.lessons.failed = false;
            fetch_state(app, cx);
        }
        LessonsMsg::State(v, status, body) if v == visit => {
            if !(ok(status) && accept(app, &body, cx)) && app.lessons.state.is_none() {
                app.lessons.failed = true;
            }
        }
        LessonsMsg::Start => {
            if !app.lessons.starting {
                app.lessons.starting = true;
                app.lessons.start_failed = false;
                let none: Option<&super::net::Empty> = None;
                cx.send("POST", "/api/rmhtype/daily/start", none, move |a| {
                    msg(LessonsMsg::Started(visit, a.status, a.text))
                });
            }
        }
        LessonsMsg::Started(v, status, body) if v == visit => {
            app.lessons.starting = false;
            app.lessons.start_failed = !(ok(status) && accept(app, &body, cx));
        }
        LessonsMsg::Send => send(app, cx),
        LessonsMsg::Sent(v, status, body) if v == visit => {
            app.lessons.sending = false;
            if ok(status) && accept(app, &body, cx) {
                app.lessons.report = None;
            } else if status == 422 || status == 409 {
                app.lessons.rejected = status == 422;
                cx.get("/api/rmhtype/daily", move |a| msg(LessonsMsg::Refetched(visit, a.status, a.text)));
            } else {
                app.lessons.send_failed = true;
            }
        }
        LessonsMsg::Refetched(v, status, body) if v == visit => {
            if ok(status) && accept(app, &body, cx) {
                app.lessons.report = None;
            } else {
                app.lessons.send_failed = true;
            }
        }
        LessonsMsg::PracticeNow => {
            if let Some(passage) = app.lessons.state.as_ref().and_then(|s| s.text.as_deref()) {
                app.lessons.typer = Some(Typer::new(passage));
                app.lessons.practice = Practice::Typing;
                cx.focus("[data-typing]");
            }
        }
        LessonsMsg::PracticeClose => app.lessons.practice = Practice::Idle,
        LessonsMsg::Day(day) => {
            app.lessons.yesterday = day == "yesterday";
            fetch_board(app, cx);
        }
        LessonsMsg::Scope(scope) => {
            app.lessons.friends = scope == "friends";
            fetch_board(app, cx);
        }
        LessonsMsg::ReloadBoard => fetch_board(app, cx),
        LessonsMsg::Board(v, key, status, body) if v == visit && key == app.lessons.board_key => {
            match kit::json::read::<Board>(&body).filter(|_| ok(status)) {
                Some(board) => app.lessons.board = Some(board),
                None => app.lessons.board_failed = true,
            }
        }
        LessonsMsg::Share => {
            if let Some((state, result)) = app.lessons.state.as_ref().and_then(|s| Some((s, s.result.as_ref()?))) {
                let said = text::daily_result(&text::iso_day(&state.day), result.wpm, result.accuracy);
                cx.copy(&said, |done| Msg::Copied(2, done));
            }
        }
        // An answer for a page that was left.
        _ => {}
    }
}

pub fn copied(app: &mut App, done: bool) {
    app.lessons.copied = done;
}

/// `useLessonLabels`.
fn finger_name(finger: usize) -> &'static str {
    let t = use_t("rmhtype-lessons");
    match finger {
        0 => t.s("finger-left-pinky", "left pinky"),
        1 => t.s("finger-left-ring", "left ring finger"),
        2 => t.s("finger-left-middle", "left middle finger"),
        3 => t.s("finger-left-index", "left index finger"),
        4 => t.s("finger-right-index", "right index finger"),
        5 => t.s("finger-right-middle", "right middle finger"),
        6 => t.s("finger-right-ring", "right ring finger"),
        7 => t.s("finger-right-pinky", "right pinky"),
        _ => t.s("finger-thumb", "thumb"),
    }
}

fn unit_title(unit: u32) -> &'static str {
    let t = use_t("rmhtype-lessons");
    match unit {
        1 => t.s("unit-1", "Home row"),
        2 => t.s("unit-2", "Top row"),
        3 => t.s("unit-3", "Bottom row"),
        4 => t.s("unit-4", "Capitals"),
        5 => t.s("unit-5", "Numbers"),
        6 => t.s("unit-6", "Punctuation"),
        _ => "",
    }
}

fn lesson_title(lesson: &Lesson) -> String {
    let t = use_t("rmhtype-lessons");
    let n: &[(&str, &dyn std::fmt::Display)] = &[("n", &lesson.n)];
    if lesson.review {
        t.with("lesson-title-review", "Lesson {{n}}: review", n).into_owned()
    } else {
        t.with("lesson-title", "Lesson {{n}}", n).into_owned()
    }
}

fn new_keys(lesson: &Lesson) -> String {
    lesson.new_keys.iter().map(|k| &**k).collect::<Vec<_>>().join(" ")
}

fn stars(count: u32, class: &str) -> Html {
    let t = use_t("rmhtype-lessons");
    html! {
        span role="img" aria-label=(t.with("stars-label", "{{stars}} of 3 stars", &[("stars", &count)]))
            class={ "inline-flex items-center gap-0.5 " (class) } {
            @for n in 1..=3 {
                (icon("Star", if n <= count { "size-4 fill-current text-app-accent" } else { "size-4 text-app-text-dim" }))
            }
        }
    }
}

/// `<LayoutPicker>`.
pub fn layout_picker(layout: &str, class: &str, app_tier: bool, m: impl Fn(&str) -> Msg) -> Html {
    let t = use_t("type-layouts");
    let name = |id: &str| match id {
        "azerty" => t.s("layout-azerty", "AZERTY"),
        "dvorak" => t.s("layout-dvorak", "Dvorak"),
        "colemak" => t.s("layout-colemak", "Colemak"),
        _ => t.s("layout-qwerty", "QWERTY"),
    };
    let look = if app_tier {
        "rounded-app-sm border border-app-border bg-app-surface text-app-text text-sm hover:border-app-border-bright focus-visible:border-app-accent focus-visible:ring-2 focus-visible:ring-app-accent"
    } else {
        "rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm"
    };
    html! {
        div class={ "flex items-center gap-2 " (class) } {
            label for="rmhtype-layout" class="text-sm text-app-text-muted" { (t.s("layout-label", "Keyboard layout")) }
            span class="relative block min-w-32" data-slot="select-control" {
                select id="rmhtype-layout" data-slot="select" data-change=(act(&m("$value")))
                    class={ "w-full cursor-pointer appearance-none h-9 pointer-coarse:h-11 px-3 py-1 pe-9 " (look) } {
                    @for id in engine::LAYOUTS {
                        option value=(id) selected[id == layout] { (name(id)) }
                    }
                }
                (icon("ChevronDown", "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-app-text-dim"))
            }
        }
    }
}

pub fn index(app: &App) -> Html {
    let t = use_t("rmhtype-lessons");
    let layouts = use_t("type-layouts");
    let layout = &*app.s.layout;
    let l = &app.lessons;
    let course = lessons::course(layout);
    let row = |id: &str| l.rows.as_deref().unwrap_or_default().iter().find(|r| r.lesson_id == id);
    let starred = |id: &str| row(id).map_or(0, |r| r.stars);
    let pending = l.rows.is_none();
    let recommended = if pending { None } else { lessons::recommended(starred, layout) };
    let mut units: Vec<u32> = course.iter().map(|lesson| lesson.unit).collect();
    units.dedup();
    let complete = units.iter().any(|unit| course.iter().filter(|x| x.unit == *unit).all(|x| starred(&x.id) >= 1));
    let heading =
        |unit: u32| t.with("unit-heading", "Unit {{n}}: {{name}}", &[("n", &unit), ("name", &unit_title(unit))]);
    html! {
        div class="app-page" {
            (parts::header(&app.s, "RMH Type", Back::To("/rmhtype", None), None, false))
            div class="mx-auto w-full max-w-3xl flex-1 p-4 md:p-8" {
                h1 class="text-3xl font-semibold" style="font-family:var(--app-font-display)" { (t.s("title", "Touch-typing lessons")) }
                p class="mt-2 max-w-xl text-app-text-muted" {
                    (t.s("intro", "Learn to type without looking, one small group of keys at a time. Every lesson is open; the recommended one is the next you have not finished."))
                }
                (layout_picker(layout, "mt-4", true, |v| msg(LessonsMsg::Layout(v.into()))))
                @if l.index_failed {
                    div class="mt-8" {
                        p class="text-app-danger" { (t.s("load-failed", "Could not load your progress.")) }
                        button type="button" data-do=(act(&msg(LessonsMsg::LoadIndex))) class="mt-2 underline hover:text-app-text" {
                            (t.s("load-retry", "Try again"))
                        }
                    }
                } @else {
                    div aria-busy=[pending.then_some("true")] {
                        @if pending {
                            p role="status" class="sr-only" { (t.s("loading", "Loading lessons")) }
                            p aria-hidden="true" class="mt-6 min-h-5 text-sm" {}
                        }
                        @if complete {
                            p class="mt-6 text-sm" {
                                (link("/rmhtype/lessons/practice", "underline hover:text-app-accent", html! { (t.s("practice-link", "Practice your worst keys")) }))
                                span class="text-app-text-muted" { " " (t.s("practice-note", "A free drill built from the keys you miss most. It earns no stars.")) }
                            }
                        }
                        @for unit in &units {
                            section data-key={ (layout) "-" (unit) } aria-labelledby={ "unit-" (unit) } class="mt-8" {
                                h2 id={ "unit-" (unit) } class="text-lg font-semibold" { (heading(*unit)) }
                                ul class="mt-2 border-t border-app-border" {
                                    @for lesson in course.iter().filter(|x| x.unit == *unit) {
                                        li data-key=(&*lesson.id) class="border-b border-app-border" {
                                            (link(&["/rmhtype/lessons/", &lesson.id].concat(), "grid grid-cols-[1fr_auto] items-center gap-x-4 gap-y-1 py-3 hover:bg-app-surface-hover sm:grid-cols-[1fr_auto_5rem]", html! {
                                                span {
                                                    span class="font-medium" { (lesson_title(lesson)) }
                                                    @if !lesson.review { kbd class="ms-3 font-mono text-sm text-app-text-muted" { (new_keys(lesson)) } }
                                                    @if Some(&*lesson.id) == recommended {
                                                        span class="ms-3 rounded-app-sm border border-app-accent px-1.5 py-0.5 text-xs text-app-accent" { (t.s("recommended", "Recommended")) }
                                                    }
                                                }
                                                @if pending { (parts::skeleton("h-4 w-[52px]")) } @else { (stars(starred(&lesson.id), "")) }
                                                span class="col-span-2 font-mono text-xs text-app-text-muted sm:col-span-1 sm:text-end" {
                                                    @if pending {
                                                        span aria-hidden="true" class="flex h-4 items-center sm:justify-end" { (parts::skeleton("h-2.5 w-16")) }
                                                    } @else if let Some(row) = row(&lesson.id) {
                                                        (t.with("best-wpm", "Best {{wpm}} WPM", &[("wpm", &engine::num(engine::round(row.best_wpm)))]))
                                                    } @else {
                                                        (t.s("not-tried", "Not tried"))
                                                    }
                                                }
                                            }))
                                        }
                                    }
                                }
                            }
                        }
                        @for unit in lessons::missing_units(layout) {
                            section aria-labelledby={ "unit-" (unit) } class="mt-8" {
                                h2 id={ "unit-" (unit) } class="text-lg font-semibold" { (heading(*unit)) }
                                p class="mt-2 border-t border-app-border pt-3 text-sm text-app-text-muted" {
                                    @if layout == "azerty" {
                                        (layouts.s("not-in-azerty", "Not part of the AZERTY course. AZERTY digits and punctuation need Shift, and a full symbol course is still to come."))
                                    } @else {
                                        (layouts.s("not-in-course", "Not part of this course."))
                                    }
                                }
                            }
                        }
                        p class="mt-8 text-xs text-app-text-dim" {
                            (t.s("footnote", "Lesson runs never count toward a leaderboard. Your key timings feed your typing statistics."))
                        }
                    }
                }
            }
        }
    }
}

/// The text of a typed run and the field that takes its keys.
fn typed_text(typer: &Typer, label: &str) -> Html {
    let typed = &typer.run.typed;
    let words: Vec<&str> = typer.text.split(' ').collect();
    let word = engine::units(&typer.text).iter().take(typed.len()).filter(|u| **u == 32).count();
    html! {
        p class="sr-only" aria-live="polite" { (words.get(word).copied().unwrap_or_default()) }
        input data-key="keys" data-typing="" value="" readonly aria-label=(label) autocomplete="off" autocapitalize="off"
            autocorrect="off" spellcheck="false" class="sr-only";
        div lang="en" dir="ltr" data-do=(act(&msg(LessonsMsg::Refocus)))
            class="rmhtype-passage select-none rounded-app border border-app-border p-5 text-2xl leading-relaxed" {
            div aria-hidden="true" {
                @for (i, c) in typer.text.chars().enumerate() {
                    span class={
                        (match typed.get(i) {
                            Some(typed) if typed.chars().eq([c]) => "rmhtype-char-correct",
                            Some(_) => "rmhtype-char-incorrect",
                            None => "rmhtype-char-untyped",
                        })
                        (if i == typed.len() { " rmhtype-cursor" } else { "" })
                    } { (c) }
                }
            }
        }
    }
}

fn refocus(label: &str) -> Html {
    html! {
        button type="button" data-refocus="" data-do=(act(&msg(LessonsMsg::Refocus))) class="underline hover:text-app-text" { (label) }
    }
}

fn keyboard(layout: &str, next: Option<char>) -> Html {
    let t = use_t("rmhtype-lessons");
    const KEY: &str = "flex h-9 min-w-0 flex-1 items-center justify-center rounded-app-sm border border-app-border bg-app-bg font-mono text-sm text-app-text-muted data-[next]:border-app-accent data-[next]:bg-app-accent data-[next]:text-app-accent-fg";
    let lit = next
        .filter(|c| *c != ' ')
        .map(|c| lessons::base_key(layout, c).map_or_else(|| c.to_lowercase().collect::<String>(), String::from));
    let shift = next
        .filter(|c| lessons::needs_shift(layout, *c))
        .map(|c| if lessons::finger(layout, c).is_some_and(|f| f < 4) { "right" } else { "left" });
    let shift_label = t.s("key-shift", "Shift");
    html! {
        div aria-hidden="true" class="mx-auto flex w-full max-w-xl select-none flex-col gap-1" {
            @for (i, row) in lessons::rows(layout).iter().enumerate() {
                div class={ "flex gap-1 " (["", "pl-[2%]", "pl-[4%]", "pl-[6%]"].get(i).copied().unwrap_or_default()) } {
                    @for key in row.chars() {
                        span class=(KEY) data-next=[lit.as_deref().filter(|l| l.chars().eq([key])).map(|_| "")] { (key) }
                    }
                }
            }
            div class="flex gap-1" {
                span class={ (KEY) " flex-[2]" } data-next=[(shift == Some("left")).then_some("")] { (shift_label) }
                span class={ (KEY) " flex-[6]" } data-next=[(next == Some(' ')).then_some("")] {}
                span class={ (KEY) " flex-[2]" } data-next=[(shift == Some("right")).then_some("")] { (shift_label) }
            }
        }
    }
}

pub fn lesson_key(app: &App, key: &Key) -> Option<Msg> {
    let typer = app.lessons.typer.as_ref().filter(|_| app.lessons.result.is_none())?;
    if typer.run.done() {
        return None;
    }
    if key.key == "Escape" {
        return Some(Msg::Go("/rmhtype/lessons".into()));
    }
    typed_key(key)
}

pub fn daily_key(app: &App, key: &Key) -> Option<Msg> {
    let on = app.lessons.practice == Practice::Typing
        || app.lessons.state.as_ref().is_some_and(|s| s.status == "running") && app.lessons.report.is_none();
    app.lessons.typer.as_ref().filter(|t| on && !t.run.done())?;
    typed_key(key)
}

/// Backspace and each character, once a press.
fn typed_key(key: &Key) -> Option<Msg> {
    let typed = key.key == "Backspace" || key.key.chars().count() == 1 && !key.repeat;
    typed.then(|| msg(LessonsMsg::Press(key.key.clone())))
}

pub fn lesson(app: &App) -> Html {
    let t = use_t("rmhtype-lessons");
    let l = &app.lessons;
    let id = lesson_id(app);
    let lesson = lessons::by_id(id);
    let layout = lesson.map_or(&*app.s.layout, |x| lessons::layout_of(&x.id));
    let title = lesson.map_or_else(|| t.s("practice-title", "Practice your worst keys").to_owned(), lesson_title);
    let page = |inner: Html| {
        html! {
            div class="app-page" {
                (parts::header(&app.s, t.s("back-to-lessons", "Lessons"), Back::To("/rmhtype/lessons", None), None, false))
                (inner)
            }
        }
    };
    let column = "mx-auto w-full max-w-3xl flex-1 p-4 md:p-8";
    if l.load_failed {
        return page(html! {
            div class=(column) {
                p class="text-app-danger" { (t.s("drill-failed", "Could not build a drill.")) }
                button type="button" data-do=(act(&msg(LessonsMsg::Again))) class="mt-3 underline hover:text-app-text" { (t.s("drill-retry", "Try again")) }
            }
        });
    }
    if let Some(result) = &l.result {
        return page(html! { div class=(column) { (lesson_result(app, lesson, result)) } });
    }
    let Some(typer) = &l.typer else {
        return page(html! {
            div class=(column) {
                h1 class="text-xl font-semibold" { (title) }
                p role="status" class="mt-4 text-app-text-muted" { (t.s("loading-drill", "Preparing your drill...")) }
            }
        });
    };
    let typed = &typer.run.typed;
    let text = &typer.run.text;
    let next = engine::char_at(text, typed.len()).chars().next();
    let mistake = typed.iter().enumerate().any(|(i, c)| *c != engine::char_at(text, i));
    let next = next.filter(|_| !mistake);
    let finger = next.and_then(|c| lessons::finger(layout, c));
    let shift = next.and_then(|c| lessons::shift_finger(layout, c));
    page(html! {
        div class="mx-auto w-full max-w-3xl flex-1 space-y-5 p-4 md:p-8" {
            div {
                h1 class="text-xl font-semibold" { (title) }
                @if let Some(lesson) = lesson.filter(|x| !x.review) {
                    p class="mt-1 text-sm text-app-text-muted" { (t.s("new-keys", "New keys")) " " kbd class="font-mono text-app-text" { (new_keys(lesson)) } }
                }
            }
            (typed_text(typer, t.s("input-label", "Type the text shown above")))
            div class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1 text-sm" {
                p class="text-app-text-muted" data-testid="lesson-guidance" {
                    @if mistake {
                        (t.s("guide-fix", "Press Backspace to fix the mistake."))
                    } @else if next == Some(' ') {
                        (t.s("guide-space", "Press the space bar with either thumb."))
                    } @else if let Some(finger) = finger {
                        (t.with("guide-finger", "Next key: use your {{finger}}.", &[("finger", &finger_name(finger))]))
                    }
                    " "
                    @if let Some(shift) = shift {
                        (t.with("guide-shift", "Hold Shift with your {{finger}}.", &[("finger", &finger_name(shift))]))
                    }
                }
                p class="font-mono text-app-text-muted" {
                    (t.with("live-accuracy", "Accuracy {{accuracy}}%", &[("accuracy", &engine::num(engine::round(typer.run.accuracy())))]))
                    " · " (typed.len()) "/" (text.len())
                }
            }
            (keyboard(layout, next))
            p class="text-xs text-app-text-dim" { (t.s("hint-escape", "Escape leaves the lesson without saving.")) }
            (refocus(t.s("hint-refocus", "Keep typing")))
        }
    })
}

fn lesson_result(app: &App, lesson: Option<&'static Lesson>, result: &run::Result) -> Html {
    let t = use_t("rmhtype-lessons");
    let l = &app.lessons;
    let stars_won = lesson.map_or(0, |x| lessons::stars_for(result.wpm, result.accuracy, x));
    let next = lesson.filter(|_| stars_won >= 1).and_then(|x| {
        let after = lessons::course(lessons::layout_of(&x.id)).get(x.n as usize).map(|n| &*n.id);
        lessons::by_id(l.next.as_deref().or(after)?)
    });
    const BUTTON: &str = "inline-flex items-center justify-center gap-2 rounded-app-sm px-4 py-2 text-sm font-semibold transition-colors pointer-coarse:min-h-11 ";
    let primary = [BUTTON, "bg-app-accent text-app-accent-fg hover:bg-app-accent-hover"].concat();
    let secondary = [BUTTON, "border border-app-border text-app-text hover:bg-app-surface-hover"].concat();
    let stat = |value: String, name: &str, class: &str, value_class: &str| {
        html! {
            div class=(class) {
                dd class={ "font-mono text-3xl font-semibold " (value_class) } { (value) }
                dt class="text-xs text-app-text-muted" { (name) }
            }
        }
    };
    html! {
        section aria-labelledby="lesson-result-title" {
            h2 id="lesson-result-title" class="text-2xl font-semibold" {
                @if lesson.is_none() { (t.s("result-title-practice", "Practice complete")) }
                @else if stars_won > 0 { (t.s("result-title-done", "Lesson complete")) }
                @else { (t.s("result-title-again", "Not quite yet")) }
            }
            @if let Some(lesson) = lesson {
                div class="mt-3 flex items-center gap-3" {
                    (stars(stars_won, "[&_svg]:size-7"))
                    p class="text-sm text-app-text-muted" {
                        @if stars_won == 3 { (t.s("result-stars-all", "Every target met.")) }
                        @else if stars_won > 0 { (t.s("result-stars-some", "Beat the next speed target for another star.")) }
                        @else { (t.with("result-stars-none", "Stars need {{accuracy}}% accuracy and the first speed target.", &[("accuracy", &lesson.targets.accuracy)])) }
                    }
                }
            }
            dl class="mt-6 grid grid-cols-3 border-y border-app-border text-center" {
                (stat(engine::num(engine::round(result.wpm)), t.s("stat-wpm", "WPM"), "py-4", "text-app-accent"))
                (stat([&engine::num(engine::round(result.accuracy)), "%"].concat(), t.s("stat-accuracy", "Accuracy"), "border-x border-app-border py-4", "text-app-accent"))
                (stat([&engine::fixed1(result.elapsed_ms / 1000.0), "s"].concat(), t.s("stat-time", "Time"), "py-4", ""))
            }
            @if let Some(lesson) = lesson {
                p class="mt-3 text-xs text-app-text-muted" {
                    (t.with("result-targets", "Targets: {{accuracy}}% accuracy, and {{one}}, {{two}} or {{three}} WPM for one, two or three stars.", &[
                        ("accuracy", &lesson.targets.accuracy), ("one", &lesson.targets.wpm.0), ("two", &lesson.targets.wpm.1), ("three", &lesson.targets.wpm.2)]))
                }
            }
            div class="mt-6" {
                h3 class="text-sm font-semibold" { (t.s("missed-title", "Keys you missed most")) }
                @if result.missed.is_empty() {
                    p class="mt-1 text-sm text-app-text-muted" { (t.s("missed-none", "No misses. Clean run.")) }
                } @else {
                    ul class="mt-2 flex flex-wrap gap-2" {
                        @for miss in &result.missed {
                            li class="rounded-app-sm border border-app-border px-2 py-1 text-sm" {
                                kbd class="font-mono" { @if miss.key == " " { (t.s("key-space", "space")) } @else { (miss.key) } }
                                span class="ms-2 text-app-text-muted" { (t.with("missed-count", "{{errors}} missed", &[("errors", &engine::num(miss.errors))])) }
                            }
                        }
                    }
                }
            }
            @if lesson.is_some() {
                p role="status" class="mt-4 text-sm text-app-text-muted" {
                    @match l.save {
                        Save::Saving => (t.s("save-saving", "Saving your progress...")),
                        Save::Saved => (t.s("save-saved", "Progress saved.")),
                        Save::Failed => {
                            span class="text-app-danger" { (t.s("save-error", "Your progress was not saved.")) } " "
                            button type="button" data-do=(act(&msg(LessonsMsg::SaveAgain))) class="underline hover:text-app-text" { (t.s("save-retry", "Try saving again")) }
                        }
                        Save::Idle => "",
                    }
                }
            }
            div class="mt-6 flex flex-wrap gap-3" {
                @if let Some(next) = next {
                    (link(&["/rmhtype/lessons/", &next.id].concat(), &primary, html! {
                        (t.s("action-next", "Next lesson"))
                        span class="sr-only" { (lesson_title(next)) }
                    }))
                }
                button type="button" data-do=(act(&msg(LessonsMsg::Again))) class=(if next.is_some() { &secondary } else { &primary }) {
                    (icon("RotateCcw", "size-4"))
                    (t.s("action-retry", "Try again"))
                }
                (link("/rmhtype/lessons", &secondary, html! { (t.s("action-all-lessons", "All lessons")) }))
            }
        }
    }
}

fn clock(ms: f64) -> String {
    let total = (ms / 1000.0).ceil().max(0.0) as i64;
    let seconds = total % 60;
    [(total / 60).to_string(), ":".into(), if seconds < 10 { "0".into() } else { String::new() }, seconds.to_string()]
        .concat()
}

fn typer_view(app: &App, timed: bool) -> Html {
    let t = use_t("rmhtype-daily");
    let Some(typer) = &app.lessons.typer else { return html! {} };
    let started = app.lessons.state.as_ref().and_then(|s| text::parse_instant(s.started_at.as_deref()?));
    let left = started.filter(|_| timed).map(|s| s + DAILY_WINDOW_MS - (app.s.clock + app.lessons.skew));
    html! {
        div class="space-y-4" {
            (typed_text(typer, t.s("input-label", "Type the text shown above")))
            p class="font-mono text-sm text-app-text-muted" {
                (t.with("live-accuracy", "Accuracy {{accuracy}}%", &[("accuracy", &engine::num(engine::round(typer.run.accuracy())))]))
                " · " (typer.run.typed.len()) "/" (typer.run.text.len())
                @if let Some(left) = left { " · " (t.with("time-left", "{{time}} left", &[("time", &clock(left))])) }
            }
            (refocus(t.s("refocus", "Keep typing")))
        }
    }
}

fn board_view(app: &App) -> Html {
    let t = use_t("rmhtype-daily");
    let l = &app.lessons;
    let day = l.board_key.split('&').next().unwrap_or_default();
    let you = t.s("board-you", "You");
    let line = |row: &BoardRow, mine: bool| {
        html! {
            li data-key=(row.user_id) aria-current=[mine.then_some("true")]
                class={ "grid grid-cols-[2.5rem_1fr_auto] items-center gap-3 border-b border-app-border py-2.5 text-sm" (if mine { " font-semibold" } else { "" }) } {
                span class="font-mono text-app-text-muted" { (engine::num(row.rank)) }
                span class="truncate" { @if mine && row.name.is_empty() { (you) } @else { (row.name) } }
                span class="font-mono text-app-text-muted" {
                    (t.with("board-score", "{{wpm}} wpm · {{accuracy}}%", &[("wpm", &engine::num(engine::round(row.wpm))), ("accuracy", &engine::num(engine::round(row.accuracy)))]))
                }
            }
        }
    };
    html! {
        section aria-labelledby="daily-board-title" class="space-y-4" {
            h2 id="daily-board-title" class="text-lg font-semibold" { (t.s("board-title", "Leaderboard")) }
            div class="flex flex-wrap items-center gap-3" {
                (parts::tabs(t.s("board-day-label", "Day"), false, &[
                    ("today", t.s("board-today", "Today"), None), ("yesterday", t.s("board-yesterday", "Yesterday"), None)],
                    if l.yesterday { "yesterday" } else { "today" }, |id| msg(LessonsMsg::Day(id.into()))))
                (parts::tabs(t.s("board-scope-label", "Who"), false, &[
                    ("global", t.s("board-everyone", "Everyone"), None), ("friends", t.s("board-friends", "Friends"), None)],
                    if l.friends { "friends" } else { "global" }, |id| msg(LessonsMsg::Scope(id.into()))))
            }
            p class="font-mono text-xs text-app-text-muted" { (text::iso_day(day)) }
            @if l.board_failed {
                div role="alert" class="space-y-2" {
                    p class="text-app-danger" { (t.s("board-failed", "Could not load the leaderboard.")) }
                    (button(Look::Default, Size::Default, &msg(LessonsMsg::ReloadBoard), false, html! { (t.s("retry", "Try again")) }))
                }
            } @else if let Some(board) = &l.board {
                @if board.rows.is_empty() {
                    p class="text-app-text-muted" {
                        @if l.friends { (t.s("board-empty-friends", "None of your friends have a score for this day yet.")) }
                        @else { (t.s("board-empty", "No scores for this day yet.")) }
                    }
                } @else {
                    ol {
                        @for row in &board.rows { (line(row, board.me.as_ref().is_some_and(|me| me.user_id == row.user_id))) }
                        @if let Some(me) = board.me.as_ref().filter(|me| !board.rows.iter().any(|r| r.user_id == me.user_id)) { (line(me, true)) }
                    }
                }
            } @else {
                div role="status" aria-busy="true" {
                    span class="sr-only" { (t.s("board-loading", "Loading the leaderboard…")) }
                    ol aria-hidden="true" {
                        @for i in 0..10 {
                            li class="grid grid-cols-[2.5rem_1fr_auto] items-center gap-3 border-b border-app-border py-2.5 text-sm" {
                                span class="flex h-5 items-center" { (parts::skeleton("h-3 w-4")) }
                                span class="flex h-5 items-center" { (parts::skeleton(["h-3 w-32", "h-3 w-24", "h-3 w-40"][i % 3])) }
                                span class="flex h-5 items-center" { (parts::skeleton("h-3 w-24")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn daily(app: &App) -> Html {
    let t = use_t("rmhtype-daily");
    let l = &app.lessons;
    let title = t.s("title", "Daily challenge");
    let page = |inner: Html| {
        html! {
            div class="app-page" {
                (parts::header(&app.s, t.s("back", "RMHType"), Back::To("/rmhtype", None), None, false))
                div class="mx-auto w-full max-w-3xl flex-1 space-y-8 p-4 md:p-8" { (inner) (board_view(app)) }
            }
        }
    };
    let Some(state) = &l.state else {
        return page(html! {
            div class="space-y-2" {
                h1 class="text-xl font-semibold" { (title) }
                div aria-hidden="true" class="flex h-5 items-center" { @if !l.failed { (parts::skeleton("h-3 w-48")) } }
            }
            @if l.failed {
                div role="alert" class="space-y-2" {
                    p class="text-app-danger" { (t.s("load-failed", "Could not load today’s challenge.")) }
                    (button(Look::Default, Size::Default, &msg(LessonsMsg::Load), false, html! { (t.s("retry", "Try again")) }))
                }
            } @else {
                div aria-busy="true" class="space-y-3" {
                    p role="status" class="sr-only" { (t.s("loading", "Loading today’s challenge...")) }
                    (parts::skeleton("h-32"))
                }
            }
        });
    };
    let streak = t.count("streak", "Streak: {{count}} day", "Streak: {{count}} days", state.streak as i64);
    let running = state.status == "running" && state.text.is_some() && state.started_at.is_some();
    let body = if running {
        html! {
            div class="space-y-4" {
                p class="text-app-text-muted" { (t.s("running-note", "Your attempt is running. If you reload, the clock keeps going and the text is shown again.")) }
                @if l.report.is_some() {
                    div role=(if l.send_failed { "alert" } else { "status" }) class="space-y-2" {
                        p class=(if l.send_failed { "text-app-danger" } else { "text-app-text-muted" }) {
                            @if l.send_failed { (t.s("send-failed", "Could not save your result.")) }
                            @else { (t.s("sending", "Saving your result...")) }
                        }
                        @if l.send_failed {
                            (parts::loading_button(Look::Default, Size::Default, &msg(LessonsMsg::Send), l.sending, false, html! { (t.s("retry", "Try again")) }))
                        }
                    }
                } @else {
                    (typer_view(app, true))
                }
            }
        }
    } else if l.practice == Practice::Typing && state.text.is_some() {
        html! {
            div class="space-y-4" {
                p class="text-app-text-muted" { (t.s("practice-note", "Practice run. It is not scored and not on the board.")) }
                (typer_view(app, false))
            }
        }
    } else if let Some(result) = l.practice_result.as_ref().filter(|_| l.practice == Practice::Done) {
        html! {
            section aria-labelledby="daily-practice-title" class="space-y-3" {
                h2 id="daily-practice-title" class="text-lg font-semibold" { (t.s("practice-done", "Practice complete")) }
                p class="font-mono text-app-text-muted" {
                    (t.with("board-score", "{{wpm}} wpm · {{accuracy}}%", &[("wpm", &engine::num(engine::round(result.wpm))), ("accuracy", &engine::num(engine::round(result.accuracy)))]))
                }
                div class="flex flex-wrap gap-3" {
                    (button(Look::Default, Size::Default, &msg(LessonsMsg::PracticeNow), false, html! { (t.s("practice-again", "Practice again")) }))
                    (button(Look::Ghost, Size::Default, &msg(LessonsMsg::PracticeClose), false, html! { (t.s("practice-close", "Done")) }))
                }
            }
        }
    } else if state.status == "ready" {
        html! {
            div class="space-y-4" {
                p { (t.count("ready-length", "Today’s passage is {{count}} character long.", "Today’s passage is {{count}} characters long.", state.passage_length as i64)) }
                p class="text-app-text-muted" { (t.s("ready-note", "Start uses today’s one scored attempt and begins the clock. You have 15 minutes. The text is shown once you start.")) }
                @if l.start_failed { p role="alert" class="text-app-danger" { (t.s("start-failed", "Could not start. Try again.")) } }
                (parts::loading_button(Look::Primary, Size::Default, &msg(LessonsMsg::Start), l.starting, false, html! { (t.s("start", "Start")) }))
            }
        }
    } else {
        html! {
            section aria-labelledby="daily-result-title" class="space-y-3" {
                h2 id="daily-result-title" class="text-lg font-semibold" {
                    @if state.status == "done" { (t.s("result-title", "Today’s result")) }
                    @else { (t.s("missed-title", "No score today")) }
                }
                @if let Some(result) = &state.result {
                    p role="status" class="font-mono" {
                        (t.with("result-line", "{{wpm}} wpm · {{accuracy}}% accuracy · {{seconds}} s", &[
                            ("wpm", &engine::num(engine::round(result.wpm))),
                            ("accuracy", &engine::num(engine::round(result.accuracy))),
                            ("seconds", &engine::fixed1(result.time_ms / 1000.0))]))
                    }
                    p { (t.with("result-rank", "Rank today: {{rank}}", &[("rank", &engine::num(result.rank))])) }
                    (parts::copy_button(&msg(LessonsMsg::Share), t.s("share", "Copy result"), l.copied))
                } @else {
                    p role="status" class="text-app-text-muted" {
                        @if l.rejected {
                            (t.s("rejected-note", "Your result was rejected as implausible, so this attempt has no score and cannot be retried. You can still practice the passage."))
                        } @else {
                            (t.s("missed-note", "The attempt was not finished within 15 minutes, so it has no score. You can still practice the passage."))
                        }
                    }
                }
                @if state.text.is_some() {
                    div {
                        (button(Look::Ghost, Size::Default, &msg(LessonsMsg::PracticeNow), false, html! { (t.s("practice", "Practice this passage")) }))
                    }
                }
            }
        }
    };
    page(html! {
        div class="space-y-2" {
            h1 class="text-xl font-semibold" { (title) }
            p class="font-mono text-sm text-app-text-muted" { (text::iso_day(&state.day)) " · " (streak) }
        }
        div { (body) }
    })
}
