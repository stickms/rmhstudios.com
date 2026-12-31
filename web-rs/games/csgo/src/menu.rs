//! CS:GO's main menu in the shape of its Panorama UI (`components/csgo-game/CsMainMenu.tsx`), and the loading screen
//! (`CsLoadingScreen.tsx`): the game's own movie, screenshot, icons and type where they are published, over a drawn
//! Dust II.

use kit::{Html, act, html};
use serde::{Deserialize, Serialize};
use source_play::{Game, files};
use source_shell::Loading;
use tf2_client::menus::source::Index;
use tf2_net::hub::RoomEntry;

use crate::{ART, Csgo, Msg, t};

pub const MAP: &str = "de_dust2";
pub const MAP_TITLE: &str = "Dust II";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    De,
    Dm,
}

impl Mode {
    pub fn word(self) -> &'static str {
        if self == Self::Dm { "dm" } else { "de" }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::De => t().s("cs_mode_de", "Bomb defusal"),
            Self::Dm => t().s("cs_mode_dm", "Deathmatch"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    #[default]
    Offline,
    Host,
    Browse,
}

impl How {
    fn label(self) -> &'static str {
        match self {
            Self::Offline => t().s("cs_offline", "Practice against bots"),
            Self::Host => t().s("cs_host", "Host a game"),
            Self::Browse => t().s("cs_rooms", "Games to join"),
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Offline => "Bot",
            Self::Host => "Server",
            Self::Browse => "Globe",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Play,
    Settings,
}

pub const LEVELS: [&str; 4] = ["easy", "normal", "hard", "expert"];

fn level_name(level: usize) -> &'static str {
    let t = t();
    match level {
        0 => t.s("play_difficulty_easy", "Easy"),
        2 => t.s("play_difficulty_hard", "Hard"),
        3 => t.s("play_difficulty_expert", "Expert"),
        _ => t.s("play_difficulty_normal", "Normal"),
    }
}

/// The rooms that players host, as the hub last said.
#[derive(Default)]
pub struct Rooms {
    /// None before it has said anything.
    pub list: Option<Vec<RoomEntry>>,
    /// Codes that came after the first list: they fade in.
    pub fresh: Vec<String>,
    pub code: String,
}

pub struct Menu {
    pub panel: Option<Panel>,
    pub mode: Mode,
    pub how: How,
    pub level: usize,
    pub rooms: Rooms,
    /// What is published of the game's own menu.
    pub index: Option<Index>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            panel: Some(Panel::Play),
            mode: Mode::De,
            how: How::Offline,
            level: 1,
            rooms: Rooms::default(),
            index: None,
        }
    }
}

pub fn icon(id: &str, class: &str) -> Html {
    let shape = ART.icons.iter().find(|icon| &*icon.id == id).map_or("", |icon| icon.shape.0);
    html! {
        svg class=(class) viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (Html::from_already_escaped_const(shape)) }
    }
}

fn published(file: &str) -> Option<String> {
    files::url(Game::Csgo, &["menu/", file].concat())
}

fn has_code(code: &str) -> bool {
    // The hub's codes: six letters and digits that are not taken for one another.
    code.len() == 6 && code.bytes().all(|b| matches!(b, b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'2'..=b'9'))
}

/// A code as it is typed or as a link has it.
pub fn code(text: &str) -> Option<String> {
    let code = text.trim().to_uppercase();
    has_code(&code).then_some(code)
}

impl Menu {
    /// The largest picture of the map, else the one the game starts with.
    fn screenshot(&self) -> Option<String> {
        let images = &self.index.as_ref()?.images.0;
        let large = ["screenshots/1080p/", MAP].concat();
        let find = |is: &dyn Fn(&str) -> bool| images.iter().find(|(path, _)| is(path)).map(|(_, file)| file);
        let file = find(&|path| path.contains(&large))
            .or_else(|| find(&|path| path.contains("screenshots/") && path.contains(MAP)))
            .or_else(|| find(&|path| path.ends_with("backgrounds/startup.png")))?;
        published(file)
    }

