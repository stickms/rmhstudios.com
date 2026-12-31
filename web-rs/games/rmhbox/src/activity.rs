//! RMH Box as a Discord Activity (`/discord/rmhbox`, `RMHboxDiscordActivity`) and the Activity's root (`/discord`, the
//! picker of `app/routes/discord/index.tsx`). The picker is here so that picking RMH Box keeps the handshake, as React's
//! does. The other games are React's pages still: picking one leaves for it, and it shakes hands again.

use kit::discord::{self, PIP, Presence, State};
use kit::{Cx, Html, T, html, number};
use rmhbox_rules::c2s;
use rmhbox_rules::types::LobbyState;
use serde::Deserialize;

use crate::app::{App, HUB, Msg, Route, Status};
use crate::icons::icon;
use crate::view::header::{Context, header};
use crate::view::{act, flow, in_game, lobby};

/// Id, name, how many, drawing.
const GAMES: [(&str, &str, &str, &str); 4] = [
    ("rmhbox", "RMH Box", "2–8", "📦"),
    ("slice-it", "Slice It!", "1–8", "🎵"),
    ("lights-out", "Lights Out", "1–10", "💡"),
    ("vibes", "RMH Vibes", "1–25", "✨"),
];

#[derive(Default)]
pub struct Activity {
    pub discord: discord::Discord,
    /// What follows the address's `?`: Discord's own names, which a page the player is handed to needs too.
    query: String,
    /// The hub has been told of the voice channel: it is asked once, not on a reconnect.
    asked_voice: bool,
    launch_checked: bool,
    /// Whether the window is small.
    away: bool,
    presence: Option<Presence>,
}

impl Activity {
    pub fn new(query: &str) -> Self {
        Activity { query: query.to_owned(), ..Activity::default() }
    }

    /// Where a game that is React's is.
    fn hand_over(&self, game: &str) -> String {
        let query = &self.query;
        match game {
            "lights-out" => format!("/discord/lights-out?{query}"),
            // Only the gateway has them: React's, asked for this game.
            _ => format!("/discord?{query}&game={game}&react=1"),
        }
    }
}

#[derive(Default, Deserialize)]
struct Launched {
    #[serde(default)]
    slug: Option<String>,
}

/// Joins the hub as the Discord player.
pub fn join(app: &mut App, cx: &mut Cx<Msg>) {
    let Some(session) = app.activity.as_ref().and_then(|a| a.discord.session()) else { return };
    app.status = Status::Connecting;
    discord::join_hub(cx, HUB, session, Msg::Hub);
}

/// The hub is there for the first time: everyone from one voice channel is put in one lobby.
pub fn connected(app: &mut App, cx: &mut Cx<Msg>) {
    let seated = app.lobby().is_some();
    let Some(activity) = &mut app.activity else { return };
    let voice = activity.discord.session().is_some_and(|s| s.channel_id.is_some());
    if !activity.asked_voice && voice && !seated {
        cx.emit(c2s::LOBBY_AUTO_JOIN, &());
    }
    activity.asked_voice = true;
}

pub fn heard(app: &mut App, event: discord::Event, cx: &mut Cx<Msg>) {
    let Some(activity) = &mut app.activity else { return };
    let ready = matches!(event, discord::Event::Ready(_));
    let layout = matches!(event, discord::Event::Layout(_));
    activity.discord.hear(event);
    if ready {
        if app.route == Route::Activity {
            join(app, cx);
        } else if let Some(channel) = activity.discord.session().and_then(|s| s.channel_id.as_deref()) {
            // A "Play in Discord" button of the bot's leaves what it launched against the channel.
            let channel: String = channel.chars().filter(char::is_ascii_alphanumeric).collect();
            cx.get(&["/api/discord/vibe-launch?channelId=", &channel].concat(), |answer| {
                Msg::Launched(answer.found::<Launched>().unwrap_or_default().slug)
            });
        } else {
            activity.launch_checked = true;
        }
    } else if layout && app.route == Route::Activity {
        let away = activity.discord.layout == PIP;
        if away != activity.away {
            activity.away = away;
            if app.status == Status::Connected && app.lobby().is_some() {
                cx.emit(if away { c2s::PLAYER_AWAY } else { c2s::PLAYER_ACTIVE }, &());
            }
        }
    }
}

