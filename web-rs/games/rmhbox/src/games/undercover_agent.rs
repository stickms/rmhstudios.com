//! `components/rmhbox/minigames/undercover-agent`: team setup, the grid, the clue, the log and the past round.

use std::collections::BTreeSet;

use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::games::undercover_agent::{
    Action, Clue, GameLog, History, LogEntry, LogPayload, Phase, Role, Snapshot, Team, TeamInfo, Teams, Tile,
    TileState, TileType, Winner, js_space,
};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act};

type Entry = LogEntry<LogPayload<Raw>>;

#[derive(Default)]
pub struct State {
    phase: Phase,
    grid: Vec<Tile>,
    teams: Option<Teams>,
    current: Team,
    clue: Option<Clue<Raw>>,
    guesses: i64,
    turn: u32,
    /// Seconds, where the header's ring has none.
    time: i64,
    timers_off: bool,
    winner: Option<Winner>,
    reason: Option<String>,
    role: Role,
    team: Option<Team>,
    turn_end: Option<String>,
    error: Option<String>,
    errors: u32,
    valid: bool,
    counts: Vec<(u32, u32)>,
    log: Vec<Entry>,
    /// The tiles this operative has picked out.
    picked: BTreeSet<u32>,
    word: String,
    /// -1 is unlimited; none yet is 1.
    number: Option<i8>,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Pick(u32),
    Confirm(u32),
    TurnTimer,
    Shuffle,
    Swap(String, Team),
    SetRole(String, Role),
    Start,
    Continue,
    EndTurn,
    Word(String),
    Number(i8),
    Submit,
    ClearError(u32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    to_team: Option<Team>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
}

#[derive(Serialize)]
struct Given<'a, N> {
    word: &'a str,
    number: N,
}

#[derive(Serialize)]
struct Position {
    position: u32,
}

#[derive(Serialize)]
struct Highlight {
    position: u32,
    highlighted: bool,
}

#[derive(Serialize)]
struct Nothing {}

/// A clue's number as it is shown: `∞` for unlimited.
fn number(raw: &Raw) -> &str {
    if raw.0.starts_with('"') { "∞" } else { &raw.0 }
}

fn spaced(text: &str) -> String {
    text.replace('_', " ")
}

fn capital(team: &str) -> String {
    let mut chars = team.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn tone(team: Team) -> &'static str {
    match team {
        Team::Red => "text-app-danger",
        Team::Blue => "text-app-info",
    }
}

fn icon(class: &str, drawing: &'static str) -> Html {
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
            { (Html::from_already_escaped_const(drawing)) }
    }
}

// Lucide's drawings.
const SHIELD: &str = r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"></path>"#;
const EYE: &str = r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"></path><circle cx="12" cy="12" r="3"></circle>"#;
const SHUFFLE: &str = r#"<path d="m18 14 4 4-4 4"></path><path d="m18 2 4 4-4 4"></path><path d="M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22"></path><path d="M2 6h1.972a4 4 0 0 1 3.6 2.2"></path><path d="M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45"></path>"#;
const TIMER: &str = r#"<line x1="10" x2="14" y1="2" y2="2"></line><line x1="12" x2="15" y1="14" y2="11"></line><circle cx="12" cy="14" r="8"></circle>"#;
const TIMER_OFF: &str = r#"<path d="M10 2h4"></path><path d="M4.6 11a8 8 0 0 0 1.7 8.7 8 8 0 0 0 8.7 1.7"></path><path d="M7.4 7.4a8 8 0 0 1 10.3 1 8 8 0 0 1 .9 10.2"></path><path d="m2 2 20 20"></path><path d="M12 12v-2"></path>"#;
const CLOCK: &str = r#"<circle cx="12" cy="12" r="10"></circle><path d="M12 6v6l4 2"></path>"#;
const SEND: &str = r#"<path d="M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z"></path><path d="M20.7 3.3 9.34 14.66"></path>"#;
const MESSAGE: &str = r#"<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"></path>"#;
const TARGET: &str = r#"<circle cx="12" cy="12" r="10"></circle><circle cx="12" cy="12" r="6"></circle><circle cx="12" cy="12" r="2"></circle>"#;
const ROTATE: &str = r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"></path><path d="M3 3v5h5"></path>"#;
const SKULL: &str = r#"<path d="m12.5 17-.5-1-.5 1z"></path><path d="M15 22a1 1 0 0 0 1-1v-1a2 2 0 0 0 1.56-3.25 8 8 0 1 0-11.12 0A2 2 0 0 0 8 20v1a1 1 0 0 0 1 1z"></path><circle cx="15" cy="12" r="1"></circle><circle cx="9" cy="12" r="1"></circle>"#;
const USERS: &str = r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><path d="M16 3.128a4 4 0 0 1 0 7.744"></path><path d="M22 21v-2a4 4 0 0 0-3-3.87"></path><circle cx="9" cy="7" r="4"></circle>"#;
const POINTER: &str = r#"<path d="M14 4.1 12 6"></path><path d="m5.1 8-2.9-.8"></path><path d="m6 12-1.9 2"></path><path d="M7.2 2.2 8 5.1"></path><path d="M9.037 9.69a.498.498 0 0 1 .653-.653l11 4.5a.5.5 0 0 1-.074.949l-4.349 1.041a1 1 0 0 0-.74.739l-1.04 4.35a.5.5 0 0 1-.95.074z"></path>"#;
const HASH: &str = r#"<line x1="4" x2="20" y1="9" y2="9"></line><line x1="4" x2="20" y1="15" y2="15"></line><line x1="10" x2="8" y1="3" y2="21"></line><line x1="16" x2="14" y1="3" y2="21"></line>"#;
const TROPHY: &str = r#"<path d="M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2"></path><path d="M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2"></path><path d="M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3"></path><path d="M4 22h16"></path><path d="M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z"></path><path d="M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3"></path>"#;
const ENDLESS: &str = r#"<path d="M6 16c5 0 7-8 12-8a4 4 0 0 1 0 8c-5 0-7-8-12-8a4 4 0 1 0 0 8"></path>"#;

fn name<'a>(seen: &'a Seen, user_id: &'a str) -> &'a str {
    seen.lobby.players.iter().find(|p| p.user_id == user_id).map_or(user_id, |p| &p.user_name)
}

impl State {
    fn set_teams(&mut self, seen: &Seen, teams: Teams) {
        (self.role, self.team) = teams.role_of(seen.me);
        self.teams = Some(teams);
    }

    /// A team with no connected operative guesses through its spymaster.
    fn can_guess(&self, seen: &Seen) -> bool {
        let lone = self.teams.as_ref().is_some_and(|teams| {
            let ids = &teams.get(self.current).operative_ids;
            ids.iter().all(|id| !seen.lobby.players.iter().any(|p| p.user_id == *id && p.is_connected))
        });
        self.phase == Phase::Guess
            && self.team == Some(self.current)
            && (self.role == Role::Operative || (self.role == Role::Spymaster && lone))
    }

