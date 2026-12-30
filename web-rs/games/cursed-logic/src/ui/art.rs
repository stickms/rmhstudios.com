//! The drawings: sigils, faces, the wordmark and what is behind it all. Their strokes and cells are the tables'.

use std::f64::consts::TAU;

use kit::data::{List, Text};
use kit::js::short;
use kit::{Html, html};

use crate::engine::data::{ART, Modifier, ProtocolId, Stance};

fn glyph(strokes: Option<&List<Text>>, size: i32, width: &str, class: &str) -> Html {
    html! {
        svg viewBox="0 0 24 24" width=(size) height=(size) class=(class) fill="none" stroke="currentColor"
            stroke-width=(width) stroke-linecap="square" aria-hidden="true" {
            @for d in strokes.into_iter().flatten() { path d=(d) {} }
        }
    }
}

/// `word` is an [`Action`](crate::engine::data::Action)'s or a [`Foe`](crate::engine::data::Foe)'s.
pub fn action(word: &str, size: i32, class: &str) -> Html {
    glyph(ART.actions.get(word), size, "1.8", class)
}
pub fn modifier(of: Modifier, size: i32) -> Html {
    glyph(ART.modifiers.get(of.word()), size, "1.8", "")
}

/// A stance's sigil, on a grid of nine nodes.
pub fn stance(of: Stance, size: i32, class: &str) -> Html {
    html! {
        svg viewBox="0 0 24 24" width=(size) height=(size) class=(class) fill="none" stroke="currentColor"
            stroke-width="1.6" stroke-linecap="square" stroke-linejoin="miter" aria-hidden="true" {
            // The nodes, as points that round caps make into dots.
            path d="M4 4h0M4 12h0M4 20h0M12 4h0M12 12h0M12 20h0M20 4h0M20 12h0M20 20h0" opacity="0.35"
                stroke-width="1.8" stroke-linecap="round" {}
            @for d in ART.sigils.get(of.word()).into_iter().flatten() { path d=(d) {} }
        }
    }
}

/// The cells of a mask that `wanted` picks, as one path: each run of a row is one box.
fn cells(mask: &List<Text>, wanted: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    for (y, row) in mask.iter().enumerate() {
        let mut from = None;
        for (x, cell) in row.chars().chain(['.']).enumerate() {
            match (from, cell != '.' && wanted(cell)) {
                (None, true) => from = Some(x),
                (Some(start), false) => {
                    let wide = (x - start).to_string();
                    out.extend(["M", &start.to_string(), " ", &y.to_string(), "h", &wide, "v1h-", &wide, "z"]);
                    from = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// A Protocol's face, with a violet ghost knocked to the left, and the ring that holds it.
pub fn face(id: ProtocolId, size: i32, ring: bool, class: &str) -> Html {
    let Some(mask) = ART.masks.get(id.word()) else { return html! {} };
    html! {
        svg viewBox="-4 -4 24 24" width=(size) height=(size) class=(class) aria-hidden="true"
            shape-rendering="crispEdges" {
            @if ring {
                g class="cl-ring" {
                    circle cx="8" cy="8" r="11.2" fill="none" stroke="#3b2a5c" stroke-width="0.25" {}
                    circle cx="8" cy="8" r="10.4" fill="none" stroke="#a970ff" stroke-width="0.12"
                        stroke-dasharray="0.6 1.4" {}
                    @for i in 0..12 {
                        @let turn = f64::from(i) / 12.0 * TAU;
                        @let (x, y) = (8.0 + turn.cos() * 11.2, 8.0 + turn.sin() * 11.2);
                        rect x=(short(x - 0.35)) y=(short(y - 0.35)) width="0.7" height="0.7"
                            fill=(if i % 3 == 0 { "#b6ff3c" } else { "#a970ff" })
                            transform={ "rotate(45 " (short(x)) " " (short(y)) ")" } {}
                    }
                }
            }
            path d=(cells(mask, |_| true)) fill="#a970ff" opacity="0.55" transform="translate(-0.45 0)" {}
            @for (code, ink) in ART.inks.0 { path d=(cells(mask, |cell| code.starts_with(cell))) fill=(ink) {} }
            // The terminal's lines over it.
            path d="M0 1.55h16v.18H0zM0 3.55h16v.18H0zM0 5.55h16v.18H0zM0 7.55h16v.18H0zM0 9.55h16v.18H0zM0 11.55h16v.18H0zM0 13.55h16v.18H0zM0 15.55h16v.18H0z"
                fill="#06040a" opacity="0.6" {}
        }
    }
}

/// CURSED//LOGIC, torn across: the lower half is knocked sideways.
pub fn wordmark(class: &str, title: &str) -> Html {
    let word = |fill: &str, x: i32| {
        html! {
            text x=(x) y="58" text-anchor="middle" font-family="Silkscreen, 'IBM Plex Mono', monospace" font-weight="700"
                font-size="42" fill=(fill) letter-spacing="2" { "CURSED//LOGIC" }
        }
    };
    html! {
        svg viewBox="0 0 480 90" class=(class) role="img" aria-label=(title) {
            defs {
                clipPath id="cl-wm-top" { rect x="0" y="0" width="480" height="43" {} }
                clipPath id="cl-wm-bot" { rect x="0" y="43" width="480" height="47" {} }
            }
            g clip-path="url(#cl-wm-top)" { (word("#a970ff", 233)) (word("#b6ff3c", 238)) (word("#e8ffd2", 236)) }
            g clip-path="url(#cl-wm-bot)" transform="translate(5 0)" { (word("#a970ff", 233)) (word("#e8ffd2", 236)) }
            rect x="14" y="42.5" width="452" height="1.5" fill="#b6ff3c" opacity="0.7" {}
        }
    }
}

/// Columns of glyphs and a sigil circle, in the sector's colour.
pub fn backdrop(sector: i32) -> Html {
    let tint = ART.tints.get((sector - 1).max(0) as usize).or(ART.tints.last()).map_or("", |tint| tint.0);
    Html::from_already_escaped(ART.backdrop.replace("@tint@", tint))
}

/// Glyphs flying off a hit.
pub fn shards(seed: u32, color: &str) -> Html {
    const SHARDS: [&str; 10] = ["#", "/", "%", "§", "¥", "∆", "0", "1", "&", "?"];
    html! {
        @for i in 0..9 {
            @let turn = f64::from(i) / 9.0 * TAU + f64::from(seed);
            @let far = f64::from(46 + (i * 37 + seed * 13) % 30);
            span class="cl-shard" aria-hidden="true"
                style={ "color:" (color) ";--dx:" (short(turn.cos() * far)) "px;--dy:" (short(turn.sin() * far)) "px" } {
                (SHARDS[((i + seed) % 10) as usize])
            }
        }
    }
}

/// Icons of the frame, from Lucide.
pub fn icon(paths: &[&str]) -> Html {
    html! {
        svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true" { @for d in paths { path d=(d) {} } }
    }
}
pub const BACK: &[&str] = &["m12 19-7-7 7-7", "M19 12H5"];
pub const CROSS: &[&str] = &["M18 6 6 18", "m6 6 12 12"];
pub const HELP: &[&str] =
    &["M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0", "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3", "M12 17h.01"];
