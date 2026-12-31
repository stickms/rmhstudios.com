//! What is only to be looked at: the wallpaper (`os/Wallpaper.tsx`), the soap bubbles (`os/BubbleField.tsx`) and the
//! gadgets (`Gadgets.tsx`).

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::dom;
use super::msg::{Drag, Msg};
use crate::engine::date;
use crate::engine::schedule;
use crate::engine::state::DUNESDAY;

/// The sun sinks west and the sky warms as the marathon goes.
pub fn wallpaper(desk: &Desk) -> Html {
    let night = desk.book.state.night;
    let chosen = desk.os.prefs.wallpaper.as_str();
    let v = if night && chosen == "meadow" { "aurora" } else { chosen };
    let p = (desk.book.pct / 100.0).clamp(0.0, 1.0);
    let sunset = if v == "aurora" || v == "harmony" { 0.0 } else { p * 0.6 };
    let n = kit::js::short;
    let ground = match v {
        "arrakis" => concat!(
            r##"<svg viewBox="0 0 1440 400" preserveAspectRatio="none"><path d="M0 230 Q 180 150 360 220 T 720 200 T 1080 190 T 1440 210 L1440 400 L0 400 Z" fill="#e0a95a"></path>"##,
            r##"<path d="M1040 205 C 1050 120 1110 90 1150 120 C 1135 125 1120 140 1112 170 C 1105 190 1100 200 1098 210 Z" fill="#a86b25" opacity="0.8"></path>"##,
            r##"<path d="M0 300 Q 240 230 520 290 T 1000 280 T 1440 300 L1440 400 L0 400 Z" fill="#c98b37"></path></svg>"##
        )
        .to_owned(),
        "harmony" => concat!(
            r##"<svg viewBox="0 0 1440 400" preserveAspectRatio="none"><path d="M0 260 C 400 160 900 340 1440 180 L1440 400 L0 400 Z" fill="#0a3a7a" opacity="0.6"></path>"##,
            r##"<path d="M0 320 C 500 230 900 380 1440 260 L1440 400 L0 400 Z" fill="#06244f" opacity="0.8"></path></svg>"##
        )
        .to_owned(),
        _ => {
            let (top, low) = if v == "aurora" { ("#2f8a64", "#145a44") } else { ("#6fd04a", "#2f9a2a") };
            let hill = "M0 290 C 260 200 520 220 760 270 S 1180 220 1440 250 L1440 400 L0 400 Z";
            format!(
                r##"<svg viewBox="0 0 1440 400" preserveAspectRatio="none"><defs><linearGradient id="ds-wall-hill" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="{top}"></stop><stop offset="1" stop-color="{low}"></stop></linearGradient><linearGradient id="ds-wall-shine" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.5"></stop><stop offset="0.25" stop-color="#fff" stop-opacity="0"></stop></linearGradient></defs><path d="M0 210 C 220 120 420 150 620 190 S 1040 120 1240 160 S 1440 170 1440 170 L1440 400 L0 400 Z" fill="url(#ds-wall-hill)" opacity="0.8"></path><path d="{hill}" fill="url(#ds-wall-hill)"></path><path d="{hill}" fill="url(#ds-wall-shine)"></path></svg>"##
            )
        }
    };
    const SWOOSH: &str = r##"<defs><linearGradient id="ds-wall-sw" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"></stop><stop offset="0.5" stop-color="#fff" stop-opacity="0.6"></stop><stop offset="1" stop-color="#fff" stop-opacity="0"></stop></linearGradient></defs><path d="M-100 560 C 300 380 720 700 1100 450 S 1500 340 1600 380" stroke="url(#ds-wall-sw)" stroke-width="40" fill="none"></path><path d="M-100 620 C 340 460 760 740 1150 500 S 1500 420 1600 450" stroke="url(#ds-wall-sw)" stroke-width="10" fill="none"></path><path d="M-100 500 C 260 400 640 580 1040 400 S 1480 300 1600 320" stroke="url(#ds-wall-sw)" stroke-width="4" fill="none"></path>"##;
    html! {
        div class={ "ds-wall ds-wall--" (v) } data-key="wall" aria-hidden="true" {
            div class="ds-wall-sky" {}
            div class="ds-wall-layer" {
                div class="ds-wall-stars" {}
                div class="ds-wall-aurora" {}
                div class="ds-wall-sunset" style={ "opacity:" (n(sunset)) } {}
                div class="ds-wall-sun" style={ "right:" (n(10.0 + p * 62.0)) "%;top:" (n(6.0 + p * 34.0)) "%" } {}
                div class="ds-wall-flare" style="top:30%;right:30%;width:9vmin;height:9vmin" {}
                div class="ds-wall-flare" style="top:46%;right:46%;width:4vmin;height:4vmin" {}
            }
            div class="ds-wall-layer" {
                svg class="ds-wall-swoosh" viewBox="0 0 1440 900" preserveAspectRatio="none" { (Html::from_already_escaped(SWOOSH.to_owned())) }
                div class="ds-wall-cloud" style="top:10%;left:-6%" {}
                div class="ds-wall-cloud" style="top:24%;left:46%;scale:0.7" {}
            }
            div class="ds-wall-layer" {
                span class="ds-butterfly ds-butterfly--1" { span {} }
                span class="ds-butterfly ds-butterfly--2" { span {} }
                @for (top, left, delay) in [(14, 18, "0s"), (9, 41, "1.1s"), (22, 72, "2.3s"), (31, 9, "0.6s"), (17, 86, "1.7s")] {
                    span class="ds-sparkle" style={ "top:" (top) "%;left:" (left) "%;animation-delay:" (delay) } {}
                }
            }
            div class="ds-wall-layer ds-wall-ground" { (Html::from_already_escaped(ground)) }
        }
    }
}

