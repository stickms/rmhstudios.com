//! `/rmhstudy/{code}` (`components/rmhstudy/RmhStudyRoomPage.tsx`, `QuizStartDialog.tsx`, `ChatPanel.tsx`).

use std::collections::BTreeMap;

use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use super::icons::{self, icon};
use super::wire::{ChatLine, InRoom, Phase, Reply, Room, Settings};
use super::{App, Kind, Msg as Top, Route, chrome, fmt, glue, quiz, room_act};
use crate::engine::media;

const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];
/// What the smile offers. The site's searchable picker and `:names:` are on the React page alone.
const EMOJI: [&str; 32] = [
    "😀", "😄", "😂", "🙂", "😉", "😊", "😍", "😎", "🤔", "😅", "😭", "😴", "🤯", "🥳", "🙏", "👍", "👎", "👏", "🙌",
    "💪", "👀", "❤️", "🔥", "✨", "🎉", "💯", "✅", "❌", "📚", "☕", "⏰", "🚀",
];
const QUIZ_COUNTS: [u32; 3] = [5, 10, 15];

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Session,
    Members,
    Chat,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Deck {
    id: String,
    title: String,
    is_public: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Decks {
    mine: Vec<Deck>,
    shared: Vec<Deck>,
}

struct QuizDialog {
    decks: Option<Result<Decks, ()>>,
    deck: Option<String>,
    count: u32,
    confirmed: bool,
}

/// What a room's page holds that goes when the page does.
#[derive(Default)]
pub struct RoomPage {
    task: String,
    chat: String,
    tab: Tab,
    unread: usize,
    pub chat_seen: usize,
    settings: bool,
    ban: Option<(String, String)>,
    reason: String,
    ban_list: bool,
    quiz: Option<QuizDialog>,
    emoji: bool,
    reacting: Option<String>,
    /// A Tenor page's picture: asked for, then found or not.
    gifs: BTreeMap<String, Option<String>>,
    broken: Vec<String>,
}

impl RoomPage {
    /// The chat is `len` lines long after `added` came.
    fn count(&mut self, len: usize, added: usize) {
        if self.tab == Tab::Chat {
            self.unread = 0;
        } else if self.chat_seen > 0 {
            self.unread += added;
        }
        self.chat_seen = len;
    }

    pub fn chat_grew(&mut self, len: usize) {
        self.count(len, len.saturating_sub(self.chat_seen));
    }

    pub fn chat_added(&mut self, added: usize) {
        let len = self.chat_seen + added;
        self.count(len, added);
    }

    /// Escape, on whatever stands over the page.
    pub fn close(&mut self) {
        (self.settings, self.ban, self.ban_list, self.quiz) = (false, None, false, None);
        (self.emoji, self.reacting) = (false, None);
        self.reason.clear();
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Control {
    Start,
    Pause,
    Resume,
    Skip,
    Reset,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Setting {
    Work,
    Short,
    Long,
    Sessions,
    AutoBreaks,
    AutoWork,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Leave,
    Copy,
    Chat(String),
    Send,
    Emoji,
    Insert(String),
    Reacting(String),
    React(String, String),
    Kick(String),
    AskBan(String),
    Reason(String),
    CancelBan,
    Ban,
    Public,
    Set(Setting, f64),
    Sessions(String),
    Timer(Control),
    Task(String),
    AddTask,
    Toggle(String),
    Delete(String),
    Tab(Tab),
    Settings(bool),
    BanList(bool),
    Unban(String),
    Answer(usize),
    StopQuiz,
    CloseQuiz,
    Quiz(bool),
    Decks(Reply),
    Deck(String),
    Count(u32),
    Confirm(String),
    StartQuiz,
    /// A picture was asked for, answered, or did not load.
    Resolve(String),
    Resolved(String, Reply),
    Broke(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Say<'a> {
    room_code: &'a str,
    message: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct React<'a> {
    message_id: &'a str,
    emoji: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnMember<'a> {
    room_code: &'a str,
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetSettings<'a, T> {
    room_code: &'a str,
    settings: &'a T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetPublic {
    is_public: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnTask<'a> {
    room_code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    task_id: Option<&'a str>,
}

#[derive(Serialize)]
struct Choice {
    choice: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StartQuiz<'a> {
    deck_id: &'a str,
    count: u32,
    confirm_private: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gif {
    gif_url: String,
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            let hex = |n: u8| char::from_digit(u32::from(n), 16).unwrap_or('0').to_ascii_uppercase();
            out.extend(['%', hex(byte >> 4), hex(byte & 15)]);
        }
    }
    out
}

impl Settings {
    fn with(&self, setting: Setting, value: f64) -> Settings {
        let mut next = self.clone();
        match setting {
            Setting::Work => next.work_duration_ms = value,
            Setting::Short => next.short_break_ms = value,
            Setting::Long => next.long_break_ms = value,
            Setting::Sessions => next.sessions_before_long_break = value,
            Setting::AutoBreaks => next.auto_start_breaks = value != 0.0,
            Setting::AutoWork => next.auto_start_work = value != 0.0,
        }
        next
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    let t = use_t("c-rmhstudy");
    let Route::Room(code) = app.route.clone() else { return };
    let connected = app.connected();
    // Nothing is queued: what is said while the hub is away is lost, as in React.
    let page = &mut app.room_page;
    let room = app.room.as_ref();
    match msg {
        Msg::Leave => {
            if connected {
                cx.emit("rmhstudy:room:leave", &InRoom { room_code: &code });
            }
            app.leave_room();
            app.go(Route::Landing, false, cx);
        }
        Msg::Copy => {
            glue::copy_link(cx, ["/rmhstudy/", &code].concat());
            app.toast(Kind::Info, t.s("invite-link-copied", "Invite link copied!"), cx);
        }
        Msg::Chat(text) => page.chat = text.chars().take(300).collect(),
        Msg::Send => {
            let line = page.chat.trim();
            if !line.is_empty() {
                if connected {
                    cx.emit("rmhstudy:room:chat", &Say { room_code: &code, message: line });
                }
                page.chat.clear();
                page.emoji = false;
            }
        }
        Msg::Emoji => page.emoji = !page.emoji,
        Msg::Insert(emoji) => {
            if page.chat.chars().count() + emoji.chars().count() <= 300 {
                page.chat.push_str(&emoji);
            }
            page.emoji = false;
            cx.focus("[data-chat-field]");
        }
        Msg::Reacting(id) => page.reacting = (page.reacting.as_deref() != Some(&id)).then_some(id),
        Msg::React(message_id, emoji) => {
            page.reacting = None;
            if connected {
                cx.emit("rmhstudy:chat:react", &React { message_id: &message_id, emoji: &emoji });
            }
        }
        Msg::Kick(target) => {
            if connected {
                let on = OnMember { room_code: &code, target_user_id: &target, reason: None };
                cx.emit("rmhstudy:room:kick", &on);
            }
        }
        Msg::AskBan(id) => {
            let name = room.and_then(|room| room.members.iter().find(|m| m.user_id == id));
            page.ban = name.map(|member| (id, member.user_name.clone()));
        }
        Msg::Reason(text) => page.reason = text.chars().take(200).collect(),
        Msg::CancelBan => (page.ban, page.reason) = (None, String::new()),
        Msg::Ban => {
            if let Some((target, _)) = page.ban.take() {
                let reason = Some(page.reason.trim()).filter(|reason| !reason.is_empty());
                if connected {
                    cx.emit("rmhstudy:room:ban", &OnMember { room_code: &code, target_user_id: &target, reason });
                }
                page.reason.clear();
            }
        }
        Msg::Public => {
            if let Some(room) = room.filter(|_| connected) {
                let settings = SetPublic { is_public: !room.is_public };
                cx.emit("rmhstudy:room:settings", &SetSettings { room_code: &code, settings: &settings });
            }
        }
        Msg::Set(setting, value) => {
            if let Some(room) = room.filter(|_| connected) {
                let settings = room.settings.with(setting, value);
                cx.emit("rmhstudy:room:settings", &SetSettings { room_code: &code, settings: &settings });
            }
        }
        Msg::Sessions(text) => {
            if let Ok(value) = text.parse() {
                update(app, Msg::Set(Setting::Sessions, value), cx);
            }
        }
        Msg::Timer(control) => {
            let name = match control {
                Control::Start => "rmhstudy:timer:start",
                Control::Pause => "rmhstudy:timer:pause",
                Control::Resume => "rmhstudy:timer:resume",
                Control::Skip => "rmhstudy:timer:skip",
                Control::Reset => "rmhstudy:timer:reset",
            };
            if connected {
                cx.emit(name, &InRoom { room_code: &code });
            }
        }
        Msg::Task(text) => page.task = text.chars().take(200).collect(),
        Msg::AddTask => {
            let text = page.task.trim();
            if !text.is_empty() {
                if connected {
                    cx.emit("rmhstudy:task:add", &OnTask { room_code: &code, text: Some(text), task_id: None });
                }
                page.task.clear();
            }
        }
        Msg::Toggle(id) => {
            if connected {
                cx.emit("rmhstudy:task:toggle", &OnTask { room_code: &code, text: None, task_id: Some(&id) });
            }
        }
        Msg::Delete(id) => {
            if connected {
                cx.emit("rmhstudy:task:delete", &OnTask { room_code: &code, text: None, task_id: Some(&id) });
            }
        }
        Msg::Tab(tab) => {
            page.tab = tab;
            if tab == Tab::Chat {
                page.unread = 0;
            }
        }
        Msg::Settings(open) => page.settings = open,
        Msg::BanList(open) => page.ban_list = open,
        Msg::Unban(target) => {
            if connected {
                let on = OnMember { room_code: &code, target_user_id: &target, reason: None };
                cx.emit("rmhstudy:room:unban", &on);
            }
        }
        Msg::Answer(choice) => {
            if connected {
                cx.emit("rmhstudy:quiz:answer", &Choice { choice });
            }
        }
        Msg::StopQuiz => {
            if connected {
                cx.emit("rmhstudy:quiz:stop", &());
            }
        }
        Msg::CloseQuiz => app.quiz = None,
        Msg::Quiz(open) => {
            page.quiz = open.then(|| {
                cx.get("/api/study/decks", |answer| Top::Room(Msg::Decks(answer.into())));
                QuizDialog { decks: None, deck: None, count: 10, confirmed: false }
            });
        }
        Msg::Decks(reply) => {
            if let Some(dialog) = &mut page.quiz {
                dialog.decks = Some(reply.found::<Decks>().ok_or(()));
            }
        }
        Msg::Deck(id) => {
            if let Some(dialog) = &mut page.quiz {
                (dialog.deck, dialog.confirmed) = (Some(id), false);
            }
        }
        Msg::Count(count) => {
            if let Some(dialog) = &mut page.quiz {
                dialog.count = count;
            }
        }
        Msg::Confirm(checked) => {
            if let Some(dialog) = &mut page.quiz {
                dialog.confirmed = checked == "true";
            }
        }
        Msg::StartQuiz => {
            let Some(dialog) = &page.quiz else { return };
            let Some(ready) = ready(dialog) else { return };
            app.quiz = None;
            if connected {
                let confirm = ready.1 && dialog.confirmed;
                let start = StartQuiz { deck_id: &ready.0, count: dialog.count, confirm_private: confirm };
                cx.emit("rmhstudy:quiz:start", &start);
            }
            page.quiz = None;
        }
        Msg::Resolve(url) => {
            if !page.gifs.contains_key(&url) {
                page.gifs.insert(url.clone(), None);
                let path = ["/api/oembed?url=", &encode(&url)].concat();
                cx.get(&path, move |answer| Top::Room(Msg::Resolved(url, answer.into())));
            }
        }
        Msg::Resolved(url, reply) => {
            let found = reply.found::<Gif>().map(|gif| gif.gif_url);
            page.gifs.insert(url, Some(found.unwrap_or_default()));
        }
        Msg::Broke(url) => page.broken.push(url),
    }
}

/// The deck to quiz and whether it is private, once it may be started.
fn ready(dialog: &QuizDialog) -> Option<(String, bool)> {
    let decks = dialog.decks.as_ref()?.as_ref().ok()?;
    let chosen = dialog.deck.clone().or_else(|| decks.mine.first().or(decks.shared.first()).map(|d| d.id.clone()))?;
    let private = decks.mine.iter().any(|d| d.id == chosen && !d.is_public);
    (!chosen.is_empty() && (!private || dialog.confirmed)).then_some((chosen, private))
}

fn time(ms: f64) -> String {
    let total = (ms / 1000.0).ceil().max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn phase_label(phase: Phase) -> &'static str {
    let t = use_t("c-rmhstudy");
    match phase {
        Phase::Idle => t.s("phase-ready", "Ready"),
        Phase::Working => t.s("phase-focus-time", "Focus Time"),
        Phase::ShortBreak => t.s("phase-short-break", "Short Break"),
        Phase::LongBreak => t.s("phase-long-break", "Long Break"),
    }
}

fn phase_color(phase: Phase) -> &'static str {
    match phase {
        Phase::Working => "text-(--rmhstudy-work)",
        Phase::ShortBreak => "text-(--rmhstudy-break)",
        Phase::LongBreak => "text-(--rmhstudy-long-break)",
        Phase::Idle => "text-app-text-muted",
    }
}

const QUIET: &str = "flex min-h-11 items-center gap-2 px-4 py-2 rounded-app-sm font-medium transition-colors bg-app-surface-hover text-app-text hover:bg-app-surface-active";
const LOUD: &str = "flex min-h-11 items-center gap-2 px-6 py-2.5 rounded-app-sm font-semibold text-app-accent-fg transition-colors bg-app-accent hover:bg-app-accent-hover";
const FIELD: &str = "px-3 py-2 rounded-app-sm text-sm border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";

fn control(what: Control, class: &str, body: &'static str, label: &str) -> Html {
    html! {
        button type="button" class=(class) data-do=(room_act(Msg::Timer(what))) { (icon(body, "h-4 w-4")) (label) }
    }
}

fn session(app: &App, room: &Room, host: bool) -> Html {
    let t = use_t("c-rmhstudy");
    let quizzes = use_t("room-quiz");
    let timer = &room.timer;
    let idle = timer.phase == Phase::Idle;
    let running = app.quiz.as_ref().is_some_and(|q| q.phase != quiz::Stage::Ended);
    let done = if timer.total_ms > 0.0 { (timer.total_ms - timer.remaining_ms) / timer.total_ms } else { 0.0 };
    let fill = match timer.phase {
        Phase::Working => "var(--rmhstudy-work)",
        Phase::ShortBreak => "var(--rmhstudy-break)",
        _ => "var(--rmhstudy-long-break)",
    };
    html! {
        div class="space-y-6" {
            @if let Some(q) = &app.quiz { (quiz::view(app, q, &room.my_user_id, host)) }
            div data-key="timer" class="rounded-app app-glass p-8 text-center" {
                div class={ "text-sm font-medium uppercase tracking-wider mb-2 " (phase_color(timer.phase)) } { (phase_label(timer.phase)) }
                div class={ "text-7xl font-bold font-mono tracking-tight " (phase_color(timer.phase)) } role="timer" {
                    (time(if idle { room.settings.work_duration_ms } else { timer.remaining_ms }))
                }
                div class="text-sm mt-2 text-app-text-muted" {
                    (t.with("session-counter", "Session {{sessionNumber}} of {{totalSessions}}",
                        &[("sessionNumber", &timer.session_number), ("totalSessions", &timer.total_sessions)]))
                }
                @if !idle && timer.total_ms > 0.0 {
                    div class="mt-4 h-2 rounded-full bg-app-bg overflow-hidden" {
                        div class="study-bar h-full w-full" style={ "transform: scaleX(" (done) "); background-color: " (fill) } {}
                    }
                }
                @if host {
                    div class="flex flex-wrap items-center justify-center gap-3 mt-6" {
                        @if idle { (control(Control::Start, LOUD, icons::PLAY, t.s("start", "Start"))) }
                        @if !idle && !timer.is_paused { (control(Control::Pause, QUIET, icons::PAUSE, t.s("pause", "Pause"))) }
                        @if timer.is_paused { (control(Control::Resume, LOUD, icons::PLAY, t.s("resume", "Resume"))) }
                        @if timer.phase != Phase::Working && !running {
                            button type="button" class=(QUIET) data-do=(room_act(Msg::Quiz(true))) {
                                (icon(icons::HELP, "h-4 w-4")) (quizzes.s("quiz-the-room", "Quiz the room"))
                            }
                        }
                        @if !idle {
                            (control(Control::Skip, QUIET, icons::SKIP_FORWARD, t.s("skip", "Skip")))
                            (control(Control::Reset, "flex min-h-11 items-center gap-2 px-4 py-2 rounded-app-sm font-medium transition-colors bg-app-danger-dim text-app-danger hover:bg-app-danger hover:text-app-bg",
                                icons::ROTATE_CCW, t.s("reset", "Reset")))
                        }
                    }
                }
            }
            div data-key="tasks" class="rounded-app app-glass p-4" {
                h3 class="text-sm font-semibold mb-3" { (t.s("my-tasks", "My Tasks")) }
                div class="flex gap-2 mb-3" {
                    input type="text" maxlength="200" value=(app.room_page.task) placeholder=(t.s("add-task-placeholder", "Add a task..."))
                        aria-label=(t.s("field-new-task", "New task"))
                        data-input=(room_act(Msg::Task("$value".into()))) data-enter=(room_act(Msg::AddTask))
                        class={ "flex-1 min-w-0 " (FIELD) };
                    button type="button" data-do=(room_act(Msg::AddTask)) aria-label=(t.s("field-new-task", "New task"))
                        class="inline-flex size-11 items-center justify-center rounded-app-sm bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" {
                        (icon(icons::PLUS, "h-4 w-4"))
                    }
                }
                @if app.tasks.is_empty() {
                    p class="text-xs text-app-text-muted text-center py-2" { (t.s("no-tasks-yet", "No tasks yet")) }
                } @else {
                    div class="space-y-1" {
                        @for task in &app.tasks {
                            div data-key=(task.id) class="flex items-center gap-2 p-2 rounded-app-sm hover:bg-app-bg group" {
                                button type="button" role="checkbox" aria-checked=(task.completed.to_string()) aria-label=(task.text)
                                    data-do=(room_act(Msg::Toggle(task.id.clone())))
                                    class={ "study-hit shrink-0 h-5 w-5 rounded-app-sm border-2 flex items-center justify-center transition-colors "
                                        @if task.completed { "bg-app-success border-app-success text-app-bg" } @else { "border-app-border-bright hover:border-app-accent" } } {
                                    @if task.completed { (icon(icons::CHECK, "h-3 w-3")) }
                                }
                                span class={ "flex-1 text-sm " @if task.completed { "line-through text-app-text-dim" } } { (task.text) }
                                button type="button" data-do=(room_act(Msg::Delete(task.id.clone())))
                                    aria-label={ (t.s("field-new-task", "New task")) ": " (task.text) " ×" }
                                    class="study-reveal study-hit shrink-0 p-1 rounded-app-sm text-app-text-dim hover:text-app-danger" {
                                    (icon(icons::TRASH, "h-3.5 w-3.5"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn members(room: &Room, host: bool) -> Html {
    let t = use_t("c-rmhstudy");
    let small = "flex min-h-11 items-center gap-1 text-xs px-2 py-1 rounded-app-sm transition-colors bg-app-bg text-app-text-muted hover:text-app-text";
    let count = i64::try_from(room.members.len()).unwrap_or(0);
    let banned = i64::try_from(room.banned_users.len()).unwrap_or(0);
    html! {
        div class="p-4" {
            div class="flex items-center justify-between mb-2" {
                h3 class="text-xs font-semibold uppercase tracking-wider text-app-text-muted" {
                    (t.count("members-count", "Members ({{count}})", "Members ({{count}})", count))
                }
                div class="flex items-center gap-1.5" {
                    @if host {
                        button type="button" data-do=(room_act(Msg::Public)) class=(small) {
                            (icon(if room.is_public { icons::GLOBE } else { icons::GLOBE_LOCK }, "h-3 w-3"))
                            @if room.is_public { (t.s("public", "Public")) } @else { (t.s("private", "Private")) }
                        }
                    }
                    button type="button" data-do=(room_act(Msg::Copy)) class=(small) { (icon(icons::COPY, "h-3 w-3")) (room.code) }
                }
            }
            div class="space-y-1" {
                @for m in &room.members {
                    @let tone = match m.status.as_str() {
                        "studying" => "text-(--rmhstudy-work)",
                        "break" => "text-(--rmhstudy-break)",
                        "away" => "text-app-text-dim",
                        _ => "text-app-text-muted",
                    };
                    div data-key=(m.user_id) class="flex min-h-7 items-center gap-2 py-1 study-row" {
                        span class=(tone) title=(m.status) role="img" aria-label=(m.status) { (icon(icons::CIRCLE, "h-2 w-2 fill-current shrink-0")) }
                        span class="text-sm truncate" { (m.user_name) }
                        @if m.is_host { (icon(icons::CROWN, "h-3 w-3 shrink-0 text-app-accent")) }
                        @if m.tasks_total > 0 {
                            span class="text-xs ms-auto text-app-text-dim" { (m.tasks_completed) "/" (m.tasks_total) }
                        }
                        @if host && m.user_id != room.my_user_id {
                            div class="study-reveal flex gap-0.5 ms-auto" {
                                button type="button" data-do=(room_act(Msg::Kick(m.user_id.clone()))) title=(t.s("kick", "Kick"))
                                    aria-label={ (t.s("kick", "Kick")) " " (m.user_name) }
                                    class="study-hit rounded-app-sm p-0.5 text-app-text-dim hover:text-app-danger transition-colors" { (icon(icons::USER_X, "h-3 w-3")) }
                                button type="button" data-do=(room_act(Msg::AskBan(m.user_id.clone()))) title=(t.s("ban", "Ban"))
                                    aria-label={ (t.s("ban", "Ban")) " " (m.user_name) }
                                    class="study-hit rounded-app-sm p-0.5 text-app-text-dim hover:text-app-danger transition-colors" { (icon(icons::BAN, "h-3 w-3")) }
                            }
                        }
                    }
                }
            }
            @if host && banned > 0 {
                div class="mt-3 flex items-center justify-end" {
                    button type="button" data-do=(room_act(Msg::BanList(true))) class=(small) {
                        (icon(icons::BAN, "h-3 w-3"))
                        (t.count("banned-count", "{{count}} banned", "{{count}} banned", banned))
                    }
                }
            }
        }
    }
}

fn picture(page: &RoomPage, embed: &media::Embed) -> Html {
    let t = use_t("shared");
    let found = embed.direct.clone().or_else(|| page.gifs.get(embed.original).cloned().flatten());
    let waiting = embed.direct.is_none() && !matches!(page.gifs.get(embed.original), Some(Some(_)));
    match found.filter(|src| !src.is_empty()) {
        Some(src) if !page.broken.contains(&src) => html! {
            a href=(embed.original) target="_blank" rel="noopener noreferrer" class="mt-1 block max-w-xs" {
                img src=(src) alt="" loading="lazy" data-embed class="rounded-site-sm max-h-48 max-w-full object-contain border border-app-border";
            }
        },
        Some(_) => html! {
            div class="mt-1 inline-flex items-center gap-1.5 px-2 py-1 rounded-site-sm text-xs bg-app-surface text-app-text-muted" {
                (icon(icons::IMAGE_OFF, "h-3.5 w-3.5")) (t.s("failed-to-load-media", "Failed to load media"))
            }
        },
        None if waiting => html! { div class="mt-1 w-48 h-32 rounded-site-sm bg-app-surface" {} },
        None => html! {},
    }
}

fn line(app: &App, room: &Room, line: &ChatLine) -> Html {
    let t = use_t("shared");
    let page = &app.room_page;
    let embeds = media::embeds(&line.message);
    let words = media::without(&line.message, &embeds);
    let tone = if line.user_id == room.host_user_id { "color: var(--app-accent)" } else { "color: var(--app-info)" };
    let react = |emoji: &str| room_act(Msg::React(line.id.clone(), emoji.to_owned()));
    html! {
        div data-key=(line.id) class="study-row relative rounded-site-sm px-2 py-1" {
            div class="flex items-baseline gap-1.5 text-sm" {
                span class="font-semibold shrink-0" style=(tone) { (line.user_name) }
                @if !words.is_empty() { span class="wrap-break-word min-w-0 flex-1 text-app-text" { (words) } }
                button type="button" data-do=(room_act(Msg::Reacting(line.id.clone()))) aria-label=(t.s("react", "React"))
                    aria-expanded=((page.reacting.as_deref() == Some(&line.id)).to_string())
                    class="study-reveal study-hit ms-auto shrink-0 self-center text-app-text-muted" {
                    (icon(icons::SMILE_PLUS, "h-4 w-4"))
                }
            }
            @if page.reacting.as_deref() == Some(&line.id) {
                div class="flex flex-wrap justify-end gap-0.5" {
                    @for emoji in REACTIONS {
                        button type="button" data-do=(react(emoji)) title=(emoji) class="inline-flex size-11 items-center justify-center rounded text-sm" { (emoji) }
                    }
                }
            }
            @if !embeds.is_empty() {
                div class="flex flex-wrap gap-1.5 pl-3" { @for embed in &embeds { (picture(page, embed)) } }
            }
            @if !line.reactions.is_empty() {
                div class="flex flex-wrap gap-1 mt-1 pl-3" {
                    @for (emoji, users) in &line.reactions {
                        @let mine = users.iter().any(|id| *id == room.my_user_id);
                        button type="button" data-do=(react(emoji)) aria-pressed=(mine.to_string())
                            class={ "study-hit inline-flex items-center gap-1 rounded-full border px-1.5 py-0.5 text-xs transition-colors "
                                @if mine { "border-app-accent bg-app-accent-dim text-app-accent" } @else { "border-app-border bg-app-surface text-app-text-muted" } } {
                            span { (emoji) } span class="font-medium" { (users.len()) }
                        }
                    }
                }
            }
        }
    }
}

fn chat(app: &App, room: &Room, class: &str) -> Html {
    let t = use_t("shared");
    let page = &app.room_page;
    html! {
        div class={ "flex flex-col min-h-0 " (class) } {
            div class="flex-1 overflow-y-auto p-4 space-y-1.5" data-chat-log role="log" {
                @if room.chat.is_empty() {
                    p class="text-xs text-center py-8 text-app-text-muted" { (t.s("no-messages-yet", "No messages yet")) }
                } @else {
                    @for said in &room.chat { (line(app, room, said)) }
                }
            }
            @if page.emoji {
                div class="flex flex-wrap gap-0.5 border-t border-app-border p-2" {
                    @for emoji in EMOJI {
                        button type="button" data-do=(room_act(Msg::Insert(emoji.to_owned()))) class="inline-flex size-11 items-center justify-center rounded text-lg" { (emoji) }
                    }
                }
            }
            div class="flex gap-2 p-3 border-t border-app-border" {
                input type="text" data-chat-field maxlength="300" value=(page.chat) placeholder=(t.s("chat-placeholder", "Chat..."))
                    aria-label=(t.s("field-chat-message", "Chat message"))
                    data-input=(room_act(Msg::Chat("$value".into()))) data-enter=(room_act(Msg::Send))
                    class={ "flex-1 w-full min-w-0 " (FIELD) };
                button type="button" data-do=(room_act(Msg::Emoji)) aria-expanded=(page.emoji.to_string())
                    aria-label=(use_t("feed").s("emoji-picker-open", "Add emoji"))
                    class="inline-flex size-11 shrink-0 items-center justify-center text-app-text-dim" { (icon(icons::SMILE, "w-5 h-5")) }
                button type="button" data-do=(room_act(Msg::Send)) disabled[page.chat.trim().is_empty()]
                    aria-label=(t.s("field-chat-message", "Chat message"))
                    class="inline-flex min-h-11 shrink-0 items-center rounded-site-sm px-3 py-2 transition-colors disabled:opacity-50 bg-app-accent text-app-accent-fg" {
                    (icon(icons::SEND, "h-4 w-4"))
                }
            }
        }
    }
}

/// A dialog over the page, closed by its scrim and by Escape.
fn dialog(label: &str, width: &str, close: String, body: Html) -> Html {
    html! {
        div data-key=(label) class="fixed inset-0 z-50 flex items-center justify-center p-4" {
            div class="absolute inset-0 app-scrim" data-do=(close) {}
            div role="dialog" aria-modal="true" aria-label=(label)
                class={ "relative w-full rounded-app app-glass p-6 max-h-[80dvh] overflow-y-auto " (width) } { (body) }
        }
    }
}

fn settings(room: &Room, host: bool) -> Html {
    let t = use_t("c-rmhstudy");
    let idle = room.timer.phase == Phase::Idle;
    let may = host && idle;
    let s = &room.settings;
    let title = if host { t.s("room-settings", "Room Settings") } else { t.s("room-info", "Room Info") };
    let close = room_act(Msg::Settings(false));
    let read = "h-8 flex items-center px-3 rounded-app-sm bg-app-bg text-sm text-app-text-muted";
    let duration = |label: &str, setting: Setting, ms: f64, choices: &[u32]| {
        let minutes = (ms / 60_000.0).round();
        html! {
            div {
                div class="flex items-center justify-between mb-2" {
                    span class="text-sm font-medium text-app-text-muted" { (label) }
                    span class="text-sm font-mono font-bold text-app-text" { (minutes) " min" }
                }
                @if may {
                    div class="flex gap-1.5" role="group" aria-label=(label) {
                        @for &m in choices {
                            button type="button" aria-pressed=((minutes == f64::from(m)).to_string())
                                data-do=(room_act(Msg::Set(setting, f64::from(m) * 60_000.0)))
                                class={ "flex-1 min-h-11 py-1.5 rounded-app-sm text-xs font-medium transition-colors "
                                    @if minutes == f64::from(m) { "bg-app-accent text-app-accent-fg" } @else { "bg-app-bg text-app-text-muted hover:bg-app-surface-hover" } } { (m) }
                        }
                    }
                } @else {
                    div class=(read) { (t.count("n-minutes", "{{count}} minute", "{{count}} minutes", minutes as i64)) }
                }
            }
        }
    };
    let toggle = |label: &str, setting: Setting, on: bool| {
        html! {
            div class="flex items-center justify-between" {
                span class="text-sm font-medium text-app-text-muted" { (label) }
                @if may {
                    button type="button" role="switch" aria-checked=(on.to_string()) aria-label=(label)
                        data-do=(room_act(Msg::Set(setting, if on { 0.0 } else { 1.0 })))
                        class={ "study-hit relative w-10 h-5.5 rounded-full transition-colors " @if on { "bg-app-accent" } @else { "bg-app-border-bright" } } {
                        span class={ "absolute top-0.5 left-0 h-4.5 w-4.5 rounded-full bg-app-text transition-transform " @if on { "translate-x-5" } @else { "translate-x-0.5" } } {}
                    }
                } @else {
                    span class="text-sm text-app-text" { @if on { (t.s("on", "On")) } @else { (t.s("off", "Off")) } }
                }
            }
        }
    };
    dialog(
        title,
        "max-w-md",
        close.clone(),
        html! {
            div class="flex items-center justify-between mb-5" {
                h3 class="text-lg font-semibold flex items-center gap-2" {
                    (icon(if host { icons::SETTINGS } else { icons::INFO }, "h-5 w-5 text-app-accent")) (title)
                }
                button type="button" data-do=(close) aria-label=(use_t("shared").s("dismiss", "Dismiss"))
                    class="inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted hover:text-app-text transition-colors" { (icon(icons::CLOSE, "h-5 w-5")) }
            }
            @if host && !idle {
                p class="text-xs text-app-warning mb-4" { (t.s("settings-idle-only", "Settings can only be changed while the timer is idle.")) }
            }
            div class="space-y-5" {
                (duration(t.s("focus-duration", "Focus Duration"), Setting::Work, s.work_duration_ms, &[15, 25, 30, 45, 60, 90]))
                (duration(t.s("short-break", "Short Break"), Setting::Short, s.short_break_ms, &[3, 5, 10, 15]))
                (duration(t.s("long-break", "Long Break"), Setting::Long, s.long_break_ms, &[10, 15, 20, 30]))
                div {
                    div class="flex items-center justify-between mb-2" {
                        span class="text-sm font-medium text-app-text-muted" { (t.s("sessions-before-long-break", "Sessions before long break")) }
                        span class="text-sm font-mono font-bold text-app-text" { (s.sessions_before_long_break) }
                    }
                    @if may {
                        input type="range" min="1" max="12" value=(s.sessions_before_long_break)
                            aria-label=(t.s("field-sessions-before-long-break", "Sessions before a long break"))
                            data-change=(room_act(Msg::Sessions("$value".into()))) class="w-full accent-app-accent min-h-11";
                    } @else {
                        div class=(read) { (t.count("n-sessions", "{{count}} session", "{{count}} sessions", s.sessions_before_long_break as i64)) }
                    }
                }
                div class="space-y-3" {
                    (toggle(t.s("auto-start-breaks", "Auto-start breaks"), Setting::AutoBreaks, s.auto_start_breaks))
                    (toggle(t.s("auto-start-work-sessions", "Auto-start work sessions"), Setting::AutoWork, s.auto_start_work))
                }
            }
        },
    )
}

fn ban_confirm(page: &RoomPage, name: &str) -> Html {
    let t = use_t("c-rmhstudy");
    let title = t.with("ban-confirm-title", "Ban {{userName}}?", &[("userName", &name)]);
    dialog(
        &title,
        "max-w-sm",
        room_act(Msg::CancelBan),
        html! {
            h3 class="text-lg font-semibold mb-2" { (title) }
            p class="text-sm text-app-text-muted mb-4" { (t.s("ban-confirm-desc", "This member will be removed and cannot rejoin this room.")) }
            input type="text" maxlength="200" value=(page.reason) placeholder=(t.s("ban-reason-placeholder", "Reason (optional)"))
                aria-label=(t.s("field-ban-reason", "Reason for removing this member"))
                data-input=(room_act(Msg::Reason("$value".into()))) class={ "w-full mb-4 " (FIELD) };
            div class="flex gap-2" {
                button type="button" data-do=(room_act(Msg::CancelBan)) class="flex-1 min-h-11 py-2 rounded-app-sm font-medium text-sm transition-colors bg-app-bg text-app-text-muted hover:text-app-text" { (t.s("cancel", "Cancel")) }
                button type="button" data-do=(room_act(Msg::Ban)) class="flex-1 min-h-11 py-2 rounded-app-sm font-medium text-sm text-app-bg transition-colors bg-app-danger hover:opacity-90" { (t.s("ban", "Ban")) }
            }
        },
    )
}

fn ban_list(app: &App, room: &Room) -> Html {
    let t = use_t("c-rmhstudy");
    let title = t.s("banned-users", "Banned Users");
    let close = room_act(Msg::BanList(false));
    dialog(
        title,
        "max-w-sm",
        close.clone(),
        html! {
            div class="flex items-center justify-between mb-4" {
                div class="flex items-center gap-2" { (icon(icons::USER_X, "h-5 w-5 text-app-danger")) h3 class="text-lg font-semibold text-app-text" { (title) } }
                button type="button" data-do=(close) aria-label=(use_t("shared").s("dismiss", "Dismiss"))
                    class="inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted hover:text-app-text" { (icon(icons::CLOSE, "h-5 w-5")) }
            }
            @if room.banned_users.is_empty() {
                p class="text-sm text-center py-6 text-app-text-dim" { (t.s("no-banned-users", "No banned users")) }
            } @else {
                div class="space-y-2 max-h-72 overflow-y-auto" {
                    @for ban in &room.banned_users {
                        div data-key=(ban.user_id) class="flex items-center justify-between p-3 rounded-app-sm bg-app-bg border border-app-border" {
                            div class="min-w-0 flex-1" {
                                p class="text-sm font-medium truncate text-app-text" { (ban.user_name) }
                                p class="text-xs text-app-text-dim" {
                                    (t.with("banned-at", "Banned {{time}}", &[("time", &fmt::since(ban.banned_at, app.now))]))
                                    @if let Some(reason) = ban.reason.as_ref().filter(|r| !r.is_empty()) { " · " (reason) }
                                }
                            }
                            button type="button" data-do=(room_act(Msg::Unban(ban.user_id.clone()))) title=(t.s("unban-user", "Unban user"))
                                class="shrink-0 ms-2 flex min-h-11 items-center gap-1 rounded-app-sm px-2 py-1 text-xs transition-colors bg-app-surface-hover text-app-text-muted hover:text-app-success hover:bg-app-success-dim" {
                                (icon(icons::UNDO, "h-3 w-3")) (t.s("unban", "Unban"))
                            }
                        }
                    }
                }
            }
        },
    )
}

fn quiz_dialog(state: &QuizDialog) -> Html {
    let t = use_t("room-quiz");
    let title = t.s("title", "Quiz the room");
    let close = room_act(Msg::Quiz(false));
    let decks = state.decks.as_ref();
    let chosen = state.deck.clone().or_else(|| {
        let decks = decks?.as_ref().ok()?;
        decks.mine.first().or(decks.shared.first()).map(|d| d.id.clone())
    });
    let chosen = chosen.unwrap_or_default();
    let option = |d: &Deck| html! { option data-key=(d.id) value=(d.id) selected[d.id == chosen] { (d.title) } };
    dialog(
        title,
        "max-w-md",
        close.clone(),
        html! {
            h3 class="text-lg font-semibold" { (title) }
            p class="text-sm text-app-text-muted mb-4" { (t.s("hint", "Everyone answers at once, 20 seconds a question, with standings at the end. Nothing is saved.")) }
            div class="space-y-4" {
                @match decks {
                    None => {
                        div role="status" aria-label=(t.s("decks-loading", "Loading your decks…")) class="space-y-1" {
                            p class="text-sm font-medium" { (t.s("deck", "Deck")) }
                            div aria-hidden="true" class="app-skeleton h-9 w-full" {}
                        }
                    }
                    Some(Err(())) => { p role="alert" class="text-sm text-app-danger" { (t.s("decks-failed", "Could not load your decks.")) } }
                    Some(Ok(all)) if all.mine.is_empty() && all.shared.is_empty() => {
                        p class="text-sm text-app-text-muted" { (t.s("no-decks", "You have no flashcard decks yet. Make one in Flashcards first.")) }
                    }
                    Some(Ok(all)) => {
                        div class="space-y-1" {
                            label for="quiz-deck" class="text-sm font-medium" { (t.s("deck", "Deck")) }
                            select id="quiz-deck" data-change=(room_act(Msg::Deck("$value".into())))
                                class="h-11 w-full rounded-app-sm border border-app-border bg-app-bg px-2 text-sm text-app-text" {
                                @if !all.mine.is_empty() { optgroup label=(t.s("your-decks", "Your decks")) { @for d in &all.mine { (option(d)) } } }
                                @if !all.shared.is_empty() { optgroup label=(t.s("shared-decks", "Shared with you")) { @for d in &all.shared { (option(d)) } } }
                            }
                            @if all.shared.iter().any(|d| d.id == chosen) {
                                p class="text-xs text-app-text-muted" { (t.s("shared-hint", "A deck shared with you can be quizzed only while its owner has it public.")) }
                            }
                        }
                        fieldset class="space-y-1" {
                            legend class="text-sm font-medium" { (t.s("questions", "Questions")) }
                            div class="flex gap-2" {
                                @for n in QUIZ_COUNTS {
                                    button type="button" role="radio" aria-checked=((state.count == n).to_string()) data-do=(room_act(Msg::Count(n)))
                                        class={ "flex h-11 min-w-12 items-center justify-center rounded-app-sm border px-3 text-sm "
                                            @if state.count == n { "border-app-accent text-app-text" } @else { "border-app-border text-app-text-muted" } } { (n) }
                                }
                            }
                        }
                        @if all.mine.iter().any(|d| d.id == chosen && !d.is_public) {
                            label class="flex items-start gap-2 text-sm" {
                                input type="checkbox" checked[state.confirmed] data-change=(room_act(Msg::Confirm("$value".into()))) class="mt-1 size-5";
                                span { (t.s("confirm-private", "This deck is private. Everyone in this room will see these cards.")) }
                            }
                        }
                    }
                }
            }
            div class="mt-4 flex justify-end gap-2" {
                button type="button" data-do=(close) class=(QUIET) { (t.s("cancel", "Cancel")) }
                button type="button" data-do=(room_act(Msg::StartQuiz)) disabled[ready(state).is_none()] class={ (LOUD) " disabled:opacity-50" } { (t.s("start", "Start quiz")) }
            }
        },
    )
}

pub fn view(app: &App, code: &str) -> Html {
    let t = use_t("c-rmhstudy");
    let Some(room) = &app.room else {
        return html! {
            div class="app-viewport" {
                (chrome::header(app, chrome::Bar { back: t.s("back", "Back"), code: None, left: html! {} }))
                div class="flex-1 flex items-center justify-center" {
                    div role="status" class="text-app-text-muted" {
                        @if app.status == super::Status::Connecting {
                            (t.s("connecting", "Connecting..."))
                        } @else {
                            (t.s("joining-room", "Joining room..."))
                        }
                    }
                }
            }
        };
    };
    let host = room.host_user_id == room.my_user_id;
    let page = &app.room_page;
    let settings_title = if host { t.s("room-settings", "Room Settings") } else { t.s("room-info", "Room Info") };
    let left = html! {
        button type="button" data-do=(room_act(Msg::Settings(true))) title=(settings_title) aria-label=(settings_title)
            class="inline-flex size-11 items-center justify-center rounded-app-sm transition-colors text-app-text-muted hover:text-app-text hover:bg-app-surface-hover" {
            (icon(if host { icons::SETTINGS } else { icons::INFO }, "h-4 w-4"))
        }
    };
    let tab = |which: Tab, body: &'static str, label: &str, badge: usize| {
        html! {
            button type="button" data-do=(room_act(Msg::Tab(which))) aria-pressed=((page.tab == which).to_string())
                class={ "flex-1 flex min-h-11 flex-col items-center gap-0.5 py-2.5 text-xs font-medium transition-colors relative "
                    @if page.tab == which { "text-app-accent" } @else { "text-app-text-muted" } } {
                (icon(body, "h-4 w-4")) (label)
                @if badge > 0 {
                    span class="absolute top-1.5 right-1/4 h-4 min-w-4 px-1 flex items-center justify-center rounded-full bg-app-accent text-app-accent-fg text-xs font-bold" {
                        @if badge > 9 { "9+" } @else { (badge) }
                    }
                }
            }
        }
    };
    html! {
        div class="app-viewport" {
            (chrome::header(app, chrome::Bar {
                back: t.s("leave", "Leave"),
                code: Some((code, room_act(Msg::Copy))),
                left,
            }))
            div class="flex-1 overflow-hidden hidden md:flex md:flex-row" {
                div class="flex-1 overflow-y-auto p-4 md:p-6" style="scrollbar-gutter: stable" {
                    div class="max-w-2xl mx-auto" {
                        div class="mb-4 flex justify-end" {
                            a href="/study" target="_blank" rel="noreferrer" class="inline-flex items-center gap-1.5 text-sm font-medium text-app-text-muted hover:text-app-text" {
                                (icon(icons::LAYERS, "h-4 w-4")) (t.s("open-flashcards", "Open flashcards")) (icon(icons::EXTERNAL, "h-3 w-3"))
                            }
                        }
                        (session(app, room, host))
                    }
                }
                div class="w-80 border-s border-app-border flex flex-col bg-app-bg-subtle" {
                    div class="border-b border-app-border" { (members(room, host)) }
                    (chat(app, room, "flex-1"))
                }
            }
            div class="flex-1 overflow-hidden flex flex-col md:hidden" {
                div class="flex-1 overflow-y-auto" {
                    @match page.tab {
                        Tab::Session => div class="p-4" { (session(app, room, host)) },
                        Tab::Members => (members(room, host)),
                        Tab::Chat => (chat(app, room, "h-full")),
                    }
                }
                div class="shrink-0 flex border-t border-app-border bg-app-surface pb-[var(--safe-bottom)] pl-[var(--safe-left)] pr-[var(--safe-right)]" {
                    (tab(Tab::Session, icons::TIMER, t.s("tab-session", "Session"), 0))
                    a href="/study" target="_blank" rel="noreferrer" class="flex-1 flex flex-col items-center gap-0.5 py-2.5 text-xs font-medium transition-colors text-app-text-muted" {
                        (icon(icons::LAYERS, "h-4 w-4")) (t.s("tab-cards", "Cards"))
                    }
                    (tab(Tab::Members, icons::USERS, t.s("tab-members", "Members"), 0))
                    (tab(Tab::Chat, icons::CHAT, t.s("tab-chat", "Chat"), page.unread))
                }
            }
            @if page.settings { (settings(room, host)) }
            @if let Some((_, name)) = &page.ban { (ban_confirm(page, name)) }
            @if let Some(state) = page.quiz.as_ref().filter(|_| host) { (quiz_dialog(state)) }
            @if page.ban_list { (ban_list(app, room)) }
        }
    }
}
