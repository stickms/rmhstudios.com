//! The logon screen and the other ends of a session (`os/Login.tsx`, `os/DunesdayOS.tsx`, `BootSplash.tsx`), and the
//! small pieces they share.

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::msg::{End, Menu, Msg, Pos};
use super::taskbar::glyph;

/// The Windows 7 user picture: the profile's, else a goldfish.
pub fn user_tile(image: Option<&str>, size: u32, class: &str) -> Html {
    const FISH: &str = r##"<defs><linearGradient id="ds-ut-bg" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#8fe3ff"></stop><stop offset="1" stop-color="#0a6fb8"></stop></linearGradient></defs><rect width="100" height="100" fill="url(#ds-ut-bg)"></rect><path d="M68 50 l18 -14 v28 Z" fill="#ffd23d"></path><ellipse cx="46" cy="50" rx="26" ry="16" fill="#ff8a3d"></ellipse><path d="M40 34 Q50 22 58 36 Z" fill="#ffd23d"></path><ellipse cx="42" cy="44" rx="16" ry="5" fill="#fff" opacity=".45"></ellipse><circle cx="32" cy="47" r="4" fill="#fff"></circle><circle cx="31" cy="47" r="2" fill="#0b2a4a"></circle><circle cx="20" cy="80" r="4" fill="none" stroke="#fff" opacity=".8"></circle><circle cx="30" cy="72" r="3" fill="none" stroke="#fff" opacity=".8"></circle><circle cx="80" cy="20" r="5" fill="none" stroke="#fff" opacity=".8"></circle><circle cx="72" cy="30" r="3" fill="none" stroke="#fff" opacity=".8"></circle>"##;
    let classes = if class.is_empty() { "ds-usertile".to_owned() } else { ["ds-usertile ", class].concat() };
    html! {
        span class=(classes) style={ "width:" (size) "px;height:" (size) "px" } aria-hidden="true" {
            @match image {
                Some(src) => img src=(src) alt="" draggable="false" referrerpolicy="no-referrer";,
                None => svg viewBox="0 0 100 100" { (Html::from_already_escaped(FISH.to_owned())) },
            }
        }
    }
}

pub fn spinner(label: &str, size: u32) -> Html {
    html! {
        div class="ds-busy" role="status" {
            span class="ds-busy-ring" style={ "width:" (size) "px;height:" (size) "px" } aria-hidden="true" {
                @for i in 0..8_i32 {
                    @let tenths = 8 - i;
                    span style={ "transform:rotate(" (i * 45) "deg);animation-delay:-0." (tenths % 10) "s" } {}
                }
            }
            span class="ds-busy-label" { (label) }
        }
    }
}

/// The ribbons of light behind the logon screen (`Login.tsx`).
pub const RIBBONS: &str = r##"<svg viewBox="0 0 1440 900" preserveAspectRatio="none"><defs><linearGradient id="ds-logon-sw" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"></stop><stop offset="0.5" stop-color="#bfe8ff" stop-opacity="0.55"></stop><stop offset="1" stop-color="#fff" stop-opacity="0"></stop></linearGradient></defs><path class="ds-logon-sw1" d="M-100 640 C 300 460 720 760 1100 520 S 1500 420 1600 460" stroke="url(#ds-logon-sw)" stroke-width="60" fill="none"></path><path class="ds-logon-sw2" d="M-100 700 C 340 560 760 800 1150 580 S 1500 500 1600 520" stroke="url(#ds-logon-sw)" stroke-width="14" fill="none"></path><path class="ds-logon-sw3" d="M-100 560 C 260 460 640 640 1040 470 S 1480 360 1600 380" stroke="url(#ds-logon-sw)" stroke-width="5" fill="none"></path></svg>"##;

