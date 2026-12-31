//! The Engineer's buildings, top left (`EngineerStatus.tsx`).

use kit::{Html, html};
use tf2_client::hud::state::{Building, BuildingKind, Engineer};

use super::layout::Panels;
use super::meters::bar;
use crate::t;

pub fn view(own: &Engineer, team: i32, panels: &Panels) -> Html {
    html! {
        div class="tf2g-panel" data-key="buildings" style=(panels.style("BuildingStatus_Engineer")) {
            ul class="tf2g-buildings" aria-label=(t().s("buildings_aria", "Your buildings")) {
                @for one in [&own.sentry, &own.dispenser, &own.entrance, &own.exit] { (row(one, team)) }
            }
        }
    }
}

fn name(kind: BuildingKind) -> &'static str {
    let t = t();
    match kind {
        BuildingKind::Sentry => t.s("building_sentry", "Sentry Gun"),
        BuildingKind::Dispenser => t.s("building_dispenser", "Dispenser"),
        BuildingKind::Entrance => t.s("building_entrance", "Teleporter Entrance"),
        BuildingKind::Exit => t.s("building_exit", "Teleporter Exit"),
    }
}

fn row(b: &Building, team: i32) -> Html {
    let t = t();
    let hp = if b.max_health > 0.0 { b.health / b.max_health } else { 0.0 };
    let alert = b.exists && (b.sapped || hp < 0.5);
    let name = name(b.kind);
    html! {
        li class={ "tf2g-building tf2g-team-" (team) } data-exists=(b.exists) data-alert=(alert) {
            span class="tf2g-building-icon" aria-hidden="true" {}
            @if b.exists {
                div class="tf2g-building-hp" data-low=(hp < 0.5) role="meter" aria-valuemin="0" aria-valuemax=(b.max_health)
                    aria-valuenow=(b.health) aria-label=(t.with("building_health", "{{name}} health", &[("name", &name)])) {
                    span style={ "height:" (hp * 100.0) "%" } {}
                }
                div class="tf2g-building-body" {
                    div class="tf2g-building-row" {
                        span class="tf2g-building-name" { (name) }
                        span { (t.with("building_level", "Lvl {{n}}", &[("n", &b.level)])) }
                    }
                    @if b.building {
                        div class="tf2g-building-row" {
                            span { (t.s("building_building", "Building…")) }
                            (bar(b.build_progress, None))
                        }
                    } @else if b.sapped {
                        div class="tf2g-building-row" {
                            span class="tf2g-pda-note" { (t.s("building_sapped", "Sapped!")) }
                        }
                    } @else {
                        (details(b))
                    }
                }
            } @else {
                div class="tf2g-building-body" {
                    span class="tf2g-building-name" { (name) }
                    span { (t.s("building_not_built", "Not built")) }
                }
            }
        }
    }
}

/// What a finished building that works shows.
fn details(b: &Building) -> Html {
    let t = t();
    let teleporter = matches!(b.kind, BuildingKind::Entrance | BuildingKind::Exit);
    html! {
        @if b.kind == BuildingKind::Sentry {
            div class="tf2g-building-row" {
                span { (t.s("building_shells", "Ammo")) }
                (bar(if b.max_shells == 0.0 { 0.0 } else { b.shells / b.max_shells }, None))
                span { (t.with("building_kills", "Kills: {{n}}", &[("n", &b.kills)])) }
            }
        }
        @if b.kind == BuildingKind::Sentry && b.max_rockets > 0.0 {
            div class="tf2g-building-row" {
                span { (t.s("building_rockets", "Rockets")) }
                (bar(b.rockets / b.max_rockets, None))
            }
        }
        @if b.kind == BuildingKind::Dispenser {
            div class="tf2g-building-row" {
                span { (t.s("building_metal", "Metal")) }
                (bar(b.metal / 400.0, None))
            }
        }
        @if teleporter {
            div class="tf2g-building-row" {
                span {
                    @if !b.linked { (t.s("building_unlinked", "No matching end")) }
                    @else if b.ready { (t.s("building_ready", "Ready")) }
                    @else { (t.s("building_charging", "Charging")) }
                }
                @if b.linked && !b.ready { (bar(b.charge, None)) }
            }
        }
        @if b.level < 3.0 && b.upgrade_metal_required > 0.0 {
            div class="tf2g-building-row" {
                span { (t.s("building_upgrade", "Upgrade")) }
                (bar(b.upgrade_metal / b.upgrade_metal_required, None))
            }
        }
    }
}
