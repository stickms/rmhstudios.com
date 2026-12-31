//! `/rmhstudy` (`components/rmhstudy/RmhStudyLanding.tsx` and `BodyDoublePanel.tsx`).

use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use super::icons::{self, icon};
use super::wire::{InRoom, Nothing, Phase, PublicRoom, Reply, Settings};
use super::{App, Kind, Msg as Top, chrome, fmt, glue, landing_act};

const PRESETS: [&str; 8] =
    ["math", "science", "programming", "languages", "writing", "humanities", "exam-prep", "reading"];

fn long(n: u32) -> String {
    use_t("f-calendar").count("bd-minutes", "{{count}} min", "{{count}} min", i64::from(n)).into_owned()
}

/// The preset's name in the reader's language.
fn preset_name(id: &str) -> &'static str {
    let t = use_t("f-calendar");
    match id {
        "math" => t.s("subject-math", "Math"),
        "science" => t.s("subject-science", "Science"),
        "programming" => t.s("subject-programming", "Programming"),
        "languages" => t.s("subject-languages", "Languages"),
        "writing" => t.s("subject-writing", "Writing"),
        "humanities" => t.s("subject-humanities", "Humanities"),
        "exam-prep" => t.s("subject-exam-prep", "Exam prep"),
        _ => t.s("subject-reading", "Reading"),
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Waiting {
    pub request_id: String,
    pub subject: String,
    pub length_min: u32,
    pub starts_at: String,
    pub mode: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Match {
    pub id: String,
    pub room_code: String,
    pub subject: String,
    pub length_min: u32,
    pub starts_at: String,
    pub ends_at: String,
    pub partner: Person,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Buddy {
    pub waiting: Vec<Waiting>,
    pub matches: Vec<Match>,
}

#[derive(Deserialize)]
struct Streak {
    streak: StreakOf,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreakOf {
    current: i64,
    studied_today: bool,
}

#[derive(Deserialize)]
struct Matched {
    matched: bool,
}

pub struct Landing {
    pub code: String,
    pub work: u32,
    pub short: u32,
    pub long: u32,
    pub sessions: u32,
    pub rooms: Vec<PublicRoom>,
    /// The streak to keep, when today has no session yet.
    keep: Option<i64>,
    preset: Option<&'static str>,
    custom: String,
    length: u32,
    /// `now`, or a slot's start in milliseconds.
    when: String,
    busy: bool,
    buddy: Buddy,
    /// The matches already known, once the first answer is in.
    known: Option<Vec<String>>,
}

impl Default for Landing {
    fn default() -> Self {
        Self {
            code: String::new(),
            work: 25,
            short: 5,
            long: 15,
            sessions: 4,
            rooms: Vec::new(),
            keep: None,
            preset: Some("math"),
            custom: String::new(),
            length: 25,
            when: "now".to_owned(),
            busy: false,
            buddy: Buddy::default(),
            known: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Code(String),
    Join,
    JoinRoom(String),
    Work(String),
    Short(String),
    Long(String),
    Sessions(String),
    Create,
    Refresh,
    Streak(Reply),
    Preset(String),
    Custom(String),
    Length(u32),
    When(String),
    Find,
    Found(Reply),
    Status(Reply),
    Cancel(String),
    Cancelled,
}

fn refresh(cx: &mut Cx<Top>) {
    cx.get("/api/study-buddy", |answer| Top::Landing(Msg::Status(answer.into())));
}

pub fn arrive(app: &mut App, cx: &mut Cx<Top>) {
    if app.connected() {
        cx.emit("rmhstudy:room:browse", &Nothing {});
    }
    let zone = fmt::time_zone().map_or_else(String::new, |zone| ["?tz=", &zone.replace('/', "%2F")].concat());
    cx.get(&["/api/rmhstudy/history", &zone].concat(), |answer| Top::Landing(Msg::Streak(answer.into())));
    refresh(cx);
}

pub fn tick(app: &mut App, n: u32, cx: &mut Cx<Top>) {
    if n.is_multiple_of(10) && app.connected() {
        cx.emit("rmhstudy:room:browse", &Nothing {});
    }
    // Only while something is waiting.
    if n.is_multiple_of(5) && !app.landing.buddy.waiting.is_empty() && glue::visible() {
        refresh(cx);
    }
}

fn number(text: &str, had: u32) -> u32 {
    text.parse().unwrap_or(had)
}

fn join(code: &str, app: &mut App, cx: &mut Cx<Top>) {
    if app.connected() {
        cx.emit("rmhstudy:room:join", &InRoom { room_code: code });
    }
}

#[derive(Serialize)]
struct Create {
    settings: Settings,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ask {
    subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<&'static str>,
    length_min: u32,
    starts_at: Option<String>,
}

fn subject(landing: &Landing) -> String {
    landing.preset.map_or_else(|| landing.custom.trim().to_owned(), |id| preset_name(id).to_owned())
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    let t = use_t("c-rmhstudy");
    let calendar = use_t("f-calendar");
    let landing = &mut app.landing;
    match msg {
        Msg::Code(text) => landing.code = text.to_uppercase().chars().take(6).collect(),
        Msg::Join => {
            let code = landing.code.trim().to_uppercase();
            if code.chars().count() == 6 {
                join(&code, app, cx);
            } else {
                app.toast(Kind::Warning, t.s("room-code-length", "Room code must be 6 characters"), cx);
            }
        }
        Msg::JoinRoom(code) => join(&code, app, cx),
        Msg::Work(v) => landing.work = number(&v, landing.work),
        Msg::Short(v) => landing.short = number(&v, landing.short),
        Msg::Long(v) => landing.long = number(&v, landing.long),
        Msg::Sessions(v) => landing.sessions = number(&v, landing.sessions),
        Msg::Create => {
            let ms = |minutes: u32| f64::from(minutes) * 60_000.0;
            let settings = Settings {
                work_duration_ms: ms(landing.work),
                short_break_ms: ms(landing.short),
                long_break_ms: ms(landing.long),
                sessions_before_long_break: f64::from(landing.sessions),
                auto_start_breaks: true,
                auto_start_work: false,
            };
            if app.connected() {
                cx.emit("rmhstudy:room:create", &Create { settings });
            }
        }
        Msg::Refresh => {
            if app.connected() {
                cx.emit("rmhstudy:room:browse", &Nothing {});
            }
        }
        Msg::Streak(reply) => {
            let found = reply.found::<Streak>().map(|found| found.streak);
            landing.keep = found.filter(|s| s.current > 0 && !s.studied_today).map(|s| s.current);
        }
        Msg::Preset(id) => landing.preset = PRESETS.into_iter().find(|p| *p == id),
        Msg::Custom(text) => {
            landing.preset = if text.trim().is_empty() { Some("math") } else { None };
            landing.custom = text.chars().take(60).collect();
        }
        Msg::Length(n) => landing.length = n,
        Msg::When(when) => landing.when = when,
        Msg::Find => {
            let subject = subject(landing);
            if subject.chars().count() < 2 || landing.busy {
                return;
            }
            landing.busy = true;
            let ask = Ask {
                subject,
                preset: landing.preset,
                length_min: landing.length,
                starts_at: landing.when.parse::<f64>().ok().map(fmt::iso),
            };
            cx.send("POST", "/api/study-buddy", Some(&ask), |answer| Top::Landing(Msg::Found(answer.into())));
        }
        Msg::Found(reply) => {
            landing.busy = false;
            match reply.found::<Matched>() {
                Some(found) => {
                    let said = if found.matched {
                        calendar.s("request-matched", "Matched! Your study room link is below.")
                    } else if landing.when == "now" {
                        calendar.s("request-waiting-now", "Looking for a partner. Stay on this page.")
                    } else {
                        calendar.s("request-waiting-slot", "Slot booked. We will tell you when someone joins it.")
                    };
                    app.toast(Kind::Success, said, cx);
                    refresh(cx);
                }
                None => {
                    let said = reply.error();
                    let said =
                        said.unwrap_or_else(|| calendar.s("request-error", "Could not send your request.").to_owned());
                    app.toast(Kind::Error, said, cx);
                }
            }
        }
        Msg::Status(reply) => {
            let Some(next) = reply.found::<Buddy>() else { return };
            let mut new = Vec::new();
            // A match that arrived while this page was open: the partner asked after us.
            if let Some(known) = &landing.known {
                for found in next.matches.iter().filter(|m| !known.contains(&m.id)) {
                    let name = found.partner.name.as_ref().or(found.partner.handle.as_ref());
                    let name = name.map_or("", String::as_str);
                    new.push(calendar.with("matched-toast", "Study buddy found: {{name}}", &[("name", &name)]));
                }
            }
            landing.known = Some(next.matches.iter().map(|m| m.id.clone()).collect());
            landing.buddy = next;
            for said in new {
                app.toast(Kind::Success, said, cx);
            }
        }
        Msg::Cancel(id) => {
            let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
            cx.send("DELETE", &["/api/study-buddy?requestId=", &id].concat(), None::<&()>, |_| {
                Top::Landing(Msg::Cancelled)
            });
        }
        Msg::Cancelled => refresh(cx),
    }
}

/// A link to another page of the app, as a row.
fn entry(href: &str, body: &'static str, title: &str, sub: Option<&str>) -> Html {
    html! {
        a href=(href) data-nav class="group flex w-full items-center gap-4 rounded-app surface-card p-5 text-left transition-colors hover:border-app-accent" {
            div class="rounded-app-sm bg-app-bg p-3" { (icon(body, "h-6 w-6 text-app-accent")) }
            div class="min-w-0 flex-1" {
                h3 class="font-semibold" { (title) }
                @if let Some(sub) = sub { p class="text-sm text-app-text-muted" { (sub) } }
            }
            (icon(icons::ARROW_RIGHT, "h-5 w-5 shrink-0 text-app-text-muted rtl-flip"))
        }
    }
}

fn slider(id: &str, label: &str, range: (u32, u32, u32), value: u32, msg: Msg) -> Html {
    html! {
        div {
            label for=(id) class="block text-xs font-medium mb-1 text-app-text-muted" { (label) }
            input id=(id) type="range" min=(range.0) max=(range.1) step=(range.2) value=(value)
                data-input=(landing_act(msg)) class="w-full accent-app-accent min-h-11";
        }
    }
}

fn phase_name(phase: Phase) -> &'static str {
    let t = use_t("c-rmhstudy");
    match phase {
        Phase::Idle => t.s("phase-waiting", "Waiting"),
        Phase::Working => t.s("phase-focusing", "Focusing"),
        Phase::ShortBreak => t.s("phase-short-break-rmh-study-landing", "Short break"),
        Phase::LongBreak => t.s("phase-long-break-rmh-study-landing", "Long break"),
    }
}

const PANEL: &str = "rounded-app app-glass p-6";

pub fn view(app: &App) -> Html {
    let t = use_t("c-rmhstudy");
    let tools = use_t("f-tools");
    let focus = use_t("rmhstudy-focus");
    let streaks = use_t("rmhstudy-streaks");
    let l = &app.landing;
    let off = !app.connected();
    html! {
        div class="app-page" {
            (chrome::header(app, chrome::Bar { back: t.s("apps", "Apps"), code: None, left: html! {} }))
            div class="flex-1 p-4 md:p-8" {
                div class="max-w-4xl mx-auto space-y-8" {
                    div class="text-center py-8" {
                        div class="inline-flex items-center gap-2 mb-4" {
                            (icon(icons::BOOK_OPEN, "h-8 w-8 text-app-accent"))
                            h2 class="wash-ul text-3xl font-bold" { "RMH Study" }
                        }
                        p class="text-app-text-muted max-w-md mx-auto" {
                            (t.s("hero-subtitle", "Study together with synced Pomodoro timers. Create a room, invite friends, and stay focused."))
                        }
                    }
                    a href="/study" class="group w-full flex items-center gap-4 rounded-app surface-card p-5 text-left transition-colors hover:border-app-accent" {
                        div class="rounded-app-sm p-3 bg-app-bg" { (icon(icons::LAYERS, "h-6 w-6 text-app-accent")) }
                        div class="flex-1 min-w-0" {
                            h3 class="font-semibold flex items-center gap-2" { (t.s("flashcards", "Flashcards")) }
                            p class="text-sm text-app-text-muted" {
                                (t.s("flashcards-subtitle", "Drill solo with flashcard decks and an AI tutor — spaced repetition, your pace."))
                            }
                        }
                        (icon(icons::ARROW_RIGHT, "h-5 w-5 shrink-0 text-app-text-muted rtl-flip"))
                    }
                    (entry("/rmhstudy/planner", icons::CALENDAR_CHECK, tools.s("plan-link-title", "Exam planner"),
                        Some(tools.s("plan-link-sub", "Turn an exam date and topics into a day-by-day plan, then start each block in a room."))))
                    (entry("/rmhstudy/history", icons::CHART_COLUMN, focus.s("link-title", "Focus history"), None))

                    div class="grid md:grid-cols-2 gap-6" {
                        div class=(PANEL) {
                            h2 class="text-xl font-semibold mb-4 flex items-center gap-2" {
                                (icon(icons::CLOCK, "h-5 w-5 text-app-accent")) (t.s("create-study-room", "Create Study Room"))
                            }
                            div class="space-y-3 mb-4" {
                                (slider("study-work-duration",
                                    &t.with("work-duration", "Work Duration: {{minutes}} min", &[("minutes", &l.work)]),
                                    (5, 120, 5), l.work, Msg::Work("$value".into())))
                                div class="grid grid-cols-2 gap-3" {
                                    (slider("study-short-break",
                                        &t.with("short-break-rmh-study-landing", "Short Break: {{minutes}} min", &[("minutes", &l.short)]),
                                        (1, 30, 1), l.short, Msg::Short("$value".into())))
                                    (slider("study-long-break",
                                        &t.with("long-break-rmh-study-landing", "Long Break: {{minutes}} min", &[("minutes", &l.long)]),
                                        (5, 60, 5), l.long, Msg::Long("$value".into())))
                                }
                                (slider("study-sessions",
                                    &t.with("sessions-before-long-break-rmh-study-landing", "Sessions before long break: {{sessions}}", &[("sessions", &l.sessions)]),
                                    (2, 8, 1), l.sessions, Msg::Sessions("$value".into())))
                            }
                            button type="button" data-do=(landing_act(Msg::Create)) disabled[off]
                                class="w-full py-3 rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover" {
                                (t.s("create-room", "Create Room"))
                            }
                        }
                        div class=(PANEL) {
                            h2 class="text-xl font-semibold mb-4 flex items-center gap-2" {
                                (icon(icons::USERS, "h-5 w-5 text-app-accent")) (t.s("join-study-room", "Join Study Room"))
                            }
                            div class="flex gap-2" {
                                input type="text" maxlength="6" value=(l.code) placeholder="ABCDEF"
                                    aria-label=(t.s("field-room-code", "Room code"))
                                    data-input=(landing_act(Msg::Code("$value".into())))
                                    data-enter=(landing_act(Msg::Join))
                                    class="w-10 min-w-0 flex-1 px-4 py-3 rounded-app-sm font-mono text-lg uppercase tracking-widest text-center border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                                button type="button" data-do=(landing_act(Msg::Join))
                                    disabled[off || l.code.trim().chars().count() != 6]
                                    class="px-6 py-3 rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover" {
                                    (t.s("join", "Join"))
                                }
                            }
                        }
                    }

                    div class=(PANEL) {
                        div class="flex items-center justify-between mb-4" {
                            h2 class="text-lg font-semibold flex items-center gap-2" {
                                (icon(icons::GLOBE, "h-5 w-5 text-app-accent")) (t.s("public-study-rooms", "Public Study Rooms"))
                            }
                            button type="button" data-do=(landing_act(Msg::Refresh)) title=(t.s("refresh", "Refresh"))
                                aria-label=(t.s("refresh", "Refresh"))
                                class="inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted hover:text-app-text hover:bg-app-surface-hover transition-colors" {
                                (icon(icons::REFRESH_CW, "h-4 w-4"))
                            }
                        }
                        @if l.rooms.is_empty() {
                            p class="text-sm text-app-text-muted text-center py-4" { (t.s("no-public-rooms", "No public rooms available. Create one!")) }
                        } @else {
                            div class="space-y-2" {
                                @for r in &l.rooms {
                                    button type="button" data-key=(r.room_code) data-do=(landing_act(Msg::JoinRoom(r.room_code.clone())))
                                        class="w-full flex items-center justify-between p-3 rounded-app-sm bg-app-bg border border-app-border hover:border-app-accent transition-colors text-left" {
                                        div {
                                            div class="font-medium text-sm" { (t.with("hosts-room", "{{host}}'s room", &[("host", &r.host_user_name)])) }
                                            div class="text-xs text-app-text-muted mt-0.5" {
                                                (t.with("min-focus", "{{minutes}} min focus", &[("minutes", &((r.work_duration_ms / 60_000.0).round()))]))
                                                " · " (phase_name(r.timer_phase))
                                            }
                                        }
                                        div class="text-xs font-mono text-app-text-muted" { (r.member_count) "/" (r.max_members) }
                                    }
                                }
                            }
                        }
                    }

                    // Both arrive after the first paint, so they come last.
                    @if let Some(current) = l.keep {
                        p data-key="streak" class="flex items-center gap-3 rounded-app surface-card p-4 text-sm" {
                            (icon(icons::FLAME, "h-5 w-5 shrink-0 text-app-accent"))
                            (streaks.count("study-today", "Study today to keep your {{count}}-day streak", "Study today to keep your {{count}}-day streak", current))
                        }
                    }
                    (buddy(app))
                }
            }
        }
    }
}

const CHIP: &str = "rounded-full border px-3 py-1.5 text-sm transition-colors";

fn chip(chosen: bool) -> String {
    let tone = if chosen {
        "border-app-accent bg-app-accent text-app-accent-fg"
    } else {
        "border-app-border hover:border-app-accent"
    };
    [CHIP, " ", tone].concat()
}

/// The next 48 hours' half-hour starts, at least half an hour ahead (`studySlotOptions`).
fn slots(now: f64) -> impl Iterator<Item = f64> {
    let minute = 60_000.0;
    let start = ((now + 30.0 * minute) / (30.0 * minute)).ceil() * 30.0;
    (0..96).map(move |i| (start + f64::from(i) * 30.0) * minute)
}

fn buddy(app: &App) -> Html {
    let t = use_t("f-calendar");
    let l = &app.landing;
    let ready = subject(l).chars().count() >= 2 && !l.busy;
    let has = !l.buddy.waiting.is_empty() || !l.buddy.matches.is_empty();
    let field = "w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm";
    html! {
        section data-key="buddy" aria-labelledby="body-double-title" class="rounded-app app-glass p-6" {
            h2 id="body-double-title" class="mb-1 flex items-center gap-2 text-xl font-semibold" {
                (icon(icons::USERS, "h-5 w-5 text-app-accent")) (t.s("bd-title", "Study with a buddy"))
            }
            p class="mb-4 text-sm text-app-text-muted" {
                (t.s("bd-subtitle", "Get matched with someone studying the same subject at the same time. You each work on your own thing, together."))
            }
            div class="space-y-4" {
                div {
                    p class="mb-2 text-xs font-medium text-app-text-muted" { (t.s("bd-subject", "Subject")) }
                    div class="flex flex-wrap gap-2" role="group" aria-label=(t.s("bd-subject", "Subject")) {
                        @for id in PRESETS {
                            button type="button" aria-pressed=((l.preset == Some(id)).to_string())
                                data-do=(landing_act(Msg::Preset(id.to_owned()))) class=(chip(l.preset == Some(id))) {
                                (preset_name(id))
                            }
                        }
                    }
                    label class="mt-3 block text-xs font-medium text-app-text-muted" for="bd-custom" { (t.s("bd-custom", "Or something else")) }
                    input id="bd-custom" value=(l.custom) maxlength="60" placeholder=(t.s("bd-custom-ph", "Organic chemistry"))
                        data-input=(landing_act(Msg::Custom("$value".into()))) class={ "mt-1 " (field) };
                }
                div class="grid gap-4 sm:grid-cols-2" {
                    div {
                        p class="mb-2 text-xs font-medium text-app-text-muted" { (t.s("bd-length", "Length")) }
                        div class="flex gap-2" role="group" aria-label=(t.s("bd-length", "Length")) {
                            @for n in [25u32, 50] {
                                button type="button" aria-pressed=((l.length == n).to_string())
                                    data-do=(landing_act(Msg::Length(n))) class=(chip(l.length == n)) {
                                    (long(n))
                                }
                            }
                        }
                    }
                    div {
                        label class="mb-2 block text-xs font-medium text-app-text-muted" for="bd-when" { (t.s("bd-when", "When")) }
                        select id="bd-when" data-change=(landing_act(Msg::When("$value".into()))) class=(field) {
                            option value="now" selected[l.when == "now"] { (t.s("bd-now", "Right now")) }
                            @for slot in slots(app.now) {
                                @let value = slot.to_string();
                                option data-key=(value) value=(value) selected[l.when == value] { (fmt::slot(slot)) }
                            }
                        }
                    }
                }
                button type="button" data-do=(landing_act(Msg::Find)) disabled[!ready]
                    class="w-full rounded-app-sm bg-app-accent py-3 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:cursor-not-allowed disabled:opacity-50" {
                    (t.s("bd-find", "Find a study buddy"))
                }
            }
            @if has {
                div class="mt-6 space-y-3" aria-live="polite" {
                    @for m in &l.buddy.matches {
                        @let starts = fmt::parse_time(&m.starts_at);
                        @let open = app.now >= starts - 300_000.0 && app.now <= fmt::parse_time(&m.ends_at);
                        @let name = m.partner.name.as_ref().or(m.partner.handle.as_ref()).map_or("", String::as_str);
                        div data-key=(m.id) class="flex flex-wrap items-center justify-between gap-3 rounded-app-sm border border-app-accent p-3" {
                            div class="min-w-0" {
                                p class="font-semibold" { (m.subject) " · " (long(m.length_min)) }
                                p class="text-sm text-app-text-muted" { (t.with("bd-with", "With {{name}}", &[("name", &name)])) " · " (fmt::slot(starts)) }
                            }
                            @if open {
                                a href=(["/rmhstudy/", &m.room_code, "?bd=", &m.id].concat())
                                    class="rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg hover:bg-app-accent-hover" {
                                    (t.s("bd-open-room", "Open the room"))
                                }
                            } @else {
                                span class="text-sm text-app-text-muted" { (t.s("bd-opens-soon", "Opens 5 minutes before")) }
                            }
                        }
                    }
                    @for w in &l.buddy.waiting {
                        div data-key=(w.request_id) class="flex flex-wrap items-center justify-between gap-3 rounded-app-sm border border-app-border p-3" {
                            p class="text-sm" {
                                @if w.mode == "now" {
                                    (t.count("bd-waiting-now", "Looking for a {{subject}} partner ({{count}} min)…",
                                        "Looking for a {{subject}} partner ({{count}} min)…", i64::from(w.length_min))
                                        .replace("{{subject}}", &w.subject))
                                } @else {
                                    (t.count("bd-waiting-slot", "{{subject}}, {{count}} min, {{time}}: waiting for someone to join the slot",
                                        "{{subject}}, {{count}} min, {{time}}: waiting for someone to join the slot", i64::from(w.length_min))
                                        .replace("{{time}}", &fmt::slot(fmt::parse_time(&w.starts_at)))
                                        .replace("{{subject}}", &w.subject))
                                }
                            }
                            button type="button" data-do=(landing_act(Msg::Cancel(w.request_id.clone())))
                                class="min-h-11 rounded-app-sm border border-app-border px-3 py-1.5 text-sm hover:border-app-accent" {
                                (t.s("bd-cancel", "Cancel"))
                            }
                        }
                    }
                }
            }
        }
    }
}
