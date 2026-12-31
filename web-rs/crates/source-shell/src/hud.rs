//! What Half-Life 2 and Portal show over the game (`components/tf2-game/sp/SpHuds.tsx`), where the games' own
//! `hudlayout.res` puts it: numbers on a screen of 480 lines, from the right with `r` and from the middle with `c`.

use kit::js::short;
use kit::{Html, html};
use source_play::HudState;
use tf2_client::Game;
use tf2_client::hud::state::{Caption, Fade, Hl2, Portal};
use tf2_client::settings::{Crosshair, Settings};
use tf2_hud::layout::Dim;

use crate::t;

/// The room there is, in CSS pixels, and what a notch or the home indicator takes of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub w: f64,
    pub h: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Default for Screen {
    fn default() -> Self {
        Self { w: 1280.0, h: 720.0, top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 }
    }
}

impl Screen {
    fn inner(&self) -> (f64, f64) {
        ((self.w - self.left - self.right).max(1.0), (self.h - self.top - self.bottom).max(1.0))
    }
    /// Pixels for each line of 480. An upright phone has never fewer than 440 across, or panels at both edges meet.
    pub fn unit(&self) -> f64 {
        let (w, h) = self.inner();
        (h / 480.0).min(w / 440.0).max(0.5)
    }
}

/// Where a panel is: `xpos`, `ypos`, `wide`, `tall`.
type Place = [&'static str; 4];

/// `[at the foot, with the touch controls]`: the thumbs cover the foot, so there the suit is on top.
fn place(name: &str, touch: bool) -> Place {
    let [x, foot, top, wide, tall] = match name {
        "HudHealth" => ["16", "432", "10", "102", "36"],
        "HudSuit" => ["140", "432", "10", "108", "36"],
        "HudSuitPower" => ["16", "396", "50", "102", "26"],
        "HudAmmo" => ["r150", "432", "10", "136", "36"],
        // Where it goes while the weapon has other ammunition too.
        "HudAmmoWithSecondary" => ["r222", "432", "10", "136", "36"],
        "HudAmmoSecondary" => ["r76", "432", "10", "60", "36"],
        "HudHistoryResource" => ["r252", "40", "60", "248", "320"],
        _ => ["c-250", "276", "276", "500", "136"],
    };
    [x, if touch { top } else { foot }, wide, tall]
}

/// Left, top, width and height in pixels.
fn rect(name: &str, touch: bool, screen: &Screen) -> [f64; 4] {
    let [x, y, wide, tall] = place(name, touch).map(|raw| Dim::read(Some(raw)));
    let ((w, h), u) = (screen.inner(), screen.unit());
    let (width, height) = (wide.size(w, u), tall.size(h, u));
    [x.place(w, u, width) + screen.left, y.place(h, u, height) + screen.top, width, height]
}

fn style([left, top, width, height]: [f64; 4]) -> String {
    let [left, top, width, height] = [left, top, width, height].map(short);
    ["left:", &left, "px;top:", &top, "px;width:", &width, "px;height:", &height, "px;z-index:0"].concat()
}

/// What the HUD needs to know besides the game's state.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub settings: &'a Settings,
    pub screen: &'a Screen,
    pub touch: bool,
}

/// The HUD of Half-Life 2 or Portal, with captions and fades. Nothing for the other games, which have their own.
pub fn view(state: &HudState, look: Look) -> Html {
    html! {
        @if state.game == Game::Hl2 && let Some(hl2) = &state.hl2 { (suit(hl2, look)) }
        @if state.game == Game::Portal && let Some(portal) = &state.portal { (gun(portal, state.fade.as_ref(), look)) }
        (captions(&state.captions, look))
    }
}

pub fn fps(state: &HudState, settings: &Settings) -> Html {
    html! {
        @if settings.show_fps {
            span class="tf2g-fps" { (t().with("fps", "{{n}} fps", &[("n", &(state.fps.round() as i64))])) }
        }
    }
}

