//! `strategies/safehouse/*`: the content the server lets this reader see, the disclosures, and recruiting.

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::Serialize;

use super::api::{Disclosure, Item, Recruited};
use super::parts::{self, PANEL, divisiveness, icon, loading, reaction_bar};
use super::{Doctrine, Msg, What};
use crate::engine::{self, FACTS};
use crate::host;

#[derive(Debug, Default)]
pub struct Recruiting {
    pub message: String,
    pub skills: String,
    pub code: Option<String>,
    pub busy: bool,
    pub shows_copied: bool,
    pub copied: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ask<'a> {
    personal_message: &'a str,
    target_skills: Vec<&'a str>,
    max_uses: u8,
}

impl Recruiting {
    pub(crate) fn generate(&mut self, cx: &mut Cx<Msg>) {
        if self.message.trim().is_empty() || self.busy {
            return;
        }
        self.busy = true;
        let body = Ask {
            personal_message: &self.message,
            target_skills: self.skills.split(',').map(str::trim).filter(|s| !s.is_empty()).collect(),
            max_uses: 5,
        };
        cx.send("POST", "/api/doctrine/recruitment/create", Some(&body), |answer| {
            Msg::Answered(What::Recruited, answer)
        });
    }

    /// One who may not recruit is refused, and nothing is said, as on the React page.
    pub(crate) fn answered(&mut self, answer: Answer) {
        self.busy = false;
        if let Some(Recruited { code }) = answer.found() {
            self.code = Some(code).filter(|code| !code.is_empty());
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct React<'a> {
    reaction: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    safehouse_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disclosure_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    incident_id: Option<&'a str>,
}

impl Doctrine {
    pub(crate) fn react(&mut self, kind: u8, id: String, reaction: usize, cx: &mut Cx<Msg>) {
        let Some((name, ..)) = parts::REACTIONS.get(reaction) else { return };
        if !self.reacting.insert(id.clone()) {
            return;
        }
        let of = |wanted| (kind == wanted).then_some(id.as_str());
        let body = React {
            reaction: name,
            safehouse_id: of(parts::SAFEHOUSE),
            disclosure_id: of(parts::DISCLOSURE),
            incident_id: of(parts::INCIDENT),
        };
        let done = id.clone();
        cx.send("POST", "/api/doctrine/reactions", Some(&body), move |answer| {
            Msg::Answered(What::Reacted(done), answer)
        });
    }
}

pub fn link(origin: &str, code: &str) -> String {
    [origin, "/strategies?recruit=", code].concat()
}

fn published(iso: &str) -> Option<String> {
    engine::instant(iso).map(|ms| host::date(ms, false))
}

fn card(item: &Item, busy: bool) -> Html {
    let (label, color) = match item.kind.as_str() {
        "DEV_LOG" => ("Dev Log", "#3B82F6"),
        "BUILD" => ("Build", "#22C55E"),
        "POSTMORTEM" => ("Postmortem", "#EF4444"),
        "DECISION" => ("Decision", "#A855F7"),
        "RAW_FOOTAGE" => ("Raw Footage", "#F59E0B"),
        "FINANCIAL" => ("Financial", "#14B8A6"),
        "VOTE" => ("Vote", "#F97316"),
        other => (other, "#6B7280"),
    };
    let tier = FACTS.tiers.get(&item.min_tier);
    let tier_color = tier.map_or("#6B7280", |tier| tier.color.0);
    html! {
        article data-key=(item.id) class="rounded-lg p-4 space-y-3 transition-colors hover:bg-white/[0.02]" style=(PANEL) {
            div class="flex items-center gap-2 flex-wrap" {
                span class="text-xs font-mono font-bold uppercase px-1.5 py-0.5 rounded" style=(["color: ", color, "; background-color: ", color, "15"].concat()) {
                    (label)
                }
                @if item.min_tier != "PUBLIC" {
                    span class="text-xs font-mono px-1.5 py-0.5 rounded" style=(["color: ", tier_color, "; background-color: ", tier_color, "15"].concat()) {
                        (tier.map_or(item.min_tier.as_str(), |tier| tier.name.0))
                    }
                }
                (divisiveness(&item.reactions))
                @if let Some(date) = item.published_at.as_deref().and_then(published) {
                    span class="ms-auto text-xs text-white/50" { (date) }
                }
            }
            h3 class="text-base font-semibold text-white/90" { (item.title) }
            p class="text-sm text-white/50 line-clamp-3" { (item.body) }
            (reaction_bar(&item.reactions, parts::SAFEHOUSE, &item.id, busy))
        }
    }
}

pub fn feed(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let items = it.content.had().map(|feed| &feed.items);
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (parts::heading(t, "safehouse-title", t.s("safehouse-title", "The Safehouse"), "shield"))
            p class="text-sm" style="color: var(--doctrine-text-muted)" {
                (t.s("safehouse-subtitle", "Classified intelligence. Raw development. Unfiltered process."))
            }
            @if it.content.waits() {
                (loading(t.s("safehouse-loading", "Loading the safehouse…"), "space-y-4", 3, "h-32"))
            }
            @if items.is_some_and(Vec::is_empty) {
                div class="text-center py-16 dc-arrive" {
                    (icon("shield", 32, "mx-auto mb-3 opacity-20", ""))
                    p class="text-sm text-white/60" { (t.s("no-intelligence", "No intelligence available at your clearance level.")) }
                    p class="text-xs text-white/50 mt-1" { (t.s("upgrade-tier", "Upgrade your tier to access classified content.")) }
                }
            }
            div class="space-y-3 dc-arrive" {
                @for item in items.into_iter().flatten() {
                    (card(item, it.reacting.contains(&item.id)))
                }
            }
        }
    }
}