/// The channel's launch is known. Until then the picker does not show, so that it never flashes.
pub fn launched(app: &mut App, slug: Option<String>, cx: &mut Cx<Msg>) {
    let Some(activity) = &mut app.activity else { return };
    if slug.is_some_and(|s| !s.is_empty()) {
        cx.go(&activity.hand_over("vibes"));
    } else {
        activity.launch_checked = true;
    }
}

pub fn pick(app: &mut App, game: &str, cx: &mut Cx<Msg>) {
    let Some(activity) = &app.activity else { return };
    if game == "rmhbox" {
        app.route = Route::Activity;
        join(app, cx);
    } else if GAMES.iter().any(|(id, ..)| *id == game) {
        cx.go(&activity.hand_over(game));
    }
}

/// Keeps what Discord shows of the player as the lobby has it.
pub fn presence(app: &mut App, cx: &mut Cx<Msg>) {
    if app.route != Route::Activity || app.activity.as_ref().is_none_or(|a| a.discord.session().is_none()) {
        return;
    }
    let t = &app.t;
    let now = match app.lobby() {
        None => Presence { state: t.s("presence-browsing", "Picking a lobby").into(), ..Presence::default() },
        Some(lobby) => {
            use LobbyState as L;
            let game = lobby.current_game.as_ref().map(|g| g.display_name.as_str());
            let state = match (lobby.state, game) {
                (L::Playing | L::Countdown | L::Instructions | L::Preloading, Some(game)) => {
                    t.with("presence-playing", "Playing {{game}}", &[("game", &game)]).into_owned().into()
                }
                (L::Voting, _) => t.s("presence-voting", "Voting on the next game").into(),
                (L::RoundResults | L::SessionResults, _) => t.s("presence-results", "Looking at the scores").into(),
                _ => t.s("presence-waiting", "In the lobby").into(),
            };
            let (count, most) = (lobby.players.len() as u32, lobby.settings.max_players);
            Presence {
                state,
                details: Some(t.with("presence-room", "Room {{code}}", &[("code", &lobby.lobby_id)]).into_owned()),
                party_size: (count > 0 && most > 0).then_some((count, most)),
                ..Presence::default()
            }
        }
    };
    let Some(activity) = &mut app.activity else { return };
    if activity.presence.as_ref() != Some(&now) {
        discord::set_activity(cx, &now);
        activity.presence = Some(now);
    }
}

// The screens.

