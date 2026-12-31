//! The title screen (`TempleMenu.tsx`): the poster, and the ticket that is also the menu.

use kit::js::short;
use kit::{Html, act, html, use_t};

use super::Msg;
use crate::engine::numbers::{fmt, format_duration, js_num, to_fixed};
use crate::engine::val::Val;

/// How long the stub takes to leave before the game opens.
pub const TEAR_MS: f64 = 520.0;
/// The saved joy counts up after this long, for this long.
const COUNT_AFTER_MS: f64 = 650.0;
const COUNT_MS: f64 = 1_200.0;

/// Bar thicknesses of the stub's barcode.
const BARS: [u8; 30] = [3, 1, 2, 1, 4, 1, 1, 3, 2, 1, 3, 1, 2, 2, 1, 4, 1, 2, 1, 3, 1, 1, 2, 3, 1, 2, 4, 1, 1, 2];
/// x, y, size, delay, duration.
const SMILEYS: [[f64; 5]; 9] = [
    [3.0, 21.0, 2.6, 0.0, 7.2],
    [8.0, 58.0, 1.5, -2.4, 6.1],
    [4.0, 86.0, 1.9, -4.1, 8.3],
    [24.0, 90.0, 2.4, -1.2, 7.7],
    [38.0, 3.0, 1.4, -3.3, 6.6],
    [47.0, 94.0, 1.7, -5.2, 9.0],
    [93.0, 30.0, 2.3, -1.9, 7.0],
    [96.0, 64.0, 1.6, -3.8, 6.4],
    [83.0, 92.0, 2.1, -0.6, 8.1],
];
/// The ones on the medallion, in shares of its box.
const FIG_SMILEYS: [[f64; 5]; 4] = [
    [8.0, 14.0, 0.13, -1.0, 6.8],
    [86.0, 8.0, 0.1, -3.2, 7.4],
    [95.0, 58.0, 0.085, -2.1, 6.2],
    [2.0, 66.0, 0.075, -4.6, 8.0],
];
/// x, y, size, delay.
const GLINTS: [[f64; 4]; 6] = [
    [24.0, 84.0, 0.07, 0.0],
    [71.0, 88.0, 0.055, -1.3],
    [43.0, 80.0, 0.045, -2.1],
    [36.0, 10.0, 0.06, -0.7],
    [76.0, 28.0, 0.05, -2.6],
    [20.0, 40.0, 0.04, -1.8],
];

const SMILEY: &str = "<svg class=\"toj-menu-smiley\" viewBox=\"0 0 40 40\" aria-hidden=\"true\" focusable=\"false\"><circle class=\"toj-menu-smiley-face\" cx=\"20\" cy=\"20\" r=\"17.5\"></circle><circle class=\"toj-menu-smiley-eye\" cx=\"14\" cy=\"16.2\" r=\"2.1\"></circle><circle class=\"toj-menu-smiley-eye\" cx=\"26\" cy=\"16.2\" r=\"2.1\"></circle><path class=\"toj-menu-smiley-mouth\" d=\"M11.5 23.2 Q20 31.8 28.5 23.2\"></path></svg>";
const GLINT: &str = "<svg class=\"toj-menu-glint-star\" viewBox=\"0 0 20 20\" aria-hidden=\"true\" focusable=\"false\"><path d=\"M10 0 C10.8 6 14 9.2 20 10 C14 10.8 10.8 14 10 20 C9.2 14 6 10.8 0 10 C6 9.2 9.2 6 10 0Z\"></path></svg>";

/// The two ways on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    Enter,
    Quit,
}

#[derive(Default)]
pub struct Menu {
    pub aim: Option<Way>,
    pub tearing: bool,
    /// When the screen came up (`Date.now()`).
    pub since: f64,
}

impl Menu {
    /// Whether the figure is still counting.
    pub fn counting(&self, now: f64) -> bool {
        now - self.since < COUNT_AFTER_MS + COUNT_MS + 40.0
    }

