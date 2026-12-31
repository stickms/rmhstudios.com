//! Bottom left (`HealthPanel.tsx`): the class on its plate, the health cross, and the condition chips.

use kit::{Html, html};
use tf2_client::hud::state::{Local, is_low};

use super::layout::Panels;
use super::words;
use crate::t;

/// The cross in a box of 128 units.
const CROSS: &str = "M43 6h42v37h37v42H85v37H43V85H6V43h37z";

/// `id` names the clip, one for each cross on the page.
pub fn cross(fraction: f64, class: Option<&str>, overheal: bool, id: &str) -> Html {
    let top = 6.0 + (1.0 - fraction.clamp(0.0, 1.0)) * 116.0;
    html! {
        svg class=[class] viewBox="0 0 128 128" aria-hidden="true" {
            @if overheal { path class="tf2g-cross-over" d=(CROSS) {} }
            path class="tf2g-cross-bg" d=(CROSS) transform="translate(-4 -4) scale(1.0625)" {}
            clipPath id=(id) { rect x="0" y=(top) width="128" height=(128.0 - top) {} }
            path class="tf2g-cross-fill" d=(CROSS) clip-path={ "url(#" (id) ")" } {}
        }
    }
}

fn chips(local: &Local) -> Vec<(&'static str, &'static str)> {
    let (t, c) = (t(), &local.conditions);
    [
        (c.ubered, "ubered", t.s("cond_uber", "Über")),
        (c.crit_boosted, "crit", t.s("cond_crits", "Crits")),
        (c.burning, "burning", t.s("cond_burning", "Fire")),
        (c.bleeding, "bleeding", t.s("cond_bleeding", "Bleed")),
        (c.jarated, "jarate", t.s("cond_jarate", "Jarate")),
        (c.milked, "milk", t.s("cond_milk", "Milk")),
        (c.marked_for_death, "marked", t.s("cond_marked", "Marked")),
    ]
    .into_iter()
    .filter_map(|(on, kind, label)| on.then_some((kind, label)))
    .collect()
}

pub fn health(local: &Local, panels: &Panels, calm: bool) -> Html {
    let overheal = local.alive && local.health > local.max_health;
    let low = local.alive && is_low(local.health, local.max_health);
    let fraction = local.health / local.max_health.max(1.0);
    let chips = chips(local);
    let aria = t().with(
        "health_aria",
        "Health {{health}} of {{max}}",
        &[("health", &local.health), ("max", &local.max_health)],
    );
    html! {
        div class={ "tf2g-panel tf2g-team-" (local.team) } data-key="class" style=(panels.style("HudPlayerClass")) aria-hidden="true" {
            div class="tf2g-class-bg" {}
            div class="tf2g-class-fallback tf2g-build" { (words::class(local.cls)) }
        }
        div class={ "tf2g-panel tf2g-health tf2g-team-" (local.team) } data-key="health" style=(panels.style("HudPlayerHealth"))
            data-overheal=(overheal) data-low=(low) data-dead=(!local.alive) data-calm=(calm) role="status" aria-label=(aria) {
            (cross(fraction, Some("tf2g-cross"), overheal, "tf2g-clip-health"))
            @if local.alive && local.health < local.max_health {
                div class="tf2g-health-max tf2g-shadow" aria-hidden="true" { (local.max_health) }
            }
            div class="tf2g-health-value" aria-hidden="true" { @if local.alive { (local.health) } }
            @if !chips.is_empty() {
                div class="tf2g-status-icons" {
                    @for (kind, label) in &chips {
                        span class="tf2g-status-icon tf2g-build" data-key=(kind) data-kind=(kind) { (label) }
                    }
                }
            }
        }
    }
}
