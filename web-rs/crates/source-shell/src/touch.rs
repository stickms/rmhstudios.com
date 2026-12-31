//! The controls on a touch screen (`components/tf2-game/touch/TouchOverlay.tsx`): a stick that stands where the left
//! thumb comes down, the view drawn along by the right one, and buttons. All of it writes into the game's [`Input`].
//! TF2's scoreboard button is not here.

use kit::cx::Finger;
use kit::js::short;
use kit::{Html, html};
use source_play::{Action, HudState, Input};
use source_sim::constants::{TF_CLASS_ENGINEER, TF_CLASS_SPY};
use tf2_client::Game;
use tf2_client::input::{STICK_RADIUS, Source, Vec2, drag_look, knob, stick_origin, stick_vector};
use tf2_client::settings::Settings;
use tf2_ui::icons;

use crate::hud::Screen;
use crate::{Msg, To, art, t};

#[derive(Clone, Copy)]
enum Face {
    Icon(&'static str),
    Crosshair,
    Reload,
    Next,
    Alt,
    /// Words of the button's own.
    Word,
}

/// From which corner, and how far from its two edges.
#[derive(Clone, Copy)]
enum At {
    Right(u32, u32),
    Left(u32, u32),
}

struct Button {
    id: &'static str,
    face: Face,
    does: Action,
    at: At,
    size: u32,
    tone: Option<&'static str>,
    /// Drawn along it turns the view too.
    look: bool,
}

const fn button(id: &'static str, face: Face, does: Action, at: At, size: u32) -> Button {
    Button { id, face, does, at, size, tone: None, look: false }
}

const PORTAL: [Button; 2] = [
    Button {
        tone: Some("blue"),
        look: true,
        ..button("blue", Face::Crosshair, Action::Attack, At::Right(24, 120), 76)
    },
    Button {
        tone: Some("orange"),
        look: true,
        ..button("orange", Face::Crosshair, Action::Attack2, At::Right(112, 160), 64)
    },
];
const GUNS: [Button; 5] = [
    Button { look: true, ..button("fire", Face::Crosshair, Action::Attack, At::Right(24, 120), 76) },
    button("alt", Face::Alt, Action::Attack2, At::Right(112, 168), 58),
    button("reload", Face::Reload, Action::Reload, At::Right(184, 36), 48),
    button("next", Face::Next, Action::InvNext, At::Right(184, 160), 46),
    button("prev", Face::Icon("ChevronLeft"), Action::InvPrev, At::Right(240, 130), 46),
];
const ALL: [Button; 3] = [
    button("jump", Face::Icon("ArrowBigUp"), Action::Jump, At::Right(24, 28), 66),
    button("duck", Face::Icon("ArrowBigDown"), Action::Duck, At::Right(104, 28), 58),
    button("use", Face::Icon("Hand"), Action::Use, At::Right(184, 98), 50),
];
const SUIT: [Button; 2] = [
    button("sprint", Face::Icon("Zap"), Action::Speed, At::Left(28, 200), 50),
    button("flashlight", Face::Icon("Flashlight"), Action::Flashlight, At::Left(90, 203), 44),
];

const MEDIC: Button = button("medic", Face::Word, Action::Medic, At::Right(184, 98), 46);
// An Engineer's PDAs and a Spy's kit are the fourth and fifth weapons.
const BUILD: [Button; 2] = [
    button("build", Face::Word, Action::Slot4, At::Left(28, 200), 50),
    button("destroy", Face::Word, Action::Slot5, At::Left(90, 203), 44),
];
const DISGUISE: Button = button("disguise", Face::Icon("VenetianMask"), Action::Slot4, At::Left(28, 200), 50);
/// In the row with the menu's button.
const TALK: [(&str, Action, &str); 2] =
    [("chat", Action::Say, "MessageSquare"), ("voice", Action::VoiceMenu1, "Megaphone")];

/// TF2 has no use button; its class says which others.
fn of_class(state: &HudState) -> impl Iterator<Item = &'static Button> {
    let class = state.local.as_ref().filter(|_| state.game == Game::Tf2).map(|local| local.cls);
    let medic = class.map(|_| &MEDIC);
    let build: &[Button] = if class == Some(TF_CLASS_ENGINEER) { &BUILD } else { &[] };
    medic.into_iter().chain(build).chain((class == Some(TF_CLASS_SPY)).then_some(&DISGUISE))
}

fn buttons(game: Game) -> impl Iterator<Item = &'static Button> {
    let guns: &[Button] = if game == Game::Portal { &PORTAL } else { &GUNS };
    let suit: &[Button] = if game == Game::Hl2 { &SUIT } else { &[] };
    guns.iter().chain(&ALL).chain(suit).filter(move |button| game != Game::Tf2 || button.id != "use")
}