    /// Panorama's own icon, the first that is published, else `otherwise`.
    fn own_icon(&self, names: &[&str], otherwise: &str) -> Html {
        let icons = self.index.as_ref().map(|index| &index.icons);
        let find = |name: &&str| {
            let end = ["/icons/ui/", name, ".svg"].concat();
            icons?.iter().find(|(path, _)| path.ends_with(&end)).and_then(|(_, file)| published(file))
        };
        match names.iter().find_map(find) {
            Some(src) => html! { img class="pano-icon" src=(src) alt="" aria-hidden="true"; },
            None => icon(otherwise, "size-6"),
        }
    }

    /// Stratum2 and its cuts, by the names of their files (`stratum2-bold.ttf`).
    fn faces(&self) -> String {
        let mut out = String::new();
        for (path, file) in self.index.iter().flat_map(|index| &index.fonts.0) {
            let Some(src) = published(file) else { continue };
            let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem);
            let has = |word: &str| stem.contains(word);
            let family = if has("stratum") { "Stratum2" } else { stem.split(['-', '_']).next().unwrap_or(stem) };
            if !family.bytes().all(|b| b.is_ascii_alphanumeric()) {
                continue;
            }
            let weight = if has("black") || has("heavy") {
                "900"
            } else if has("bold") {
                "700"
            } else if has("medium") {
                "500"
            } else if has("light") {
                "300"
            } else {
                "400"
            };
            let style = if has("italic") { "italic" } else { "normal" };
            for part in [
                "@font-face{font-family:'",
                family,
                "';src:url(",
                &src,
                ");font-weight:",
                weight,
                ";font-style:",
                style,
                ";font-display:swap}",
            ] {
                out.push_str(part);
            }
        }
        out
    }

    fn backdrop(&self, movie: bool) -> Html {
        let shot = self.screenshot();
        let video = self.index.as_ref().and_then(|index| published(&index.video.as_ref()?.file)).filter(|_| movie);
        html! {
            (Html::from_already_escaped_const(ART.scene.0))
            @if let Some(video) = video {
                video class="pano-bg" data-key="video" src=(video) autoplay muted loop playsinline aria-hidden="true" poster=[shot] {}
            } @else if let Some(shot) = shot {
                img class={ "pano-bg" (if movie { " pano-bg-still" } else { "" }) } data-key="shot" src=(shot) alt="" aria-hidden="true";
            }
        }
    }
}

fn side(name: &str, on: bool, press: &Msg, picture: Html) -> Html {
    html! {
        button type="button" class={ "pano-side-btn" (if on { " pano-side-btn-on" } else { "" }) } aria-pressed=(is(on))
            data-do=(act(press)) title=(name) {
            (picture)
            span class="pano-side-label" { (name) }
        }
    }
}

fn close(press: &Msg) -> Html {
    html! {
        button type="button" class="pano-close" data-do=(act(press)) aria-label=(t().s("close", "Close")) { (icon("X", "size-5")) }
    }
}

fn sign_in() -> Html {
    html! {
        a href="/login?callbackURL=%2Fcsgo" class="pano-signin" {
            (icon("LogIn", "size-4"))
            (t().s("mp_sign_in", "Sign in to play online"))
        }
    }
}