fn drop_card(d: &Disclosure, busy: bool) -> Html {
    let classified = d.status == "CLASSIFIED";
    let (drawing, drawn, color) = match d.status.as_str() {
        "CLASSIFIED" => ("lock", "text-white/20", "color: #52525B"),
        "TEASED" => ("eye-off", "text-amber-400/60", "color: #F59E0B"),
        "DISCLOSED" => ("eye", "text-green-400/60", "color: #22C55E"),
        _ => ("", "", "color: #22C55E"),
    };
    html! {
        article data-key=(d.id) class="rounded-lg p-4 space-y-2"
            style=(if classified { "background: var(--doctrine-bg-secondary); border: 1px solid rgba(255,255,255,0.03); opacity: 0.5" } else { "background: var(--doctrine-bg-secondary); border: 1px solid rgba(255,255,255,0.06); opacity: 1" }) {
            div class="flex items-center gap-2" {
                @if !drawing.is_empty() { (icon(drawing, 12, drawn, "")) }
                span class="text-xs font-mono uppercase" style=(color) { (d.status) }
                span class="text-xs font-mono text-white/50" { (d.codename) }
                (divisiveness(&d.reactions))
            }
            h3 class=(if classified { "text-sm font-semibold text-white/20 blur-sm select-none" } else { "text-sm font-semibold text-white/90" }) {
                (d.public_title)
            }
            @if let Some(narrative) = d.narrative.as_ref().filter(|n| !n.is_empty()) {
                p class="text-xs text-white/60 line-clamp-2" { (narrative) }
            }
            @if d.status == "DISCLOSED" {
                (reaction_bar(&d.reactions, parts::DISCLOSURE, &d.id, busy))
            }
        }
    }
}

pub fn drops(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            div {
                h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" {
                    (t.s("controlled-disclosures", "Controlled Disclosures"))
                }
                p class="text-sm mt-1" style="color: var(--doctrine-text-muted)" {
                    (t.s("features-not-released", "Features are not released. They are disclosed."))
                }
            }
            @if it.disclosures.waits() {
                (loading(t.s("drops-loading", "Loading drops…"), "space-y-3", 3, "h-24"))
            }
            div class="space-y-3 dc-arrive" {
                @for d in it.disclosures.had().into_iter().flatten() {
                    (drop_card(d, it.reacting.contains(&d.id)))
                }
            }
        }
    }
}

