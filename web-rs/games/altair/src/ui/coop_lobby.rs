//! The screens around a match: `app/routes/altair/multiplayer/index.tsx` and `$lobbyId.tsx`, `LobbyWaiting.tsx`,
//! `MultiplayerResultsScreen.tsx`, and `ChatPanel.tsx` as this lobby uses it.

use kit::{Cx, Html, T, html, use_t};
use serde::Serialize;

use super::super::icons::{icon, tinted};
use super::{Coop, InLobby, Lobby, Msg, Player, ResultPlayer, Results, Status, c2s, on, words};
use crate::engine::data::{self, CLASSES};
use crate::engine::types::PLAYER_SLOT_COLORS;
use crate::render::{class_sheet, sprite_icon};

const WINDOWS: [&str; 3] = ["first_5min", "first_10min", "anytime"];
/// `CHAT_MAX_LENGTH`.
const CHAT_MOST: usize = 300;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewSettings {
    max_players: u8,
    visibility: &'static str,
    double_time: bool,
    drop_in_allowed: bool,
    drop_in_window: &'static str,
}

#[derive(Serialize)]
struct Create {
    settings: NewSettings,
}

/// The settings a host changes, one at a time.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_players: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    double_time: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed<'a> {
    lobby_id: &'a str,
    settings: Change,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    lobby_id: &'a str,
    target_user_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Said<'a> {
    lobby_id: &'a str,
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chosen<'a> {
    lobby_id: &'a str,
    class_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadyAs<'a> {
    lobby_id: &'a str,
    ready: bool,
}