fn name(id: &str) -> &'static str {
    let t = t();
    match id {
        "blue" => t.s("touch_blue", "Fire blue portal"),
        "orange" => t.s("touch_orange", "Fire orange portal"),
        "fire" => t.s("touch_fire", "Fire"),
        "alt" => t.s("touch_alt", "Alt-fire"),
        "reload" => t.s("touch_reload", "Reload"),
        "next" => t.s("touch_next", "Next weapon"),
        "prev" => t.s("touch_prev", "Previous weapon"),
        "jump" => t.s("touch_jump", "Jump"),
        "duck" => t.s("touch_duck", "Crouch"),
        "use" => t.s("touch_use", "Use"),
        "sprint" => t.s("touch_sprint", "Sprint"),
        "medic" => t.s("touch_medic", "Call for a Medic"),
        "build" => t.s("touch_build", "Build"),
        "destroy" => t.s("touch_destroy", "Destroy"),
        "disguise" => t.s("touch_disguise", "Disguise"),
        "chat" => t.s("touch_chat", "Chat"),
        "voice" => t.s("touch_voice", "Voice commands"),
        _ => t.s("touch_flashlight", "Flashlight"),
    }
}

/// A slot's action, from 1.
fn slot(n: i32) -> Action {
    [Action::Slot1, Action::Slot2, Action::Slot3][(n - 1).clamp(0, 2) as usize]
}

/// The fingers on the controls.
#[derive(Default)]
pub struct Fingers {
    /// Where the stick stands in its part of the screen, and its knob from there.
    stick: Option<(i32, Vec2, Vec2)>,
    /// Those that turn the view, and where each was last.
    looks: Vec<(i32, (f64, f64))>,
    pressed: Vec<(i32, String)>,
}

/// What a press asks of the page.
#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// A button went down: it is felt.
    Pressed,
    /// The same, for something that is asked for once: the page may hear it.
    Asked(Action),
    Menu,
}

impl Fingers {
    /// A finger came down on a control, or was lifted.
    pub fn touch(&mut self, on: &str, id: i32, up: bool, game: Game, input: &mut Input) -> Then {
        if up {
            self.looks.retain(|(held, _)| *held != id);
            if self.stick.is_some_and(|(held, ..)| held == id) {
                self.stick = None;
                input.analog[Source::Touch as usize] = Vec2::default();
            }
            if let Some(at) = self.pressed.iter().position(|(held, _)| *held == id) {
                self.pressed.remove(at);
                if let Some(button) = buttons(game).find(|button| button.id == on)
                    && button.does.is_held()
                {
                    input.hold(Source::Touch, button.does, false);
                }
            }
            return Then::Nothing;
        }
        // The two halves follow a finger from the next frame on.
        if matches!(on, "move" | "look") {
            return Then::Nothing;
        }
        self.pressed.push((id, on.to_owned()));
        if on == "menu" {
            return Then::Menu;
        }
        let of_tf2 = || {
            let talk = TALK.iter().find(|(id, ..)| *id == on).map(|(_, does, _)| *does);
            talk.or_else(|| BUILD.iter().chain([&MEDIC, &DISGUISE]).find(|b| b.id == on).map(|b| b.does))
        };
        let does = if let Some(n) = on.strip_prefix("slot").and_then(|n| n.parse().ok()) {
            slot(n)
        } else if let Some(button) = buttons(game).find(|button| button.id == on) {
            button.does
        } else if let Some(does) = of_tf2().filter(|_| game == Game::Tf2) {
            does
        } else {
            return Then::Pressed;
        };
        if does.is_held() {
            input.hold(Source::Touch, does, true);
            return Then::Pressed;
        }
        input.push(does, true);
        Then::Asked(does)
    }

    /// Where the fingers are now, once for each frame. With `menu` they are the menu's.
    pub fn follow(&mut self, fingers: &[Finger], menu: bool, game: Game, on: (&Settings, &Screen), input: &mut Input) {
        let (settings, screen) = on;
        if menu {
            (self.stick, self.looks) = (None, Vec::new());
            input.analog[Source::Touch as usize] = Vec2::default();
            return;
        }
        let radius = STICK_RADIUS * settings.touch.button_scale;
        let (wide, high) = (screen.w * 0.42, screen.h);
        for finger in fingers {
            if finger.on == "move" {
                let at = Vec2 { x: finger.at.0 + wide / 2.0, y: finger.at.1 + high / 2.0 };
                let (id, from, _) = *self.stick.get_or_insert_with(|| {
                    let start = Vec2 { x: 16.0, y: high * 0.35 };
                    let end = Vec2 { x: wide - 16.0, y: high - 16.0 };
                    (finger.id, stick_origin(at, start, end, radius), Vec2::default())
                });
                if id == finger.id {
                    input.analog[Source::Touch as usize] = stick_vector(from, at, radius);
                    self.stick = Some((id, from, knob(from, at, radius)));
                }
                continue;
            }
            let looks = finger.on == "look" || buttons(game).any(|button| button.look && button.id == finger.on);
            if !looks {
                continue;
            }
            match self.looks.iter_mut().find(|(id, _)| *id == finger.id) {
                Some((_, was)) => {
                    let (dx, dy) = (finger.at.0 - was.0, finger.at.1 - was.1);
                    let (yaw, pitch) = drag_look(dx, dy, settings.touch.look_sensitivity, settings.invert_y);
                    input.look_yaw += yaw;
                    input.look_pitch += pitch;
                    *was = finger.at;
                }
                None => self.looks.push((finger.id, finger.at)),
            }
        }
    }

