//! The match that the HUD is tried on, what is behind it, and its animations by hand (`TestPanel.tsx`).

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::js::compare;
use tf2_hud::state::{CLASSES, Class, PLAY, State, Team};
use tf2_hud::view::Behind;
use tf2_ui::{Btn, Choice, FIELD, Float, Kind, Number, Select, Size, icon, icons, panel_head, row, t, tick, typed};

use crate::Msg as All;
use crate::core::Core;

/// Events that are listed at first, and as many more each time their end comes near.
const PART: usize = 60;
const EVENTS: &str = "test-event";

#[derive(Default)]
pub struct Test {
    typed: String,
    /// The animation events, by name, as they were when the list was opened.
    names: Vec<String>,
    picked: Option<String>,
    /// Parts that are drawn after the first.
    more: usize,
}

/// The numbers of the match, and of how it is looked at.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Of {
    Health,
    MaxHealth,
    Clip,
    Reserve,
    Metal,
    Charge,
    Meter,
    Pipes,
    Sentry,
    Progress,
    Red,
    Blue,
    Round,
    /// Of the HUD, in hundredths.
    Opacity,
    /// Of the picture over it.
    Compare,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Set(Of, String),
    Preset(usize),
    Reset,
    Class(Class),
    Weapon(String),
    Team(Team),
    Player(String),
    Event(String, bool),
    Behind(Behind),
    /// A picture was picked, or is to go.
    Shot,
    NoShot,
    /// The animations come into sight: the HUD's scripts are read.
    Near,
    List,
    Typed(String),
    More,
    Pick(Option<String>),
    First,
    Run,
    Still,
}

fn on(msg: Msg) -> String {
    act(&All::Test(msg))
}

/// The least and the most a number may be.
fn range(of: Of) -> (f64, f64) {
    match of {
        Of::Health => (0.0, 9999.0),
        Of::MaxHealth => (1.0, 9999.0),
        Of::Clip | Of::Reserve | Of::Metal => (0.0, 999.0),
        Of::Charge | Of::Meter | Of::Progress | Of::Opacity | Of::Compare => (0.0, 100.0),
        Of::Pipes => (0.0, 14.0),
        Of::Sentry => (0.0, 3.0),
        Of::Red | Of::Blue => (0.0, 99.0),
        Of::Round => (0.0, 5999.0),
    }
}

fn set(core: &mut Core, of: Of, value: f64) {
    let state = &mut core.state;
    *match of {
        Of::Health => &mut state.health,
        Of::MaxHealth => &mut state.max_health,
        Of::Clip => &mut state.ammo_clip,
        Of::Reserve => &mut state.ammo_reserve,
        Of::Metal => &mut state.metal,
        Of::Charge => &mut state.charge,
        Of::Meter => &mut state.meter,
        Of::Pipes => &mut state.pipes,
        Of::Sentry => &mut state.sentry_level,
        Of::Progress => &mut state.progress,
        Of::Red => &mut state.red_score,
        Of::Blue => &mut state.blue_score,
        Of::Round => &mut state.round_seconds,
        Of::Opacity => return core.view.hud_opacity = value / 100.0,
        Of::Compare => return core.view.compare_opacity = value / 100.0,
    } = value;
}

fn number(of: Of, label: &str, value: f64, class: &str) -> Html {
    let (least, most) = range(of);
    let input = on(Msg::Set(of, "$value".into()));
    Number { label, value, least, most, step: 1.0, input: &input, class }.html()
}

/// A row that is a slider alone.
fn slider(of: Of, label: &str, value: f64) -> Html {
    let (least, most) = range(of);
    let input = on(Msg::Set(of, "$value".into()));
    row(label, Number { label, value, least, most, step: 1.0, input: &input, class: "w-32" }.slider())
}

/// A row that is a list to choose from.
fn select(core: &Core, id: &str, label: &str, class: &str, choices: Vec<Choice>) -> Html {
    let select = Select {
        id,
        label,
        open: core.menu.as_deref() == Some(id),
        toggle: act(&All::Menu(id.to_owned())),
        close: act(&All::Close),
        choices,
        class,
        off: false,
    };
    row(label, select.html())
}

fn choice(label: &str, on_it: bool, msg: Msg) -> Choice<'_> {
    Choice { label, pick: on(msg), on: on_it, group: "" }
}

