//! The race (`GlobeSetRace.tsx`, `lib/globeset/socket.ts`, `race-store.ts`): one seed, one deck, a board each. The hub
//! holds every player's run; this page shows the board it last confirmed, and claims by naming cards.

use daily::icons::Icon;
use daily::shell::{DEFAULT, GHOST, PRIMARY};
use kit::json;
use kit::{Answer, Cx, Html, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::icons::{self, icon};
use super::view::{Cards, button, flat_board, globe};
use super::{Globeset, Msg as Page};
use crate::engine::share::duration;
use crate::engine::{Card, toggled, xor_all};

const MIN_PLAYERS: usize = 2;
const SPRINT_TARGETS: [u32; 3] = [5, 10, 15];
const TICK_MS: f64 = 200.0;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Heard {
    Connected(bool),
    Lost,
    Event(String, String),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Msg {
    Hub(Heard),
    Retry,
    Quickplay,
    Create,
    Code(String),
    Submit,
    Join(String),
    Browse,
    Leave,
    Ready(bool),
    Goal(bool),
    Sprint(u32),
    Public(bool),
    Start,
    Rematch,
    Forfeit,
    CopyInvite,
    Copied(bool),
    Uncopy(u32),
    Tick(u32),
    Record(u16, String),
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Player {
    socket_id: String,
    name: String,
    ready: bool,
    is_host: bool,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Lobby {
    code: String,
    phase: String,
    players: Vec<Player>,
    is_public: bool,
    goal: String,
    sprint_target: u32,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Open {
    code: String,
    host_name: String,
    player_count: u32,
    max_players: u32,
    goal: String,
    sprint_target: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Browsed {
    lobbies: Vec<Open>,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Countdown {
    starts_at: f64,
    roster: Vec<Player>,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Dealt {
    board: Vec<Card>,
    globe_sets: u32,
    finished_at_ms: Option<f64>,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Standing {
    socket_id: String,
    name: String,
    placement: u32,
    time_ms: Option<f64>,
    cleared: u32,
    globe_sets: u32,
    done: bool,
    forfeited: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Standings {
    standings: Vec<Standing>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Joined {
    socket_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Said {
    message: String,
    reason: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    races_played: u32,
    races_won: u32,
    best_race_ms: Option<f64>,
}

#[derive(Deserialize)]
struct Recorded {
    record: Option<Record>,
}

#[derive(Serialize)]
struct Nothing {}

#[derive(Default, PartialEq, Clone, Copy)]
enum Status {
    #[default]
    Offline,
    Connecting,
    Connected,
}

#[derive(Default)]
pub struct Race {
    has_hub: bool,
    status: Status,
    me: String,
    lobby: Option<Lobby>,
    browse: Vec<Open>,
    browsing: bool,
    start: Option<Countdown>,
    dealt: Option<Dealt>,
    standings: Vec<Standing>,
    results: Option<Vec<Standing>>,
    record: Option<Record>,
    selected: Vec<Card>,
    /// Sent to the hub and not yet seen gone.
    pending: Vec<Card>,
    code: String,
    now: f64,
    tick_n: u32,
    copied: Option<u32>,
    copy_n: u32,
}

fn say(cx: &mut Cx<Page>, name: &str, data: &impl Serialize) {
    cx.emit(&["globeset:", name].concat(), data);
}

fn origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        kit::browser::window().location().origin().unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    "https://rmhstudios.com".to_owned()
}

#[derive(Serialize)]
struct Code<'a> {
    code: &'a str,
}

#[derive(Serialize)]
struct Ready {
    ready: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    goal: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sprint_target: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_public: Option<bool>,
}

#[derive(Serialize)]
struct Claim<'a> {
    cards: &'a [Card],
}

impl Race {
    pub fn new(start: &Start) -> Self {
        Self { has_hub: start.has_hub(), ..Self::default() }
    }

    /// The race tab is the only thing on the page that needs the hub.
    pub fn enter(&mut self, cx: &mut Cx<Page>) {
        if self.has_hub {
            self.status = Status::Connecting;
            cx.join("/socket/", Globeset::hub);
            self.tick_n += 1;
            self.tick(cx);
        }
    }

    pub fn exit(&mut self, cx: &mut Cx<Page>) {
        cx.leave();
        *self = Self { has_hub: self.has_hub, tick_n: self.tick_n + 1, ..Self::default() };
    }

    fn tick(&mut self, cx: &mut Cx<Page>) {
        self.now = cx.clock;
        cx.later(TICK_MS, Page::Race(Msg::Tick(self.tick_n)));
    }

    pub fn board_shown(&self) -> bool {
        self.results.is_none()
            && self.lobby.as_ref().is_some_and(|l| l.phase != "waiting")
            && self.start.is_some()
            && self.dealt.as_ref().is_none_or(|d| d.finished_at_ms.is_none())
    }

    fn counting(&self, now: f64) -> bool {
        self.start.as_ref().is_some_and(|s| s.starts_at > now)
    }

    pub fn locked(&self, now: f64) -> bool {
        self.counting(now) || !self.pending.is_empty()
    }

    fn board(&self) -> &[Card] {
        self.dealt.as_ref().map_or(&[], |d| &d.board)
    }

    pub fn toggle(&mut self, card: Card, cx: &mut Cx<Page>) {
        if self.locked(cx.clock) || !self.board().contains(&card) {
            return;
        }
        let current: Vec<Card> = self.selected.iter().copied().filter(|c| self.board().contains(c)).collect();
        let next = toggled(&current, card);
        if !next.is_empty() && xor_all(&next) == 0 {
            say(cx, "submit", &Claim { cards: &next });
            self.pending = next;
            self.selected.clear();
            return;
        }
        self.selected = next;
    }

    pub fn clear(&mut self) {
        self.selected.clear();
    }

    /// Out of the room.
    fn left(&mut self) {
        (self.lobby, self.start, self.dealt, self.results) = (None, None, None, None);
        (self.standings, self.selected, self.pending) = (Vec::new(), Vec::new(), Vec::new());
    }

    fn browse(&mut self, cx: &mut Cx<Page>) {
        self.browsing = true;
        say(cx, "browse", &Nothing {});
    }

    /// The line to show, if the message has one.
    pub fn update(&mut self, msg: Msg, cx: &mut Cx<Page>) -> Option<String> {
        match msg {
            Msg::Hub(Heard::Connected(again)) => {
                self.status = Status::Connected;
                // A hub that dialled again has forgotten the room.
                if again {
                    self.left();
                }
                if self.lobby.is_none() {
                    self.browse(cx);
                }
            }
            Msg::Hub(Heard::Lost) => self.status = Status::Connecting,
            Msg::Hub(Heard::Event(name, data)) => return self.heard(&name, &data, cx),
            Msg::Retry => self.enter(cx),
            Msg::Quickplay => say(cx, "quickplay", &Nothing {}),
            Msg::Create => say(cx, "create", &Nothing {}),
            Msg::Code(code) => self.code = code.to_uppercase().chars().take(8).collect(),
            Msg::Submit => {
                let code = self.code.trim();
                if code.len() >= 4 {
                    say(cx, "join", &Code { code });
                }
            }
            Msg::Join(code) => say(cx, "join", &Code { code: &code }),
            Msg::Browse => self.browse(cx),
            Msg::Leave => {
                say(cx, "leave", &Nothing {});
                self.left();
                self.browse(cx);
            }
            Msg::Ready(ready) => say(cx, "ready", &Ready { ready }),
            Msg::Goal(sprint) => {
                let goal = Some(if sprint { "sprint" } else { "clear" });
                say(cx, "settings", &Settings { goal, sprint_target: None, is_public: None });
            }
            Msg::Sprint(n) => say(cx, "settings", &Settings { goal: None, sprint_target: Some(n), is_public: None }),
            Msg::Public(on) => say(cx, "settings", &Settings { goal: None, sprint_target: None, is_public: Some(on) }),
            Msg::Start => say(cx, "start", &Nothing {}),
            Msg::Rematch => say(cx, "rematch", &Nothing {}),
            Msg::Forfeit => say(cx, "forfeit", &Nothing {}),
            Msg::CopyInvite => {
                if let Some(lobby) = &self.lobby {
                    let url = [&origin(), "/daily/globeset?room=", &lobby.code].concat();
                    cx.copy(&url, |ok| Page::Race(Msg::Copied(ok)));
                }
            }
            Msg::Copied(ok) => {
                if ok {
                    self.copy_n += 1;
                    self.copied = Some(self.copy_n);
                    cx.later(2000.0, Page::Race(Msg::Uncopy(self.copy_n)));
                }
            }
            Msg::Uncopy(n) => {
                if self.copied == Some(n) {
                    self.copied = None;
                }
            }
            Msg::Tick(n) => {
                if n == self.tick_n {
                    self.tick(cx);
                }
            }
            Msg::Record(status, text) => {
                self.record = (Answer { status, text }).found::<Recorded>().and_then(|r| r.record);
            }
        }
        None
    }

    fn heard(&mut self, name: &str, data: &str, cx: &mut Cx<Page>) -> Option<String> {
        fn read<T: serde::de::DeserializeOwned + Default>(data: &str) -> T {
            json::read(data).unwrap_or_default()
        }
        match name {
            "globeset:lobby" => {
                self.lobby = json::read(data);
                // A rematch puts the room back to waiting: the last round's screens go with it.
                if self.lobby.as_ref().is_some_and(|l| l.phase == "waiting") {
                    (self.start, self.dealt, self.results) = (None, None, None);
                    (self.standings, self.selected, self.pending) = (Vec::new(), Vec::new(), Vec::new());
                }
            }
            "globeset:browseResult" => (self.browse, self.browsing) = (read::<Browsed>(data).lobbies, false),
            "globeset:joined" => self.me = read::<Joined>(data).socket_id,
            "globeset:countdown" => {
                self.start = json::read(data);
                (self.results, self.dealt) = (None, None);
                (self.standings, self.selected, self.pending) = (Vec::new(), Vec::new(), Vec::new());
            }
            "globeset:board" => {
                self.dealt = json::read(data);
                (self.selected, self.pending) = (Vec::new(), Vec::new());
            }
            "globeset:reject" => self.pending.clear(),
            "globeset:standings" => self.standings = read::<Standings>(data).standings,
            "globeset:results" => {
                self.results = Some(read::<Standings>(data).standings);
                self.record = None;
                cx.get("/api/globeset/record", |a| Page::Race(Msg::Record(a.status, a.text)));
            }
            "globeset:kicked" => {
                let reason = read::<Said>(data).reason;
                self.left();
                return Some(if reason.is_empty() { "Removed from the race.".to_owned() } else { reason });
            }
            "globeset:error" => {
                let message = read::<Said>(data).message;
                return Some(if message.is_empty() { "Something went wrong.".to_owned() } else { message });
            }
            _ => {}
        }
        None
    }
}

// ── The screens ─────────────────────────────────────────────────────────────────────────────────────────────────────

fn msg(msg: Msg) -> Page {
    Page::Race(msg)
}

fn press(of: Msg, kind: &str, disabled: bool, pressed: Option<bool>, children: Html) -> Html {
    button(&msg(of), kind, "", disabled, pressed, children)
}

fn panel(children: Html) -> Html {
    html! { div class="mt-4 surface-panel rounded-site p-5" { (children) } }
}

pub fn view(race: &Race, game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    if race.status == Status::Connecting {
        return panel(html! {
            div role="status" class="flex items-center justify-center gap-2 py-8 text-site-text-muted" {
                (t.s("globeset-race-connecting", "Connecting…"))
            }
        });
    }
    if race.status != Status::Connected {
        return panel(html! {
            div class="flex flex-col items-center gap-3 py-8 text-center" {
                (icon(icons::PLUG, "h-6 w-6 text-site-text-muted"))
                p class="text-sm text-site-text-muted" {
                    (t.s("globeset-race-offline", "Not connected to the race server. Check your connection."))
                }
                (press(Msg::Retry, DEFAULT, false, None, html! { (t.s("globeset-race-retry", "Try again")) }))
            }
        });
    }
    if let Some(results) = &race.results {
        return standings(race, results);
    }
    match &race.lobby {
        Some(lobby) if race.start.is_some() && lobby.phase != "waiting" => board(race, lobby, game),
        Some(lobby) => waiting(race, lobby),
        None => picker(race),
    }
}

fn goal_short(goal: &str, target: u32) -> String {
    let t = use_t("c-daily-puzzles");
    if goal == "sprint" {
        t.with("globeset-race-goal-sprint-short", "Sprint to {{n}}", &[("n", &target)]).into_owned()
    } else {
        t.s("globeset-race-goal-clear-short", "Full deck").to_owned()
    }
}

fn picker(race: &Race) -> Html {
    let t = use_t("c-daily-puzzles");
    html! {
        (panel(html! {
            h2 class="text-lg font-bold text-site-text" { (t.s("globeset-race-title", "Race someone")) }
            p class="mt-1 text-sm text-site-text-muted" {
                (t.s("globeset-race-lede", "Everyone gets the same deck. First to clear it wins — or set a sprint and race to a GlobeSet count."))
            }
            div class="mt-4 flex flex-wrap gap-2" {
                (press(Msg::Quickplay, PRIMARY, false, None, html! { (t.s("globeset-race-quickplay", "Quick match")) }))
                (press(Msg::Create, DEFAULT, false, None, html! { (t.s("globeset-race-create", "Create a room")) }))
            }
            div class="mt-4 flex flex-wrap items-end gap-2" {
                label class="flex-1 text-sm" {
                    span class="mb-1 block font-medium text-site-text" { (t.s("globeset-race-code-label", "Room code")) }
                    input type="text" data-key="code" dir="ltr" value=(race.code) maxlength="8" autocomplete="off" spellcheck="false"
                        placeholder="ABC123" data-input=(act(&msg(Msg::Code("$value".to_owned()))))
                        data-keys="Enter" data-onkey=(act(&msg(Msg::Submit)))
                        class="surface-field block h-10 w-full rounded-site border border-site-border bg-site-bg px-3 font-mono text-base tracking-widest text-site-text pointer-coarse:h-11";
                }
                (press(Msg::Submit, DEFAULT, race.code.trim().len() < 4, None, html! { (t.s("globeset-race-join", "Join")) }))
            }
            div class="mt-6" {
                div class="flex items-center justify-between" {
                    h3 class="text-sm font-semibold text-site-text" { (t.s("globeset-race-open-rooms", "Open rooms")) }
                    (press(Msg::Browse, GHOST, false, None, html! { (t.s("globeset-race-refresh", "Refresh")) }))
                }
                @if race.browsing {
                    p class="mt-3 text-sm text-site-text-muted" { (t.s("globeset-race-looking", "Looking…")) }
                } @else if race.browse.is_empty() {
                    p class="mt-3 text-sm text-site-text-muted" {
                        (t.s("globeset-race-no-rooms", "Nobody is waiting right now — create a room and share the code."))
                    }
                } @else {
                    ul class="mt-3 space-y-2" {
                        @for room in &race.browse {
                            li data-key=(room.code) {
                                button type="button" data-do=(act(&msg(Msg::Join(room.code.clone()))))
                                    class="surface-card flex min-h-11 w-full items-center justify-between rounded-site px-3 py-2 text-start transition-colors hover:border-site-accent" {
                                    span class="font-mono text-sm font-semibold tracking-widest text-site-text" { (room.code) }
                                    span class="text-xs text-site-text-muted" {
                                        (room.host_name) " · " (room.player_count) "/" (room.max_players) " · "
                                        (goal_short(&room.goal, room.sprint_target))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }))
    }
}

fn waiting(race: &Race, lobby: &Lobby) -> Html {
    let t = use_t("c-daily-puzzles");
    let me = lobby.players.iter().find(|p| p.socket_id == race.me);
    let host = me.is_some_and(|p| p.is_host);
    let ready = me.is_some_and(|p| p.ready);
    let enough = lobby.players.len() >= MIN_PLAYERS;
    let all_ready = lobby.players.iter().all(|p| p.is_host || p.ready);
    let sprint = lobby.goal == "sprint";
    let kind = |on: bool| if on { DEFAULT } else { GHOST };
    panel(html! {
        div class="flex flex-wrap items-center justify-between gap-3" {
            div {
                p class="text-xs font-medium uppercase tracking-wide text-site-text-muted" { (t.s("globeset-race-code-label", "Room code")) }
                p class="font-mono text-2xl font-bold tracking-[0.3em] text-site-text" { (lobby.code) }
            }
            div class="flex items-center gap-2" {
                (press(Msg::CopyInvite, DEFAULT, false, None, html! {
                    @if race.copied.is_some() { (Icon::Check.draw("size-4 shrink-0 text-site-success")) }
                    @else { (icon(icons::COPY, "size-4 shrink-0")) }
                    (t.s("copy-invite-link", "Copy invite link"))
                }))
                (press(Msg::Leave, GHOST, false, None, html! { (t.s("globeset-race-leave-globe-set-race", "Leave")) }))
            }
        }
        ul class="mt-5 space-y-2" aria-label=(t.s("globeset-race-players", "Players")) {
            @for player in &lobby.players {
                li data-key=(player.socket_id) class="surface-card flex items-center justify-between rounded-site px-3 py-2" {
                    span class="flex items-center gap-2 text-sm font-medium text-site-text" {
                        @if player.is_host { (icon(icons::CROWN, "h-4 w-4 text-site-warning")) }
                        bdi { (player.name) }
                    }
                    span class=(if player.ready { "text-xs font-semibold text-site-success" } else { "text-xs font-semibold text-site-text-muted" }) {
                        @if player.ready { (t.s("globeset-race-ready", "Ready")) } @else { (t.s("globeset-race-not-ready", "Waiting")) }
                    }
                }
            }
        }
        @if host {
            fieldset class="mt-5" {
                legend class="text-sm font-semibold text-site-text" { (t.s("globeset-race-goal", "Win condition")) }
                div class="mt-2 flex flex-wrap gap-2" {
                    (press(Msg::Goal(false), kind(!sprint), false, Some(!sprint), html! { (t.s("globeset-race-goal-clear", "Clear all 63 cards")) }))
                    (press(Msg::Goal(true), kind(sprint), false, Some(sprint), html! { (t.s("globeset-race-goal-sprint", "Sprint")) }))
                    @if sprint {
                        @for n in SPRINT_TARGETS {
                            (press(Msg::Sprint(n), kind(lobby.sprint_target == n), false, Some(lobby.sprint_target == n), html! {
                                (t.count("globeset-race-sprint-n", "{{n}} set", "{{n}} sets", n.into()).replace("{{n}}", &n.to_string()))
                            }))
                        }
                    }
                    (press(Msg::Public(!lobby.is_public), kind(lobby.is_public), false, Some(lobby.is_public), html! {
                        (icon(icons::USERS, "size-4 shrink-0"))
                        @if lobby.is_public { (t.s("globeset-race-public", "Listed publicly")) }
                        @else { (t.s("globeset-race-private", "Invite only")) }
                    }))
                }
            }
        }
        div class="mt-6 flex flex-wrap items-center gap-2" {
            @if host {
                (press(Msg::Start, PRIMARY, !enough || !all_ready, None, html! { (t.s("globeset-race-start", "Start the race")) }))
            } @else {
                (press(Msg::Ready(!ready), DEFAULT, false, None, html! {
                    @if ready { (t.s("globeset-race-unready", "Not ready")) } @else { (t.s("globeset-race-im-ready", "I'm ready")) }
                }))
            }
            @if !enough {
                p class="text-sm text-site-text-muted" { (t.s("globeset-race-need-more", "Waiting for one more player.")) }
            }
        }
    })
}

fn board(race: &Race, lobby: &Lobby, game: &Globeset) -> Html {
    let t = use_t("c-daily-puzzles");
    let start = race.start.as_ref();
    let starts = start.map_or(0.0, |s| s.starts_at);
    let to_start = starts - race.now;
    let counting = to_start > 0.0;
    let finished = race.dealt.as_ref().and_then(|d| d.finished_at_ms);
    let elapsed = finished.unwrap_or_else(|| (race.now - starts).max(0.0));
    let name = |id: &str| {
        start
            .and_then(|s| s.roster.iter().find(|p| p.socket_id == id))
            .map_or_else(|| t.s("globeset-race-unknown-player", "Player").to_owned(), |p| p.name.clone())
    };
    let cards = Cards {
        board: race.board(),
        selected: &race.selected,
        hinted: &[],
        solving: &race.pending,
        locked: counting || !race.pending.is_empty(),
    };
    html! {
        div class="mt-5 space-y-4" {
            div class="surface-panel flex flex-wrap items-center justify-between gap-4 rounded-site p-5" {
                div {
                    p class="text-xs font-medium text-site-text-muted" {
                        @if counting { (t.s("globeset-race-starting", "Starting in")) } @else { (t.s("globeset-stat-time", "Time")) }
                    }
                    p class="font-mono text-3xl font-bold tabular-nums text-site-text" {
                        @if counting { ((to_start / 1000.0).ceil() as i64) } @else { (duration((elapsed / 1000.0).floor())) }
                    }
                }
                div class="text-end" {
                    p class="text-xs font-medium text-site-text-muted" { (goal_short(&lobby.goal, lobby.sprint_target)) }
                    p class="font-mono text-lg font-semibold tabular-nums text-site-text" { (race.dealt.as_ref().map_or(0, |d| d.globe_sets)) }
                }
                (press(Msg::Forfeit, GHOST, false, None, html! { (t.s("globeset-race-forfeit", "Forfeit")) }))
            }
            ul class="grid gap-2 sm:grid-cols-2" {
                @for row in &race.standings {
                    li data-key=(row.socket_id) class={ "surface-card flex items-center justify-between rounded-site px-3 py-2 text-sm " (if row.socket_id == race.me { "border-site-accent" } else { "" }) } {
                        span class="truncate font-medium text-site-text" { bdi { (name(&row.socket_id)) } }
                        span class="font-mono text-xs tabular-nums text-site-text-muted" {
                            @if row.done { (t.s("globeset-race-done", "Done")) } @else {
                                (t.with("globeset-race-cleared", "{{cleared}} cards · {{sets}} sets", &[("cleared", &row.cleared), ("sets", &row.globe_sets)]))
                            }
                        }
                    }
                }
            }
            @if finished.is_some() {
                div data-key="over" class="surface-panel rounded-site p-6 text-center" {
                    p class="text-sm text-site-text-muted" { (t.s("globeset-race-waiting-others", "Finished — waiting for the rest of the room.")) }
                }
            } @else if game.flat {
                div data-key="board" { (flat_board(&cards, game.shapes)) }
            } @else {
                div data-key="globe" { (globe(&cards, game)) }
            }
        }
    }
}

fn standings(race: &Race, results: &[Standing]) -> Html {
    let t = use_t("c-daily-puzzles");
    let host = race.lobby.as_ref().is_some_and(|l| l.players.iter().any(|p| p.socket_id == race.me && p.is_host));
    let time = |ms: f64| duration((ms / 1000.0).round());
    let figure = |label: &str, value: String| {
        html! {
            div {
                dt class="text-xs font-medium text-site-text-muted" { (label) }
                dd class="mt-0.5 font-mono text-base font-bold tabular-nums text-site-text" { (value) }
            }
        }
    };
    panel(html! {
        h2 class="text-lg font-bold text-site-text" { (t.s("globeset-race-results", "Final standings")) }
        ol class="mt-4 space-y-2" {
            @for row in results {
                li data-key=(row.socket_id) class={ "surface-card flex items-center justify-between rounded-site px-3 py-2 " (if row.socket_id == race.me { "border-site-accent" } else { "" }) } {
                    span class="flex items-center gap-2 text-sm font-medium text-site-text" {
                        span class="w-6 font-mono text-site-text-muted" { "#" (row.placement) }
                        bdi { (row.name) }
                    }
                    span class="font-mono text-sm tabular-nums text-site-text" {
                        @if row.forfeited {
                            (t.s("globeset-race-forfeited", "Forfeit"))
                        } @else if let Some(ms) = row.time_ms {
                            (time(ms))
                        } @else {
                            (t.with("globeset-race-cleared", "{{cleared}} cards · {{sets}} sets", &[("cleared", &row.cleared), ("sets", &row.globe_sets)]))
                        }
                    }
                }
            }
        }
        @if let Some(record) = race.record.as_ref().filter(|r| r.races_played > 0) {
            dl class="surface-card mt-4 grid grid-cols-3 gap-3 rounded-site p-4 text-center" {
                (figure(t.s("globeset-record-races", "Races"), record.races_played.to_string()))
                (figure(t.s("globeset-record-wins", "Wins"), record.races_won.to_string()))
                (figure(t.s("globeset-record-best", "Best race"), record.best_race_ms.map_or_else(|| "—".to_owned(), time)))
            }
        }
        div class="mt-5 flex flex-wrap gap-2" {
            @if host { (press(Msg::Rematch, PRIMARY, false, None, html! { (t.s("globeset-race-rematch", "Rematch")) })) }
            (press(Msg::Leave, GHOST, false, None, html! { (t.s("globeset-race-leave", "Leave room")) }))
        }
    })
}