/// The bubbles rise by the sheet's animation (`game.css`); a tap pops one, which floats back.
pub fn bubbles(count: usize, big: bool) -> Html {
    const SIZES: [u32; 12] = [64, 38, 52, 26, 80, 44, 30, 58, 34, 48, 22, 70];
    html! {
        div class="ds-os-bubbles" data-key="bubbles" aria-hidden="true" {
            @for i in 0..count {
                @let size = SIZES[i % SIZES.len()] * if big { 8 } else { 5 } / 5;
                span class="ds-os-bubble ds-rise" data-key={ "o" (i) }
                    style={
                        "width:" (size) "px;height:" (size) "px;left:" ((i * 37 + 7) % 96) "%;animation-duration:"
                        (18 + (i * 7) % 17) "s;animation-delay:-" ((i * 11) % 23) "s"
                    } {}
            }
        }
    }
}

pub fn gadgets(desk: &Desk, torn: u32) -> Html {
    let t = desk.words();
    let slot = |id: &str, inner: Html| {
        let at = desk.os.gadget_pos.get(id).copied().unwrap_or(crate::engine::os::Offset { x: 0.0, y: 0.0 });
        html! {
            div class="ds-gadget-slot" data-key=(id) style={ "translate:" (kit::js::short(at.x)) "px " (kit::js::short(at.y)) "px" }
                data-drag=(kit::act(&Msg::GadgetDrag(id.to_owned(), Drag::default()))) data-drag-all { (inner) }
        }
    };
    html! {
        div class="ds-gadget-col" data-key="gadgets" role="group" aria-label=(t.s("gadgets", "Gadgets")) {
            (slot("clock", clock(desk)))
            (slot("meter", meter(desk)))
            (slot("weather", weather(desk)))
            (slot("calendar", tear_off(desk, torn)))
        }
    }
}

fn clock(desk: &Desk) -> Html {
    let t = desk.words();
    let [_, _, _, h, m, s, _] = dom::local(desk.now);
    let time = dom::date_text(desk.now, &[("hour", "numeric"), ("minute", "2-digit")]);
    let label = if time.is_empty() { t.s("clock", "Clock").to_owned() } else { time };
    html! {
        div class="ds-gadget ds-gadget--clock" {
            svg viewBox="0 0 120 120" role="img" aria-label=(label) {
                defs {
                    radialGradient id="ds-clock-face" cx="50%" cy="35%" r="70%" {
                        stop offset="0" stop-color="#ffffff" {}
                        stop offset="0.7" stop-color="#e3f3ff" {}
                        stop offset="1" stop-color="#9ccdf0" {}
                    }
                    linearGradient id="ds-clock-rim" x1="0" x2="0" y1="0" y2="1" {
                        stop offset="0" stop-color="#5fc8ff" {}
                        stop offset="1" stop-color="#0a5ea8" {}
                    }
                }
                circle cx="60" cy="60" r="57" fill="url(#ds-clock-rim)" {}
                circle cx="60" cy="60" r="51" fill="url(#ds-clock-face)" {}
                @for i in 0..12 {
                    rect x="58.5" y="12" width="3" height=(if i % 3 == 0 { 9 } else { 5 }) rx="1.5" fill="#28507a"
                        transform={ "rotate(" (i * 30) " 60 60)" } {}
                }
                text x="60" y="80" text-anchor="middle" font-size="8" font-weight="700" fill="#2a6aa8" { "DUNESDAY" }
                rect x="57.5" y="32" width="5" height="30" rx="2.5" fill="#0b2a4a"
                    transform={ "rotate(" ((h % 12) * 30 + m / 2) " 60 60)" } {}
                rect x="58.5" y="20" width="3" height="42" rx="1.5" fill="#1b4b7a"
                    transform={ "rotate(" (m * 6 + s / 10) " 60 60)" } {}
                rect x="59.4" y="16" width="1.2" height="52" fill="#e3462f" transform={ "rotate(" (s * 6) " 60 60)" } {}
                circle cx="60" cy="60" r="4" fill="#e3462f" {}
                ellipse cx="60" cy="36" rx="38" ry="20" fill="#ffffff" opacity="0.35" {}
            }
        }
    }
}