fn is(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

impl Csgo {
    pub fn menu_view(&self) -> Html {
        let (t, menu) = (t(), &self.menu);
        let faces = menu.faces();
        html! {
            @if !faces.is_empty() { style { (Html::from_already_escaped(faces)) } }
            div class="pano-root" {
                (menu.backdrop(true))
                div class="pano-shade" aria-hidden="true" {}
                nav class="pano-sidebar" aria-label=(t.s("play_menu", "Main menu")) {
                    span class="pano-mark" aria-hidden="true" { (icon("Crosshair", "size-7")) }
                    (side(t.s("cs_play", "Play"), menu.panel == Some(Panel::Play), &Msg::Panel(Panel::Play),
                        menu.own_icon(&["play", "play_filled"], "Play")))
                    (side(t.s("settings", "Options"), menu.panel == Some(Panel::Settings), &Msg::Panel(Panel::Settings),
                        menu.own_icon(&["settings", "gear"], "Settings")))
                    span class="pano-sidebar-gap" {}
                    a href="/games" class="pano-side-btn" title=(t.s("menu_quit", "Quit")) {
                        (menu.own_icon(&["power", "quit", "exit"], "Power"))
                        span class="pano-side-label" { (t.s("menu_quit", "Quit")) }
                    }
                }
                div class="pano-stage" {
                    header class="pano-masthead" {
                        h1 { img src=(ART.logo) alt=(t.s("csgo_title", "Counter-Strike: Global Offensive")); }
                    }
                    @match menu.panel {
                        Some(Panel::Play) => { (self.play_panel()) }
                        Some(Panel::Settings) => {
                            section class="pano-panel pano-settings" data-key="settings" aria-label=(t.s("settings", "Options")) {
                                header class="pano-panel-head" {
                                    h2 class="pano-panel-title" { (t.s("settings", "Options")) }
                                    (close(&Msg::Panel(Panel::Settings)))
                                }
                                div class="pano-skin" { (self.shell.options_view(source_shell::say::<Msg>)) }
                            }
                        }
                        None => {}
                    }
                }
            }
        }
    }

    fn play_panel(&self) -> Html {
        let (t, menu) = (t(), &self.menu);
        let can_go = menu.how == How::Offline || self.member;
        html! {
            section class="pano-panel pano-play" data-key="play" aria-label=(t.s("cs_play", "Play")) {
                header class="pano-panel-head" {
                    div class="pano-modes" role="radiogroup" aria-label=(t.s("cs_mode", "Mode")) {
                        @for mode in [Mode::De, Mode::Dm] {
                            button type="button" role="radio" aria-checked=(is(mode == menu.mode)) class="pano-mode" data-do=(act(&Msg::Mode(mode))) { (mode.label()) }
                        }
                    }
                    (close(&Msg::Panel(Panel::Play)))
                }
                div class="pano-how" role="radiogroup" aria-label=(t.s("cs_how", "How to play")) {
                    @for how in [How::Offline, How::Host, How::Browse] {
                        button type="button" role="radio" aria-checked=(is(how == menu.how)) class="pano-how-item" data-do=(act(&Msg::How(how))) {
                            (icon(how.icon(), "size-4"))
                            (how.label())
                        }
                    }
                }
                @if menu.how == How::Browse { (self.rooms()) } @else {
                    (self.map_tile())
                    footer class="pano-go-row" data-key="go" {
                        p class="pano-go-summary" {
                            span { (menu.how.label()) }
                            span { (menu.mode.label()) }
                            span { (MAP_TITLE) }
                        }
                        button type="button" class="pano-go" disabled[!can_go] data-do=(act(&Msg::Go)) {
                            span class="contents [&>svg]:fill-current" { (icon("Play", "size-5")) }
                            (t.s("cs_go", "Go"))
                        }
                    }
                }
            }
        }
    }

    fn map_tile(&self) -> Html {
        let (t, menu) = (t(), &self.menu);
        html! {
            div class="pano-maps" data-key="maps" {
                div class="pano-map" aria-current="true" {
                    @if let Some(shot) = menu.screenshot() { img src=(shot) alt="" aria-hidden="true"; }
                    @else { span class="pano-map-blank" aria-hidden="true" {} }
                    span class="pano-map-tag" aria-hidden="true" { (menu.mode.label()) }
                    span class="pano-map-check" aria-hidden="true" { (icon("Check", "size-4")) }
                    span class="pano-map-name" { (MAP_TITLE) }
                }
                div class="pano-play-side" {
                    @if menu.how == How::Host {
                        p class="pano-note" {
                            (t.s("cs_host_body", "The match runs in your browser and friends connect to you directly. Bots fill the empty seats."))
                        }
                    }
                    label class="pano-field" {
                        span { (t.s("play_difficulty", "Difficulty")) }
                        select data-change=(act(&Msg::Level("$value".into()))) {
                            @for (at, word) in LEVELS.iter().enumerate() {
                                option value=(word) selected[at == menu.level] { (level_name(at)) }
                            }
                        }
                    }
                    @if menu.how == How::Host && !self.member { (sign_in()) }
                }
            }
        }
    }

    /// The rooms that players host, and joining by a code.
    fn rooms(&self) -> Html {
        let (t, rooms) = (t(), &self.menu.rooms);
        let known = code(&rooms.code).is_some();
        html! {
            div class="pano-rooms" data-key="rooms" {
                div class="pano-rooms-head" {
                    span { (t.s("cs_rooms", "Games to join")) }
                    button type="button" class="pano-link" data-do=(act(&Msg::Refresh)) {
                        (icon("RefreshCw", "size-4"))
                        (t.s("play_refresh", "Refresh"))
                    }
                }
                @match &rooms.list {
                    None => { p class="pano-note" data-key="wait" { (t.s("play_status_connecting", "Connecting…")) } }
                    Some(list) if list.is_empty() => {
                        p class="pano-note arrive" data-key="none" {
                            (t.s("cs_rooms_empty", "Nobody is hosting right now. Host a game, or practise offline."))
                        }
                    }
                    Some(list) => {
                        ul class="pano-room-list arrive" data-key="list" {
                            @for room in list { (self.room(room)) }
                        }
                    }
                }
                form class="pano-code" data-submit=(act(&Msg::Enter)) {
                    label class="pano-field" {
                        span { (t.s("play_code", "Join by code")) }
                        input value=(rooms.code) maxlength="6" autocapitalize="characters" spellcheck="false"
                            placeholder=(t.s("play_code_placeholder", "ABC234")) data-input=(act(&Msg::Code("$value".into())));
                    }
                    @if self.member {
                        button type="submit" class="pano-button" disabled[!known] {
                            (icon("KeyRound", "size-4"))
                            (t.s("play_join", "Join"))
                        }
                    } @else { (sign_in()) }
                }
            }
        }
    }

    fn room(&self, room: &RoomEntry) -> Html {
        let t = t();
        let fresh = self.menu.rooms.fresh.contains(&room.code);
        let mode = if room.mode == "dm" { Mode::Dm } else { Mode::De };
        html! {
            li data-key=(room.code) class={ "pano-room" (if fresh { " arrive" } else { "" }) } {
                span class="pano-room-name" {
                    span { (if room.name.is_empty() { &room.code } else { &room.name }) }
                    small {
                        (mode.label()) " · "
                        (t.with("play_room_players", "{{n}}/{{max}}", &[("n", &room.players), ("max", &room.max_players)]))
                        @if let Some(host) = room.host.as_ref().filter(|host| !host.is_empty()) {
                            " · " (t.with("browser_hosted_by_name", "Hosted by {{name}}", &[("name", host)]))
                        }
                    }
                }
                @if self.member {
                    button type="button" class="pano-button" disabled[room.players >= room.max_players] data-do=(act(&Msg::Join(room.code.clone()))) {
                        (t.s("play_join", "Join"))
                    }
                }
            }
        }
    }

    pub fn loading_view(&self, load: &Loading) -> Html {
        let t = t();
        let done = (load.share * 100.0).round() as i32;
        html! {
            div class="pano-root pano-load" {
                (self.menu.backdrop(false))
                div class="pano-load-shade" aria-hidden="true" {}
                div class="pano-load-info" {
                    p class="pano-load-mode" { (self.mode_label()) }
                    h2 class="pano-load-map" { (MAP_TITLE) }
                }
                img class="pano-load-logo" src=(ART.logo) alt="" aria-hidden="true";
                div class="pano-load-foot" {
                    div class="pano-load-row" {
                        span class="pano-load-label" {
                            (t.s("play_loading", "Loading"))
                            @if !load.stage.is_empty() { span class="pano-load-stage" { " · " (load.stage) } }
                        }
                        button type="button" class="pano-link" data-do=(source_shell::say::<Msg>(source_shell::Msg::Leave)) {
                            (t.s("play_cancel", "Cancel"))
                        }
                    }
                    span class="pano-load-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=(done) aria-valuetext=(load.stage) {
                        span style={ "width:" (done) "%" } {}
                    }
                }
            }
        }
    }
}

impl Rooms {
    /// Another list from the hub. What was not in the last one is new, unless that one had nothing.
    pub fn take(&mut self, list: Vec<RoomEntry>) {
        let list: Vec<RoomEntry> = list.into_iter().filter(|room| room.game == "csgo").collect();
        let had = self.list.take().unwrap_or_default();
        self.fresh.retain(|code| list.iter().any(|room| room.code == *code));
        if !had.is_empty() {
            for room in &list {
                if !had.iter().any(|old| old.code == room.code) && !self.fresh.contains(&room.code) {
                    self.fresh.push(room.code.clone());
                }
            }
        }
        self.list = Some(list);
    }
}