    pub fn view(&self, save: Option<&Val>, now: f64) -> Html {
        let t = use_t("c-temple-of-joy");
        let num = |name: &str| Val::num(save.and_then(|save| save.get(name)));
        let played = num("lifetimeJoy") > 0.0 || num("totalTouches") > 0.0 || num("playtime") > 0.0;
        let scientific = save.and_then(|s| s.get("numberFormat")).and_then(Val::string) == Some("scientific");
        let format = if scientific { "scientific" } else { "named" };
        let flourish_off = save.and_then(|s| s.get("reducedFlourish")) == Some(&Val::Bool(true));
        let joy = num("joy").max(0.0);
        let p = ((now - self.since - COUNT_AFTER_MS) / COUNT_MS).clamp(0.0, 1.0);
        let counted = fmt(joy * (1.0 - (1.0 - p).powi(3)), format);
        let style = |x: f64, y: f64, width: String, delay: f64, dur: Option<f64>| {
            let mut out =
                ["left:", &short(x), "%;top:", &short(y), "%;width:", &width, ";--tm-delay:", &short(delay), "s"]
                    .concat();
            if let Some(dur) = dur {
                out.push_str(&[";--tm-dur:", &short(dur), "s"].concat());
            }
            out
        };
        let fig = |size: f64| ["calc(var(--fig) * ", &short(size), ")"].concat();
        let over = |way: Option<Way>| act(&Msg::Aim(way));
        let phase = if self.tearing { "tearing" } else { "idle" };
        let mut y = 0.0;
        html! {
            div class="toj toj-title" data-theme="dawn" data-flourish=[flourish_off.then_some("off")] data-no-twemoji
                data-key="menu" {
                div class="toj-menu-ground" aria-hidden="true" {
                    div class="toj-menu-burst" {}
                    div class="toj-menu-glow" {}
                    div class="toj-menu-halftone" {}
                    div class="toj-menu-grain" {}
                    @for [x, y, size, delay, dur] in SMILEYS {
                        span class="toj-menu-drift" style=(style(x, y, [&short(size), "rem"].concat(), delay, Some(dur))) {
                            (Html::from_already_escaped_const(SMILEY))
                        }
                    }
                }
                main class="toj-menu app-screen" data-aim=[self.aim.map(|way| match way { Way::Enter => "enter", Way::Quit => "quit" })]
                    data-phase=(phase) aria-labelledby="toj-menu-title" data-over=(over(None)) {
                    div class="toj-menu-wrap" {
                        div class="toj-menu-top" aria-hidden="true" {
                            span { (t.s("menu-catalogue", "RMH Studios / Catalogue No. 080")) }
                            span class="toj-menu-top-tags" { (t.s("menu-tags", "Idle · Clicker · Prestige")) }
                        }
                        div class="toj-menu-art" aria-hidden="true" {
                            svg class="toj-menu-rings" viewBox="0 0 100 100" focusable="false" {
                                circle class="toj-menu-ring toj-menu-ring-a" cx="50" cy="46" r="48" {}
                                circle class="toj-menu-ring toj-menu-ring-b" cx="50" cy="46" r="44.5" {}
                                circle class="toj-menu-ring toj-menu-ring-c" cx="50" cy="46" r="41" {}
                            }
                            div class="toj-menu-halo" {}
                            div class="toj-menu-disc" {}
                            @for [x, y, size, delay, dur] in FIG_SMILEYS {
                                span class="toj-menu-drift toj-menu-drift-fig" style=(style(x, y, fig(size), delay, Some(dur))) {
                                    (Html::from_already_escaped_const(SMILEY))
                                }
                            }
                            div class="toj-menu-coins" {
                                span class="toj-menu-coin toj-menu-coin-lo" {}
                                span class="toj-menu-coin toj-menu-coin-hi" {}
                            }
                            div class="toj-menu-figure" {
                                div class="toj-menu-figure-bob" {
                                    img class="toj-menu-figure-img" src="/images/temple-of-joy/figure.webp" alt="" width="720"
                                        height="938" draggable="false" decoding="async" fetchpriority="high";
                                }
                            }
                            @for [x, y, size, delay] in GLINTS {
                                span class="toj-menu-glint" style=(style(x, y, fig(size), delay, None)) { (Html::from_already_escaped_const(GLINT)) }
                            }
                            svg class="toj-menu-stamp" viewBox="0 0 120 120" focusable="false" {
                                defs { path id="toj-stamp-ring" d="M60 60 m-43 0 a43 43 0 1 1 86 0 a43 43 0 1 1 -86 0" {} }
                                circle class="toj-menu-stamp-line" cx="60" cy="60" r="55" {}
                                circle class="toj-menu-stamp-line toj-menu-stamp-inner" cx="60" cy="60" r="33" {}
                                text class="toj-menu-stamp-text" {
                                    textPath href="#toj-stamp-ring" startOffset="0" { "ADMIT ONE · ADMIT ONE · ADMIT ONE ·" }
                                }
                                circle class="toj-menu-stamp-dot" cx="49" cy="52" r="3" {}
                                circle class="toj-menu-stamp-dot" cx="71" cy="52" r="3" {}
                                path class="toj-menu-stamp-mouth" d="M46 68 Q60 77 76 66" {}
                            }
                        }
                        p class="toj-menu-caption" aria-hidden="true" {
                            (t.s("menu-figure-caption", "Fig. 1 — Smiling figure (Sonriente), Veracruz, 600–1000 CE"))
                        }
                        div class="toj-menu-side" {
                            h1 id="toj-menu-title" class="toj-menu-title" {
                                img class="toj-menu-logo" src="/images/games/logos/temple-of-joy.svg" alt="Temple of Joy"
                                    width="1120" height="471" draggable="false" decoding="async" fetchpriority="high";
                            }
                            p class="toj-menu-tagline" { (t.s("menu-tagline", "An unreasonable amount of gladness.")) }
                            section class="toj-ticket" data-phase=(phase) {
                                div class="toj-ticket-main" {
                                    header class="toj-ticket-head" {
                                        span class="toj-ticket-admit" { (t.s("menu-admit", "Admit one")) }
                                        span class="toj-ticket-no" { (t.s("menu-ticket-no", "No. 080 · Row J")) }
                                    }
                                    @if played {
                                        dl class="toj-ticket-stats" {
                                            div class="toj-ticket-joy" {
                                                dt { (t.s("menu-saved-joy", "Saved joy")) }
                                                dd { span { (counted) } }
                                            }
                                            div {
                                                dt { (t.s("ascensions", "Ascensions")) }
                                                dd { (js_num(num("ascensions"))) }
                                            }
                                            div {
                                                dt { (t.s("save-playtime", "Time in the temple")) }
                                                dd { (format_duration(num("playtime"))) }
                                            }
                                        }
                                    } @else {
                                        p class="toj-ticket-fresh" {
                                            (t.s("menu-fresh", "A fresh temple is waiting for its first joy."))
                                        }
                                    }
                                    nav class="toj-menu-nav" aria-label=(t.s("menu-label", "Main menu")) {
                                        button type="button" class="toj-menu-btn toj-menu-btn-enter" data-at="menu-enter"
                                            data-over=(over(Some(Way::Enter))) data-do=(act(&Msg::Enter)) {
                                            span {
                                                @if played { (t.s("menu-continue", "Continue")) }
                                                @else { (t.s("menu-enter", "Enter the Temple")) }
                                            }
                                            (Html::from_already_escaped_const(ARROW))
                                        }
                                        // A link, so that the way out is one without the script too.
                                        a href="/games" class="toj-menu-btn toj-menu-btn-quit" data-at="menu-quit"
                                            data-over=(over(Some(Way::Quit))) {
                                            span { (t.s("quit", "Quit")) }
                                            (Html::from_already_escaped_const(LOG_OUT))
                                        }
                                    }
                                    p class="toj-ticket-foot" aria-hidden="true" {
                                        (t.s("menu-footnote", "Gladness is non-refundable"))
                                    }
                                }
                                div class="toj-ticket-stub" aria-hidden="true" {
                                    svg class="toj-ticket-bars" viewBox="0 0 40 100" preserveAspectRatio="none" focusable="false" {
                                        @for h in BARS {
                                            @let at = { let was = y; y += f64::from(h) + 1.35; was };
                                            rect x="0" y=(to_fixed(at, 2)) width="40" height=(to_fixed(f64::from(h) * 0.9, 2)) {}
                                        }
                                    }
                                    span class="toj-ticket-serial" { "NO. 000080" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Lucide's `ArrowRight` and `LogOut`.
const ARROW: &str = "<svg class=\"toj-menu-btn-icon\" xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M5 12h14\"></path><path d=\"m12 5 7 7-7 7\"></path></svg>";
const LOG_OUT: &str = "<svg class=\"toj-menu-btn-icon\" xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"m16 17 5-5-5-5\"></path><path d=\"M21 12H9\"></path><path d=\"M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4\"></path></svg>";
