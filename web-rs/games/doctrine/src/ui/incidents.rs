//! `strategies/incidents.tsx` and `incident-card.tsx`.

use kit::{Html, html, use_t};

use super::Doctrine;
use super::api::Incident;
use super::parts::{self, divisiveness, icon, loading, reaction_bar};
use crate::engine::{self, Reactions};
use crate::host;

fn card(incident: &Incident, busy: bool) -> Html {
    let severity = match incident.severity.as_str() {
        "COSMETIC" => "#6B7280",
        "DEGRADED" => "#F59E0B",
        "CATASTROPHIC" => "#DC2626",
        _ => "#EF4444",
    };
    let status = match incident.status.as_str() {
        "ACTIVE" => "#EF4444",
        "MITIGATED" => "#F59E0B",
        "RESOLVED" => "#22C55E",
        "LEGENDARY" => "#A855F7",
        _ => "#6B7280",
    };
    let edge = if incident.status == "ACTIVE" { [severity, "30"].concat() } else { "rgba(255,255,255,0.06)".into() };
    let tag = |color: &str| ["color: ", color, "; background: ", color, "15"].concat();
    let reactions = Reactions::of(incident.reactions.iter().map(|r| r.reaction.as_str()));
    html! {
        article data-key=(incident.id) class="rounded-lg p-4 space-y-3 transition-colors hover:bg-white/[0.02]"
            style=(["background: var(--doctrine-bg-secondary, #141416); border: 1px solid ", &edge].concat()) {
            div class="flex items-center gap-1.5 md:gap-2 flex-wrap" {
                span class="text-xs font-mono" style=(["color: ", severity].concat()) { (incident.codename) }
                span class="text-xs font-mono uppercase px-1.5 md:px-1 py-0.5 rounded" style=(tag(severity)) { (incident.severity) }
                span class="text-xs font-mono uppercase px-1.5 md:px-1 py-0.5 rounded" style=(tag(status)) { (incident.status) }
                (divisiveness(&reactions))
                div class="basis-full md:basis-auto md:ms-auto flex items-center gap-2 text-white/50" {
                    span class="flex items-center gap-1 text-xs" { (icon("message", 10, "", "")) " " (incident.count.reports) }
                    span class="flex items-center gap-1 text-xs" {
                        (icon("clock", 10, "", ""))
                        " "
                        (engine::instant(&incident.created_at).map(|ms| host::date(ms, false)).unwrap_or_default())
                    }
                }
            }
            h3 class="text-base font-semibold text-white/90" { (incident.title) }
            p class="text-sm text-white/50 line-clamp-2" { (incident.narrative) }
            (reaction_bar(&reactions, parts::INCIDENT, &incident.id, busy))
        }
    }
}

pub fn page(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            div class="flex items-center gap-2" {
                (icon("alert", 20, "", "color: var(--doctrine-error)"))
                h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" { (t.s("incident-feed", "Incident Feed")) }
            }
            p class="text-sm" style="color: var(--doctrine-text-muted)" {
                (t.s("hall-of-incidents-desc", "Every failure is content. Every outage is an event. This is the Hall of Incidents."))
            }
            @if it.incidents.waits() {
                (loading(t.s("incidents-loading", "Loading incidents…"), "space-y-3", 3, "h-32"))
            }
            div class="space-y-3 dc-arrive" {
                @for incident in it.incidents.had().into_iter().flatten() {
                    (card(incident, it.reacting.contains(&incident.id)))
                }
            }
            @if it.incidents.had().is_some_and(Vec::is_empty) {
                div class="text-center py-16 dc-arrive" {
                    (icon("alert", 32, "mx-auto mb-3 opacity-10", ""))
                    p class="text-sm text-white/50" { (t.s("all-systems-nominal", "All systems nominal. For now.")) }
                }
            }
        }
    }
}