pub fn captions(all: &[Caption], look: Look) -> Html {
    let screen = look.screen;
    let [_, top, width, height] = rect("HudCloseCaption", look.touch, screen);
    // An upright phone is narrower than the box: 16 pixels are left on each side.
    let room = screen.inner().0;
    let width = width.min(room - 32.0);
    let left = screen.left + ((room - width) / 2.0).max(16.0);
    html! {
        @if look.settings.captions && !all.is_empty() {
            div class="tf2g-panel" style=(style([left, top, width, height])) {
                div class="sp-captions" style="left:0;right:0;bottom:0" role="log" aria-live="polite" aria-label=(t().s("captions_aria", "Captions")) {
                    @for line in all {
                        p class="sp-caption" data-key=(line.id) data-sfx=(line.sfx) style=[line.color.as_ref().map(|color| ["color:", color].concat())] {
                            @if let Some(who) = &line.speaker { b { (who) ": " } }
                            @if line.sfx { "[" (line.text) "]" } @else { (line.text) }
                        }
                    }
                }
            }
        }
    }
}

struct Panel<'a> {
    at: &'a str,
    low: Option<bool>,
    aria: &'a str,
    label: &'a str,
    number: f64,
    small: Option<f64>,
}

fn panel(of: Panel, look: Look) -> Html {
    html! {
        div class="hl2g-panel" data-key=(of.label) style=(style(rect(of.at, look.touch, look.screen))) data-low=[of.low] role="status" aria-label=(of.aria) {
            span class="hl2g-label" { (of.label) }
            span class="hl2g-num" aria-hidden="true" { (short(of.number)) }
            @if let Some(small) = of.small { span class="hl2g-num-small" aria-hidden="true" { (short(small)) } }
        }
    }
}

fn suit(hl2: &Hl2, look: Look) -> Html {
    let t = t();
    let [health, armor, clip, reserve, other] = [hl2.health, hl2.armor, hl2.clip, hl2.reserve, hl2.alt_ammo].map(short);
    html! {
        @if hl2.has_suit {
            div class="hl2g-hud" {
                (panel(Panel {
                    at: "HudHealth",
                    low: Some(hl2.health <= 20.0),
                    aria: &t.with("hl2_health_aria", "Health {{n}}", &[("n", &health)]),
                    label: t.s("hl2_health", "Health"),
                    number: hl2.health,
                    small: None,
                }, look))
                @if hl2.armor > 0.0 {
                    (panel(Panel {
                        at: "HudSuit",
                        low: None,
                        aria: &t.with("hl2_suit_aria", "Suit {{n}}", &[("n", &armor)]),
                        label: t.s("hl2_suit", "Suit"),
                        number: hl2.armor,
                        small: None,
                    }, look))
                }
                (power(hl2, look))
                @if hl2.clip >= 0.0 {
                    (panel(Panel {
                        at: if hl2.alt_ammo >= 0.0 { "HudAmmoWithSecondary" } else { "HudAmmo" },
                        low: Some(hl2.clip == 0.0),
                        aria: &t.with("hl2_ammo_aria", "Ammo {{clip}}, reserve {{reserve}}", &[("clip", &clip), ("reserve", &reserve)]),
                        label: t.s("hl2_ammo", "Ammo"),
                        number: hl2.clip,
                        small: Some(hl2.reserve),
                    }, look))
                }
                @if hl2.alt_ammo >= 0.0 {
                    (panel(Panel {
                        at: "HudAmmoSecondary",
                        low: None,
                        aria: &t.with("hl2_alt_aria", "Alt ammo {{n}}", &[("n", &other)]),
                        label: t.s("hl2_alt", "Alt"),
                        number: hl2.alt_ammo,
                        small: None,
                    }, look))
                }
                @if !hl2.pickups.is_empty() {
                    ul class="hl2g-pickups" style=(style(rect("HudHistoryResource", look.touch, look.screen))) aria-live="polite" {
                        @for one in &hl2.pickups {
                            li class="hl2g-pickup" data-key=(one.id) {
                                @if one.amount > 1.0 { (short(one.amount)) " × " }
                                (one.label)
                            }
                        }
                    }
                }
                (hurts(hl2, look.screen))
                @if hl2.health > 0.0 { (brackets(hl2)) }
            }
        }
    }
}