    fn my_clue(&self) -> bool {
        self.phase == Phase::Clue && self.role == Role::Spymaster && self.team == Some(self.current)
    }

    fn append(&mut self, entries: Vec<Entry>) {
        for entry in entries {
            if !self.log.iter().any(|known| known.seq == entry.seq) {
                self.log.push(entry);
            }
        }
        self.log.sort_by_key(|entry| entry.seq);
    }

    fn snapshot(&mut self, seen: &Seen, data: Snapshot<Raw, LogPayload<Raw>>) {
        self.phase = data.phase;
        self.grid = data.grid;
        self.set_teams(seen, data.teams);
        self.current = data.current_team;
        self.clue = data.current_clue;
        self.guesses = data.guesses_remaining;
        self.turn = data.turn_number;
        self.winner = data.winner;
        self.reason = data.win_reason;
        self.time = data.time_remaining;
        self.timers_off = !data.turn_timers_enabled;
        self.valid = data.is_team_valid;
        self.counts = counts(data.highlight_counts);
        self.log = data.action_log;
    }

    fn action(&mut self, seen: &Seen, out: &mut Out, a: Action<Raw>) {
        match a.kind.as_str() {
            "UA_TEAM_SETUP" => {
                self.phase = Phase::TeamSetup;
                if let Some(teams) = a.teams {
                    self.set_teams(seen, teams);
                }
            }
            "UA_ROLES_CHANGED" | "UA_TEAMS_UPDATED" => {
                if let Some(valid) = a.is_valid {
                    self.valid = valid;
                }
                if let Some(teams) = a.teams {
                    self.set_teams(seen, teams);
                }
            }
            "UA_SETUP" => {
                self.phase = Phase::Setup;
                self.log.clear();
                self.picked.clear();
                self.grid = a.grid.unwrap_or_default();
                if let Some(teams) = a.teams {
                    self.set_teams(seen, teams);
                }
                self.current = a.current_team.unwrap_or_default();
                out.sfx("swoosh");
            }
            "UA_KEY_CARD" => {
                for card in a.key_card.unwrap_or_default() {
                    if let Some(tile) = self.grid.iter_mut().find(|t| t.position == card.position) {
                        tile.kind = card.kind;
                    }
                }
            }
            "UA_PHASE_CHANGE" => {
                self.phase = a.phase.unwrap_or(self.phase);
                self.current = a.current_team.unwrap_or(self.current);
                self.turn = a.turn_number.unwrap_or(self.turn);
                self.time = a.timeout.unwrap_or(0);
                self.turn_end = None;
                self.error = None;
            }
            "UA_CLUE" => {
                if let (Some(word), Some(number), Some(team_id)) = (a.word, a.number, a.team_id) {
                    self.clue = Some(Clue { word, number, team_id, guesses_used: 0 });
                }
                self.guesses = a.guesses_remaining.unwrap_or(0);
                self.time = a.timeout.unwrap_or(0);
                self.phase = Phase::Guess;
                out.sfx("click");
            }
            "UA_TILE_REVEALED" => {
                if let Some(tile) = self.grid.iter_mut().find(|t| Some(t.position) == a.position) {
                    tile.kind = a.tile_type;
                    tile.state = TileState::Revealed;
                    tile.revealed_by = a.revealed_by;
                }
                if let (Some(found), Some(teams)) = (a.agents_revealed, &mut self.teams) {
                    teams.red.agents_revealed = found.red;
                    teams.blue.agents_revealed = found.blue;
                }
                let agent = matches!(a.tile_type, Some(TileType::RedAgent | TileType::BlueAgent));
                out.sfx(if agent { "scoreDing" } else { "buzzer" });
            }
            "UA_GUESS_RESULT" => {
                self.guesses = a.guesses_remaining.unwrap_or(self.guesses);
                if let Some(teams) = &mut self.teams {
                    let team = teams.get_mut(self.current);
                    team.agents_revealed = a.team_agents_revealed.unwrap_or(team.agents_revealed);
                    team.agents_total = a.team_agents_total.unwrap_or(team.agents_total);
                }
            }
            "UA_TURN_END" => {
                self.turn_end = a.reason;
                self.phase = Phase::TurnTransition;
                self.clue = None;
                out.sfx("swoosh");
            }
            "UA_BOARD_REVEAL" => {
                self.phase = Phase::BoardReveal;
                self.winner = a.winner;
                self.reason = a.reason;
                if let Some(grid) = a.grid {
                    self.grid = grid;
                }
                if let Some(teams) = a.teams {
                    self.teams = Some(teams);
                }
            }
            "UA_GAME_OVER" => {
                self.phase = Phase::GameOver;
                self.winner = a.winner;
                self.reason = a.reason;
                out.sfx("victoryFanfare");
            }
            "UA_HIGHLIGHTS" => self.counts = counts(a.counts.unwrap_or_default()),
            "UA_TURN_TIMERS_TOGGLED" => {
                self.timers_off = a.enabled == Some(false);
                self.time = a.time_remaining.unwrap_or(0);
            }
            "UA_ACTION_REJECTED" => {
                self.error = a.reason;
                self.errors += 1;
                out.later(3000.0, Msg::ClearError(self.errors));
            }
            _ => {}
        }
        if let Some(entries) = a.action_log_entries {
            self.append(entries);
        }
    }

    // ─── Views ───────────────────────────────────────────────────

    fn indicator(&self, seen: &Seen) -> Html {
        let label = match self.phase {
            Phase::TeamSetup => "Team Setup",
            Phase::Setup => "Setting Up",
            Phase::Clue => "Clue Phase",
            Phase::Guess => "Guess Phase",
            Phase::TurnTransition => "Switching Turns…",
            Phase::BoardReveal => "Board Reveal",
            Phase::GameOver => "Game Over",
        };
        let over = matches!(self.phase, Phase::GameOver | Phase::BoardReveal);
        let time = seen.timer.map_or(self.time, |t| t.0);
        html! {
            div class="surface-card flex items-center justify-between rounded-app-sm px-4 py-2 text-sm" data-key="turn" {
                div class="flex items-center gap-2" {
                    @if !over {
                        span class={ "font-bold uppercase " (tone(self.current)) } { (self.current.id()) }
                        span class="text-app-text-muted" { "—" }
                    }
                    span class="font-medium text-app-text" { (label) }
                    @if let Some(team) = self.winner.and_then(Winner::team) {
                        span class={ "ml-2 font-bold flex items-center gap-1 " (tone(team)) } {
                            (icon("h-4 w-4", TROPHY)) " " (capital(team.id())) " wins!"
                        }
                    }
                }
                div class="flex items-center gap-4" {
                    @if self.turn > 0 {
                        span class="flex items-center gap-1 text-app-text-muted" {
                            (icon("h-3.5 w-3.5", HASH))
                            span class="font-mono" { (self.turn) }
                        }
                    }
                    @if !over && time > 0 {
                        span class={ "flex items-center gap-1 font-mono font-semibold "
                            (if time <= 10 { "text-app-danger" } else { "text-app-text-muted" }) } {
                            (icon("h-3.5 w-3.5", CLOCK)) (time) "s"
                        }
                    }
                }
            }
        }
    }