fn picker(activity: &Activity) -> Html {
    let t = kit::use_t("r-discord");
    let Some(session) = activity.discord.session() else { return html!() };
    let count = session.participants.len();
    html! {
        div class="min-h-dvh bg-[#1a1a2e] flex items-center justify-center p-4 pl-[calc(1rem+var(--safe-left))] pr-[calc(1rem+var(--safe-right))] arrive" {
            div class="w-full max-w-md" {
                div class="text-center mb-8" {
                    h1 class="text-2xl font-bold text-white mb-2" { (t.s("gateway-title", "What are we playing?")) }
                    @if count > 1 {
                        p class="text-[#949ba4] text-xs flex items-center justify-center gap-2" {
                            (icon("users", "w-4 h-4"))
                            (t.count("gateway-participant-count", "{{count}} person in this Activity", "{{count}} people in this Activity", count as i64))
                        }
                    }
                }
                @if !session.is_launcher() {
                    div class="mb-4 rounded-xl bg-[#2b2d31] border border-[#3f4147] px-4 py-3 text-center" {
                        p class="text-[#b5bac1] text-xs" {
                            @if let Some(name) = session.launcher().map(discord::User::name).filter(|n| !n.is_empty()) {
                                (t.with("gateway-follow-named", "{{name}} started this Activity — pick the same game to play together.", &[("name", &name)]))
                            } @else {
                                (t.s("gateway-follow", "Pick the same game as whoever started this Activity to play together."))
                            }
                        }
                    }
                }
                div class="space-y-3" {
                    @for (id, title, players, drawing) in GAMES {
                        button type="button" data-do=(act(Msg::Gateway(id.to_owned())))
                            class="w-full flex items-center gap-4 p-4 rounded-xl bg-[#2b2d31] border border-[#3f4147] hover:border-[#5865f2]/60 transition-colors text-left group" {
                            div class="w-12 h-12 shrink-0 rounded-lg bg-[#1e1f22] flex items-center justify-center text-2xl" aria-hidden="true" { (drawing) }
                            div class="flex-1 min-w-0" {
                                div class="text-white font-semibold group-hover:text-[#5865f2] transition-colors truncate" { (title) }
                                div class="text-[#949ba4] text-xs" { (t.with("gateway-players-hint", "{{range}} players", &[("range", &players)])) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `LobbyBrowser`.
fn browser(app: &App, t: T) -> Html {
    let connected = app.status == Status::Connected;
    let primary = "rounded-lg font-semibold text-app-accent-fg text-sm transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover";
    html! {
        div class="flex-1 overflow-y-auto p-4 space-y-4" {
            div class="text-center pt-2 pb-1" {
                div class="flex items-center justify-center gap-2" {
                    (icon("gamepad-2", "w-6 h-6 text-app-accent"))
                    h1 class="text-2xl font-bold text-app-text" { "RMH Box" }
                }
                p class="text-xs text-app-text-muted mt-1" { (t.s("party-games-tagline", "Party games for Discord")) }
            }
            div class="rounded-xl app-glass p-4" {
                h2 class="text-base font-semibold mb-2" { (t.s("create-lobby", "Create Lobby")) }
                button type="button" data-do=(act(Msg::Create)) disabled[!connected] class={ "w-full py-2.5 " (primary) } {
                    (t.s("create-lobby", "Create Lobby"))
                }
            }
            div class="rounded-xl app-glass p-4" {
                h2 class="text-base font-semibold mb-2" { (t.s("join-lobby", "Join Lobby")) }
                form data-submit=(act(Msg::Join)) class="flex gap-2" {
                    input aria-label=(t.s("field-join-code", "Join code")) type="text" maxlength="6" value=(app.join_code)
                        data-input=(act(Msg::JoinInput("$value".into()))) placeholder="ABCDEF"
                        class="flex-1 min-w-0 px-3 py-2 rounded-lg font-mono text-sm uppercase tracking-widest text-center border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                    button type="submit" disabled[!connected || app.join_code.trim().chars().count() != 6] class={ "px-4 py-2 " (primary) } {
                        (t.s("join", "Join"))
                    }
                }
            }
        }
    }
}

/// The session's end, which the Activity draws its own way.
fn session_results(app: &App, t: T) -> Html {
    let session = app.session.as_ref();
    let part = "w-full rounded-xl app-glass p-4";
    let row = "flex items-center justify-between rounded-lg bg-app-bg px-4 py-2";
    html! {
        div class="mx-auto flex w-full max-w-2xl flex-col items-center gap-6 p-6 h-full justify-center" {
            h1 class="text-4xl font-bold" style="font-family:var(--app-font-display)" {
                (t.s("session-complete", "Session Complete!")) " " (icon("party-popper", "h-8 w-8 inline"))
            }
            @if let Some(session) = session.filter(|s| !s.standings.is_empty()) {
                div class=(part) {
                    h2 class="mb-3 text-lg font-semibold text-app-accent" { (t.s("final-standings", "Final Standings")) }
                    div class="space-y-2" {
                        @for s in &session.standings {
                            div class=(row) {
                                div class="flex items-center gap-3" {
                                    span class="text-xl font-bold" style={ "color:" (match s.rank {
                                        1 => "var(--app-warning)",
                                        2 => "#c0c0c0",
                                        3 => "#cd7f32",
                                        _ => "var(--app-text-muted)",
                                    }) } { "#" (s.rank) }
                                    span class="font-semibold" { (s.user_name) }
                                }
                                div class="flex items-center gap-4 text-sm" {
                                    span class="text-app-text-muted" { (t.count("wins-count", "{{count}} win", "{{count}} win", i64::from(s.wins))) }
                                    span class="font-bold text-app-accent" {
                                        (t.count("score-pts-rmhbox-discord-activity", "{{count}} pt", "{{count}} pts", s.total_score as i64)
                                            .replace(&(s.total_score as i64).to_string(), &number(s.total_score)))
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if let Some(session) = session.filter(|s| !s.match_history.is_empty()) {
                div class=(part) {
                    h2 class="mb-3 text-lg font-semibold text-app-accent" { (t.s("match-history", "Match History")) }
                    div class="space-y-2" {
                        @for m in &session.match_history {
                            div class={ (row) " text-sm" } {
                                div {
                                    span class="font-semibold" { (m.minigame_display_name) }
                                    span class="ml-2 text-app-text-muted" { "· " (t.count("player-count", "{{count}} player", "{{count}} players", m.player_count)) }
                                }
                                span class="text-app-success flex items-center gap-1" {
                                    (icon("trophy", "h-3.5 w-3.5")) " " (m.winner_user_name.as_deref().unwrap_or("N/A"))
                                }
                            }
                        }
                    }
                }
            }
            button type="button" data-do=(act(Msg::BackToLobby))
                class="px-8 py-3 rounded-lg font-semibold bg-app-accent text-app-accent-fg hover:bg-app-accent-hover transition-colors" {
                (t.s("back-to-lobby-browser", "Back to Lobby Browser"))
            }
        }
    }
}

/// The window Discord shrinks the Activity to.
fn overlay(app: &App) -> Html {
    let said = app.lobby().map(|l| match &l.current_game {
        Some(game) => format!("Playing: {}", game.display_name),
        None => format!("Lobby {}", l.lobby_id),
    });
    html! {
        div class="fixed inset-0 z-50 flex flex-col items-center justify-center bg-[#1a1a2e] select-none" {
            div class="flex flex-col items-center gap-2" {
                (icon("gamepad-2", "w-10 h-10 text-[#5865f2]"))
                span class="text-white font-bold text-base tracking-wide" { "RMH Box" }
                @if let Some(said) = said {
                    span class="text-[#b5bac1] text-xs text-center max-w-30 leading-tight" { (said) }
                }
            }
        }
    }
}

/// What stands in the app's frame.
pub fn screen(app: &App) -> Html {
    let t = app.t;
    let waiting = matches!(app.status, Status::Connecting | Status::Disconnected);
    html! {
        @if app.activity.as_ref().is_some_and(|a| a.discord.layout == PIP) { (overlay(app)) }
        div class="app-viewport" {
            @if let Some(lobby) = app.lobby() {
                @if in_game(lobby.state) {
                    (header(app, Context::Game, lobby.current_game.as_ref().map(|g| g.display_name.as_str())))
                }
                div class="flex-1 min-h-0 overflow-y-auto relative" {
                    @if lobby.my_role == "spectator" { (flow::spectator_banner(app)) }
                    @match lobby.state {
                        LobbyState::Waiting => (lobby::waiting_room(app)),
                        LobbyState::SessionResults => (session_results(app, t)),
                        _ => (flow::phase(app)),
                    }
                }
            } @else if waiting {
                div class="flex flex-1 items-center justify-center" {
                    div class="text-center" {
                        div class="text-xl mb-4 text-app-text" { (t.s("connecting", "Connecting...")) }
                        div class="animate-spin w-8 h-8 border-2 border-t-transparent rounded-full mx-auto border-app-accent" {}
                    }
                }
            } @else if app.status == Status::Connected {
                (browser(app, t))
            }
        }
    }
}

/// The screens before the game: Discord being reached, the handshake failed, the picker. None once the game has the page.
pub fn before(app: &App) -> Option<Html> {
    let activity = app.activity.as_ref()?;
    let gateway = app.route == Route::Gateway;
    Some(match &activity.discord.state {
        State::Failed(error) => discord::failed(error),
        State::Ready(_) if !gateway => return None,
        State::Ready(_) if activity.launch_checked => picker(activity),
        _ => discord::connecting(gateway),
    })
}
