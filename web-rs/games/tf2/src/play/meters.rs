//! Bottom right (`AmmoPanel.tsx`): the ammunition, the sticky charge, the Medic's ÜberCharge and the item meter.

use kit::{Html, html};
use tf2_client::hud::state::{AmmoKind, Local};

use super::layout::Panels;
use crate::t;

pub fn bar(value: f64, tone: Option<&str>) -> Html {
    let width = value.clamp(0.0, 1.0) * 100.0;
    html! { div class="tf2g-bar" data-tone=[tone] { span style={ "width:" (width) "%" } {} } }
}

pub fn view(local: &Local, panels: &Panels) -> Html {
    html! {
        @if local.alive {
            (ammo(local, panels))
            @if let Some(charge) = local.meters.sticky_charge.filter(|c| *c > 0.0) {
                div class="tf2g-panel" data-key="sticky" style=(panels.style("HudDemomanCharge")) aria-hidden="true" {
                    (bar(charge, None))
                }
            }
            @if let Some(uber) = local.meters.uber { (medic(local, uber, panels)) }
            (item(local, panels))
        }
    }
}

fn ammo(local: &Local, panels: &Panels) -> Html {
    let (t, a) = (t(), &local.ammo);
    let clip = a.kind == AmmoKind::Clip;
    let low = if clip { a.clip == 0.0 } else { a.reserve <= (a.max_reserve * 0.2).ceil() };
    let label = if clip {
        t.with(
            "ammo_aria",
            "Ammo {{clip}} in clip, {{reserve}} in reserve",
            &[("clip", &a.clip), ("reserve", &a.reserve)],
        )
    } else {
        t.with("ammo_aria_noclip", "Ammo {{reserve}}", &[("reserve", &a.reserve)])
    };
    html! {
        @if a.kind != AmmoKind::None {
            div class={ "tf2g-panel tf2g-ammo tf2g-team-" (local.team) } data-key="ammo" style=(panels.style("HudWeaponAmmo"))
                data-low=(low) role="status" aria-label=(label) {
                div class="tf2g-ammo-bg" {}
                @if clip {
                    div class="tf2g-ammo-clip tf2g-shadow" aria-hidden="true" { (a.clip) }
                    div class="tf2g-ammo-reserve tf2g-shadow" aria-hidden="true" { (a.reserve) }
                } @else {
                    div class="tf2g-ammo-noclip tf2g-shadow" aria-hidden="true" { (a.reserve) }
                }
            }
        }
    }
}

fn medic(local: &Local, uber: f64, panels: &Panels) -> Html {
    let pct = (uber * 100.0).floor();
    let tone = local.meters.uber_deployed.then_some("team");
    html! {
        div class={ "tf2g-panel tf2g-team-" (local.team) } data-key="uber" style=(panels.style("HudMedicCharge")) {
            div class="tf2g-meter-box tf2g-uber" data-full=(uber >= 1.0) role="status" {
                div class="tf2g-meter-label tf2g-shadow" { (t().with("ubercharge", "ÜberCharge: {{pct}}%", &[("pct", &pct)])) }
                (bar(uber, tone))
            }
        }
    }
}

/// One of cloak, stickybombs, metal and minigun spin, by class.
fn item(local: &Local, panels: &Panels) -> Html {
    let (t, m) = (t(), &local.meters);
    let body = if let Some(cloak) = m.cloak {
        html! {
            div class="tf2g-meter-label tf2g-shadow" { (t.s("cloak", "Cloak")) }
            (bar(cloak, (cloak < 0.15).then_some("warn")))
        }
    } else if let Some(count) = m.sticky_count {
        html! {
            div class="tf2g-pipes" {
                span class="tf2g-pipes-count tf2g-shadow" { (count) }
                span class="tf2g-meter-label tf2g-shadow" { (t.s("stickies", "Stickies")) }
            }
        }
    } else if let Some(own) = &local.engineer {
        html! {
            div class="tf2g-meter-label tf2g-shadow" { (t.with("metal", "Metal: {{metal}}", &[("metal", &own.metal)])) }
            (bar(own.metal / own.max_metal.max(1.0), None))
        }
    } else if let Some(spin) = m.minigun_spin.filter(|s| *s > 0.0) {
        html! {
            div class="tf2g-meter-label tf2g-shadow" { (t.s("minigun_spin", "Spin")) }
            (bar(spin, None))
        }
    } else {
        return html! {};
    };
    html! {
        div class={ "tf2g-panel tf2g-team-" (local.team) } data-key="effect" style=(panels.style("HudItemEffectMeter")) {
            div class="tf2g-meter-box tf2g-effect" role="status" { (body) }
        }
    }
}