fn power(hl2: &Hl2, look: Look) -> Html {
    let t = t();
    let on = (hl2.aux * 10.0).ceil() as i32;
    let uses = [
        (hl2.aux_sprint, t.s("hl2_sprint", "Sprint")),
        (hl2.aux_flashlight, t.s("hl2_flashlight", "Flashlight")),
        (hl2.aux_oxygen, t.s("hl2_oxygen", "Oxygen")),
    ];
    let uses: Vec<_> = uses.into_iter().filter(|(on, _)| *on).map(|(_, name)| name).collect();
    let name = t.s("hl2_aux", "Aux power");
    html! {
        @if hl2.aux < 1.0 {
            div class="hl2g-panel hl2g-aux" data-key="aux" style=(style(rect("HudSuitPower", look.touch, look.screen))) data-low=(hl2.aux < 0.25)
                role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow=((hl2.aux * 100.0).round() as i32) aria-label=(name) {
                span class="hl2g-label" { (name) }
                div class="hl2g-aux-bar" aria-hidden="true" { @for i in 0..10 { span data-on=(i < on) {} } }
                @if !uses.is_empty() { span class="hl2g-aux-uses" { (uses.join(" · ")) } }
            }
        }
    }
}

/// Red arcs towards what hurt the player (`CHudDamageIndicator`).
fn hurts(hl2: &Hl2, screen: &Screen) -> Html {
    let (cx, cy) = (screen.w / 2.0, screen.h / 2.0);
    let r = screen.w.min(screen.h) * 0.36;
    let half = 18_f64.to_radians();
    let point = |a: f64| [short(cx + a.cos() * r), " ".to_owned(), short(cy + a.sin() * r)].concat();
    let r = short(r);
    html! {
        @if !hl2.damage_directions.is_empty() {
            svg class="hl2g-damage" viewBox={ "0 0 " (short(screen.w)) " " (short(screen.h)) } aria-hidden="true" {
                @for from in &hl2.damage_directions {
                    // 0 is ahead, which is up; more is to the left, as Source counts it.
                    @let a = -from.angle.to_radians() - std::f64::consts::FRAC_PI_2;
                    path data-key=(from.id) d={ "M" (point(a - half)) " A" (r) " " (r) " 0 0 1 " (point(a + half)) }
                        stroke="rgb(255 0 0)" stroke-opacity="0.7" stroke-width="10" fill="none" {}
                }
            }
        }
    }
}

/// The dot with health on its left and ammunition on its right, each emptying from below.
fn brackets(hl2: &Hl2) -> Html {
    use std::f64::consts::PI;
    let health = (hl2.health / 100.0).clamp(0.0, 1.0);
    let ammo = if hl2.clip >= 0.0 && hl2.clip + hl2.reserve > 0.0 { 1.0 } else { 0.0 };
    let arc = |side: f64, share: f64| {
        let (from, to) = (PI * 0.7, PI * 1.3);
        let point =
            |a: f64| [short(24.0 + side * -a.cos() * 14.0), " ".to_owned(), short(24.0 + a.sin() * -14.0)].concat();
        let sweep = if side < 0.0 { "0" } else { "1" };
        let way = |end: f64| ["M", &point(from), " A14 14 0 0 ", sweep, " ", &point(end)].concat();
        html! {
            path d=(way(to)) stroke="currentColor" stroke-opacity="0.25" stroke-width="2.5" fill="none" {}
            @if share > 0.0 {
                path d=(way(from + (to - from) * share)) stroke="currentColor" stroke-width="2.5" fill="none" {}
            }
        }
    };
    html! {
        svg class="hl2g-crosshair" width="48" height="48" viewBox="0 0 48 48" aria-hidden="true" {
            (arc(-1.0, health))
            (arc(1.0, ammo))
            circle cx="24" cy="24" r="1.6" fill="currentColor" {}
            @for (x, y) in [("18", "24"), ("30", "24"), ("24", "18"), ("24", "30")] {
                circle cx=(x) cy=(y) r="1" fill="currentColor" {}
            }
        }
    }
}