fn dial(value: f64, label: &str, sub: &str) -> Html {
    let angle = -120.0 + value.clamp(0.0, 1.0) * 240.0;
    html! {
        div class="ds-dial" {
            svg viewBox="0 0 100 100" aria-hidden="true" {
                defs {
                    radialGradient id="ds-dial-face" cx="50%" cy="40%" r="65%" {
                        stop offset="0" stop-color="#3d4d5e" {}
                        stop offset="1" stop-color="#0d141c" {}
                    }
                }
                circle cx="50" cy="50" r="46" fill="url(#ds-dial-face)" stroke="#9fb3c6" stroke-width="3" {}
                @for i in 0..11 {
                    rect x="49.2" y="9" width="1.6" height=(if i % 5 == 0 { 8 } else { 5 })
                        fill=(if i > 8 { "#ff6b5a" } else { "#cfe6ff" })
                        transform={ "rotate(" (-120 + i * 24) " 50 50)" } {}
                }
                path class="ds-needle" d="M49 52 L50 14 L51 52 Z" fill="#ff4b3a"
                    style={ "rotate:" (kit::js::short(angle)) "deg" } {}
                circle cx="50" cy="50" r="5" fill="#cfd8e0" {}
                ellipse cx="50" cy="30" rx="32" ry="16" fill="#ffffff" opacity="0.12" {}
            }
            div class="ds-dial-read" { strong { (label) } span { (sub) } }
        }
    }
}

fn meter(desk: &Desk) -> Html {
    let t = desk.words();
    let (minutes, budget) = desk.book.tonight().map_or((0.0, 0.0), |d| (d.minutes, d.budget));
    let load = if budget > 0.0 { minutes / budget } else { 0.0 };
    html! {
        div class="ds-gadget ds-gadget--meter" {
            (dial(desk.book.pct / 100.0, &format!("{}%", kit::js::short(desk.book.pct)), t.s("dial-watched", "watched")))
            (dial(load, &schedule::minutes(minutes), t.s("dial-tonight", "tonight")))
        }
    }
}

fn weather(desk: &Desk) -> Html {
    let t = desk.words();
    let seed: u32 = desk.book.today.chars().map(u32::from).sum();
    let levels = [
        t.s("worm-low", "Low"),
        t.s("worm-moderate", "Moderate"),
        t.s("worm-high", "High"),
        t.s("worm-shai-hulud", "Shai-Hulud"),
    ];
    html! {
        div class="ds-gadget ds-gadget--weather" {
            div class="ds-weather-top" {
                span class="ds-weather-sun" {
                    (super::taskbar::glyph("M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4", 34))
                }
                div {
                    div class="ds-weather-temp" { (52 + seed % 9) "°C" }
                    div class="ds-weather-place" { (t.s("arrakis", "Arrakis")) }
                }
            }
            div class="ds-weather-row" {
                (super::taskbar::glyph("M12.8 19.6A2 2 0 1 0 14 16H2M17.5 8a2.5 2.5 0 1 1 2 4H2M9.8 4.4A2 2 0 1 1 11 8H2", 13))
                (t.with("worm-sign", "Worm sign: {{level}}", &[("level", &levels[seed as usize % levels.len()])]))
            }
            div class="ds-weather-row" { (t.s("spice", "Spice: flowing")) }
        }
    }
}

fn tear_off(desk: &Desk, torn: u32) -> Html {
    let t = desk.words();
    let left = date::between(&desk.book.today, DUNESDAY).max(0);
    html! {
        button type="button" class="ds-gadget ds-gadget--cal" data-do=(kit::act(&Msg::Tear))
            aria-label=(t.count("cal-gadget", "{{count}} day until Dunesday", "{{count}} days until Dunesday", left)) {
            span class="ds-cal-rings" aria-hidden="true" {}
            span class="ds-cal-page" data-key={ "p" (torn) } {
                span class="ds-cal-num" { (left) }
                span class="ds-cal-label" { (t.s("cal-days-to-go", "days to go")) }
            }
        }
    }
}