/// The class's name as the menu writes it. It is a name of the game, the same in every language here.
fn class_name(class: Class) -> &'static str {
    match class {
        Class::Scout => "Scout",
        Class::Soldier => "Soldier",
        Class::Pyro => "Pyro",
        Class::Demoman => "Demoman",
        Class::Heavy => "Heavy",
        Class::Engineer => "Engineer",
        Class::Medic => "Medic",
        Class::Sniper => "Sniper",
        Class::Spy => "Spy",
    }
}

impl Test {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Set(of, text) => {
                let (least, most) = range(of);
                if let Some(value) = typed(&text, least, most) {
                    set(core, of, value);
                }
            }
            Msg::Preset(at) => {
                if let Some(preset) = PLAY.presets.get(at) {
                    core.state = std::mem::take(&mut core.state).with(&preset.patch);
                }
            }
            Msg::Reset => core.state = State::default(),
            Msg::Class(class) => {
                core.menu = None;
                let health = class.stats().health;
                let state = &mut core.state;
                (state.player_class, state.max_health, state.health) = (class, health, health);
                state.weapon = "auto".into();
            }
            Msg::Weapon(weapon) => (core.state.weapon, core.menu) = (weapon, None),
            Msg::Team(team) => (core.state.team, core.menu) = (team, None),
            Msg::Player(name) => core.state.player_name = name,
            Msg::Event(id, on) => {
                let events = &mut core.state.events;
                events.retain(|had| *had != id);
                if on {
                    events.push(id);
                }
            }
            Msg::Behind(behind) => (core.view.backdrop, core.menu) = (behind, None),
            Msg::Shot => cx.command("assets:shot", &()),
            Msg::NoShot => {
                if let Some(old) = core.view.backdrop_image.take() {
                    cx.command("assets:forget", &old);
                }
                (core.view.backdrop, core.view.compare_opacity) = (Behind::Auto, 0.0);
            }
            Msg::Near => core.animate = true,
            Msg::List => {
                let opens = core.menu.as_deref() != Some(EVENTS);
                core.menu = opens.then(|| EVENTS.to_owned());
                if opens {
                    (self.typed, self.more) = (String::new(), 0);
                    self.names = core.controller().script().events().iter().map(|event| event.name.clone()).collect();
                    kit::js::sort_by(&mut self.names, |a, b| compare(a, b, false));
                }
            }
            Msg::Typed(text) => (self.typed, self.more) = (text, 0),
            Msg::More => self.more += 1,
            Msg::Pick(name) => (self.picked, core.menu) = (name, None),
            Msg::First => {
                if !self.typed.trim().is_empty() {
                    let Some(first) = self.found().first().map(|name| (*name).clone()) else { return };
                    self.picked = Some(first);
                }
                core.menu = None;
            }
            Msg::Run => {
                if let Some(name) = &self.picked {
                    core.animate(name, cx.now);
                }
            }
            Msg::Still => core.stop_animation(None),
        }
    }

    /// The picture that was picked has an address now.
    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        if name == "shot"
            && let Some(url) = kit::json::read::<String>(data)
        {
            if let Some(old) = core.view.backdrop_image.replace(url) {
                cx.command("assets:forget", &old);
            }
            core.view.backdrop = Behind::Image;
        }
    }

    fn found(&self) -> Vec<&String> {
        let typed = self.typed.trim().to_lowercase();
        self.names.iter().filter(|name| name.to_lowercase().contains(&typed)).collect()
    }

    fn animations(&self, core: &Core) -> Html {
        let t = t();
        let is_there = !core.controller().script().events().is_empty();
        let is_open = core.menu.as_deref() == Some(EVENTS);
        let label = t.s("animation-event", "Animation event");
        let none = t.s("animation-none", "Pick an event");
        html! {
            div class="space-y-1.5 pt-2" data-key="animations" data-seen=(on(Msg::Near)) {
                h3 class="tf2hud-panel-head" { (t.s("animations", "Animations")) }
                p class="text-[11px] text-app-text-dim" {
                    (if is_there { t.s("animations-hint", "Run an event from hudanimations to see it play on the preview.") } else { t.s("animations-loading", "Loading the HUD’s animations…") })
                }
                button type="button" id=(EVENTS) aria-haspopup="listbox" aria-expanded=(if is_open { "true" } else { "false" }) data-menu-button
                    aria-label={ (label) ": " (self.picked.as_deref().unwrap_or(none)) } data-do=(on(Msg::List))
                    class={ (FIELD) "flex h-8 w-full items-center justify-between gap-2 text-start" } {
                    span class=(if self.picked.is_some() { "truncate" } else { "truncate text-app-text-dim" }) { (self.picked.as_deref().unwrap_or(none)) }
                    (icon(icons::CHEVRON_DOWN, "size-3.5 shrink-0 text-app-text-dim"))
                }
                @if is_open { (self.events(label, none)) }
                div class="flex gap-1.5" {
                    (Btn { text: t.s("animation-run", "Run"), press: on(Msg::Run), off: self.picked.is_none() || !is_there, ..Btn::default() }.html())
                    (Btn { kind: Kind::Ghost, text: t.s("animation-reset", "Reset"), press: on(Msg::Still), ..Btn::default() }.html())
                }
            }
        }
    }

    fn events(&self, label: &str, none: &str) -> Html {
        let hint = t().s("animation-search-events", "Search events");
        let found = self.found();
        let shown = (self.more + 1) * PART;
        let line = |name: Option<&String>, words: &str| {
            let is_on = self.picked.as_ref() == name;
            html! {
                button type="button" role="option" tabindex="-1" aria-selected=(if is_on { "true" } else { "false" }) data-key=(words)
                    data-do=(on(Msg::Pick(name.cloned())))
                    class={ "flex w-full items-center gap-2 rounded-app-sm px-2 py-1.5 text-start text-xs hover:bg-app-surface-hover focus-visible:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:text-sm" (if name.is_none() { " text-app-text-dim" } else { "" }) } {
                    span class="min-w-0 flex-1 truncate" { (words) }
                    @if is_on { (icon(icons::CHECK, "size-3.5 shrink-0 text-app-accent-text")) }
                }
            }
        };
        Float { beside: EVENTS, label, width: 300, close: &act(&All::Close), class: "p-2" }.html(html! {
            div data-menu {
                div class="relative mb-2" {
                    (icon(icons::SEARCH, "pointer-events-none absolute start-2 top-1/2 size-3.5 -translate-y-1/2 text-app-text-dim"))
                    input type="search" value=(self.typed) placeholder=(hint) aria-label=(hint) data-input=(on(Msg::Typed("$value".into()))) data-enter=(on(Msg::First))
                        class="h-8 w-full min-w-0 rounded-app-sm border border-app-border-bright bg-app-bg ps-7 pe-2 text-xs text-app-text placeholder:text-app-text-dim focus-visible:border-app-accent pointer-coarse:h-11 pointer-coarse:text-base";
                }
                div role="listbox" aria-label=(label) class="max-h-64 overflow-y-auto overscroll-contain" {
                    @if self.typed.trim().is_empty() { (line(None, none)) }
                    @for name in found.iter().take(shown) { (line(Some(name), name)) }
                    @if shown < found.len() { div data-key={ "more-" (shown) } data-seen=(on(Msg::More)) class="h-px" {} }
                    @if found.is_empty() && !self.typed.trim().is_empty() { p class="px-2 py-3 text-center text-xs text-app-text-dim" { "—" } }
                }
            }
        })
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let (state, view) = (&core.state, &core.view);
        let class = state.player_class;
        let weapon = if state.weapon == "auto" { class.stats().weapon.0 } else { &state.weapon };
        let weapons = PLAY
            .weapons
            .iter()
            .filter(|weapon| matches!(weapon.class_id.0, "any") || weapon.class_id.0 == class.word());
        let shot = view.backdrop_image.is_some();
        let behind = [
            (Behind::Auto, t.s("bd-auto", "Automatic")),
            (Behind::Checker, t.s("bd-checker", "Checkerboard")),
            (Behind::Game, t.s("bd-game", "Arena")),
            (Behind::Menu, t.s("bd-menu", "Menu")),
            (Behind::Image, t.s("bd-image", "My screenshot")),
        ];
        let behind = behind.into_iter().filter(|(behind, _)| shot || *behind != Behind::Image);
        let hundredths = |of: f64| f64::from(kit::js::round(of * 100.0));
        // A field whose row says its name.
        let alone = |of, label, value| row(label, number(of, label, value, "w-20"));
        let player = t.s("player-name", "Player name");
        html! {
            section class="flex h-full min-h-0 flex-col" aria-label=(t.s("test-state", "Test state")) {
                (panel_head(t.s("test-state", "Test state"), html! {
                    (Btn { kind: Kind::Ghost, size: Size::Xs, icon: Some(icons::ROTATE_CCW), text: t.s("reset", "Reset"), press: on(Msg::Reset), ..Btn::default() }.html())
                }))
                div class="min-h-0 flex-1 space-y-1 overflow-y-auto px-3 py-2" {
                    div class="mb-2 flex flex-wrap gap-1" {
                        @for (at, preset) in PLAY.presets.iter().enumerate() {
                            (Btn { size: Size::Xs, text: &preset.label, press: on(Msg::Preset(at)), ..Btn::default() }.html())
                        }
                    }
                    (select(core, "test-class", t.s("class", "Class"), "h-8 w-32",
                        CLASSES.iter().map(|one| choice(class_name(*one), *one == class, Msg::Class(*one))).collect()))
                    (select(core, "test-weapon", t.s("weapon", "Weapon"), "h-8 w-44",
                        weapons.map(|one| choice(&one.label, one.id.0 == weapon, Msg::Weapon(one.id.0.to_owned()))).collect()))
                    (select(core, "test-team", t.s("team", "Team"), "h-8 w-32",
                        [(Team::Red, "RED"), (Team::Blue, "BLU")].map(|(team, label)| choice(label, state.team == team, Msg::Team(team))).into()))
                    (row(t.s("health", "Health"), html! {
                        (number(Of::Health, t.s("health", "Health"), state.health, "w-20"))
                        span class="text-xs text-app-text-dim" { "/" }
                        (number(Of::MaxHealth, t.s("max-health", "Max health"), state.max_health, "w-20"))
                    }))
                    (row(t.s("ammo", "Ammo (clip / reserve)"), html! {
                        (number(Of::Clip, t.s("ammo-clip", "Clip"), state.ammo_clip, "w-20"))
                        (number(Of::Reserve, t.s("ammo-reserve", "Reserve"), state.ammo_reserve, "w-20"))
                    }))
                    (alone(Of::Metal, t.s("metal", "Metal"), state.metal))
                    (slider(Of::Charge, t.s("charge", "Charge %"), state.charge))
                    (slider(Of::Meter, t.s("meter", "Weapon meter %"), state.meter))
                    (alone(Of::Pipes, t.s("pipes", "Active stickies"), state.pipes))
                    (alone(Of::Sentry, t.s("sentry", "Sentry level (0 = none)"), state.sentry_level))
                    (slider(Of::Progress, t.s("progress", "Progress bars %"), state.progress))
                    (row(t.s("score", "Score (RED – BLU)"), html! {
                        (number(Of::Red, "RED", state.red_score, "w-16"))
                        (number(Of::Blue, "BLU", state.blue_score, "w-16"))
                    }))
                    (alone(Of::Round, t.s("round-time", "Round time (s)"), state.round_seconds))
                    (row(player, html! {
                        input value=(state.player_name) maxlength="32" aria-label=(player) data-input=(on(Msg::Player("$value".into()))) class={ (FIELD) "h-8 w-32" };
                    }))

                    h3 class="tf2hud-panel-head pt-3" { (t.s("events", "On-screen events")) }
                    @for event in PLAY.events.iter().chain(&PLAY.situations) {
                        @let is_on = state.events.iter().any(|id| id == event.id.0);
                        label class="flex items-center justify-between gap-3 py-0.5 text-xs pointer-coarse:min-h-11" {
                            span class="text-app-text-muted" { (event.label) }
                            (tick(&event.label, is_on, &on(Msg::Event(event.id.0.to_owned(), !is_on))))
                        }
                    }

                    h3 class="tf2hud-panel-head pt-3" { (t.s("backdrop", "Backdrop")) }
                    (select(core, "test-behind", t.s("backdrop-style", "Behind the HUD"), "h-8 w-36",
                        behind.map(|(behind, label)| choice(label, view.backdrop == behind, Msg::Behind(behind))).collect()))
                    div class="flex items-center gap-2" {
                        (Btn { size: Size::Xs, icon: Some(icons::IMAGE_UP), text: t.s("upload-screenshot", "Use a screenshot"), picks: Some("test-shot"), ..Btn::default() }.html())
                        @if shot {
                            (Btn { kind: Kind::Ghost, size: Size::Xs, icon: Some(icons::X), text: t.s("remove", "Remove"), press: on(Msg::NoShot), ..Btn::default() }.html())
                        }
                        input id="test-shot" type="file" accept="image/png,image/jpeg,image/webp" class="sr-only" tabindex="-1" aria-hidden="true" data-files=(on(Msg::Shot));
                    }
                    (slider(Of::Opacity, t.s("hud-opacity", "HUD opacity"), hundredths(view.hud_opacity)))
                    @if shot { (slider(Of::Compare, t.s("compare", "Overlay screenshot"), hundredths(view.compare_opacity))) }
                    (self.animations(core))
                }
            }
        }
    }
}