impl Coop {
    pub(super) fn lobby_update<M: From<Msg> + 'static>(&mut self, msg: Msg, cx: &mut Cx<M>) {
        let (_, r) = words();
        let id = self.at.clone().unwrap_or_default();
        let lobby_id = id.as_str();
        match msg {
            Msg::MaxPlayers(n) => self.form.max_players = n.clamp(2, 4),
            Msg::Public(public) => self.form.public = public,
            Msg::DoubleTime => self.form.double_time = !self.form.double_time,
            Msg::DropIn => self.form.drop_in = !self.form.drop_in,
            Msg::Window(w) => self.form.window = w.min(2),
            Msg::Create if self.status == Status::Connected => cx.emit(
                c2s::CREATE,
                &Create {
                    settings: NewSettings {
                        max_players: self.form.max_players,
                        visibility: if self.form.public { "public" } else { "private" },
                        double_time: self.form.double_time,
                        drop_in_allowed: self.form.drop_in,
                        drop_in_window: WINDOWS[usize::from(self.form.window)],
                    },
                },
            ),
            Msg::Code(code) => self.form.code = code.to_uppercase().chars().take(6).collect(),
            Msg::Join => {
                let code = self.form.code.trim().to_uppercase();
                if code.chars().count() != 6 {
                    self.toast(r.s("room-code-length", "Room code must be 6 characters"), "warning", cx);
                } else if self.status == Status::Connected {
                    cx.emit(c2s::JOIN, &InLobby { lobby_id: &code });
                }
            }
            Msg::JoinPublic(code) => {
                cx.emit(c2s::JOIN, &InLobby { lobby_id: &code });
                self.form.code = code;
            }
            Msg::Refresh if self.status == Status::Connected => {
                self.refreshing = true;
                self.refresh += 1;
                cx.emit(c2s::BROWSE, &super::Empty {});
                cx.later(3000.0, M::from(Msg::Refreshed(self.refresh)));
            }
            Msg::Refreshed(n) if n == self.refresh => self.refreshing = false,
            Msg::Browse(n) if n == self.browse && self.at.is_none() => {
                if self.status == Status::Connected {
                    self.browse(cx);
                } else {
                    cx.later(super::BROWSE_EVERY_MS, M::from(Msg::Browse(n)));
                }
            }
            Msg::Back => cx.go("/altair"),
            Msg::Leave => {
                cx.emit(c2s::LEAVE, &InLobby { lobby_id });
                self.forget();
                self.list(true, cx);
            }
            Msg::ToList => self.list(true, cx),
            Msg::Edit => self.editing = !self.editing,
            Msg::SetMax(n) => cx.emit(
                c2s::SETTINGS,
                &Changed { lobby_id, settings: Change { max_players: Some(n), ..Change::default() } },
            ),
            Msg::SetPublic(public) => cx.emit(
                c2s::SETTINGS,
                &Changed {
                    lobby_id,
                    settings: Change {
                        visibility: Some(if public { "public" } else { "private" }),
                        ..Change::default()
                    },
                },
            ),
            Msg::ToggleDouble => {
                if let Some(now) = self.lobby.as_ref().map(|l| l.settings.double_time) {
                    cx.emit(
                        c2s::SETTINGS,
                        &Changed { lobby_id, settings: Change { double_time: Some(!now), ..Change::default() } },
                    );
                }
            }
            Msg::Ready => {
                if let Some(me) = self.lobby.as_ref().and_then(Lobby::me) {
                    cx.emit(c2s::READY, &ReadyAs { lobby_id, ready: !me.is_ready });
                }
            }
            Msg::Start => cx.emit(c2s::START, &InLobby { lobby_id }),
            Msg::Kick(target) => cx.emit(c2s::KICK, &Target { lobby_id, target_user_id: &target }),
            Msg::Transfer(target) => cx.emit(c2s::TRANSFER, &Target { lobby_id, target_user_id: &target }),
            Msg::Picker => self.picking = !self.picking,
            Msg::Class(class) => {
                if self.unlocked.contains(&class) {
                    cx.emit(c2s::CLASS, &Chosen { lobby_id, class_id: &class });
                    self.picking = false;
                }
            }
            Msg::Chat(text) => self.chat = text.chars().take(CHAT_MOST).collect(),
            Msg::SendChat => {
                let text = self.chat.trim().to_owned();
                if !text.is_empty() {
                    cx.emit(c2s::CHAT, &Said { lobby_id, text: &text });
                    self.chat.clear();
                }
            }
            Msg::Copy => {
                // The lobby is its own page, so the invite is its address.
                #[cfg(target_arch = "wasm32")]
                let origin = kit::browser::window().location().origin().unwrap_or_default();
                #[cfg(not(target_arch = "wasm32"))]
                let origin = String::new();
                let link = [&origin, super::PATH, "/", lobby_id].concat();
                cx.copy(&link, |done| M::from(Msg::Copied(done)));
            }
            Msg::Copied(true) => {
                self.copied = true;
                self.copy += 1;
                cx.later(2000.0, M::from(Msg::CopyOver(self.copy)));
            }
            Msg::CopyOver(n) if n == self.copy => self.copied = false,
            Msg::Reopen(n) if n == self.reopen && self.reopen_in > 0 => {
                self.reopen_in -= 1;
                if self.reopen_in > 0 {
                    cx.later(1000.0, M::from(Msg::Reopen(n)));
                }
            }
            _ => {}
        }
    }

    pub(super) fn screen(&self) -> Html {
        let (c, r) = words();
        let title = r.s("multiplayer-title", "Multiplayer");
        let Some(id) = &self.at else {
            return html! {
                (self.header(title, Some(Msg::Back)))
                (self.list_view())
            };
        };
        if let Some(game) = &self.game {
            return game.view(self.lobby.as_ref(), id, self.status == Status::Connected, &self.settings);
        }
        if self.status == Status::Connecting {
            return html! {
                (self.header(title, Some(Msg::ToList)))
                (waiting(r.s("connecting", "Connecting..."), r))
            };
        }
        if self.status == Status::Failed {
            return html! {
                (self.header(title, Some(Msg::ToList)))
                div class="flex flex-1 items-center-safe justify-center-safe p-4" {
                    div class="flex flex-col items-center gap-4 text-center" {
                        div class="text-2xl text-(--altair-danger)" role="alert" { (r.s("connection-error", "Connection error")) }
                        button type="button" data-do=(on(Msg::ToList))
                            class="min-h-11 px-6 py-2 rounded-(--altair-radius) bg-(--altair-accent) text-(--altair-accent-fg) font-semibold hover:bg-(--altair-accent-hover) transition-colors" {
                            (r.s("back-to-lobby-browser", "Back to Lobby Browser"))
                        }
                    }
                }
            };
        }
        let Some(lobby) = &self.lobby else {
            let joining = r.with("joining-lobby", "Joining lobby {{lobbyId}}...", &[("lobbyId", id)]);
            return html! {
                (self.header(title, Some(Msg::ToList)))
                (waiting(&joining, r))
            };
        };
        if lobby.state == "RESULTS"
            && let Some(results) = &self.results
        {
            return self.results_view(results);
        }
        if lobby.state == "COUNTDOWN"
            && let Some(seconds) = self.countdown
        {
            return html! {
                (self.header(title, None))
                div class="flex flex-1 items-center-safe justify-center-safe p-4" data-key="countdown" {
                    div class="flex flex-col items-center gap-4 text-center" role="status" {
                        div class="text-sm tracking-widest text-(--altair-text-muted)" { (r.s("game-starts-in", "Game starts in")) }
                        div class="text-9xl font-black text-(--altair-accent) animate-pulse" style="font-family:var(--altair-font-display)" {
                            (seconds)
                        }
                    }
                }
            };
        }
        let name = r.with("lobby-title", "Lobby {{lobbyId}}", &[("lobbyId", id)]);
        html! {
            (self.header(&name, Some(Msg::Leave)))
            div class="contents" data-key="waiting" { (self.waiting_view(c, id, lobby)) }
        }
    }

    /// `AltairHeader` as co-op uses it.
    fn header(&self, title: &str, back: Option<Msg>) -> Html {
        let (c, _) = words();
        let (said, dot) = match self.status {
            Status::Connected => (c.s("connected", "Connected"), "fill-(--altair-success) text-(--altair-success)"),
            Status::Connecting => {
                (c.s("connecting", "Connecting..."), "fill-(--altair-warning) text-(--altair-warning) animate-pulse")
            }
            Status::Failed => (c.s("disconnected", "Disconnected"), "fill-(--altair-danger) text-(--altair-danger)"),
        };
        html! {
            header class="altair-scan-surface grid h-14 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 overflow-hidden border-b border-(--altair-border) bg-(--altair-bg) px-3 sm:px-4" {
                div class="flex min-w-0 items-center gap-2" {
                    @if let Some(back) = back {
                        button type="button" data-do=(on(back))
                            class="inline-flex min-h-11 min-w-11 items-center -ml-2 pl-2 text-sm font-medium text-(--altair-text-muted) hover:text-(--altair-accent) transition-colors" {
                            span class="flex items-center gap-1.5" {
                                (icon("ArrowLeft", 16, "shrink-0 rtl-flip"))
                                span class="hidden xs:inline" { (c.s("back", "Back")) }
                                span class="sr-only xs:hidden" { (c.s("back", "Back")) }
                            }
                        }
                    }
                }
                h1 class="min-w-0 truncate px-2 text-center text-xl font-bold leading-tight tracking-wider text-(--altair-accent) sm:text-3xl"
                    style="font-family:var(--altair-font-display)" { (title) }
                div class="flex min-w-0 items-center justify-end gap-2" {
                    span title=(said) role="img" aria-label=(said) { (icon("Circle", 10, &["h-2.5 w-2.5 ", dot].concat())) }
                }
            }
        }
    }

    fn list_view(&self) -> Html {
        let (c, r) = words();
        let off = self.status != Status::Connected;
        let form = &self.form;
        let pick = |on_: bool| {
            if on_ {
                "bg-(--altair-accent) text-(--altair-accent-fg)"
            } else {
                "bg-(--altair-bg) text-(--altair-text-muted) hover:bg-(--altair-surface-hover)"
            }
        };
        let card = "rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) px-4 py-4 md:px-6 md:py-5";
        let main_button = "rounded-(--altair-radius) font-bold text-(--altair-accent-fg) transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-(--altair-accent) hover:bg-(--altair-accent-hover)";
        let create = r.s("create-lobby", "Create Lobby");
        html! {
            main class="mx-auto flex w-full max-w-4xl flex-col gap-4 px-4 pt-4 pb-12 md:gap-6 md:px-8 md:pt-8" {
                div class="grid gap-4 md:grid-cols-2 md:gap-6" {
                    div class=(card) {
                        h2 class="text-xl font-bold text-(--altair-text) mb-4 flex items-center gap-2" {
                            (icon("Users", 20, "text-(--altair-accent)"))
                            (create)
                        }
                        div class="mb-5 flex flex-col gap-3" {
                            div role="group" aria-label=(r.s("players-label", "Players")) {
                                span class="text-xs font-semibold text-(--altair-text-muted)" { (r.s("players-label", "Players")) }
                                div class="flex gap-2 mt-1" {
                                    @for n in [2u8, 3, 4] {
                                        button type="button" data-do=(on(Msg::MaxPlayers(n))) aria-pressed=(flag(form.max_players == n))
                                            class={ "flex-1 min-h-11 rounded-(--altair-radius) text-sm font-bold transition-colors " (pick(form.max_players == n)) } {
                                            (n)
                                        }
                                    }
                                }
                            }
                            div role="group" aria-label=(r.s("visibility-label", "Visibility")) {
                                span class="text-xs font-semibold text-(--altair-text-muted)" { (r.s("visibility-label", "Visibility")) }
                                div class="flex gap-2 mt-1" {
                                    @for public in [false, true] {
                                        button type="button" data-do=(on(Msg::Public(public))) aria-pressed=(flag(form.public == public))
                                            class={ "flex-1 min-h-11 rounded-(--altair-radius) text-sm font-semibold transition-colors flex items-center justify-center gap-1.5 " (pick(form.public == public)) } {
                                            (icon(if public { "Globe" } else { "Lock" }, 14, ""))
                                            @if public { (r.s("visibility-public", "Public")) } @else { (r.s("visibility-private", "Private")) }
                                        }
                                    }
                                }
                            }
                            label class="flex items-center gap-3 cursor-pointer" {
                                input type="checkbox" checked[form.double_time] data-change=(on(Msg::DoubleTime))
                                    class="size-5 rounded accent-(--altair-warning)";
                                span class="text-sm text-(--altair-text) flex items-center gap-1.5" {
                                    (icon("Zap", 14, "text-(--altair-warning)"))
                                    (r.s("double-time", "Double Time (2x speed)"))
                                }
                            }
                            label class="flex items-center gap-3 cursor-pointer" {
                                input type="checkbox" checked[form.drop_in] data-change=(on(Msg::DropIn))
                                    class="size-5 rounded accent-(--altair-accent)";
                                span class="text-sm text-(--altair-text)" { (r.s("allow-drop-in", "Allow drop-in")) }
                            }
                            @if form.drop_in {
                                div class="pl-7" {
                                    div class="flex gap-2" {
                                        @for (i, name) in [
                                            r.s("drop-in-first-5min", "First 5 min"),
                                            r.s("drop-in-first-10min", "First 10 min"),
                                            r.s("drop-in-anytime", "Anytime"),
                                        ].into_iter().enumerate() {
                                            button type="button" data-do=(on(Msg::Window(i as u8))) aria-pressed=(flag(usize::from(form.window) == i))
                                                class={ "flex-1 min-h-11 rounded-(--altair-radius-sm) text-xs font-semibold transition-colors " (pick(usize::from(form.window) == i)) } {
                                                (name)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        button type="button" data-do=(on(Msg::Create)) disabled[off] class={ "w-full py-3 " (main_button) } { (create) }
                    }
                    div class=(card) {
                        h2 class="text-xl font-bold text-(--altair-text) mb-4 flex items-center gap-2" {
                            (icon("UserPlus", 20, "text-(--altair-accent)"))
                            (r.s("join-by-code", "Join by Code"))
                        }
                        form class="flex gap-2" data-submit=(on(Msg::Join)) {
                            input type="text" maxlength="6" autocomplete="off" autocapitalize="characters" spellcheck="false"
                                aria-label=(r.s("field-lobby-code", "Lobby code")) value=(form.code)
                                data-input=(on(Msg::Code("$value".into()))) placeholder="ABCDEF"
                                class="min-w-0 flex-1 px-3 py-3 rounded-(--altair-radius) font-mono text-lg uppercase tracking-widest text-center border border-(--altair-border) bg-(--altair-bg) text-(--altair-text) placeholder:text-(--altair-text-dim)";
                            button type="submit" disabled[off || form.code.trim().chars().count() != 6]
                                class={ "px-6 py-3 " (main_button) } { (r.s("join-button", "Join")) }
                        }
                    }
                }
                div class=(card) {
                    div class="mb-4 flex items-center justify-between gap-3" {
                        h2 class="text-xl font-bold text-(--altair-text) flex items-center gap-2" {
                            (icon("Globe", 20, "text-(--altair-accent)"))
                            (r.s("public-lobbies", "Public Lobbies"))
                        }
                        button type="button" data-do=(on(Msg::Refresh)) disabled[off]
                            class="min-h-11 text-sm px-3 py-2 rounded-(--altair-radius-sm) transition-colors bg-(--altair-surface-hover) text-(--altair-text-muted) hover:text-(--altair-text) disabled:opacity-50 flex items-center gap-1.5" {
                            (icon("RefreshCw", 14, if self.refreshing { "animate-spin" } else { "" }))
                            (c.s("refresh", "Refresh"))
                        }
                    }
                    @if self.public.is_empty() {
                        p class="text-sm text-center py-6 text-(--altair-text-muted)" {
                            (r.s("no-public-lobbies", "No public lobbies available. Create one!"))
                        }
                    } @else {
                        div class="flex flex-col gap-2" {
                            @for lobby in &self.public {
                                button type="button" data-key=(lobby.lobby_id) data-do=(on(Msg::JoinPublic(lobby.lobby_id.clone())))
                                    class="w-full flex items-center justify-between p-3 rounded-(--altair-radius) transition-colors border border-(--altair-border) bg-(--altair-bg) hover:bg-(--altair-surface-hover) text-left" {
                                    div class="flex items-center gap-3" {
                                        span class="font-mono font-bold text-(--altair-text)" { (lobby.lobby_id) }
                                        span class="text-sm text-(--altair-text-muted)" {
                                            (r.with("lobby-host", "Host: {{hostName}}", &[("hostName", &lobby.host_name)]))
                                        }
                                        @if lobby.double_time {
                                            span class="text-xs text-(--altair-warning) flex items-center gap-0.5" { (icon("Zap", 12, "")) " 2x" }
                                        }
                                        @if lobby.state == "PLAYING" && lobby.drop_in_allowed {
                                            span class="text-xs text-(--altair-success) font-semibold" { (r.s("drop-in-label", "Drop-in")) }
                                        }
                                    }
                                    div class="text-sm text-(--altair-text-muted) flex items-center gap-1" {
                                        (icon("Users", 14, ""))
                                        (lobby.player_count) "/" (lobby.max_players)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn waiting_view(&self, c: T, id: &str, lobby: &Lobby) -> Html {
        let host = lobby.is_host();
        let me = lobby.me();
        let ready = me.is_some_and(|p| p.is_ready);
        let class = me.and_then(|p| p.class_id.as_deref());
        let all_ready = lobby.players.len() >= 2 && lobby.players.iter().all(|p| p.is_ready && p.is_connected);
        let card = "rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) p-4";
        let empty = (lobby.settings.max_players as usize).saturating_sub(lobby.players.len());
        let count = c.with(
            "players-count",
            "Players ({{current}}/{{max}})",
            &[("current", &lobby.players.len()), ("max", &lobby.settings.max_players)],
        );
        html! {
            div class="mx-auto flex w-full max-w-3xl flex-col gap-4 px-4 pt-4 pb-12 md:gap-6 md:px-6" {
                div class="flex items-center justify-between p-4 rounded-(--altair-radius-lg) bg-(--altair-surface) border border-(--altair-border)" {
                    div {
                        div class="mb-1 text-xs text-(--altair-text-muted)" { (c.s("room-code", "Room Code")) }
                        div class="text-3xl font-mono font-black tracking-[0.2em] text-(--altair-accent)" { (id) }
                    }
                    button type="button" data-do=(on(Msg::Copy))
                        class="flex min-h-11 items-center gap-2 px-4 py-2 rounded-(--altair-radius) bg-(--altair-bg) text-(--altair-text-muted) hover:text-(--altair-text) transition-colors border border-(--altair-border)" {
                        @if self.copied {
                            (icon("Check", 16, "text-(--altair-success)"))
                            (c.s("copied", "Copied!"))
                        } @else {
                            (icon("Copy", 16, ""))
                            (c.s("copy-invite", "Copy Invite"))
                        }
                    }
                }
                div class="grid gap-4 md:grid-cols-[1fr_300px] md:gap-6" {
                    div class="space-y-4" {
                        div class=(card) {
                            h3 class="text-sm font-semibold text-(--altair-text) mb-3 flex items-center gap-2" {
                                (icon("Users", 16, ""))
                                (count)
                            }
                            div class="space-y-2" {
                                @for player in &lobby.players {
                                    (player_row(c, player, lobby))
                                }
                                @for i in 0..empty {
                                    div data-key={ "empty-" (i) } class="flex items-center gap-3 p-3 rounded-(--altair-radius) border border-dashed border-(--altair-border) opacity-40" {
                                        div class="w-8 h-8 rounded-full bg-(--altair-surface-hover)" {}
                                        span class="text-sm text-(--altair-text-dim) italic" { (c.s("waiting-for-player", "Waiting for player...")) }
                                    }
                                }
                            }
                        }
                        (self.class_picker(c, class))
                        (self.settings_card(c, lobby))
                        button type="button" data-do=(on(Msg::Ready)) disabled[class.is_none()] aria-pressed=(flag(ready))
                            class={ "w-full py-3 rounded-(--altair-radius-lg) font-bold text-lg transition-colors flex items-center justify-center gap-2 " (
                                if ready {
                                    "bg-(--altair-success) text-(--altair-bg) hover:bg-(--altair-success)/80"
                                } else if class.is_some() {
                                    "bg-(--altair-surface) text-(--altair-text) border border-(--altair-border) hover:bg-(--altair-surface-hover)"
                                } else {
                                    "bg-(--altair-surface) text-(--altair-text-dim) cursor-not-allowed opacity-50"
                                }
                            ) } {
                            @if ready {
                                (icon("Check", 20, ""))
                                (c.s("ready", "Ready!"))
                            } @else {
                                (c.s("ready-up", "Ready Up"))
                            }
                        }
                        @if host {
                            button type="button" data-do=(on(Msg::Start)) disabled[!all_ready]
                                class="w-full py-4 rounded-(--altair-radius-lg) font-bold text-(--altair-accent-fg) text-lg tracking-wider transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-(--altair-accent) hover:bg-(--altair-accent-hover) shadow-(--altair-shadow) flex items-center justify-center gap-2" {
                                (icon("Play", 22, ""))
                                (c.s("start-game", "Start Game"))
                            }
                        } @else {
                            div class="text-center text-sm text-(--altair-text-muted) py-4" {
                                (c.s("waiting-for-host", "Waiting for host to start the game..."))
                            }
                        }
                        @if host && !all_ready {
                            div class="text-center text-xs text-(--altair-text-muted)" {
                                @if lobby.players.len() < 2 {
                                    (c.s("need-two-players", "Co-op needs at least 2 players."))
                                } @else {
                                    (c.s("waiting-for-ready", "Waiting for everyone to pick a class and ready up."))
                                }
                            }
                        }
                    }
                    (self.chat_card(c, lobby))
                }
                button type="button" data-do=(on(Msg::Leave))
                    class="w-full py-3 rounded-(--altair-radius-lg) font-semibold text-(--altair-text-muted) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover) hover:text-(--altair-danger) transition-colors" {
                    (c.s("leave-lobby", "Leave Lobby"))
                }
            }
        }
    }

    fn settings_card(&self, c: T, lobby: &Lobby) -> Html {
        let host = lobby.is_host();
        let settings = &lobby.settings;
        let small = |on_: bool| {
            if on_ {
                "bg-(--altair-accent) text-(--altair-accent-fg)"
            } else {
                "bg-(--altair-bg) text-(--altair-text-muted) hover:bg-(--altair-surface-hover)"
            }
        };
        let tag = "px-2 py-1 rounded-(--altair-radius-sm) bg-(--altair-bg) text-(--altair-text-muted)";
        let double = c.s("double-time-lobby-waiting", "Double Time");
        html! {
            div class="rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) p-4" {
                div class="flex items-center justify-between mb-2" {
                    h3 class="text-sm font-semibold text-(--altair-text)" { (c.s("settings", "Settings")) }
                    @if host {
                        button type="button" data-do=(on(Msg::Edit))
                            class="flex items-center gap-1 text-xs text-(--altair-text-dim) hover:text-(--altair-text) transition-colors" {
                            (icon("Settings", 14, ""))
                            @if self.editing { (c.s("done", "Done")) } @else { (c.s("edit", "Edit")) }
                        }
                    }
                }
                @if self.editing && host {
                    div class="space-y-3" {
                        div class="flex items-center justify-between" {
                            span class="text-xs text-(--altair-text-muted)" { (c.s("max-players", "Max Players")) }
                            div class="flex gap-1" {
                                @for n in [2u8, 3, 4] {
                                    button type="button" data-do=(on(Msg::SetMax(n)))
                                        class={ "px-3 py-1 rounded-(--altair-radius-sm) text-xs font-bold transition-colors " (small(settings.max_players == f64::from(n))) } {
                                        (n)
                                    }
                                }
                            }
                        }
                        div class="flex items-center justify-between" {
                            span class="text-xs text-(--altair-text-muted)" { (c.s("visibility", "Visibility")) }
                            div class="flex gap-1" {
                                @for (public, name) in [(true, "public"), (false, "private")] {
                                    button type="button" data-do=(on(Msg::SetPublic(public)))
                                        class={ "px-3 py-1 rounded-(--altair-radius-sm) text-xs font-bold capitalize transition-colors " (small(settings.visibility == name)) } {
                                        (name)
                                    }
                                }
                            }
                        }
                        div class="flex items-center justify-between" {
                            span class="text-xs text-(--altair-text-muted) flex items-center gap-1" { (icon("Zap", 12, "")) " " (double) }
                            button type="button" data-do=(on(Msg::ToggleDouble)) aria-pressed=(flag(settings.double_time))
                                class={ "px-3 py-1 rounded-(--altair-radius-sm) text-xs font-bold transition-colors " (
                                    if settings.double_time {
                                        "bg-(--altair-warning) text-(--altair-bg)"
                                    } else {
                                        "bg-(--altair-bg) text-(--altair-text-muted) hover:bg-(--altair-surface-hover)"
                                    }
                                ) } {
                                @if settings.double_time { (c.s("on", "ON")) } @else { (c.s("off", "OFF")) }
                            }
                        }
                    }
                } @else {
                    div class="flex flex-wrap gap-2 text-xs" {
                        span class=(tag) { (settings.max_players) " Players" }
                        span class={ (tag) " capitalize" } { (settings.visibility.replacen('_', " ", 1)) }
                        @if settings.double_time {
                            span class="px-2 py-1 rounded-(--altair-radius-sm) bg-(--altair-warning-dim) text-(--altair-warning) flex items-center gap-1" {
                                (icon("Zap", 12, "")) " " (double)
                            }
                        }
                        @if settings.drop_in_allowed {
                            span class=(tag) {
                                "Drop-in: " (settings.drop_in_window.replacen("first_", "", 1).replacen("min", " min", 1))
                            }
                        }
                    }
                }
            }
        }
    }

    fn class_picker(&self, c: T, current: Option<&str>) -> Html {
        let chosen = current.and_then(data::class);
        html! {
            div class="rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) p-4" {
                h3 class="text-sm font-semibold text-(--altair-text) mb-3 flex items-center gap-2" {
                    (icon("Swords", 16, ""))
                    (c.s("your-class", "Your Class"))
                }
                button type="button" data-do=(on(Msg::Picker)) aria-expanded=(flag(self.picking))
                    class="w-full flex items-center gap-3 p-3 rounded-(--altair-radius) bg-(--altair-bg) hover:bg-(--altair-surface-hover) transition-colors border border-(--altair-border)" {
                    @if let Some(class) = chosen {
                        (sprite_icon(&class_sheet(&class.id), 0, 28, ""))
                        span class="text-sm font-bold flex-1 text-left" style={ "color:" (class.color) } { (class.name) }
                    } @else {
                        span class="text-sm text-(--altair-text-dim) italic flex-1 text-left" { (c.s("select-a-class", "Select a class...")) }
                    }
                    (icon("ChevronDown", 16, if self.picking { "text-(--altair-text-dim) transition-transform rotate-180" } else { "text-(--altair-text-dim) transition-transform" }))
                }
                @if self.picking {
                    div class="grid grid-cols-2 gap-2 mt-3" {
                        @for class in CLASSES.iter() {
                            @let unlocked = self.unlocked.iter().any(|had| *had == *class.id);
                            @let active = current == Some(&*class.id);
                            button type="button" disabled[!unlocked] data-do=(on(Msg::Class(class.id.to_string())))
                                aria-pressed=(flag(active))
                                class={ "flex items-center gap-2 p-2.5 rounded-(--altair-radius) text-left transition-colors border bg-(--altair-bg) " (
                                    if active {
                                        "border-2 shadow-(--altair-shadow)"
                                    } else if unlocked {
                                        "border-(--altair-border) hover:bg-(--altair-surface-hover)"
                                    } else {
                                        "border-(--altair-border) opacity-35 cursor-not-allowed"
                                    }
                                ) }
                                style=[active.then(|| format!("border-color:{0};box-shadow:0 0 12px {0}25", class.color))] {
                                (sprite_icon(&class_sheet(&class.id), 0, 24, ""))
                                div class="min-w-0 flex-1" {
                                    div class="text-xs font-bold truncate" style=[unlocked.then(|| format!("color:{}", class.color))] { (class.name) }
                                    div class="text-xs text-(--altair-text-dim)" { (class.difficulty) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn chat_card(&self, c: T, lobby: &Lobby) -> Html {
        let shared = use_t("shared");
        html! {
            div class="rounded-(--altair-radius-lg) border border-(--altair-border) bg-(--altair-surface) flex flex-col h-80 md:h-auto overflow-hidden" {
                div class="px-4 py-3 border-b border-(--altair-border) flex items-center gap-2" {
                    (icon("MessageSquare", 16, "text-(--altair-text-muted)"))
                    h3 class="text-sm font-semibold text-(--altair-text)" { (c.s("chat", "Chat")) }
                }
                div class="flex flex-col min-h-0 flex-1" {
                    // Laid from the bottom, so that what is newest stays in sight.
                    div class="flex-1 overflow-y-auto p-4 flex flex-col-reverse" role="log" {
                        div class="space-y-1.5" {
                            @if lobby.chat.is_empty() {
                                p class="text-xs text-center py-8" style="color:var(--altair-text-dim)" {
                                    (shared.of("no-messages-yet", "No messages yet"))
                                }
                            }
                            @for said in &lobby.chat {
                                div data-key=(said.id) class="group rounded-site-sm px-2 py-1 transition-colors" {
                                    div class="flex items-baseline gap-1.5 text-sm" {
                                        span class="font-semibold shrink-0" style={ "color:" (
                                            if said.user_id == lobby.host_user_id {
                                                "var(--altair-accent)"
                                            } else {
                                                "var(--altair-info, var(--altair-accent))"
                                            }
                                        ) } {
                                            @if said.is_system { "System" } @else { (said.user_name) }
                                        }
                                        span class="wrap-break-word min-w-0" style="color:var(--altair-text)" { (said.text) }
                                    }
                                }
                            }
                        }
                    }
                    form class="flex gap-2 p-3" data-submit=(on(Msg::SendChat))
                        style="border-top:1px solid var(--altair-border)" {
                        div class="relative flex-1 min-w-0" {
                            input type="text" maxlength=(CHAT_MOST) autocomplete="off" value=(self.chat)
                                aria-label=(shared.of("field-chat-message", "Chat message"))
                                placeholder=(c.s("type-a-message", "Type a message..."))
                                data-input=(on(Msg::Chat("$value".into())))
                                class="w-full px-3 py-2 rounded-site-sm text-sm outline-none"
                                style="border:1px solid var(--altair-border);background-color:var(--altair-bg);color:var(--altair-text)";
                        }
                        button type="submit" disabled[self.chat.trim().is_empty()] aria-label=(shared.of("send", "Send"))
                            class="shrink-0 rounded-site-sm px-3 py-2 transition-colors disabled:opacity-50 text-white"
                            style="background-color:var(--altair-accent)" {
                            (icon("Send", 16, "h-4 w-4"))
                        }
                    }
                }
            }
        }
    }

    fn results_view(&self, results: &Results) -> Html {
        let (c, _) = words();
        let left = results.ended_reason.as_deref() == Some("host_left");
        let color = if results.victory { "text-(--altair-success)" } else { "text-(--altair-danger)" };
        let title = if left {
            c.s("coop-run-ended", "RUN ENDED")
        } else if results.victory {
            c.s("victory", "VICTORY")
        } else {
            c.s("defeated", "DEFEATED")
        };
        let grid = match results.players.len() {
            0..=2 => "md:grid-cols-2",
            3 => "md:grid-cols-2 lg:grid-cols-3",
            _ => "md:grid-cols-2 lg:grid-cols-4",
        };
        let bosses = results.bosses_defeated.len();
        html! {
            div class="flex flex-1 flex-col" data-key="results" {
                div class="flex-1 px-4 pt-4 pb-12 md:px-8 md:pt-8" {
                    div class="mx-auto flex max-w-4xl flex-col gap-4 md:gap-6" {
                        @if left {
                            div role="alert" class="rounded-(--altair-radius-lg) border border-(--altair-warning) bg-(--altair-surface) px-4 py-3 text-center text-(--altair-warning)" {
                                (c.s("coop-host-left", "The host left, so the run ended."))
                            }
                        }
                        div class="text-center py-6" {
                            h1 class={ "text-5xl font-black tracking-wider " (color) } style="font-family:var(--altair-font-display)" { (title) }
                            p class="text-(--altair-text-muted) mt-2 text-sm" {
                                (results.shared_kills) " kills | " (clock(results.time_survived)) " survived"
                                @if bosses > 0 { " | " (bosses) " boss" @if bosses > 1 { "es" } " defeated" }
                                @if results.double_time { " | " (c.s("double-time-lobby-waiting", "Double Time")) }
                            }
                        }
                        div class={ "grid gap-4 " (grid) } {
                            @for player in &results.players { (stat_card(c, player)) }
                        }
                        div class="flex gap-4 justify-center pt-4" {
                            p data-testid="results-reopen" class="self-center text-sm text-(--altair-text-muted)" {
                                (c.with("coop-lobby-reopens", "Back to the lobby in {{seconds}}s, ready for another run.", &[("seconds", &self.reopen_in)]))
                            }
                            button type="button" data-do=(on(Msg::Leave))
                                class="flex items-center gap-2 px-8 py-3 rounded-(--altair-radius-lg) font-semibold text-(--altair-text-muted) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover) transition-colors" {
                                (icon("ArrowLeft", 18, ""))
                                (c.s("leave", "Leave"))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn flag(on_: bool) -> &'static str {
    if on_ { "true" } else { "false" }
}

/// `m:ss`.
pub(super) fn clock(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    format!("{}:{:02}", all / 60, all % 60)
}

fn waiting(text: &str, r: T) -> Html {
    html! {
        div class="flex flex-1 items-center-safe justify-center-safe p-4" {
            div class="flex flex-col items-center gap-4 text-center" {
                div class="text-2xl text-(--altair-text)" { (text) }
                div role="status" aria-label=(r.s("loading", "Loading…"))
                    class="mx-auto size-8 animate-spin rounded-full border-2 border-(--altair-accent) border-t-transparent" {}
            }
        }
    }
}

fn slot_color(color: &str, slot: f64) -> &str {
    if color.is_empty() { PLAYER_SLOT_COLORS.get(slot as usize).copied().unwrap_or("#666") } else { color }
}

fn initial(name: &str) -> String {
    name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

fn player_row(c: T, player: &Player, lobby: &Lobby) -> Html {
    let local = player.user_id == lobby.my_user_id;
    let class = player.class_id.as_deref().and_then(data::class);
    let transfer = c.s("transfer-host", "Transfer host");
    let kick = c.s("kick-player", "Kick player");
    html! {
        div data-key=(player.user_id) class={ "flex items-center gap-3 p-3 rounded-(--altair-radius) transition-colors " (
            if local { "bg-(--altair-accent)/10 border border-(--altair-accent)/30" } else { "bg-(--altair-bg)" }
        ) } {
            div class="w-8 h-8 rounded-full flex items-center justify-center font-bold text-sm text-(--altair-hud-ink)"
                style={ "background-color:" (slot_color(&player.color, player.slot)) } { (initial(&player.user_name)) }
            div class="flex-1 min-w-0" {
                div class="flex items-center gap-2" {
                    span class={ "text-sm font-semibold truncate " (if local { "text-(--altair-accent)" } else { "text-(--altair-text)" }) } {
                        (player.user_name)
                    }
                    @if player.is_host { (icon("Crown", 14, "text-(--altair-warning) shrink-0")) }
                    @if local { span class="text-xs text-(--altair-text-dim)" { (c.s("you", "(you)")) } }
                }
                div class="flex items-center gap-1.5 mt-0.5" {
                    @if let Some(class) = class {
                        (sprite_icon(&class_sheet(&class.id), 0, 14, ""))
                        span class="text-xs font-semibold" style={ "color:" (class.color) } { (class.name) }
                    } @else {
                        span class="text-xs text-(--altair-text-dim) italic" { (c.s("no-class-selected", "No class selected")) }
                    }
                    @if player.is_ready {
                        span class="flex items-center gap-1 text-xs text-(--altair-success) ml-1" {
                            (icon("Check", 12, ""))
                            (c.s("ready", "Ready!"))
                        }
                    }
                    @if !player.is_connected {
                        span class="text-xs text-(--altair-danger) ml-1" { (c.s("disconnected", "Disconnected")) }
                    }
                }
            }
            @if lobby.is_host() && !local {
                div class="flex gap-1" {
                    button type="button" data-do=(on(Msg::Transfer(player.user_id.clone()))) title=(transfer) aria-label=(transfer)
                        class="p-1.5 rounded-(--altair-radius-sm) text-(--altair-text-dim) hover:text-(--altair-warning) hover:bg-(--altair-surface-hover) transition-colors" {
                        (icon("ArrowRightLeft", 14, ""))
                    }
                    button type="button" data-do=(on(Msg::Kick(player.user_id.clone()))) title=(kick) aria-label=(kick)
                        class="p-1.5 rounded-(--altair-radius-sm) text-(--altair-text-dim) hover:text-(--altair-danger) hover:bg-(--altair-surface-hover) transition-colors" {
                        (icon("UserMinus", 16, ""))
                    }
                }
            }
        }
    }
}

fn stat_card(c: T, player: &ResultPlayer) -> Html {
    let class = data::class(&player.class_id);
    let color = slot_color(class.map_or("", |class| class.color.0), player.slot);
    let name: &str = class.map_or(player.class_id.as_str(), |class| class.name.0);
    let stat = |mark: &str, label: &str, value: String| {
        html! {
            div class="flex items-center gap-1.5 text-(--altair-text-muted)" {
                (tinted(mark, 12, "", None))
                span { (label) ":" }
                span class="font-bold text-(--altair-text)" { (value) }
            }
        }
    };
    html! {
        div data-key=(player.user_id) class="rounded-(--altair-radius-lg) border bg-(--altair-surface) p-4" style={ "border-color:" (color) "40" } {
            div class="flex items-center gap-3 mb-3" {
                div class="w-10 h-10 rounded-full flex items-center justify-center font-bold text-(--altair-hud-ink)"
                    style={ "background-color:" (color) } { (initial(&player.user_name)) }
                div {
                    div class="font-bold text-(--altair-text)" { (player.user_name) }
                    div class="text-xs" style={ "color:" (color) } { (name) " — Lv." (player.level) }
                }
                @if !player.was_alive_at_end { (icon("Skull", 16, "ml-auto text-(--altair-danger)")) }
            }
            div class="grid grid-cols-2 gap-2 text-xs" {
                (stat("Swords", c.s("kills", "Kills"), player.kills.to_string()))
                (stat("Clock", c.s("time", "Time"), clock(player.time_survived)))
                (stat("Heart", c.s("revives", "Revives"), format!("{} given / {} recv", player.revives_given, player.revives_received)))
            }
            p class="mt-3 border-t border-(--altair-border) pt-3 text-xs text-(--altair-text-dim)" {
                (c.s("coop-no-coins", "Co-op runs do not earn coins yet."))
            }
        }
    }
}