    fn setup_column(&self, seen: &Seen, team: &TeamInfo, id: Team) -> Html {
        let t = seen.t;
        let other = id.other();
        let border = if id == Team::Red { "border-app-danger/40" } else { "border-app-info/40" };
        let spymaster = (!team.spymaster_id.is_empty()).then_some((&team.spymaster_id, Role::Spymaster));
        let members: Vec<(&String, Role)> = spymaster
            .into_iter()
            .chain(team.operative_ids.iter().filter(|id| !id.is_empty()).map(|id| (id, Role::Operative)))
            .collect();
        html! {
            div class={ "rounded-app border " (border) " bg-app-surface p-3" } {
                h3 class={ "mb-3 text-center text-sm font-bold uppercase tracking-wider " (tone(id)) } {
                    (id.id()) " team"
                }
                div class="space-y-1.5" {
                    @if members.is_empty() {
                        p class="text-center text-[10px] text-app-text-muted italic py-2" {
                            (t.s("ua-no-players", "No players"))
                        }
                    }
                    @for (user, role) in members {
                        @let own = user == seen.me;
                        @let spy = role == Role::Spymaster;
                        div class={ "flex items-center justify-between rounded-app-sm px-2 py-1.5 text-xs transition-colors "
                            (if own { "bg-app-accent/10 font-bold" } else { "" }) } data-key=(user) {
                            div class="flex items-center gap-1.5 min-w-0" {
                                span class={ "shrink-0 " (if spy { tone(id) } else { "text-app-text-muted" }) } {
                                    (icon("h-3 w-3", if spy { SHIELD } else { EYE }))
                                }
                                span class="truncate" { (name(seen, user)) }
                            }
                            @if seen.host() || own {
                                div class="flex items-center gap-1 shrink-0 ml-1" {
                                    @let to = if spy { Role::Operative } else { Role::Spymaster };
                                    @let title = if spy {
                                        t.s("ua-make-operative", "Make operative")
                                    } else {
                                        t.s("ua-make-spymaster", "Make spymaster")
                                    };
                                    button type="button" data-do=(act(Msg::SetRole(user.clone(), to))) title=(title)
                                        aria-label={ (title) ": " (name(seen, user)) }
                                        class="rounded px-1.5 py-0.5 text-[10px] border border-app-border/50 hover:bg-app-accent/10 transition-colors min-h-11 min-w-11" {
                                        (if spy { "↓ Op" } else { "↑ Spy" })
                                    }
                                    @let title = t.with("ua-move-to-team", "Move to {{team}} team", &[("team", &other.id())]);
                                    button type="button" data-do=(act(Msg::Swap(user.clone(), other))) title=(title)
                                        aria-label={ (title) ": " (name(seen, user)) }
                                        class={ "rounded px-1.5 py-0.5 text-[10px] border border-app-border/50 hover:bg-app-accent/10 transition-colors min-h-11 min-w-11 "
                                            (tone(other)) } {
                                        (if id == Team::Red { "→" } else { "←" }) " " (capital(other.id()))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn team_setup(&self, seen: &Seen, teams: &Teams) -> Html {
        let t = seen.t;
        html! {
            div class="flex flex-col items-center gap-5" data-key="team-setup" {
                h2 class="text-xl font-bold" { (t.s("ua-team-assignment", "Team Assignment")) }
                p class="text-sm text-app-text-muted" {
                    @if seen.host() {
                        (t.s("ua-host-arrange-teams", "Arrange teams, then press Start when ready."))
                    } @else {
                        (t.s("ua-waiting-host-start",
                            "Waiting for the host to start the game. Click your name to switch teams or roles."))
                    }
                }
                div class="grid w-full max-w-lg grid-cols-2 gap-4" {
                    (self.setup_column(seen, &teams.red, Team::Red))
                    (self.setup_column(seen, &teams.blue, Team::Blue))
                }
                @if seen.host() {
                    div class="flex items-center gap-3" {
                        button type="button" data-do=(act(Msg::Shuffle))
                            class="surface-card rounded-app-sm px-4 py-2 text-sm font-medium text-app-text transition-colors hover:bg-app-accent/10 min-h-11" {
                            (icon("h-4 w-4 inline-block mr-1", SHUFFLE)) (t.s("ua-shuffle", "Shuffle"))
                        }
                        button type="button" data-do=(act(Msg::Start)) disabled[!self.valid]
                            class={ "rounded-app-sm px-6 py-2 text-sm font-bold transition-colors min-h-11 "
                                (if self.valid { "bg-app-accent text-app-accent-fg hover:brightness-110" }
                                 else { "cursor-not-allowed bg-app-surface text-app-text-muted opacity-50" }) } {
                            (t.s("ua-start-game", "Start Game"))
                        }
                    }
                }
                @if !self.valid {
                    p class="text-xs text-app-warning/80" {
                        (t.s("ua-team-requirement", "Each team needs at least 1 spymaster + 1 operative (min 4 players)"))
                    }
                }
            }
        }
    }

    fn team_panel(&self, seen: &Seen, team: &TeamInfo, id: Team) -> Html {
        let red = id == Team::Red;
        let border = if red { "border-app-danger/40" } else { "border-app-info/40" };
        let glow = match (self.current == id, red) {
            (false, _) => "",
            (true, true) => "ring-2 ring-app-danger/30",
            (true, false) => "ring-2 ring-app-info/30",
        };
        let width = if team.agents_total == 0 {
            0.0
        } else {
            f64::from(team.agents_revealed) / f64::from(team.agents_total) * 100.0
        };
        let member = |user: &str| {
            let own = if user == seen.me { ["font-bold ", tone(id)].concat() } else { "text-app-text".to_owned() };
            html! { span class={ "truncate " (own) } { (name(seen, user)) } }
        };
        html! {
            div class={ "flex-1 rounded-app border " (border) " bg-app-surface p-3 " (glow) " transition" }
                aria-current=[(self.current == id).then_some("true")] {
                div class="flex items-center justify-between" {
                    h4 class={ "text-sm font-bold uppercase tracking-wider " (tone(id)) } { (id.id()) }
                    span class={ "text-xs font-mono " (tone(id)) } { (team.agents_revealed) "/" (team.agents_total) }
                }
                div class="mt-1.5 h-1 w-full overflow-hidden rounded-full bg-app-border" {
                    div class={ "h-full rounded-full transition-colors duration-500 "
                        (if red { "bg-app-danger" } else { "bg-app-info" }) }
                        style={ "width:" (kit::js::short(width)) "%" } {}
                }
                ul class="mt-2 space-y-1" {
                    li class="flex items-center gap-1.5 text-xs" {
                        (icon(&["h-3 w-3 ", tone(id)].concat(), SHIELD))
                        (member(&team.spymaster_id))
                    }
                    @if !team.operative_ids.is_empty() {
                        li aria-hidden="true" class={ "border-t "
                            (if red { "border-app-danger/20" } else { "border-app-info/20" }) " my-1" } {}
                    }
                    @for user in &team.operative_ids {
                        li class="flex items-center gap-1.5 text-xs" data-key=(user) {
                            (icon("h-3 w-3 text-app-text-muted", EYE))
                            (member(user))
                        }
                    }
                }
            }
        }
    }

    fn clue_input(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let word = self.word.trim_matches(js_space);
        let spaces = word.contains(js_space);
        let on_grid = self.grid.iter().any(|tile| tile.word.to_lowercase() == word.to_lowercase());
        let valid = !word.is_empty() && !spaces && !on_grid;
        let time = seen.timer.map_or(self.time, |t| t.0);
        let chosen = self.number.unwrap_or(1);
        html! {
            form class="app-glass mx-auto flex w-full max-w-md flex-col items-center gap-4 rounded-app p-5"
                data-submit=(act(Msg::Submit)) data-key="clue-input" {
                @if time > 0 {
                    div class="flex items-center gap-2 text-sm text-app-text-muted" {
                        (icon("h-4 w-4", CLOCK))
                        span class="font-mono font-semibold" { (time) "s" }
                    }
                }
                h3 class="text-lg font-bold text-app-text" { (t.s("give-a-clue", "Give a Clue")) }
                p class="text-xs text-app-text-muted" {
                    (t.s("clue-hint", "One word + a number (how many tiles relate to it)"))
                }
                input id="ua-clue" type="text" aria-label=(t.s("field-clue-word", "Your one-word clue"))
                    value=(self.word) data-input=(act(Msg::Word("$value".into()))) autocomplete="off"
                    placeholder=(t.s("clue-placeholder", "Enter a one-word clue...")) maxlength="30"
                    class="w-full rounded-app-sm border border-app-border bg-app-bg px-4 py-2 text-sm text-app-text placeholder:text-app-text-muted focus:outline-none focus:ring-2 focus:ring-app-accent min-h-11";
                @if spaces {
                    p class="text-xs text-app-warning" {
                        (t.s("clue-no-spaces", "Clue must be a single word (no spaces)"))
                    }
                }
                @if on_grid {
                    p class="text-xs text-app-warning" { (t.s("clue-on-grid", "This word is on the grid!")) }
                }
                div class="flex flex-wrap items-center justify-center gap-1.5" {
                    @for n in [0i8, 1, 2, 3, 4, 5, 6, 7, 8, 9, -1] {
                        @let on = chosen == n;
                        button type="button" data-do=(act(Msg::Number(n))) aria-pressed=(if on { "true" } else { "false" })
                            class={ "surface-card rounded-app-sm border px-3 py-1.5 text-sm font-medium transition-colors min-h-11 min-w-11 "
                                (if on { "border-app-accent bg-app-accent/20 text-app-accent" }
                                 else { "border-app-border text-app-text-muted hover:bg-app-accent/10" }) } {
                            @if n < 0 { "∞" } @else { (n) }
                        }
                    }
                }
                button type="submit" disabled[!valid]
                    class="flex items-center gap-2 rounded-app-sm bg-app-accent px-6 py-2 text-sm font-medium text-app-accent-fg transition-opacity hover:opacity-90 disabled:opacity-40 min-h-11" {
                    (icon("h-4 w-4", SEND)) " " (t.s("submit-clue", "Submit Clue"))
                }
            }
        }
    }

    fn clue_display(&self, seen: &Seen, end_turn: bool) -> Html {
        let t = seen.t;
        let Some(clue) = &self.clue else {
            if self.phase != Phase::Clue {
                return html! {};
            }
            let spymaster = self.teams.as_ref().map(|teams| name(seen, &teams.get(self.current).spymaster_id));
            return html! {
                div class="surface-card mx-auto flex w-full max-w-md flex-col items-center gap-3 rounded-app p-4 text-center"
                    data-key="waiting" {
                    (icon("h-6 w-6 text-app-text-muted animate-pulse", MESSAGE))
                    p class="text-sm text-app-text-muted" {
                        (t.s("waiting-for-label", "Waiting for")) " "
                        span class="font-semibold text-app-accent" { (spymaster.unwrap_or("Spymaster")) } " "
                        (t.s("to-give-a-clue", "to give a clue…"))
                    }
                }
            };
        };
        let color = tone(self.current);
        let ground = if self.current == Team::Red { "bg-app-danger/20" } else { "bg-app-info/20" };
        html! {
            div class="surface-card mx-auto flex w-full max-w-md flex-col items-center gap-3 rounded-app p-4"
                data-key="clue" aria-live="polite" {
                div class="flex items-baseline gap-3" {
                    span class={ "text-2xl font-extrabold uppercase tracking-wide " (color) } { (clue.word) }
                    span class={ "rounded-full " (ground) " px-3 py-1 text-lg font-bold " (color) } {
                        @if number(&clue.number) == "∞" {
                            span class="sr-only" { "∞" }
                            (icon("h-5 w-5 inline-block", ENDLESS))
                        } @else {
                            (number(&clue.number))
                        }
                    }
                }
                p class="text-sm text-app-text-muted" {
                    (t.s("guesses-remaining", "Guesses remaining:")) " "
                    span class="font-mono font-semibold text-app-text" { (self.guesses) }
                }
                @if end_turn {
                    button type="button" data-do=(act(Msg::EndTurn))
                        class="mt-1 rounded-app-sm border border-app-border px-4 py-1.5 text-sm font-medium text-app-text-muted transition-colors hover:border-app-accent hover:text-app-accent min-h-11" {
                        (t.s("end-turn", "End Turn"))
                    }
                }
            }
        }
    }

    fn board(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let can = self.can_guess(seen);
        let key_shown = matches!(self.role, Role::Spymaster | Role::Spectator) || self.phase == Phase::BoardReveal;
        html! {
            div class="grid w-full max-w-lg grid-cols-5 gap-1.5 sm:gap-2" data-key="grid" {
                @for tile in &self.grid {
                    @let revealed = tile.state == TileState::Revealed;
                    @let clickable = can && !revealed;
                    @let picked = can && !revealed && self.picked.contains(&tile.position);
                    @let count = self.counts.iter().find(|(p, _)| *p == tile.position).map_or(0, |(_, n)| *n);
                    @let hint = match tile.kind.filter(|_| key_shown) {
                        Some(TileType::RedAgent) => "ring-2 ring-app-danger/50",
                        Some(TileType::BlueAgent) => "ring-2 ring-app-info/50",
                        Some(TileType::Bystander) => "ring-2 ring-app-warning/50",
                        Some(TileType::Assassin) => "ring-2 ring-app-border-bright bg-app-scrim",
                        None => "",
                    };
                    @let look = match (revealed, tile.kind) {
                        (true, Some(TileType::RedAgent)) => "bg-app-danger/80 text-app-bg border-transparent opacity-80",
                        (true, Some(TileType::BlueAgent)) => "bg-app-info/80 text-app-bg border-transparent opacity-80",
                        (true, Some(TileType::Bystander)) => "bg-app-warning/40 text-app-text border-transparent opacity-80",
                        (true, Some(TileType::Assassin)) =>
                            "bg-app-surface-hover border-app-border-bright text-app-text opacity-80",
                        (true, None) => "border-transparent opacity-80",
                        _ if picked => "border-app-warning bg-app-warning/15 text-app-text ring-2 ring-app-warning/50",
                        _ => "border-app-border bg-app-surface text-app-text",
                    };
                    @let cursor = match (clickable, picked) {
                        (true, false) => "cursor-pointer hover:border-app-warning/60 hover:bg-transparent",
                        (true, true) => "cursor-pointer",
                        _ if !revealed => "cursor-default",
                        _ => "",
                    };
                    // What a revealed or keyed tile is, said as well as coloured.
                    @let kind = match tile.kind.filter(|_| revealed || key_shown) {
                        Some(TileType::RedAgent) => Some(t.s("legend-red-agent", "Red Agent")),
                        Some(TileType::BlueAgent) => Some(t.s("legend-blue-agent", "Blue Agent")),
                        Some(TileType::Bystander) => Some(t.s("legend-bystander", "Bystander")),
                        Some(TileType::Assassin) => Some(t.s("legend-assassin", "Assassin")),
                        None => None,
                    };
                    div class="relative flex" data-key=(tile.position) {
                        button type="button" data-do=(act(Msg::Pick(tile.position))) disabled[!clickable]
                            aria-pressed=[clickable.then_some(if picked { "true" } else { "false" })]
                            title=[kind]
                            class={ "flex w-full items-center justify-center rounded-app-sm border-2 box-border px-1 py-3 font-semibold transition duration-200 sm:py-4 "
                                (word_size(&tile.word)) " " (look) " " (hint) " " (cursor) } {
                            span class="text-center leading-tight truncate w-full px-0.5" { (tile.word) }
                            @if let Some(kind) = kind {
                                span class="sr-only" { ", " (kind) }
                            }
                        }
                        @if count > 0 && !revealed {
                            div class="absolute -top-1.5 -left-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-app-warning text-app-bg shadow-lg sm:h-6 sm:w-6"
                                title=(t.count("operatives-highlighting", "{{count}} operative highlighting",
                                    "{{count}} operatives highlighting", i64::from(count))) {
                                span class="text-[9px] font-bold sm:text-[10px]" { (count) }
                            }
                        }
                        @if picked {
                            button type="button" data-do=(act(Msg::Confirm(tile.position)))
                                title=(t.s("confirm-guess", "Confirm guess"))
                                aria-label={ (t.s("confirm-guess", "Confirm guess")) ": " (tile.word) }
                                class="absolute -bottom-1.5 -right-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-app-warning text-app-bg shadow-lg cursor-pointer hover:bg-app-warning transition-colors sm:h-6 sm:w-6 before:absolute before:-inset-3" {
                                (icon("h-3 w-3 sm:h-3.5 sm:w-3.5", POINTER))
                            }
                        }
                    }
                }
            }
        }
    }

    fn log_line(&self, seen: &Seen, entry: &Entry) -> Option<(&'static str, Team, String)> {
        let p = &entry.payload;
        let who = |id: &Option<String>| match id.as_deref() {
            Some(id) if !id.is_empty() => [name(seen, id), ": "].concat(),
            _ => String::new(),
        };
        Some(match entry.kind.as_str() {
            "clue_given" => {
                let word = p.word.as_deref().unwrap_or("").to_uppercase();
                let num = p.number.as_ref().map_or("", number);
                let text = format!("{}Clue: {word} {num}", who(&p.spymaster_id));
                (MESSAGE, p.team.unwrap_or_default(), text)
            }
            "tile_reveal" => {
                let team = p.team_id.unwrap_or_default();
                let word = p.word.clone().unwrap_or_else(|| format!("tile #{}", p.position.unwrap_or(0)));
                let (drawing, label) = match p.kind {
                    Some(TileType::Assassin) => (SKULL, "Assassin!"),
                    Some(TileType::Bystander) => (USERS, "Bystander"),
                    kind => (
                        if kind == Some(team.agent()) { TARGET } else { USERS },
                        if kind == Some(TileType::RedAgent) { "Red Agent" } else { "Blue Agent" },
                    ),
                };
                (drawing, team, format!("{}{} → {label}", who(&p.revealed_by), word.to_uppercase()))
            }
            "turn_end" => {
                let text = format!("Turn ended — {}", spaced(p.reason.as_deref().unwrap_or("")));
                (ROTATE, p.team_id.unwrap_or_default(), text)
            }
            "game_end" => {
                let team = p.winning_team.and_then(Winner::team).unwrap_or_default();
                let text = format!("Game over — {}", spaced(p.win_condition.as_deref().unwrap_or("")));
                (SKULL, team, text)
            }
            _ => return None,
        })
    }

    fn game_log(&self, seen: &Seen, teams: &Teams) -> Html {
        let t = seen.t;
        let lines: Vec<(u64, &'static str, Team, String)> = self
            .log
            .iter()
            .filter_map(|e| self.log_line(seen, e).map(|(d, team, text)| (e.seq, d, team, text)))
            .collect();
        let score = |team: &TeamInfo, label: &str, color: &str, ground: &str| {
            html! {
                div class={ "flex-1 flex flex-col items-center justify-center py-2 px-3 " (ground) } {
                    span class={ "text-[10px] font-bold uppercase tracking-wider " (color) } { (label) }
                    span class={ "text-lg font-mono font-bold " (color) } {
                        (team.agents_revealed) "/" (team.agents_total)
                    }
                }
            }
        };
        html! {
            div class="app-glass flex flex-col rounded-app overflow-hidden" {
                div class="flex items-stretch border-b border-app-border" {
                    (score(&teams.red, t.s("team-red", "Red"), "text-app-danger", "bg-app-danger/10"))
                    div class="w-px bg-app-border" {}
                    (score(&teams.blue, t.s("team-blue", "Blue"), "text-app-info", "bg-app-info/10"))
                }
                div class="px-3 py-1.5 border-b border-app-border" {
                    span class="text-[10px] font-bold uppercase tracking-wider text-app-text-muted" {
                        (t.s("game-log", "Game Log"))
                    }
                }
                // Newest first in the box and reversed by the sheet, so the last line stays in view.
                div class="flex flex-col-reverse overflow-y-auto max-h-48 lg:max-h-64 px-2 py-1.5" role="log" tabindex="0" {
                    div class="space-y-1" {
                        @if lines.is_empty() {
                            p class="text-center text-[10px] text-app-text-muted italic py-4" {
                                (t.s("no-actions-yet", "No actions yet"))
                            }
                        }
                        @for (seq, drawing, team, text) in &lines {
                            div class="flex items-start gap-1.5 text-[11px] leading-tight py-0.5" data-key=(seq) {
                                (icon(&["h-3 w-3 shrink-0 mt-0.5 ", tone(*team)].concat(), drawing))
                                span class="text-app-text" { (text) }
                            }
                        }
                    }
                }
            }
        }
    }

    fn verdict(&self, seen: &Seen) -> Html {
        let t = seen.t;
        html! {
            @if let Some(team) = self.winner.and_then(Winner::team) {
                p class={ "text-lg font-semibold " (tone(team)) } {
                    (t.with("ua-team-wins", "{{team}} Team Wins!", &[("team", &capital(team.id()))]))
                }
            }
            @if self.winner == Some(Winner::Draw) {
                p class="text-lg font-semibold text-app-warning" { (t.s("ua-draw", "It's a Draw!")) }
            }
            @if let Some(reason) = &self.reason {
                p class="text-sm text-app-text-muted capitalize" { (spaced(reason)) }
            }
        }
    }

    fn stage(&self, seen: &Seen) -> Html {
        let t = seen.t;
        match self.phase {
            Phase::TeamSetup => html! {},
            Phase::Setup => html! {
                div class="flex flex-col items-center gap-3" data-key="setup" {
                    h2 class="text-xl font-bold" { (t.s("ua-setting-up-board", "Setting up the board…")) }
                    p class="text-sm text-app-text-muted" {
                        (t.s("ua-your-role", "Your role:")) " "
                        span class="font-semibold capitalize text-app-accent" { (self.role.id()) }
                        @if let Some(team) = self.team {
                            " " (t.s("ua-on-team", "on")) " "
                            span class={ "font-semibold " (tone(team)) } { (team.id()) }
                            " " (t.s("ua-team-label", "team"))
                        }
                    }
                }
            },
            Phase::Clue => html! {
                div class="w-full" data-key="clue-phase" {
                    @if self.my_clue() && self.clue.is_none() {
                        (self.clue_input(seen))
                    } @else {
                        (self.clue_display(seen, false))
                    }
                }
            },
            Phase::Guess => html! {
                div class="w-full" data-key="guess-phase" { (self.clue_display(seen, self.can_guess(seen))) }
            },
            Phase::TurnTransition => html! {
                div class="flex flex-col items-center gap-2 py-4" data-key="transition" {
                    h3 class="text-lg font-bold" { (t.s("ua-turn-over", "Turn Over")) }
                    @if let Some(reason) = &self.turn_end {
                        p class="text-sm text-app-text-muted capitalize" { (spaced(reason)) }
                    }
                }
            },
            Phase::BoardReveal => html! {
                div class="flex flex-col items-center gap-3 py-4" data-key="board-reveal" {
                    h2 class="text-2xl font-bold" { (t.s("ua-board-reveal", "Board Reveal")) }
                    (self.verdict(seen))
                    @if seen.host() {
                        button type="button" data-do=(act(Msg::Continue))
                            class="mt-2 rounded-app-sm bg-app-accent px-6 py-2 text-sm font-bold text-app-accent-fg transition-colors hover:brightness-110 min-h-11" {
                            (t.s("ua-continue-results", "Continue to Results"))
                        }
                    } @else {
                        p class="text-xs text-app-text-muted mt-1" {
                            (t.s("ua-waiting-host-continue", "Waiting for host to continue…"))
                        }
                    }
                }
            },
            Phase::GameOver => html! {
                div class="flex flex-col items-center gap-3 py-4" data-key="game-over" {
                    h2 class="text-2xl font-bold" { (t.s("ua-game-over", "Game Over!")) }
                    (self.verdict(seen))
                }
            },
        }
    }
}

fn counts(map: std::collections::BTreeMap<String, u32>) -> Vec<(u32, u32)> {
    map.into_iter().filter_map(|(position, n)| Some((position.parse().ok()?, n))).collect()
}

/// Long words are set smaller, so that they fit.
fn word_size(word: &str) -> &'static str {
    match word.chars().count() {
        0..=7 => "text-xs sm:text-sm",
        8..=9 => "text-[10px] sm:text-xs",
        10..=12 => "text-[9px] sm:text-[11px]",
        13..=15 => "text-[7px] sm:text-[9px]",
        _ => "text-[6px] sm:text-[8px]",
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        let had_clue = self.my_clue();
        match heard {
            Heard::Snapshot(data) => {
                if let Some(snapshot) = json::read(data) {
                    self.snapshot(seen, snapshot);
                }
            }
            Heard::Action(data) => {
                if let Some(action) = json::read(data) {
                    self.action(seen, out, action);
                }
            }
        }
        if self.my_clue() && !had_clue {
            self.word.clear();
            self.number = None;
            out.focus("#ua-clue");
        }
        if !self.can_guess(seen) {
            self.picked.clear();
        }
        for tile in &self.grid {
            if tile.state == TileState::Revealed {
                self.picked.remove(&tile.position);
            }
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Pick(position) => {
                let hidden = self.grid.iter().any(|t| t.position == position && t.state == TileState::Hidden);
                if self.can_guess(seen) && hidden {
                    let highlighted = !self.picked.remove(&position);
                    if highlighted {
                        self.picked.insert(position);
                    }
                    out.input("HIGHLIGHT_TILE", Highlight { position, highlighted });
                }
            }
            Msg::Confirm(position) => {
                self.picked.remove(&position);
                out.input("GUESS_TILE", Position { position });
            }
            Msg::TurnTimer => out.input("TOGGLE_TURN_TIMER", Nothing {}),
            Msg::Shuffle => out.input("SHUFFLE_TEAMS", Nothing {}),
            Msg::Swap(user, to) => {
                out.input("SWAP_PLAYER", Target { target_user_id: &user, to_team: Some(to), role: None });
            }
            Msg::SetRole(user, role) => {
                out.input("SET_ROLE", Target { target_user_id: &user, to_team: None, role: Some(role) });
            }
            Msg::Start => out.input("START_GAME", Nothing {}),
            Msg::Continue => out.input("CONTINUE_BOARD_REVEAL", Nothing {}),
            Msg::EndTurn => out.input("END_TURN", Nothing {}),
            Msg::Word(word) => self.word = word,
            Msg::Number(n) => self.number = Some(n),
            Msg::Submit => {
                let word = self.word.trim_matches(js_space);
                let on_grid = self.grid.iter().any(|t| t.word.to_lowercase() == word.to_lowercase());
                if word.is_empty() || word.contains(js_space) || on_grid || !self.my_clue() {
                    return;
                }
                match self.number.unwrap_or(1) {
                    n if n < 0 => out.input("GIVE_CLUE", Given { word, number: "unlimited" }),
                    number => out.input("GIVE_CLUE", Given { word, number }),
                }
                self.word.clear();
            }
            Msg::ClearError(n) => {
                if n == self.errors {
                    self.error = None;
                }
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let setup = self.phase == Phase::TeamSetup;
        html! {
            div class="flex w-full max-w-5xl flex-col gap-4 text-app-text" {
                @if !setup {
                    (self.indicator(seen))
                }
                @if seen.host() && !matches!(self.phase, Phase::GameOver | Phase::BoardReveal) {
                    div class="flex justify-center" data-key="turn-timer" {
                        button type="button" data-do=(act(Msg::TurnTimer))
                            aria-pressed=(if self.timers_off { "false" } else { "true" })
                            class="surface-card rounded-app-sm px-4 py-2 text-sm font-medium text-app-text transition-colors hover:bg-app-accent/10 min-h-11" {
                            @if self.timers_off {
                                (icon("mr-1 inline-block h-4 w-4", TIMER))
                                (t.s("ua-turn-timers-on", "Turn on turn timers"))
                            } @else {
                                (icon("mr-1 inline-block h-4 w-4", TIMER_OFF))
                                (t.s("ua-turn-timers-off", "Turn off turn timers"))
                            }
                        }
                    }
                }
                @if let Some(error) = &self.error {
                    div role="alert" data-key={ "error-" (self.errors) }
                        class="rounded-app-sm bg-app-danger/20 border border-app-danger/40 px-4 py-2 text-center text-sm text-app-danger" {
                        @match error.as_str() {
                            "invalid_team_composition" =>
                                (t.s("ua-err-invalid-team", "Each team needs at least 1 spymaster and 1 operative")),
                            "not_host" => (t.s("ua-err-not-host", "Only the host can do that")),
                            other => (spaced(other)),
                        }
                    }
                }
                @if let Some(teams) = &self.teams {
                    @if setup {
                        (self.team_setup(seen, teams))
                    } @else {
                        div class="flex flex-col gap-4 lg:flex-row" data-key="play" {
                            aside class="flex gap-3 lg:w-48 lg:flex-col" {
                                (self.team_panel(seen, &teams.red, Team::Red))
                                (self.team_panel(seen, &teams.blue, Team::Blue))
                            }
                            div class="flex flex-1 flex-col items-center gap-4" {
                                (self.stage(seen))
                                (self.board(seen))
                            }
                            aside class="flex flex-col gap-3 lg:w-52" { (self.game_log(seen, teams)) }
                        }
                    }
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        let read: Option<History<Raw>> = json::read(&data.0);
        let (log, players) = match read {
            Some(History { game_log: Some(log), players }) => (log, players),
            Some(History { game_log: None, players }) => match json::read::<GameLog<Raw>>(&data.0) {
                Some(log) => (log, players),
                None => return html! {},
            },
            None => return html! {},
        };
        let mut players = players.unwrap_or_else(|| log.final_results.clone());
        players.sort_by_key(|p| p.rank);
        history_view(&log, &players, seen)
    }
}

fn history_view(log: &GameLog<Raw>, players: &[rmhbox_rules::games::undercover_agent::Finalist], seen: &Seen) -> Html {
    let t = seen.t;
    let initial = &log.initial_state;
    let player = |id: &str| -> String {
        players.iter().find(|p| p.user_id == id).map_or_else(|| name(seen, id).to_owned(), |p| p.user_name.clone())
    };
    let kind = |word: &str| -> (&'static str, &'static str) {
        let in_key = |list: &[String]| list.iter().any(|w| w == word);
        match &initial.key_card {
            Some(key) if in_key(&key.team_a) => ("bg-app-danger/20 text-app-danger border-app-danger/30", "Red"),
            Some(key) if in_key(&key.team_b) => ("bg-app-info/20 text-app-info border-app-info/30", "Blue"),
            Some(key) if key.assassin == word => {
                ("bg-app-surface-hover text-app-text border-app-border-bright", "Assassin")
            }
            _ => ("bg-app-surface-hover/20 text-app-text-muted border-app-border/30", "Neutral"),
        }
    };
    let label = |tile: Option<TileType>| match tile {
        Some(TileType::RedAgent) => "RED_AGENT",
        Some(TileType::BlueAgent) => "BLUE_AGENT",
        Some(TileType::Bystander) => "BYSTANDER",
        Some(TileType::Assassin) => "ASSASSIN",
        None => "",
    };
    let revealed: Vec<&str> = log
        .actions
        .iter()
        .filter(|a| matches!(a.kind.as_str(), "guess" | "tile_reveal"))
        .filter_map(|a| a.payload.word.as_deref())
        .collect();
    let mut turns: Vec<Vec<&Entry>> = Vec::new();
    for event in &log.actions {
        match event.kind.as_str() {
            "turn_start" => turns.push(vec![event]),
            "clue_given" | "guess" | "tile_reveal" | "pass" | "turn_end" => {
                if let Some(turn) = turns.last_mut() {
                    turn.push(event);
                }
            }
            _ => {}
        }
    }
    let team_word = |team: Team| match team {
        Team::Red => t.s("team-red", "Red"),
        Team::Blue => t.s("team-blue", "Blue"),
    };
    let end = log.actions.iter().find(|a| a.kind == "game_end");
    let spymaster = |id: &Option<String>| id.as_deref().filter(|id| !id.is_empty()).map_or("—".into(), player);
    let panel = "rounded-app-sm border border-app-border bg-app-bg p-4";
    let heading = "text-sm font-semibold text-app-text-muted mb-3";
    html! {
        div class="space-y-4" data-testid="undercover-agent-history-detail" {
            @if initial.team_a_spymaster.is_some() || initial.team_b_spymaster.is_some() {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-2" { (t.s("team-setup", "Team Setup")) }
                    div class="grid grid-cols-2 gap-3 text-xs" {
                        @for (title, color, id) in [
                            (t.s("red-team", "Red Team"), "font-medium text-app-danger", &initial.team_a_spymaster),
                            (t.s("blue-team", "Blue Team"), "font-medium text-app-info", &initial.team_b_spymaster),
                        ] {
                            div {
                                span class=(color) { (title) }
                                div class="text-app-text-muted mt-0.5" {
                                    (t.s("spymaster-label", "Spymaster:")) " "
                                    span class="text-app-text" { (spymaster(id)) }
                                }
                            }
                        }
                    }
                }
            }
            @if !initial.words.is_empty() {
                div class=(panel) {
                    h4 class=(heading) { (t.s("grid-key-card-revealed", "Grid (Key Card Revealed)")) }
                    div class="grid grid-cols-5 gap-1.5" {
                        @for word in &initial.words {
                            @let (color, what) = kind(word);
                            @let seen_it = revealed.contains(&word.as_str());
                            @let title = if seen_it {
                                t.with("tile-title-revealed", "{{label}} (revealed during game)", &[("label", &what)])
                            } else {
                                what.into()
                            };
                            div class={ "rounded border p-1.5 text-center text-xs font-medium " (color) " "
                                (if seen_it { "ring-1 ring-app-border-bright" } else { "opacity-70" }) }
                                title=(title) {
                                (word)
                                span class="sr-only" { ", " (title) }
                            }
                        }
                    }
                    div class="flex gap-3 mt-2 text-[10px] text-app-text-muted" {
                        @for (swatch, text) in [
                            ("w-2 h-2 rounded bg-app-danger/40", t.s("legend-red-agent", "Red Agent")),
                            ("w-2 h-2 rounded bg-app-info/40", t.s("legend-blue-agent", "Blue Agent")),
                            ("w-2 h-2 rounded bg-app-surface-hover/40", t.s("legend-bystander", "Bystander")),
                            ("w-2 h-2 rounded-app-sm bg-app-surface-hover border border-app-border-bright",
                                t.s("legend-assassin", "Assassin")),
                        ] {
                            span class="flex items-center gap-1" { span class=(swatch) {} " " (text) }
                        }
                    }
                }
            }
            div class=(panel) {
                h4 class=(heading) { (t.s("turn-by-turn-timeline", "Turn-by-Turn Timeline")) }
                div class="space-y-3" {
                    @for (i, turn) in turns.iter().enumerate() {
                        @let team = turn[0].payload.team.unwrap_or(Team::Blue);
                        @let border = if team == Team::Red { "border-app-danger/40" } else { "border-app-info/40" };
                        @let of = |kind: &'static str| turn.iter().copied().filter(move |e| e.kind == kind);
                        div class={ "border-l-2 " (border) " pl-3" } {
                            div class={ "text-xs font-semibold " (tone(team)) " mb-1" } {
                                (t.with("turn-heading", "Turn {{number}} — {{team}} Team", &[
                                    ("number", &turn[0].payload.turn_number.unwrap_or(i as u32 + 1)),
                                    ("team", &team_word(team)),
                                ]))
                            }
                            @if let Some(clue) = of("clue_given").next() {
                                div class="text-sm mb-1" {
                                    span class="text-app-text-muted" { (t.s("clue-label", "Clue:")) " " }
                                    span class={ "font-bold " (tone(team)) } {
                                        "“" (clue.payload.word.as_deref().unwrap_or("")) "” ("
                                        (clue.payload.number.as_ref().map_or("", number)) ")"
                                    }
                                    span class="text-xs text-app-text-muted ml-1" {
                                        (t.with("clue-by", "by {{player}}", &[
                                            ("player", &player(clue.payload.spymaster_id.as_deref().unwrap_or(""))),
                                        ]))
                                    }
                                }
                            }
                            @if of("guess").next().is_some() {
                                div class="ml-2 space-y-0.5" {
                                    @for g in of("guess") {
                                        @let correct = g.payload.correct == Some(true);
                                        @let shown = g.payload.tile_type.or_else(|| {
                                            of("tile_reveal").find(|r| r.payload.word == g.payload.word)
                                                .and_then(|r| r.payload.kind)
                                        });
                                        @let guesser = g.payload.operative_id.as_ref().or(g.payload.user_id.as_ref());
                                        div class={ "text-xs flex items-center gap-1 "
                                            (if correct { "text-app-success" } else { "text-app-danger" }) } {
                                            (if correct { "✓" } else { "✗" })
                                            span class="font-medium" { (g.payload.word.as_deref().unwrap_or("")) }
                                            span class="opacity-60" { "(" (label(shown)) ")" }
                                            span class="text-app-text-muted opacity-50" {
                                                "— " (player(guesser.map_or("", String::as_str)))
                                            }
                                        }
                                    }
                                }
                            }
                            @if let Some(pass) = of("pass").next() {
                                div class="ml-2 text-xs text-app-text-muted italic" {
                                    (t.with("player-passed", "{{player}} passed", &[
                                        ("player", &player(pass.payload.user_id.as_deref().unwrap_or(""))),
                                    ]))
                                }
                            }
                            @if let Some(end) = of("turn_end").next() {
                                div class="ml-2 text-[10px] text-app-text-muted opacity-60" {
                                    (t.with("turn-ended", "Turn ended: {{reason}}", &[
                                        ("reason", &spaced(end.payload.reason.as_deref().unwrap_or(""))),
                                    ]))
                                }
                            }
                        }
                    }
                }
            }
            @if let Some(end) = end {
                div class=(panel) {
                    h4 class="text-sm font-semibold text-app-text-muted mb-2" { (t.s("result-heading", "Result")) }
                    p class="text-sm text-app-text" {
                        span class="font-bold text-app-accent" {
                            @match end.payload.winning_team {
                                Some(Winner::Red) => (t.s("team-red", "Red")),
                                Some(Winner::Blue) => (t.s("team-blue", "Blue")),
                                Some(Winner::Draw) => (t.s("draw", "Draw")),
                                None => {}
                            }
                        }
                        @if end.payload.winning_team != Some(Winner::Draw) {
                            " " (t.s("wins-undercover-agent-history-detail", "wins"))
                        }
                        @if let Some(why) = &end.payload.win_condition {
                            " — " (spaced(why))
                        }
                    }
                    @if let (Some(red), Some(blue)) =
                        (end.payload.red_agents_revealed, end.payload.blue_agents_revealed)
                    {
                        div class="flex gap-4 mt-1 text-xs text-app-text-muted" {
                            span { (t.count("red-agents-revealed", "Red agents revealed: {{count}}", "Red agents revealed: {{count}}", (red) as i64)) }
                            span { (t.count("blue-agents-revealed", "Blue agents revealed: {{count}}", "Blue agents revealed: {{count}}", (blue) as i64)) }
                        }
                    }
                }
            }
            div class=(panel) {
                h4 class="text-sm font-semibold text-app-text-muted mb-2" { (t.s("final-scores", "Final Scores")) }
                div class="space-y-1" {
                    @for p in players {
                        div class={ "flex justify-between text-sm "
                            (if p.user_id == seen.me { "text-app-accent font-semibold" } else { "text-app-text" }) } {
                            span {
                                @if p.rank > 0 { "#" (p.rank) " " }
                                (p.user_name)
                            }
                            span class="font-mono" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}