fn gun(portal: &Portal, fade: Option<&Fade>, look: Look) -> Html {
    let (t, calm) = (t(), look.settings.reduced_flashing);
    let placed = [
        (portal.blue_placed, t.s("ptl_blue_placed", "Blue portal placed")),
        (portal.orange_placed, t.s("ptl_orange_placed", "Orange portal placed")),
    ];
    let placed: Vec<_> = placed.into_iter().filter(|(on, _)| *on).map(|(_, name)| name).collect();
    let hurt = if calm { 0.35 } else { (100.0 - portal.health) / 100.0 };
    html! {
        div class="ptl-hud" {
            @if portal.has_gun { (marks(portal)) }
            span class="tf2g-sr" role="status" { (placed.join(", ")) }
            @if portal.health < 100.0 && portal.health > 0.0 {
                div class="ptl-damage" style={ "opacity:" (short(hurt)) } aria-hidden="true" {}
            }
            @if let Some(fade) = fade {
                @let alpha = if calm { fade.alpha.min(0.6) } else { fade.alpha };
                div class="ptl-fade" style={ "background:" (fade.color) ";opacity:" (short(alpha)) } aria-hidden="true" {}
            }
        }
    }
}

/// The gun's two brackets, each full once its portal is there.
fn marks(portal: &Portal) -> Html {
    let one = |sweep: &str, x: &str, color: &str, placed: bool, on: bool| {
        let way = ["M", x, " 9 A13 13 0 0 ", sweep, " ", x, " 35"].concat();
        html! {
            @if on {
                path d=(way) stroke="rgb(0 0 0 / 0.45)" stroke-width="5" fill="none" {}
                path d=(way) stroke=(color) stroke-width="2.5" fill=(if placed { color } else { "none" }) fill-opacity=(if placed { "0.85" } else { "0" }) {}
            }
        }
    };
    html! {
        svg class="ptl-crosshair" width="44" height="44" viewBox="0 0 44 44" aria-hidden="true" {
            (one("0", "18", "var(--ptl-blue)", portal.blue_placed, portal.can_fire_blue))
            (one("1", "26", "var(--ptl-orange)", portal.orange_placed, portal.can_fire_orange))
            circle cx="22" cy="22" r="1.4" fill="rgb(255 255 255)" {}
        }
    }
}

/// The crosshair of the settings (`tf2/Crosshair.tsx`).
pub fn crosshair(style: Crosshair, color: &str, size: f64) -> Html {
    let (s, c, gap, len) = (size, size / 2.0, size * 0.16, size * 0.3);
    let [cs, near, far, over, end] = [c, c - gap - len, c - gap, c + gap, c + gap + len].map(short);
    let lines = |color: &str, width: &str| {
        html! {
            g stroke=(color) stroke-width=(width) stroke-linecap="square" {
                line x1=(cs) y1=(near) x2=(cs) y2=(far) {}
                line x1=(cs) y1=(over) x2=(cs) y2=(end) {}
                line x1=(near) y1=(cs) x2=(far) y2=(cs) {}
                line x1=(over) y1=(cs) x2=(end) y2=(cs) {}
            }
        }
    };
    let ring = short(s * 0.28);
    let s = short(s);
    const DARK: &str = "rgb(0 0 0 / 0.55)";
    html! {
        @if style != Crosshair::None {
            svg class="tf2g-crosshair" width=(s) height=(s) viewBox={ "0 0 " (s) " " (s) } aria-hidden="true" {
                @if !matches!(style, Crosshair::Circle | Crosshair::Dot) { (lines(DARK, "3.5")) (lines(color, "1.6")) }
                @if style == Crosshair::Circle {
                    circle cx=(cs) cy=(cs) r=(ring) fill="none" stroke=(DARK) stroke-width="3.5" {}
                    circle cx=(cs) cy=(cs) r=(ring) fill="none" stroke=(color) stroke-width="1.6" {}
                }
                @if matches!(style, Crosshair::Dot | Crosshair::CrossDot | Crosshair::Circle) {
                    circle cx=(cs) cy=(cs) r="2.6" fill=(DARK) {}
                    circle cx=(cs) cy=(cs) r="1.5" fill=(color) {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_stand_where_the_game_has_them() {
        let wide = Screen { w: 1280.0, h: 960.0, ..Screen::default() };
        assert_eq!(rect("HudAmmo", false, &wide), [980.0, 864.0, 272.0, 72.0]);
        assert_eq!(rect("HudCloseCaption", false, &wide), [140.0, 552.0, 1000.0, 272.0]);
        let phone = Screen { w: 844.0, h: 390.0, left: 47.0, right: 47.0, bottom: 21.0, ..Screen::default() };
        assert_eq!(phone.unit(), 369.0 / 480.0);
        assert_eq!(rect("HudHealth", true, &phone)[..2], [59.0, 7.0]);
    }
}