fn form(it: &Doctrine) -> Html {
    let c = use_t("c-doctrine");
    let r = &it.recruiting;
    let title = |key: &str, english: &str| {
        html! {
            h3 class="text-sm font-semibold text-white/80 flex items-center gap-2" {
                (icon("user-plus", 16, "", "color: var(--doctrine-accent, #F97316)"))
                (c.of(key, english))
            }
        }
    };
    let ground = "background: var(--doctrine-bg-secondary, #141416)";
    if let Some(code) = &r.code {
        let copied = if r.shows_copied { c.s("link-copied", "Link copied") } else { c.s("copy-link", "Copy link") };
        return html! {
            div class="space-y-3 p-4 rounded-lg" style=(ground) data-key="made" {
                (title("recruitment-link-generated", c.s("recruitment-link-generated", "Recruitment Link Generated")))
                div class="flex items-center gap-2" {
                    code class="flex-1 text-xs font-mono text-white/60 bg-white/5 p-2 rounded truncate" { (link(&it.origin, code)) }
                    button type="button" data-do=(act(&Msg::Copy)) aria-label=(copied)
                        class="rounded hover:bg-white/10 transition-colors size-11 shrink-0 flex items-center justify-center" {
                        @if r.shows_copied { (icon("check", 16, "text-green-400", "")) } @else { (icon("copy", 16, "text-white/60", "")) }
                    }
                }
                button type="button" data-do=(act(&Msg::Another))
                    class="text-sm md:text-xs text-white/60 hover:text-white/90 transition-colors min-h-11 md:min-h-0 flex items-center" {
                    (c.s("generate-another", "Generate another"))
                }
            }
        };
    }
    html! {
        div class="space-y-3 p-4 rounded-lg" style=(ground) data-key="form" {
            (title("recruit-an-asset", c.s("recruit-an-asset", "Recruit an Asset")))
            textarea aria-label=(c.s("recruitment-message-label", "Recruitment message")) data-input=(act(&Msg::Message("$value".into())))
                placeholder=(c.s("recruitment-message-placeholder", "Write a personal recruitment message...")) maxlength="500"
                class="w-full h-28 md:h-24 text-base md:text-sm bg-white/5 border border-white/10 rounded-lg p-3 text-white/80 placeholder:text-white/50 resize-none focus:border-white/20" {
                (r.message)
            }
            input type="text" aria-label=(c.s("target-skills-label", "Target skills")) value=(r.skills) data-input=(act(&Msg::Skills("$value".into())))
                placeholder=(c.s("target-skills-placeholder", "Target skills (comma-separated): frontend, design, music"))
                class="w-full text-base md:text-sm bg-white/5 border border-white/10 rounded-lg p-3 md:p-2.5 text-white/80 placeholder:text-white/50 focus:border-white/20 min-h-11";
            button type="button" data-do=(act(&Msg::Generate)) disabled[r.message.trim().is_empty() || r.busy]
                class="w-full py-3 md:py-2 text-base md:text-sm font-medium rounded-lg transition disabled:opacity-40 min-h-11"
                style="background: var(--doctrine-accent, #F97316); color: #000" {
                @if r.busy { (c.s("generating", "Generating...")) } @else { (c.s("generate-recruitment-code", "Generate Recruitment Code")) }
            }
        }
    }
}

pub fn recruit(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-2xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (parts::heading(t, "asset-recruitment", t.s("asset-recruitment", "Asset Recruitment"), "user-plus"))
            p class="text-base md:text-sm" style="color: var(--doctrine-text-muted)" {
                (t.s("recruit-description", "You don't sign up for this. You're recruited. Generate personalized invite links for targets whose skills would strengthen the coalition."))
            }
            (form(it))
            div class="rounded-lg p-4 space-y-2" style=(PANEL) {
                h3 class="text-sm md:text-xs font-mono uppercase tracking-wider text-white/60" {
                    (t.s("how-recruitment-works", "How Recruitment Works"))
                }
                ul class="text-sm md:text-xs text-white/50 space-y-1.5 md:space-y-1" {
                    li { (t.s("recruit-step-1", "1. Generate a personalized invite link with a custom message")) }
                    li { (t.s("recruit-step-2", "2. Share the link with your target recruit")) }
                    li { (t.s("recruit-step-3", "3. When they join, you earn 50 XP per signup")) }
                    li { (t.s("recruit-step-4", "4. If they convert to a paid tier, you earn 200 XP")) }
                    li { (t.s("recruit-step-5", "5. Links expire after 30 days or max uses")) }
                }
            }
        }
    }
}
