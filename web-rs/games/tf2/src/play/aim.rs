//! The middle of the screen (`Crosshair.tsx`): the crosshair, damage numbers and the Sniper's scope.

use kit::{Html, html};
use tf2_client::hud::state::DamageNumber;
use tf2_client::settings::{Crosshair, Settings};

use crate::t;

const EDGE: &str = "rgb(0 0 0 / 0.55)";

/// The pictures of the game are drawn here as a cross.
pub fn crosshair(settings: &Settings) -> Html {
    let look = &settings.crosshair;
    let style = look.style;
    let s = (32.0 * look.scale).round();
    let (c, gap, len, r) = (s / 2.0, s * 0.16, s * 0.3, s * 0.28);
    let color = look.color.as_str();
    let view = ["0 0 ", &s.to_string(), " ", &s.to_string()].concat();
    let lines = |stroke: &str, width: f64| {
        html! {
            g stroke=(stroke) stroke-width=(width) stroke-linecap="square" {
                line x1=(c) y1=(c - gap - len) x2=(c) y2=(c - gap) {}
                line x1=(c) y1=(c + gap) x2=(c) y2=(c + gap + len) {}
                line x1=(c - gap - len) y1=(c) x2=(c - gap) y2=(c) {}
                line x1=(c + gap) y1=(c) x2=(c + gap + len) y2=(c) {}
            }
        }
    };
    html! {
        @if style != Crosshair::None {
            svg class="tf2g-crosshair" data-key="cross" width=(s) height=(s) viewBox=(view) aria-hidden="true" {
                @if style != Crosshair::Circle && style != Crosshair::Dot {
                    (lines(EDGE, 3.5))
                    (lines(color, 1.6))
                }
                @if style == Crosshair::Circle {
                    circle cx=(c) cy=(c) r=(r) fill="none" stroke=(EDGE) stroke-width="3.5" {}
                    circle cx=(c) cy=(c) r=(r) fill="none" stroke=(color) stroke-width="1.6" {}
                }
                @if matches!(style, Crosshair::Dot | Crosshair::CrossDot | Crosshair::Circle) {
                    circle cx=(c) cy=(c) r="2.6" fill=(EDGE) {}
                    circle cx=(c) cy=(c) r="1.5" fill=(color) {}
                }
            }
        }
    }
}

pub fn damage(numbers: &[DamageNumber], settings: &Settings) -> Html {
    html! {
        @if settings.damage_numbers && !numbers.is_empty() {
            div data-key="damage" aria-hidden="true" {
                @for d in numbers {
                    span class="tf2g-damage" data-key=(d.id) data-crit=(d.crit) style=(spot(d)) { "-" (d.amount) }
                }
            }
        }
    }
}

/// Numbers without a place stack beside the crosshair, nudged apart by id.
fn spot(d: &DamageNumber) -> String {
    if let Some(at) = d.screen {
        let (x, y) = ((at.x * 100.0).to_string(), (at.y * 100.0).to_string());
        return ["left:", &x, "%;top:", &y, "%"].concat();
    }
    let x = (30 + (d.id * 37) % 40 - 20).to_string();
    let y = (24 + (d.id * 13) % 16).to_string();
    ["left:calc(50% + ", &x, "px);top:calc(50% - ", &y, "px)"].concat()
}

/// Black outside the lens, a thin reticle across it, and the charge beside it.
pub fn scope(charge: Option<f64>, w: f64, h: f64) -> Html {
    let r = w.min(h) * 0.49;
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (thin, thick) = ((h / 720.0).max(1.0), (h / 220.0).max(2.0));
    let view = ["0 0 ", &w.to_string(), " ", &h.to_string()].concat();
    html! {
        svg class="tf2g-scope" data-key="scope" viewBox=(view) preserveAspectRatio="none" aria-hidden="true" {
            defs {
                radialGradient id="tf2g-scope-edge" cx="0.5" cy="0.5" r="0.5" {
                    stop offset="0.9" stop-color="rgb(0 0 0)" stop-opacity="0" {}
                    stop offset="1" stop-color="rgb(0 0 0)" stop-opacity="0.85" {}
                }
                mask id="tf2g-scope-hole" {
                    rect width=(w) height=(h) fill="white" {}
                    circle cx=(cx) cy=(cy) r=(r) fill="black" {}
                }
            }
            rect width=(w) height=(h) fill="rgb(0 0 0)" mask="url(#tf2g-scope-hole)" {}
            circle cx=(cx) cy=(cy) r=(r) fill="url(#tf2g-scope-edge)" {}
            g stroke="rgb(0 0 0)" stroke-linecap="butt" {
                line x1=(cx - r) y1=(cy) x2=(cx + r) y2=(cy) stroke-width=(thin) {}
                line x1=(cx) y1=(cy - r) x2=(cx) y2=(cy + r) stroke-width=(thin) {}
                line x1=(cx - r) y1=(cy) x2=(cx - r * 0.42) y2=(cy) stroke-width=(thick) {}
                line x1=(cx + r * 0.42) y1=(cy) x2=(cx + r) y2=(cy) stroke-width=(thick) {}
                line x1=(cx) y1=(cy + r * 0.42) x2=(cx) y2=(cy + r) stroke-width=(thick) {}
            }
        }
        @if let Some(charge) = charge {
            @let pct = (charge * 100.0).round();
            div class="tf2g-scope-charge" data-key="charge" data-full=(charge >= 1.0) role="meter" aria-valuemin="0"
                aria-valuemax="100" aria-valuenow=(pct) aria-label=(t().s("sniper_charge", "Rifle charge")) {
                span style={ "height:" (pct) "%" } {}
            }
        }
    }
}