/// Behind the logon screen; the cover draws it too.
pub fn logon_ground() -> Html {
    html! {
        div class="ds-logon-bg" aria-hidden="true" {
            (Html::from_already_escaped(RIBBONS.to_owned()))
            div class="ds-logon-glow" {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Password,
    Switch,
    Welcome,
}

pub struct Login {
    pub step: Step,
    /// Logging on as Guest, though signed in.
    pub guest: bool,
    pub locked: bool,
}

impl Default for Login {
    fn default() -> Self {
        Self { step: Step::Password, guest: false, locked: false }
    }
}

impl Login {
    pub fn view(&self, desk: &Desk) -> Html {
        let t = desk.words();
        let signed_in = desk.user.is_some();
        let guest = self.guest || !signed_in;
        let guest_name = t.s("guest", "Guest");
        let name = if guest { guest_name.to_owned() } else { desk.name() };
        let image = if guest { None } else { desk.image() };
        let corner = |menu: Menu, x: f64| kit::act(&Msg::Context(menu, Pos([x, desk.height - 70.0])));
        html! {
            main class="ds-logon" data-key="logon" aria-labelledby="ds-logon-title" {
                (logon_ground())
                h1 id="ds-logon-title" class="ds-sr-only" { (t.s("logon-title", "Dunesday 7 — log on")) }
                div class="ds-logon-center" {
                    @match self.step {
                        Step::Welcome => div class="ds-logon-welcome" data-key="welcome" {
                            (spinner(t.s("logon-welcome", "Welcome"), 44))
                        },
                        Step::Switch => div class="ds-logon-switch" data-key="switch" {
                            ul class="ds-logon-tiles" aria-label=(t.s("logon-users", "Users")) {
                                @if signed_in {
                                    li {
                                        button type="button" class="ds-logon-tilebtn" data-do=(kit::act(&Msg::Choose(false))) {
                                            (user_tile(desk.image(), 96, "")) span { (desk.name()) }
                                        }
                                    }
                                }
                                li {
                                    button type="button" class="ds-logon-tilebtn" data-do=(kit::act(&Msg::Choose(true))) {
                                        (user_tile(None, 96, "")) span { (guest_name) }
                                    }
                                }
                                @if !signed_in {
                                    li {
                                        a class="ds-logon-tilebtn" href="/login?callbackURL=%2Fdunesday" {
                                            span class="ds-usertile ds-logon-signin" style="width:96px;height:96px" aria-hidden="true" {
                                                (glyph("M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3", 40))
                                            }
                                            span { (t.s("logon-rmh", "Sign in with RMH Studios")) }
                                        }
                                    }
                                }
                            }
                        },
                        Step::Password => form class="ds-logon-form" data-key="password" data-submit=(kit::act(&Msg::LogOn)) {
                            (user_tile(image, 128, "ds-logon-tile"))
                            p class="ds-logon-name" { (name) }
                            @if self.locked { p class="ds-logon-locked" { (t.s("logon-locked", "Locked")) } }
                            div class="ds-logon-row" {
                                label for="ds-logon-pw" class="ds-sr-only" { (t.s("logon-password", "Password")) }
                                // Never read: any password, or none, lets you in.
                                input id="ds-logon-pw" type="password" class="ds-logon-input" autocomplete="off"
                                    placeholder=(t.s("logon-password", "Password")) aria-describedby="ds-logon-hint"
                                    data-input=(kit::act(&Msg::Caps));
                                button type="submit" class="ds-logon-go" aria-label=(t.s("logon-submit", "Log on")) {
                                    (glyph("M5 12h14M12 5l7 7-7 7", 20))
                                }
                            }
                            div aria-live="polite" class="ds-logon-caps" {
                                @if super::dom::caps_lock() { (t.s("logon-caps", "Caps Lock is on.")) }
                            }
                            p id="ds-logon-hint" class="ds-logon-hint" {
                                (t.s("logon-hint", "Any password works — or none. Nothing you type here is sent or saved."))
                            }
                            button type="button" class="ds-logon-switchbtn" data-do=(kit::act(&Msg::SwitchUser)) {
                                (glyph("M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8M22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8", 16))
                                (t.s("logon-switch", "Switch User"))
                            }
                            a class="ds-logon-leave" href="/games" { (kit::words::use_t("shared").s("back-to-games", "Back to games")) }
                        },
                    }
                }
                button type="button" class="ds-logon-corner ds-logon-ease" aria-haspopup="menu"
                    aria-label=(t.s("logon-ease", "Ease of Access")) data-do=(corner(Menu::Ease, 16.0)) {
                    (glyph(ACCESS, 22))
                }
                p class="ds-logon-brand" aria-hidden="true" { "Dunesday" span { "7" } " " small { "Ultimate" } }
                div class="ds-logon-corner ds-logon-power" {
                    button type="button" class="ds-logon-powerbtn" aria-label=(t.s("power-shutdown", "Shut down"))
                        data-do=(kit::act(&Msg::Leave(End::Shutdown))) { (glyph(POWER, 20)) }
                    button type="button" class="ds-logon-powerarrow" aria-haspopup="menu"
                        aria-label=(t.s("power-options", "Shut down options"))
                        data-do=(corner(Menu::Power, desk.width - 180.0)) { (glyph("m18 15-6-6-6 6", 14)) }
                }
            }
        }
    }
}

const ACCESS: &str = "M15 4a1 1 0 1 0 2 0 1 1 0 1 0-2 0M18 19l1-7-6 1M5 8l3-3 5.5 3-2.36 3.6M4.24 14.5a5 5 0 0 0 6.88 6M13.76 17.5a5 5 0 0 0-6.88-6";
const POWER: &str = "M12 2v10M18.4 6.6a9 9 0 1 1-12.8 0";

pub fn closing(desk: &Desk, kind: End) -> Html {
    let t = desk.words();
    let label = match kind {
        End::Logoff => t.s("logging-off", "Logging off…"),
        End::Restart => t.s("restarting", "Restarting…"),
        End::Shutdown => t.s("shutting-down", "Shutting down…"),
    };
    html! { div class="ds-logon ds-closing" data-key="closing" role="status" { (spinner(label, 44)) } }
}

pub fn off(desk: &Desk) -> Html {
    let t = desk.words();
    html! {
        div class="ds-off" data-key="off" {
            p { (t.s("safe-off", "It’s now safe to turn off your computer.")) }
            button type="button" class="ds-off-power" data-do=(kit::act(&Msg::PowerOn)) {
                (glyph(POWER, 28))
                span { (t.s("power-on", "Turn on Dunesday 7")) }
            }
        }
    }
}

/// Four lights swirl into an orb. A press or a key dismisses it.
pub fn boot(desk: &Desk, id: u32) -> Html {
    let t = desk.words();
    html! {
        div class="ds-boot" data-key="boot" role="presentation" data-do=(kit::act(&Msg::BootDone(id))) {
            div class="ds-boot-stage" aria-hidden="true" {
                @for (i, (colour, x, y)) in [("#ff5a3c", -140, -60), ("#7ad33c", 140, -70), ("#2ba7ff", -120, 90), ("#ffc928", 130, 80)].iter().enumerate() {
                    span class="ds-boot-light" style={
                        "background:radial-gradient(circle, " (colour) " 0%, transparent 70%);--x:" (x) "px;--y:" (y)
                        "px;animation-delay:" (i * 60) "ms"
                    } {}
                }
                span class="ds-boot-orb" {}
            }
            p class="ds-boot-text" { (t.s("booting", "Starting Dunesday")) }
        }
    }
}
