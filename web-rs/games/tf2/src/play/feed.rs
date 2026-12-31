//! The kill feed, top right (`KillFeed.tsx`), and who is under the crosshair (`TargetId.tsx`).

use kit::{Html, html};
use tf2_client::hud::state::{Kill, Target};

use super::layout::Panels;
use super::{status, words};
use crate::t;

/// A `#Token` as words.
fn said(raw: &str) -> String {
    raw.strip_prefix('#').map_or_else(|| raw.to_owned(), |token| words::localize(token, token))
}

/// Words for a kill's icon: the kind of kill first, then the weapon.
fn icon(kill: &Kill) -> String {
    let t = t();
    let name = match kill.custom_kill {
        1 => t.s("kill_headshot", "Headshot"),
        2 => t.s("kill_backstab", "Backstab"),
        3 => t.s("kill_burning", "Afterburn"),
        16 => t.s("kill_telefrag", "Telefrag"),
        _ if kill.icon.starts_with("obj_sentrygun") => t.s("kill_sentry", "Sentry"),
        _ if matches!(kill.icon.as_str(), "world" | "trigger_hurt" | "") => t.s("kill_world", "Skull"),
        _ if !kill.weapon_name.is_empty() => &kill.weapon_name,
        _ => {
            let bare = kill.icon.strip_prefix("tf_weapon_").or_else(|| kill.icon.strip_prefix("tf_projectile_"));
            return bare.unwrap_or(&kill.icon).replace('_', " ");
        }
    };
    name.to_owned()
}

/// `read` keeps it for screen readers only.
pub fn kills(entries: &[Kill], panels: &Panels, read: bool) -> Html {
    let style = (!read).then(|| panels.style("HudDeathNotice"));
    html! {
        @if !entries.is_empty() {
            div class=(if read { "sr-only" } else { "tf2g-panel" }) data-key="kills" style=[style] {
                ol class="tf2g-killfeed" aria-live="polite" aria-label=(t().s("killfeed_aria", "Kill feed")) {
                    @for kill in entries { (row(kill)) }
                }
            }
        }
    }
}

fn row(kill: &Kill) -> Html {
    let info = kill.info.as_deref().map(said).filter(|info| !info.is_empty());
    let weapon =
        info.unwrap_or_else(|| if kill.object { t().s("kill_destroyed", "Destroyed").to_owned() } else { icon(kill) });
    let victim = &kill.victim.name;
    let victim = match kill.subject.as_deref().map(said) {
        None => victim.clone(),
        Some(subject) if victim.is_empty() => subject,
        Some(subject) => [&subject, " (", victim, ")"].concat(),
    };
    html! {
        li class="tf2g-kill" data-key=(kill.id) data-local=(kill.involves_local) {
            @if !kill.self_inflicted && let Some(by) = &kill.attacker {
                span class={ "tf2g-kill-name tf2g-team-" (by.team) } {
                    (kill.cappers.as_ref().map_or_else(|| by.name.clone(), |all| all.join(", ")))
                }
            }
            @if let Some(helper) = &kill.assister {
                span class="tf2g-kill-plus" { "+" }
                span class={ "tf2g-kill-name tf2g-team-" (helper.team) } { (helper.name) }
            }
            span class="tf2g-kill-icon" data-crit=(kill.crit == 2) {
                @if kill.crit == 2 { (t().s("kill_crit_prefix", "Crit")) " · " }
                (weapon)
            }
            span class={ "tf2g-kill-name tf2g-team-" (kill.victim.team) } { (victim) }
        }
    }
}

pub fn target(target: &Target, panels: &Panels) -> Html {
    let fraction = target.health / target.max_health.max(1.0);
    html! {
        div class={ "tf2g-target tf2g-team-" (target.team) } data-key="target" style=(panels.style("CMainTargetID"))
            data-testid="target-id" {
            div class="tf2g-target-plate" {
                span class="tf2g-target-health" {
                    (status::cross(fraction, Some("tf2g-target-cross"), false, "tf2g-clip-target"))
                    span class="tf2g-target-number" { (target.health.round().max(0.0)) }
                }
                span class="tf2g-target-words" {
                    span class="tf2g-target-name" { (target.name) }
                    @if let Some(uber) = target.uber {
                        span class="tf2g-target-data" {
                            (t().with("target_uber", "ÜberCharge: {{pct}}%", &[("pct", &(uber * 100.0).round())]))
                        }
                    }
                }
            }
        }
    }
}