    /// The controls went away: nothing stays held.
    pub fn end(&mut self, input: &mut Input) {
        *self = Self::default();
        input.release(Source::Touch);
    }

    /// `more` are the page's own buttons, in the row with the menu's.
    pub fn view(&self, state: &HudState, settings: &Settings, menu: bool, more: Html) -> Html {
        let pressed = |id: &str| self.pressed.iter().any(|(_, on)| on == id);
        let game = state.game;
        let slots: Vec<_> = match &state.local {
            Some(local) if game != Game::Portal => local.slots.iter().filter(|slot| slot.slot <= 2).collect(),
            _ => Vec::new(),
        };
        let t = t();
        html! {
            div class="tf2g-touch tf2g-interactive" style={ "--touch-scale:" (short(settings.touch.button_scale)) } data-menu-open=(menu)
                aria-label=(t.s("touch_aria", "Touch controls")) role="group" {
                div class="tf2g-touch-zone" data-zone="move" data-touch="move" {
                    @if let Some((_, from, knob)) = self.stick {
                        span class="tf2g-stick-base" style={ "left:" (short(from.x)) "px;top:" (short(from.y)) "px" } {}
                        span class="tf2g-stick-knob" style={ "left:" (short(from.x + knob.x)) "px;top:" (short(from.y + knob.y)) "px" } {}
                    } @else {
                        span class="tf2g-stick-hint" aria-hidden="true" {}
                    }
                }
                div class="tf2g-touch-zone" data-zone="look" data-touch="look" {}
                @for button in buttons(game).chain(of_class(state)) {
                    @let (side, x, y) = match button.at { At::Right(x, y) => ("right", x, y), At::Left(x, y) => ("left", x, y) };
                    button type="button" class="tf2g-touch-btn" data-key=(button.id) data-touch=(button.id) data-pressed=(pressed(button.id)) data-tone=[button.tone] data-anchor=(side) aria-label=(name(button.id))
                        style={ "--size:" (button.size) "px;" (side) ":calc(env(safe-area-inset-" (side) ", 0px) + " (x) "px * var(--touch-scale));bottom:calc(env(safe-area-inset-bottom, 0px) + " (y) "px * var(--touch-scale))" } {
                        @match button.face {
                            Face::Icon(id) => { (art::icon(id, "")) }
                            Face::Crosshair => { (tf2_ui::icon(icons::CROSSHAIR, "")) }
                            Face::Reload => { (tf2_ui::icon(icons::ROTATE_CCW, "")) }
                            Face::Next => { (tf2_ui::icon(icons::CHEVRON_RIGHT, "")) }
                            Face::Alt => { span { (t.s("touch_alt_short", "Alt")) } }
                            Face::Word => {
                                span {
                                    @match button.id {
                                        "medic" => { "+" }
                                        "destroy" => { (t.s("touch_destroy_short", "Demo")) }
                                        _ => { (name(button.id)) }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="tf2g-touch-side" {
                    @if game == Game::Tf2 {
                        @for (id, _, icon) in TALK {
                            button type="button" class="tf2g-touch-btn" style="--size:44px" data-key=(id) data-touch=(id) data-pressed=(pressed(id)) aria-label=(name(id)) { (art::icon(icon, "")) }
                        }
                    }
                    button type="button" class="tf2g-touch-btn" style="--size:44px" data-touch="menu" data-pressed=(pressed("menu")) aria-label=(t.s("touch_menu", "Menu")) { (art::icon("Menu", "")) }
                    (more)
                    @if slots.len() > 1 {
                        @for one in slots {
                            @let n = one.slot + 1;
                            @let id = ["slot", &n.to_string()].concat();
                            button type="button" class="tf2g-touch-btn" style="--size:44px" data-key=(id) data-touch=(id) data-pressed=(pressed(&id)) data-slot-button="true"
                                aria-label=(t.with("touch_slot", "Weapon {{n}}: {{name}}", &[("n", &n), ("name", &one.name)])) { span { (n) } }
                        }
                    }
                }
            }
        }
    }
}

/// One of the page's own buttons in that row.
pub fn extra(id: &str, label: &str, icon: Html, press: Msg, to: To) -> Html {
    html! {
        button type="button" class="tf2g-touch-btn" style="--size:44px" data-key=(id) aria-label=(label) data-do=(to(press)) { (icon) }
    }
}
