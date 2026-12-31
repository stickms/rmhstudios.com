//! The landing page, the lobby and a room (`RmhTypeLanding`, `RmhTypeMultiplayerPage`, `RmhTypeRoomPage`).

use kit::{Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{self, Back, icon, link};
use super::{App, Kind, Msg, Page, Shared, net};
use crate::engine::{self, play};

const DIFFICULTIES: [&str; 3] = ["easy", "medium", "hard"];
const LENGTHS: [&str; 3] = ["short", "medium", "long"];

pub struct Race {
    /// The boards, easy to hard; None while one is awaited.
    pub boards: [Option<Vec<net::Leader>>; 3],
    pub daily: Option<super::lessons::DailyState>,
    pub join_code: String,
    pub difficulty: String,
    pub length: String,
    pub rounds: u32,
    pub rooms: Vec<net::PublicRoom>,
    /// Which lobby the ten-second look belongs to.
    visit: u32,
    pub field: play::Field,
    ban: Option<(String, String)>,
    ban_reason: String,
    ban_list: bool,
    chat: String,
    next_round: Option<u32>,
    round: u32,
}

impl Default for Race {
    fn default() -> Self {
        Self {
            boards: [None, None, None],
            daily: None,
            join_code: String::new(),
            difficulty: "medium".into(),
            length: "medium".into(),
            rounds: 3,
            rooms: Vec::new(),
            visit: 0,
            field: play::Field::default(),
            ban: None,
            ban_reason: String::new(),
            ban_list: false,
            chat: String::new(),
            next_round: None,
            round: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RaceMsg {
    Daily(u16, String),
    Difficulty(String),
    Length(String),
    Rounds(String),
    JoinCode(String),
    Join,
    JoinRoom(String),
    Create,
    Browse,
    BrowseTick(u32),
    TogglePublic,
    Ready,
    Start,
    RoomDifficulty(String),
    RoomLength(String),
    RoomRounds(String),
    Kick(String),
    AskBan(String, String),
    BanReason(String),
    Ban,
    CancelBan,
    ShowBans(bool),
    Unban(String),
    Leave,
    Typed(String),
    Chat(String),
    SendChat,
    NextRound(u32),
    PeerTick,
}

fn msg(msg: RaceMsg) -> Msg {
    Msg::Race(msg)
}

/// Fetches the three boards over the hub.
fn fetch_boards(cx: &mut Cx<Msg>) {
    for difficulty in DIFFICULTIES {
        cx.emit("rmhtype:leaderboard:fetch", &net::Fetch { limit: 20, difficulty });
    }
}

fn go_to_room(app: &mut App, cx: &mut Cx<Msg>) -> bool {
    let Some(code) = app.s.room.as_ref().map(|room| room.room_code.clone()) else { return false };
    app.go(&["/rmhtype/", &code].concat(), cx);
    true
}

pub fn enter_landing(app: &mut App, cx: &mut Cx<Msg>) {
    app.s.connect(cx);
    if go_to_room(app, cx) {
        return;
    }
    if app.s.connected() {
        fetch_boards(cx);
    }
    cx.get("/api/rmhtype/daily", |answer| msg(RaceMsg::Daily(answer.status, answer.text)));
}

pub fn enter_multiplayer(app: &mut App, cx: &mut Cx<Msg>) {
    app.s.connect(cx);
    if go_to_room(app, cx) {
        return;
    }
    app.race.visit += 1;
    cx.later(10_000.0, msg(RaceMsg::BrowseTick(app.race.visit)));
    app.s.emit(cx, "rmhtype:room:browse", &net::Empty {});
}

pub fn enter_room(app: &mut App, code: &str, cx: &mut Cx<Msg>) {
    app.s.pending_room = Some(code.into());
    app.s.connect(cx);
    app.s.emit(cx, "rmhtype:room:join", &net::Code { room_code: code });
    app.race.ban = None;
    app.race.ban_list = false;
    if app.s.room.as_ref().is_some_and(|room| room.status == "TYPING") {
        new_round(app, cx);
    }
}

pub fn connected(app: &mut App, cx: &mut Cx<Msg>) {
    match app.page {
        Page::Landing => fetch_boards(cx),
        Page::Multiplayer => cx.emit("rmhtype:room:browse", &net::Empty {}),
        _ => {}
    }
}

/// A passage to race has come: the field is emptied and takes the keyboard.
fn new_round(app: &mut App, cx: &mut Cx<Msg>) {
    let passage = app.s.room.as_ref().and_then(|room| room.passage.clone()).unwrap_or_default();
    app.race.field = play::Field::new(&passage, cx.clock);
    app.race.round += 1;
    cx.focus("[data-race-field]");
}

pub fn heard(app: &mut App, name: &str, data: &str, cx: &mut Cx<Msg>) {
    use kit::json::read;
    match name {
        "rmhtype:room:state" => {
            let Some(state) = read::<net::Room>(data) else { return };
            let code = state.room_code.clone();
            let typing = state.status == "TYPING"
                && app.s.room.as_ref().is_none_or(|room| room.status != "TYPING" || room.passage != state.passage);
            app.s.room = Some(state);
            match app.page {
                Page::Multiplayer | Page::Landing if !code.is_empty() => app.go(&["/rmhtype/", &code].concat(), cx),
                Page::Room(_) if typing => new_round(app, cx),
                _ => {}
            }
        }
        "rmhtype:room:list" => app.race.rooms = read::<net::Rooms>(data).unwrap_or_default().rooms,
        "rmhtype:room:kicked" => {
            app.s.pending_room = None;
            left(app, cx);
            app.s.toast(cx, Kind::Warning, "You have been kicked from the room.");
        }
        "rmhtype:leaderboard:data" => {
            let Some(board) = read::<net::Leaderboard>(data) else { return };
            let at = DIFFICULTIES.iter().position(|d| Some(*d) == board.difficulty.as_deref());
            if let Some(at) = at {
                app.race.boards[at] = Some(board.leaderboard);
            }
        }
        _ => {
            let Some(room) = &mut app.s.room else { return };
            match name {
                "rmhtype:room:chat" => {
                    if let Some(chat) = read::<net::Chat>(data) {
                        if room.chat.len() > 199 {
                            room.chat.drain(..room.chat.len() - 199);
                        }
                        room.chat.push(chat);
                    }
                }
                "rmhtype:game:countdown" => {
                    let seconds = read::<net::Countdown>(data).unwrap_or_default().seconds;
                    room.countdown_seconds = seconds;
                    if seconds.is_some() {
                        room.status = "COUNTDOWN".into();
                    }
                }
                "rmhtype:game:passage" => {
                    let Some(passage) = read::<net::PassageSet>(data) else { return };
                    let total = engine::len(&passage.text) as f64;
                    room.progress = room
                        .players
                        .iter()
                        .map(|p| net::Progress {
                            user_id: p.user_id.clone(),
                            user_name: p.user_name.clone(),
                            total_chars: total,
                            ..net::Progress::default()
                        })
                        .collect();
                    room.passage = Some(passage.text);
                    room.current_round = passage.round;
                    room.total_rounds = passage.total_rounds;
                    room.status = "TYPING".into();
                    room.round_results = None;
                    if matches!(app.page, Page::Room(_)) {
                        new_round(app, cx);
                    }
                }
                "rmhtype:game:progress" => {
                    for new in read::<Vec<net::Progress>>(data).unwrap_or_default() {
                        for had in room.progress.iter_mut().filter(|had| had.user_id == new.user_id) {
                            *had = new.clone();
                        }
                    }
                }
                "rmhtype:game:playerFinished" => {
                    let Some(done) = read::<net::Finished>(data) else { return };
                    for had in room.progress.iter_mut().filter(|had| had.user_id == done.user_id) {
                        had.finished = true;
                        had.wpm = done.wpm;
                    }
                }
                "rmhtype:game:roundResults" => {
                    let Some(results) = read::<net::RoundResults>(data) else { return };
                    let last = results.is_last_round;
                    room.round_results = Some(results);
                    room.status = "ROUND_RESULTS".into();
                    app.race.next_round = None;
                    if !last {
                        app.race.next_round = Some(5);
                        cx.later(1000.0, msg(RaceMsg::NextRound(app.race.round)));
                    }
                }
                "rmhtype:game:finalResults" => {
                    room.final_results = read::<net::FinalResults>(data);
                    room.status = "FINAL_RESULTS".into();
                }
                _ => {}
            }
        }
    }
}

/// The room is no more: a room's page goes home.
fn left(app: &mut App, cx: &mut Cx<Msg>) {
    let had = app.s.room.take().is_some();
    if had && matches!(app.page, Page::Room(_)) {
        app.go("/rmhtype", cx);
    }
}

fn code(app: &App) -> String {
    match &app.page {
        Page::Room(code) => code.clone(),
        _ => String::new(),
    }
}

pub fn copy_invite(app: &mut App, cx: &mut Cx<Msg>) {
    let url = ["/rmhtype/", &code(app)].concat();
    #[cfg(target_arch = "wasm32")]
    let url = [kit::browser::window().location().origin().unwrap_or_default(), url].concat();
    cx.copy(&url, |done| Msg::Copied(1, done));
}

pub fn update(app: &mut App, m: RaceMsg, cx: &mut Cx<Msg>) {
    let t = use_t("c-rmhtype");
    match m {
        RaceMsg::Daily(status, text) => {
            if (200..300).contains(&status) {
                app.race.daily = kit::json::read(&text);
            }
        }
        RaceMsg::Difficulty(d) => app.race.difficulty = d,
        RaceMsg::Length(l) => app.race.length = l,
        RaceMsg::Rounds(n) => app.race.rounds = n.parse().unwrap_or(app.race.rounds),
        RaceMsg::JoinCode(code) => app.race.join_code = code.to_uppercase().chars().take(6).collect(),
        RaceMsg::Join => {
            let wanted = app.race.join_code.trim().to_uppercase();
            if engine::len(&wanted) != 6 {
                app.s.toast(cx, Kind::Warning, t.s("room-code-length", "Room code must be 6 characters"));
            } else if !app.s.emit(cx, "rmhtype:room:join", &net::Code { room_code: &wanted }) {
                app.s.toast(cx, Kind::Error, t.s("not-connected", "Not connected to server. Try refreshing the page."));
            }
        }
        RaceMsg::JoinRoom(code) => {
            app.s.emit(cx, "rmhtype:room:join", &net::Code { room_code: &code });
        }
        RaceMsg::Create => {
            let settings = net::NewSettings {
                difficulty: Some(&app.race.difficulty),
                passage_length: Some(&app.race.length),
                rounds: Some(app.race.rounds),
                is_public: None,
            };
            if !app.s.emit(cx, "rmhtype:room:create", &net::WithSettings { settings }) {
                app.s.toast(cx, Kind::Error, t.s("not-connected", "Not connected to server. Try refreshing the page."));
            }
        }
        RaceMsg::Browse => {
            app.s.emit(cx, "rmhtype:room:browse", &net::Empty {});
        }
        RaceMsg::BrowseTick(visit) => {
            if visit == app.race.visit && app.page == Page::Multiplayer {
                app.s.emit(cx, "rmhtype:room:browse", &net::Empty {});
                cx.later(10_000.0, msg(RaceMsg::BrowseTick(visit)));
            }
        }
        RaceMsg::TogglePublic => {
            let public = app.s.room.as_ref().map(|room| !room.is_public);
            settings(
                app,
                cx,
                net::NewSettings { difficulty: None, passage_length: None, rounds: None, is_public: public },
            );
        }
        RaceMsg::RoomDifficulty(d) => {
            settings(
                app,
                cx,
                net::NewSettings { difficulty: Some(&d), passage_length: None, rounds: None, is_public: None },
            );
        }
        RaceMsg::RoomLength(l) => {
            settings(
                app,
                cx,
                net::NewSettings { difficulty: None, passage_length: Some(&l), rounds: None, is_public: None },
            );
        }
        RaceMsg::RoomRounds(n) => {
            let rounds = n.parse().ok();
            settings(app, cx, net::NewSettings { difficulty: None, passage_length: None, rounds, is_public: None });
        }
        RaceMsg::Ready => {
            app.s.emit(cx, "rmhtype:room:ready", &net::Code { room_code: &code(app) });
        }
        RaceMsg::Start => {
            app.s.emit(cx, "rmhtype:game:start", &net::Code { room_code: &code(app) });
        }
        RaceMsg::Kick(id) => {
            app.s.emit(cx, "rmhtype:room:kick", &net::Target { target_user_id: &id, reason: None });
        }
        RaceMsg::AskBan(id, name) => app.race.ban = Some((id, name)),
        RaceMsg::BanReason(reason) => app.race.ban_reason = reason.chars().take(200).collect(),
        RaceMsg::CancelBan => (app.race.ban, app.race.ban_reason) = (None, String::new()),
        RaceMsg::Ban => {
            if let Some((id, _)) = app.race.ban.take() {
                let reason = app.race.ban_reason.trim();
                let reason = (!reason.is_empty()).then_some(reason);
                app.s.emit(cx, "rmhtype:room:ban", &net::Target { target_user_id: &id, reason });
                app.race.ban_reason = String::new();
            }
        }
        RaceMsg::ShowBans(show) => app.race.ban_list = show,
        RaceMsg::Unban(id) => {
            app.s.emit(cx, "rmhtype:room:unban", &net::Target { target_user_id: &id, reason: None });
        }
        RaceMsg::Leave => {
            app.s.emit(cx, "rmhtype:room:leave", &net::Code { room_code: &code(app) });
            app.s.pending_room = None;
            app.s.room = None;
            app.go("/rmhtype", cx);
        }
        RaceMsg::Typed(value) => typed(app, &value, cx),
        RaceMsg::Chat(text) => app.race.chat = text.chars().take(300).collect(),
        RaceMsg::SendChat => {
            let said = app.race.chat.trim().to_owned();
            if !said.is_empty() {
                app.s.emit(cx, "rmhtype:room:chat", &net::Say { room_code: &code(app), message: &said });
                app.race.chat.clear();
            }
        }
        RaceMsg::NextRound(round) => {
            let waiting = app.s.room.as_ref().is_some_and(|room| room.status == "ROUND_RESULTS");
            if round == app.race.round && waiting {
                app.race.next_round = app.race.next_round.filter(|n| *n > 1).map(|n| n - 1);
                if app.race.next_round.is_some() {
                    cx.later(1000.0, msg(RaceMsg::NextRound(round)));
                }
            }
        }
        RaceMsg::PeerTick => {
            if app.s.waiting.is_some() {
                cx.later(250.0, msg(RaceMsg::PeerTick));
            }
        }
    }
}

fn settings(app: &mut App, cx: &mut Cx<Msg>, settings: net::NewSettings) {
    app.s.emit(cx, "rmhtype:room:update_settings", &net::WithSettings { settings });
}

fn typed(app: &mut App, value: &str, cx: &mut Cx<Msg>) {
    if app.s.room.as_ref().is_none_or(|room| room.status != "TYPING") {
        return;
    }
    let Some(change) = app.race.field.input(value, false, cx.now, cx.clock) else { return };
    let progress = net::Finish { position: change.position, errors: change.errors, samples: None };
    app.s.emit(cx, "rmhtype:game:progress", &progress);
    if let Some(done) = change.done {
        let finish = net::Finish { position: change.position, errors: change.errors, samples: Some(done.samples) };
        app.s.emit(cx, "rmhtype:game:finish", &finish);
    }
}

pub fn escape(app: &App) -> Option<Msg> {
    if app.race.ban.is_some() {
        return Some(msg(RaceMsg::CancelBan));
    }
    app.race.ban_list.then(|| msg(RaceMsg::ShowBans(false)))
}

fn entry(href: &str, mark: &str, title: &str, said: Option<&str>, status: Option<&str>) -> Html {
    link(
        href,
        "rounded-app surface-card p-6 text-left transition-colors hover:border-app-accent hover:bg-app-surface-hover",
        html! {
            (icon(mark, "h-8 w-8 mb-4 text-app-accent"))
            h3 class="text-xl font-semibold mb-2" { (title) }
            @if let Some(said) = said { p class="text-sm text-app-text-muted" { (said) } }
            @if let Some(status) = status { p role="status" class="mt-3 text-sm font-medium" { (status) } }
        },
    )
}

fn board(entries: Option<&Vec<net::Leader>>) -> Html {
    let t = use_t("c-rmhtype");
    let head = html! {
        thead { tr class="text-app-text-muted border-b border-app-border" {
            th class="text-start py-2 pe-3 font-medium" { (t.s("col-rank", "#")) }
            th class="text-start py-2 pe-3 font-medium" { (t.s("col-player", "Player")) }
            th class="text-end py-2 pe-3 font-medium" { (t.s("col-score", "Score")) }
            th class="text-end py-2 pe-3 font-medium" { (t.s("col-best-wpm", "Best WPM")) }
            th class="text-end py-2 pe-3 font-medium" { (t.s("col-accuracy", "Accuracy")) }
            th class="text-end py-2 font-medium" { (t.s("col-games", "Games")) }
        } }
    };
    match entries {
        None => html! {
            div class="overflow-x-auto" role="status" aria-label=(t.s("loading", "Loading...")) {
                table class="w-full text-sm" {
                    (head)
                    tbody aria-hidden="true" {
                        @for i in 0..10 {
                            tr class="border-b border-app-border/50 last:border-b-0" {
                                td class="py-2.5 pe-3" { span class="flex h-5 items-center" { (parts::skeleton("h-3 w-5")) } }
                                td class="py-2.5 pe-3" { span class="flex h-5 items-center gap-2" {
                                    (parts::skeleton("size-5 rounded-full"))
                                    (parts::skeleton(if i % 2 == 1 { "h-3 w-20" } else { "h-3 w-28" }))
                                } }
                                @for c in 0..4 {
                                    td class=(if c < 3 { "py-2.5 pe-3" } else { "py-2.5" }) {
                                        span class="flex h-5 items-center justify-end" { (parts::skeleton("h-3 w-10")) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
        Some(entries) if entries.is_empty() => html! {
            p class="text-sm text-app-text-muted text-center py-4" { (t.s("no-scores-yet", "No scores yet. Be the first!")) }
        },
        Some(entries) => html! {
            div class="overflow-x-auto" {
                table class="w-full text-sm" {
                    (head)
                    tbody {
                        @for row in entries {
                            tr data-key=(row.user_id) class="border-b border-app-border/50 last:border-b-0" {
                                td class="py-2.5 pe-3 font-mono text-app-text-muted" {
                                    @match row.rank as i64 {
                                        1 => "🥇",
                                        2 => "🥈",
                                        3 => "🥉",
                                        _ => (engine::num(row.rank)),
                                    }
                                }
                                td class="py-2.5 pe-3 flex items-center gap-2" {
                                    @match row.avatar_url.as_deref().filter(|url| !url.is_empty()) {
                                        Some(url) => { img src=(url) alt="" class="h-5 w-5 rounded-full"; }
                                        None => div class="h-5 w-5 rounded-full bg-app-accent/20" {},
                                    }
                                    span class="truncate max-w-35" { (row.user_name) }
                                }
                                td class="py-2.5 pe-3 text-end font-mono font-semibold text-app-accent" { (engine::fixed1(row.leaderboard_score)) }
                                td class="py-2.5 pe-3 text-end font-mono text-app-text-muted" { (engine::fixed1(row.best_wpm)) }
                                td class="py-2.5 pe-3 text-end font-mono text-app-text-muted" { (engine::fixed1(row.best_wpm_accuracy)) "%" }
                                td class="py-2.5 text-end font-mono text-app-text-muted" { (engine::num(row.total_games_played)) }
                            }
                        }
                    }
                }
            }
        },
    }
}

pub fn landing(app: &App) -> Html {
    let t = use_t("c-rmhtype");
    let daily = use_t("rmhtype-daily");
    let lessons = use_t("rmhtype-lessons");
    let progress = use_t("rmhtype-progress");
    let status = app.race.daily.as_ref().map(|state| match (&*state.status, &state.result) {
        ("done", Some(result)) => daily
            .with("entry-done", "Done today: {{wpm}} wpm", &[("wpm", &engine::num(engine::round(result.wpm)))])
            .into_owned(),
        ("running", _) => daily.s("entry-running", "In progress").into(),
        ("missed", _) => daily.s("entry-missed", "Missed today").into(),
        _ => daily.s("entry-not-done", "Not done today").into(),
    });
    html! {
        div class="app-page" {
            (parts::header(&app.s, t.s("apps", "Apps"), Back::To("/apps", None), None, false))
            div class="flex-1 p-4 md:p-8" {
                div class="max-w-4xl mx-auto space-y-8" {
                    div class="text-center py-8" {
                        div class="inline-flex items-center gap-2 mb-4" {
                            (icon("Keyboard", "h-8 w-8 text-app-accent"))
                            h2 class="wash-hl text-3xl font-bold" style="font-family:var(--app-font-display)" { "RMH Type" }
                        }
                        p class="text-app-text-muted max-w-md mx-auto" {
                            (t.s("hero-subtitle", "Test your typing speed solo or race against friends in real-time."))
                        }
                    }
                    div class="grid md:grid-cols-2 gap-6" {
                        (entry("/rmhtype/solo", "User", t.s("solo-title", "Solo Practice"), None, None))
                        (entry("/rmhtype/multiplayer", "Users", t.s("multiplayer-title", "Multiplayer Race"), None, None))
                        (entry("/rmhtype/daily", "CalendarCheck", daily.s("entry-title", "Daily Challenge"),
                            Some(daily.s("entry-desc", "One passage a day for everyone, one scored attempt and a daily leaderboard.")), status.as_deref()))
                        (entry("/rmhtype/lessons", "GraduationCap", lessons.s("entry-title", "Touch-typing Lessons"),
                            Some(lessons.s("entry-desc", "Learn the home row first, then one new group of keys at a time, with the right finger shown for every key.")), None))
                        (entry("/rmhtype/progress", "LineChart", progress.s("entry-title", "Your Progress"), None, None))
                    }
                    div class="space-y-6" {
                        div class="flex items-center gap-2" {
                            (icon("Trophy", "h-5 w-5 text-app-accent"))
                            h3 class="text-lg font-semibold" { (t.s("leaderboards-title", "Leaderboards")) }
                            span class="text-xs text-app-text-muted ms-auto" { (t.s("leaderboards-ranked-by", "Ranked by WPM × Accuracy")) }
                        }
                        @for (i, d) in DIFFICULTIES.iter().enumerate() {
                            div class="rounded-app app-glass p-6" {
                                h4 class="text-sm font-semibold capitalize mb-3 flex items-center gap-2" {
                                    span class={ "inline-block w-2 h-2 rounded-full " (["bg-app-success", "bg-app-warning", "bg-app-danger"][i]) } {}
                                    (d)
                                }
                                (board(app.race.boards[i].as_ref()))
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A row of choices, one pressed. `small` is the room's own.
pub fn choices(all: &[&str], value: &str, small: bool, on: &str, of: impl Fn(&str) -> Msg) -> Html {
    html! {
        div class=(if small { "flex gap-1" } else { "flex gap-2" }) {
            @for choice in all {
                @let pressed = *choice == value;
                button type="button" aria-pressed=(if pressed { "true" } else { "false" }) data-do=(act(&of(choice)))
                    class={ "flex-1 rounded-app-sm font-medium capitalize transition-colors "
                        (if small { "py-1.5 text-xs " } else { "py-2 text-sm " })
                        (if pressed { "bg-app-accent text-app-accent-fg" }
                         else if small { "bg-app-surface text-app-text-muted hover:bg-app-surface-hover" }
                         else { "bg-app-bg text-app-text-muted hover:bg-app-surface-hover" }) " " (on) } {
                    (choice)
                }
            }
        }
    }
}

const PRIMARY: &str = "rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover";

pub fn multiplayer(app: &App) -> Html {
    let t = use_t("c-rmhtype");
    let off = !app.s.connected();
    let code = app.race.join_code.trim();
    html! {
        div class="app-page" {
            (parts::header(&app.s, "RMH Type", Back::To("/rmhtype", None), None, false))
            div class="flex-1 p-4 md:p-8" {
                div class="max-w-4xl mx-auto space-y-8" {
                    div class="grid md:grid-cols-2 gap-6" {
                        div class="rounded-app app-glass p-6" {
                            h2 class="text-xl font-semibold mb-4" { (t.s("create-room", "Create Room")) }
                            div class="space-y-3 mb-4" {
                                div {
                                    label class="block text-sm font-medium mb-2 text-app-text-muted" { (t.s("difficulty", "Difficulty")) }
                                    (choices(&DIFFICULTIES, &app.race.difficulty, false, "", |d| msg(RaceMsg::Difficulty(d.into()))))
                                }
                                div {
                                    label class="block text-sm font-medium mb-2 text-app-text-muted" { (t.s("length", "Length")) }
                                    (choices(&LENGTHS, &app.race.length, false, "", |l| msg(RaceMsg::Length(l.into()))))
                                }
                                div {
                                    label class="block text-sm font-medium mb-2 text-app-text-muted" {
                                        (t.count("rounds-label", "Rounds: {{count}}", "Rounds: {{count}}", i64::from(app.race.rounds)))
                                    }
                                    input aria-label=(t.s("field-rounds", "Rounds")) type="range" min="1" max="10"
                                        value=(app.race.rounds) data-input=(act(&msg(RaceMsg::Rounds("$value".into()))))
                                        class="w-full accent-app-accent";
                                }
                            }
                            button type="button" data-do=(act(&msg(RaceMsg::Create))) disabled[off] class={ "w-full py-3 " (PRIMARY) } {
                                (t.s("create-room", "Create Room"))
                            }
                        }
                        div class="rounded-app app-glass p-6" {
                            h2 class="text-xl font-semibold mb-4" { (t.s("join-room", "Join Room")) }
                            form data-submit=(act(&msg(RaceMsg::Join))) class="flex gap-2" {
                                input aria-label=(t.s("field-room-code", "Room code")) type="text" maxlength="6"
                                    value=(app.race.join_code) data-input=(act(&msg(RaceMsg::JoinCode("$value".into()))))
                                    placeholder="ABCDEF"
                                    class="w-10 min-w-0 flex-1 px-4 py-3 rounded-app-sm font-mono text-lg uppercase tracking-widest text-center border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                                button type="submit" disabled[off || engine::len(code) != 6] class={ "px-6 py-3 " (PRIMARY) } {
                                    (t.s("join", "Join"))
                                }
                            }
                        }
                    }
                    div class="rounded-app app-glass p-6" {
                        div class="flex items-center justify-between mb-4" {
                            h2 class="text-lg font-semibold flex items-center gap-2" {
                                (icon("Globe", "h-5 w-5 text-app-accent"))
                                (t.s("public-rooms", "Public Rooms"))
                            }
                            button type="button" data-do=(act(&msg(RaceMsg::Browse)))
                                class="p-1.5 pointer-coarse:min-h-11 pointer-coarse:min-w-11 rounded-app-sm text-app-text-muted hover:text-app-text hover:bg-app-surface-hover transition-colors"
                                title=(t.s("refresh", "Refresh")) aria-label=(t.s("refresh", "Refresh")) {
                                (icon("RefreshCw", "h-4 w-4"))
                            }
                        }
                        @if app.race.rooms.is_empty() {
                            p class="text-sm text-app-text-muted text-center py-4" { (t.s("no-public-rooms", "No public rooms available. Create one!")) }
                        } @else {
                            div class="space-y-2" {
                                @for r in &app.race.rooms {
                                    button type="button" data-key=(r.room_id) data-do=(act(&msg(RaceMsg::JoinRoom(r.room_id.clone()))))
                                        class="w-full flex items-center justify-between p-3 rounded-app-sm bg-app-bg border border-app-border hover:border-app-accent transition-colors text-start" {
                                        div {
                                            div class="font-medium text-sm" { (t.with("room-of-host", "{{name}}'s room", &[("name", &r.host_user_name)])) }
                                            div class="text-xs text-app-text-muted mt-0.5" {
                                                span class="capitalize" { (r.difficulty) } " · " span class="capitalize" { (r.passage_length) } " · "
                                                (engine::num(r.rounds)) " "
                                                @if r.rounds == 1.0 { (t.s("round", "round")) } @else { (t.s("rounds-rmh-type-multiplayer-page", "rounds")) }
                                            }
                                        }
                                        div class="text-xs font-mono text-app-text-muted" { (engine::num(r.player_count)) "/" (engine::num(r.max_players)) }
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

/// `rmhtype-passage`'s characters: typed right, typed wrong, the caret and a ghost's.
pub fn passage(passage: &str, typed: &str, ghost: Option<usize>, returns: bool) -> Html {
    let typed = engine::units(typed);
    html! {
        @for (i, c) in passage.chars().enumerate() {
            @let mut pair = [0; 2];
            @let own = c.encode_utf16(&mut pair);
            span class={
                (match typed.get(i) {
                    Some(unit) if own.len() == 1 && *unit == own[0] => "rmhtype-char-correct",
                    Some(_) => "rmhtype-char-incorrect",
                    None => "rmhtype-char-untyped",
                })
                (if i == typed.len() { " rmhtype-cursor" } else { "" })
                (if ghost == Some(i) { " rmhtype-char-ghost" } else { "" })
            } {
                @if returns && c == '\n' { "↵\n" } @else { (c) }
            }
        }
    }
}

pub const TYPING_INPUT: &str = "shrink-0 w-full px-4 py-3 rounded-app-sm font-mono border border-app-border bg-app-bg text-app-text outline-none focus:ring-1 focus:ring-app-accent rmhtype-typing-input";

pub fn room(app: &App) -> Html {
    let t = use_t("c-rmhtype");
    let code = code(app);
    let Some(room) = &app.s.room else {
        return html! {
            div class="app-viewport" {
                (parts::header(&app.s, t.s("back", "Back"), Back::To("/rmhtype", None), None, false))
                div class="flex-1 flex items-center justify-center" {
                    div class="text-center" {
                        div role="status" class="text-app-text-muted" {
                            @if app.s.status == super::Status::Connecting { (t.s("connecting", "Connecting...")) }
                            @else { (t.s("joining-room", "Joining room...")) }
                        }
                    }
                }
            }
        };
    };
    let me = &room.my_user_id;
    let host = room.players.iter().any(|p| p.user_id == *me && p.is_host);
    let all_ready = room.players.len() > 1 && room.players.iter().all(|p| p.is_ready || p.is_host);
    let ready = room.players.iter().any(|p| p.user_id == *me && p.is_ready);
    let typing = room.status == "TYPING";
    let round_of = || {
        t.with(
            "round-of",
            "Round {{current}} of {{total}}",
            &[("current", &engine::num(room.current_round)), ("total", &engine::num(room.total_rounds))],
        )
    };
    html! {
        div class=(if typing { "app-viewport rmhtype-typing-view" } else { "app-page" }) {
            (parts::header(&app.s, t.s("leave", "Leave"), Back::Do(msg(RaceMsg::Leave)), Some(&code), false))
            div class={ "flex-1 p-4 md:p-6 " (if typing { "min-h-0 flex flex-col" } else { "" }) } {
                div class={ (if typing { "max-w-3xl flex-1 min-h-0 flex flex-col gap-4 rmhtype-typing-area" } else { "max-w-5xl space-y-6" }) " mx-auto w-full" } {
                    @if room.status == "WAITING" { (waiting(&app.s, room, &code, host, all_ready, ready)) (chat(app, room)) }
                    @if room.status == "COUNTDOWN" {
                        div class="flex items-center justify-center py-20" {
                            div class="text-center" {
                                div role="status" class="text-8xl font-bold text-app-accent" {
                                    (room.countdown_seconds.map_or_else(|| "...".into(), engine::num))
                                }
                                p class="mt-4 text-app-text-muted" { (t.s("get-ready", "Get ready to type!")) }
                                p class="text-sm text-app-text-dim" { (round_of()) }
                            }
                        }
                    }
                    @if let Some(text) = room.passage.as_deref().filter(|_| typing) {
                        div class="shrink-0 text-sm text-app-text-muted text-center rmhtype-round-info" { (round_of()) }
                        div class="flex-1 min-h-0 rounded-app app-glass p-6 rmhtype-passage-scroll" {
                            div dir="auto" class="rmhtype-passage select-none" { (passage(text, &app.race.field.typed, None, false)) }
                        }
                        input data-key={ "race-" (app.race.round) } data-race-field="" data-nopaste="" dir="auto"
                            aria-label=(t.s("field-typing", "Type the passage")) type="text" value=(app.race.field.typed)
                            data-input=(act(&msg(RaceMsg::Typed("$value".into())))) disabled[app.race.field.finished]
                            autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" class=(TYPING_INPUT)
                            placeholder=(if app.race.field.finished { t.s("waiting-for-others", "Waiting for others...") }
                                else { t.s("start-typing-rmh-type-room-page", "Start typing...") });
                        div class="shrink-0 space-y-2 rmhtype-progress-section" {
                            @for p in &room.progress {
                                div data-key=(p.user_id) class="flex items-center gap-3" {
                                    span class="text-sm font-medium w-24 truncate text-app-text-muted" { (p.user_name) }
                                    div class="flex-1 rmhtype-progress-bar" {
                                        div class="rmhtype-progress-fill" style={ "width:" (kit::js::short(if p.total_chars > 0.0 { p.chars_typed / p.total_chars * 100.0 } else { 0.0 })) "%" } {}
                                    }
                                    span class="text-sm font-mono w-16 text-end text-app-text-muted" { (engine::num(p.wpm)) " WPM" }
                                    @if p.finished { (icon("Check", "h-4 w-4 text-app-success")) }
                                }
                            }
                        }
                    }
                    @if let Some(results) = room.round_results.as_ref().filter(|_| room.status == "ROUND_RESULTS") {
                        (round_results(results, app.race.next_round))
                    }
                    @if let Some(results) = room.final_results.as_ref().filter(|_| room.status == "FINAL_RESULTS") {
                        div class="rounded-app app-glass p-6" {
                            h2 class="text-2xl font-bold mb-6 text-center" { (t.s("final-results", "Final Results")) }
                            div class="space-y-2" {
                                @for (i, r) in results.rankings.iter().enumerate() {
                                    div data-key=(r.user_id) class={ "flex items-center justify-between p-4 rounded-app-sm "
                                        (if i == 0 { "bg-app-accent-dim border-2 border-app-accent" } else { "bg-app-bg" }) } {
                                        div class="flex items-center gap-3" {
                                            span class="text-xl font-bold w-10 text-center" {
                                                @if i == 0 { "🏆" } @else { "#" (engine::num(r.rank)) }
                                            }
                                            span class="font-semibold text-lg" { (r.user_name) }
                                        }
                                        div class="text-end" {
                                            div class="text-2xl font-bold text-app-accent" { (engine::num(r.total_score)) }
                                            div class="text-xs text-app-text-muted" { (t.s("total-score", "Total Score")) }
                                        }
                                    }
                                }
                            }
                            @if host {
                                button type="button" data-do=(act(&msg(RaceMsg::Start))) class={ "w-full mt-6 py-3 " (PRIMARY) } {
                                    (t.s("play-again", "Play Again"))
                                }
                            }
                        }
                    }
                }
            }
            (ban_dialogs(app, room))
        }
    }
}

fn round_results(results: &net::RoundResults, next: Option<u32>) -> Html {
    let t = use_t("c-rmhtype");
    let scoring = use_t("type-scoring");
    html! {
        div class="rounded-app app-glass p-6" role="status" {
            h2 class="text-xl font-semibold mb-4 text-center" {
                (t.with("round-results", "Round {{round}} Results", &[("round", &engine::num(results.round))]))
            }
            div class="space-y-2" {
                @for (i, r) in results.rankings.iter().enumerate() {
                    div data-key=(r.user_id) class={ "flex items-center justify-between p-3 rounded-app-sm "
                        (if i == 0 { "bg-app-accent-dim border border-app-accent" } else { "bg-app-bg" }) } {
                        div class="flex items-center gap-3" {
                            span class="text-lg font-bold w-8 text-center text-app-text-dim" { "#" (engine::num(r.rank)) }
                            span class="font-medium" { (r.user_name) }
                        }
                        @if r.did_not_finish {
                            div class="text-sm text-app-danger text-end" {
                                div { (scoring.s("did-not-finish", "Did not finish")) }
                                @if let Some(reason) = &r.reason { div class="text-xs text-app-text-muted" { (reason_text(reason)) } }
                            }
                        } @else {
                            div class="flex items-center gap-4 text-sm text-app-text-muted" {
                                span { (engine::num(r.wpm)) " WPM" }
                                span { (engine::num(r.accuracy)) "%" }
                                span class="font-bold text-app-accent" { (engine::num(r.score)) " pts" }
                            }
                        }
                    }
                }
            }
            @if !results.is_last_round {
                p class="text-center text-sm mt-4 text-app-text-muted" {
                    (t.s("next-round-starting", "Next round starting in")) " "
                    span class="font-bold text-app-accent" { (next.map_or_else(|| "...".into(), |n| n.to_string())) } "..."
                }
            }
        }
    }
}

/// `useRunReasonText`.
pub fn reason_text(reason: &str) -> &'static str {
    let t = use_t("type-scoring");
    match reason {
        "short" => t.s("reason-short", "Not ranked: the run did not reach the end of the passage."),
        "too-fast" => t.s("reason-too-fast", "Not ranked: the speed is above what can be typed."),
        _ => t.s("reason-implausible", "Not ranked: the run could not be checked."),
    }
}

fn waiting(_s: &Shared, room: &net::Room, code: &str, host: bool, all_ready: bool, ready: bool) -> Html {
    let t = use_t("c-rmhtype");
    let small = "flex items-center gap-1.5 text-sm px-3 py-1.5 pointer-coarse:min-h-11 rounded-app-sm transition-colors bg-app-bg text-app-text-muted hover:text-app-text";
    let remove = "rounded-app-sm p-1 pointer-coarse:size-11 text-app-text-dim hover:text-app-danger transition-colors";
    let heading = |text: &str| html! { div class="text-xs uppercase tracking-wide mb-1" { (text) } };
    let fact = |name: &str, value: &str, class: &str| {
        html! {
            div { div class="text-xs uppercase tracking-wide" { (name) } div class={ "font-medium text-app-text " (class) } { (value) } }
        }
    };
    html! {
        div class="rounded-app app-glass p-6" {
            div class="flex items-center justify-between mb-4" {
                h2 class="text-lg font-semibold" {
                    (t.count("players-count", "Players ({{count}}/8)", "Players ({{count}}/8)", room.players.len() as i64))
                }
                div class="flex items-center gap-2" {
                    @if host {
                        button type="button" data-do=(act(&msg(RaceMsg::TogglePublic))) class=(small) {
                            (icon(if room.is_public { "Globe" } else { "GlobeLock" }, "h-3.5 w-3.5"))
                            @if room.is_public { (t.s("public", "Public")) } @else { (t.s("private", "Private")) }
                        }
                    }
                    button type="button" data-do=(act(&Msg::CopyInvite)) class=(small) {
                        (icon("Copy", "h-3.5 w-3.5"))
                        (code)
                    }
                }
            }
            div class="space-y-2" {
                @for p in &room.players {
                    div data-key=(p.user_id) class="flex items-center justify-between p-3 rounded-app-sm bg-app-bg" {
                        div class="flex items-center gap-2" {
                            @if p.is_host { (icon("Crown", "h-4 w-4 text-app-accent")) }
                            span class="font-medium" { (p.user_name) }
                            @if p.user_id == room.my_user_id { span class="text-xs text-app-text-dim" { (t.s("you", "(you)")) } }
                        }
                        div class="flex items-center gap-2" {
                            @if p.is_ready { (icon("Check", "h-4 w-4 text-app-success")) span class="sr-only" { (t.s("ready-done", "Ready!")) } }
                            @if host && p.user_id != room.my_user_id {
                                div class="flex gap-1" {
                                    button type="button" data-do=(act(&msg(RaceMsg::Kick(p.user_id.clone())))) class=(remove)
                                        title=(t.s("kick", "Kick")) aria-label=(t.s("kick", "Kick")) { (icon("UserX", "h-3.5 w-3.5")) }
                                    button type="button" data-do=(act(&msg(RaceMsg::AskBan(p.user_id.clone(), p.user_name.clone())))) class=(remove)
                                        title=(t.s("ban", "Ban")) aria-label=(t.s("ban", "Ban")) { (icon("Ban", "h-3.5 w-3.5")) }
                                }
                            }
                        }
                    }
                }
            }
            div class="mt-4 flex gap-3" {
                @if !host {
                    button type="button" data-do=(act(&msg(RaceMsg::Ready))) aria-pressed=(if ready { "true" } else { "false" })
                        class={ "flex-1 py-2.5 rounded-app-sm font-semibold transition-colors "
                            (if ready { "bg-app-success text-app-bg" } else { "bg-app-surface-hover text-app-text hover:bg-app-accent hover:text-app-accent-fg" }) } {
                        @if ready { (t.s("ready-done", "Ready!")) } @else { (t.s("ready-up", "Ready Up")) }
                    }
                }
                @if host {
                    button type="button" data-do=(act(&msg(RaceMsg::Start))) disabled[!all_ready] class={ "flex-1 py-2.5 " (PRIMARY) } {
                        (t.s("start-game", "Start Game"))
                    }
                }
            }
            div class="mt-4 p-3 rounded-app-sm bg-app-bg text-sm text-app-text-muted" {
                @if host {
                    div class="space-y-3" {
                        div { (heading(t.s("difficulty", "Difficulty")))
                            (choices(&DIFFICULTIES, &room.settings.difficulty, true, "", |d| msg(RaceMsg::RoomDifficulty(d.into())))) }
                        div { (heading(t.s("length", "Length")))
                            (choices(&LENGTHS, &room.settings.passage_length, true, "", |l| msg(RaceMsg::RoomLength(l.into())))) }
                        div {
                            (heading(&t.count("rounds-count", "Rounds: {{count}}", "Rounds: {{count}}", room.total_rounds as i64)))
                            input aria-label=(t.s("field-rounds", "Rounds")) type="range" min="1" max="10"
                                value=(engine::num(room.total_rounds)) data-input=(act(&msg(RaceMsg::RoomRounds("$value".into()))))
                                class="w-full accent-app-accent";
                        }
                    }
                } @else {
                    div class="grid grid-cols-3 gap-2 text-center" {
                        (fact(t.s("difficulty", "Difficulty"), &room.settings.difficulty, "capitalize"))
                        (fact(t.s("length", "Length"), &room.settings.passage_length, "capitalize"))
                        (fact(t.s("rounds", "Rounds"), &engine::num(room.total_rounds), ""))
                    }
                }
            }
            @if host && !room.banned_users.is_empty() {
                div class="mt-4 flex items-center justify-end" {
                    button type="button" data-do=(act(&msg(RaceMsg::ShowBans(true))))
                        class="flex items-center gap-1.5 text-xs px-3 py-1.5 pointer-coarse:min-h-11 rounded-app-sm transition-colors bg-app-bg text-app-text-muted hover:text-app-text" {
                        (icon("Ban", "h-3.5 w-3.5"))
                        (t.count("banned-count", "{{count}} banned", "{{count}} banned", room.banned_users.len() as i64))
                    }
                }
            }
        }
    }
}

fn chat(app: &App, room: &net::Room) -> Html {
    let t = use_t("c-rmhtype");
    let shared = use_t("shared");
    html! {
        div class="rounded-app app-glass overflow-hidden" style="height:16rem" {
            div class="flex flex-col min-h-0 h-full" {
                div data-chat-log="" role="log" class="flex-1 overflow-y-auto p-4 space-y-1.5" {
                    @if room.chat.is_empty() {
                        p class="text-xs text-center py-8" style="color:var(--rmhtype-text-dim)" { (shared.s("no-messages-yet", "No messages yet")) }
                    }
                    @for line in &room.chat {
                        div data-key=(line.id) class="group rounded-site-sm px-2 py-1 transition-colors" {
                            div class="flex items-baseline gap-1.5 text-sm" {
                                span class="font-semibold shrink-0" style=(if line.user_id == room.host_user_id && !room.host_user_id.is_empty() {
                                    "color:var(--rmhtype-accent)" } else { "color:var(--rmhtype-info, var(--rmhtype-accent))" }) { (line.user_name) }
                                span dir="auto" class="wrap-break-word min-w-0" style="color:var(--rmhtype-text)" { (line.message) }
                            }
                        }
                    }
                }
                form data-submit=(act(&msg(RaceMsg::SendChat))) class="flex gap-2 p-3" style="border-top:1px solid var(--rmhtype-border)" {
                    div class="relative flex-1 min-w-0" {
                        input aria-label=(shared.s("field-chat-message", "Chat message")) type="text" dir="auto" value=(app.race.chat)
                            data-input=(act(&msg(RaceMsg::Chat("$value".into())))) maxlength="300"
                            placeholder=(t.s("chat-placeholder", "Type a message...")) class="w-full px-3 py-2 rounded-site-sm text-sm outline-none"
                            style="border:1px solid var(--rmhtype-border);background-color:var(--rmhtype-bg);color:var(--rmhtype-text)";
                    }
                    // React's button has no name; this one borrows the word.
                    button type="submit" disabled[app.race.chat.trim().is_empty()] aria-label=(use_t("c-game").s("send", "Send"))
                        class="shrink-0 rounded-site-sm px-3 py-2 pointer-coarse:min-h-11 transition-colors disabled:opacity-50 text-white"
                        style="background-color:var(--rmhtype-accent)" {
                        (icon("Send", "h-4 w-4"))
                    }
                }
            }
        }
    }
}

fn ban_dialogs(app: &App, room: &net::Room) -> Html {
    let t = use_t("c-rmhtype");
    html! {
        @if let Some((_, name)) = &app.race.ban {
            div class="fixed inset-0 z-50 flex items-center justify-center p-4" {
                div class="absolute inset-0 app-scrim" data-do=(act(&msg(RaceMsg::CancelBan))) {}
                div role="dialog" aria-modal="true" aria-labelledby="ban-title" class="relative w-full max-w-sm rounded-app app-glass p-6" {
                    h3 id="ban-title" class="text-lg font-semibold mb-2" { (t.with("ban-confirm-title", "Ban {{name}}?", &[("name", name)])) }
                    p class="text-sm text-app-text-muted mb-4" { (t.s("ban-confirm-body", "This player will be removed and cannot rejoin this room.")) }
                    input aria-label=(t.s("field-ban-reason", "Reason for removing this player")) type="text" value=(app.race.ban_reason)
                        data-input=(act(&msg(RaceMsg::BanReason("$value".into())))) placeholder=(t.s("ban-reason-placeholder", "Reason (optional)")) maxlength="200"
                        class="w-full px-3 py-2 rounded-app-sm text-sm border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent mb-4";
                    div class="flex gap-2" {
                        button type="button" data-do=(act(&msg(RaceMsg::CancelBan)))
                            class="flex-1 py-2 pointer-coarse:min-h-11 rounded-app-sm font-medium text-sm transition-colors bg-app-bg text-app-text-muted hover:text-app-text" {
                            (t.s("cancel", "Cancel"))
                        }
                        button type="button" data-do=(act(&msg(RaceMsg::Ban)))
                            class="flex-1 py-2 pointer-coarse:min-h-11 rounded-app-sm font-medium text-sm text-app-bg transition-colors bg-app-danger hover:opacity-90" {
                            (t.s("ban", "Ban"))
                        }
                    }
                }
            }
        }
        @if app.race.ban_list {
            div class="fixed inset-0 z-50 flex items-center justify-center p-4" {
                div class="absolute inset-0 app-scrim" data-do=(act(&msg(RaceMsg::ShowBans(false)))) {}
                div role="dialog" aria-modal="true" aria-labelledby="bans-title" class="relative w-full max-w-sm rounded-app app-glass p-6" {
                    div class="flex items-center justify-between mb-4" {
                        div class="flex items-center gap-2" {
                            (icon("UserX", "h-5 w-5 text-app-danger"))
                            h3 id="bans-title" class="text-lg font-semibold text-app-text" { (t.s("banned-users", "Banned Users")) }
                        }
                        button type="button" data-do=(act(&msg(RaceMsg::ShowBans(false)))) aria-label=(use_t("c-ui").s("close", "Close"))
                            class="rounded-app-sm p-1 pointer-coarse:size-11 text-app-text-muted hover:text-app-text" { (icon("X", "h-5 w-5")) }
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
                                            (t.with("banned-time", "Banned {{time}}", &[("time", &ago(app.s.clock, ban.banned_at))]))
                                            @if let Some(reason) = ban.reason.as_deref().filter(|r| !r.is_empty()) { " · " (reason) }
                                        }
                                    }
                                    button type="button" data-do=(act(&msg(RaceMsg::Unban(ban.user_id.clone()))))
                                        class="shrink-0 ms-2 flex items-center gap-1 pointer-coarse:min-h-11 rounded-app-sm px-2 py-1 text-xs transition-colors bg-app-surface-hover text-app-text-muted hover:text-app-success hover:bg-app-success-dim"
                                        title=(t.s("unban-user", "Unban user")) {
                                        (icon("Undo2", "h-3 w-3"))
                                        (t.s("unban", "Unban"))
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

/// `formatRelativeTime` (`lib/utils.ts`).
fn ago(now: f64, at: f64) -> String {
    let seconds = ((now - at) / 1000.0).floor() as i64;
    match seconds {
        ..10 => "just now".into(),
        10..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        _ => {
            let day = engine::text::iso_day(&engine::text::day_key((at / 86_400_000.0) as i64));
            super::intl::date(&day, false, false)
        }
    }
}
